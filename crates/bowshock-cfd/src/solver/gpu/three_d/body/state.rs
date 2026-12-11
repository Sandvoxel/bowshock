impl LazySolver3 {
    pub fn config(&self) -> &Config3 {
        &self.cfg
    }

    /// Replaces the configuration (free stream, CFL, limiter, `first_order_iters`, low-Mach flag, scheme) without touching state or geometry; the next run reads it when it traces its step.
    /// Changing the scheme restarts the CFL ramp; a change of the free stream does not ([`LazySolver3::restart_ramp`]).
    pub fn set_config(&mut self, cfg: &Config3) -> Result<()> {
        let scheme_changed = cfg.scheme != self.cfg.scheme;
        self.compiled = None;
        self.cfg = cfg.clone();
        if scheme_changed {
            self.restart_ramp()?;
        }
        Ok(())
    }

    /// The convergence scheme.
    pub fn scheme(&self) -> Scheme3 {
        self.cfg.scheme
    }

    /// CFL of the first iteration after a restart of the ramp: `min(cfl0, cfl_max)` for the implicit scheme, the constant `Config3::cfl` of the explicit one.
    fn cfl_start(&self) -> f64 {
        match self.cfg.scheme {
            Scheme3::Implicit(p) => p.cfl0.min(p.cfl_max),
            Scheme3::Explicit => self.cfg.cfl,
        }
    }

    /// Restarts the CFL ramp of the implicit scheme at `cfl0` (call at the start of a run and after a change of the free stream; the loop state of
    /// the explicit scheme carries the constant CFL).
    pub fn restart_ramp(&mut self) -> Result<()> {
        let cfl = up(&self.ctx, &[self.cfl_start()], 1)?;
        if let Some(s) = &mut self.state {
            s[6] = cfl;
        }
        Ok(())
    }

    /// Puts the CFL of the implicit scheme's ramp at `cfl` (at most `cfl_max`) instead of restarting it at `cfl0`: a warm start from a converged field of a neighbouring
    /// point goes on at the CFL the neighbour ended at (the ramp then continues from there up to `cfl_max`).
    pub fn set_cfl(&mut self, cfl: f64) -> Result<()> {
        let cfl = match self.cfg.scheme {
            Scheme3::Implicit(p) => cfl.min(p.cfl_max),
            Scheme3::Explicit => self.cfg.cfl,
        };
        let cfl = up(&self.ctx, &[cfl], 1)?;
        if let Some(s) = &mut self.state {
            s[6] = cfl;
        }
        Ok(())
    }

    /// A copy of the loop state to return to ([`LazySolver3::restore`]), downloaded to host memory (the raw `S` elements: a restore gives back the state bit for bit): the CFL
    /// controller of the runner keeps up to seven of them, 49 B per cell each of an SST run, which as device arrays would be 340 B per cell of the pool.
    pub fn snapshot(&self) -> Result<Snapshot3> {
        self.snapshot_into(None)
    }

    /// [`LazySolver3::snapshot`] into the host buffers of `spare` (a snapshot of the same grid that is no longer needed): a read-back into memory the host already owns costs about half
    /// of one into fresh pages (`Array::read_into`), and a snapshot is taken every chunk of a run.
    pub fn snapshot_into(&self, spare: Option<Snapshot3>) -> Result<Snapshot3> {
        let state = self.state.as_ref().ok_or_else(no_state)?;
        let mut spare = spare.map_or_else(Vec::new, |s| s.state).into_iter();
        let arrays = state
            .iter()
            .map(|a| {
                let mut v = spare.next().map_or_else(Vec::new, |(v, _)| v);
                if v.len() == a.len() {
                    a.read_into(&mut v)?;
                } else {
                    v = a.to_vec()?;
                }
                Ok((v, a.shape()))
            })
            .collect::<Result<_>>()?;
        Ok(Snapshot3 { state: arrays, iter: self.iter })
    }

    /// Returns to `snap` (the state, the CFL of its ramp and the iteration count); with `cfl_cap` the CFL of the state is at most that (a controller that lowers `cfl_max`
    /// after a failure: [`LazySolver3::set_config`] first, then this).
    pub fn restore(&mut self, snap: &Snapshot3, cfl_cap: Option<f64>) -> Result<()> {
        let state: Vec<A> = snap.state.iter().map(|(v, shape)| Array::from_slice_on(&self.ctx, v, *shape)).collect::<Result<_>>()?;
        let mut state: State3 = state.try_into().unwrap_or_else(|_| unreachable!("a snapshot holds the 11 arrays of the loop state"));
        if let Some(cap) = cfl_cap {
            let cfl = to_f64(&state[6])?[0].min(cap);
            state[6] = up(&self.ctx, &[cfl], 1)?;
        }
        self.state = Some(state);
        self.iter = snap.iter;
        Ok(())
    }

    /// Overwrites the conserved state and restarts the iteration counter and the CFL ramp (`k`, `omega`, `mu_t` of an SST run at the free stream).
    pub fn set_state(&mut self, u: &[Cons3]) -> Result<()> {
        self.set_state_turb(u, None)
    }

    /// [`LazySolver3::set_state`] with the `[k, omega]` of every cell given (`Some`; `mu_t = min(rho k / omega, 1e5 / re_c)`, the host init's value for a cell without strain and
    /// wall distance). Solid cells and jet cells are as in `set_state`; `None` is the free stream.
    pub fn set_state_turb(&mut self, u: &[Cons3], turb_in: Option<&[[f64; 2]]>) -> Result<()> {
        // the jet cells hold the jet state whatever the caller passes (a reset to the free stream, a state of another Mach number)
        let mut u = u.to_vec();
        if let Some(j) = &self.jet {
            let q = prim_to_cons3(&j.state.state);
            for &c in &j.cells {
                u[c] = q;
            }
        }
        let mut s = upload_state3(&self.ctx, &u, [self.ni, self.nj, self.nk], self.cfl_start())?;
        // an SST run restarts `k`, `omega`, `mu_t` at the free stream (the host `turbulence::init`) or at the given scalars; the other runs carry three one-element placeholders
        if let Some(t) = &self.turb {
            let (mut turb, mut mu_t) = t.init_host(&self.solid_host, self.cfg.freestream[0]);
            if let Some(given) = turb_in {
                let cap = 1e5 / t.re_c;
                for c in 0..turb.len() {
                    if !self.solid_host[c] {
                        turb[c] = given[c];
                        mu_t[c] = (u[c][0] * given[c][0] / given[c][1]).min(cap) * t.gamma_host.get(c).copied().unwrap_or(1.0);
                    }
                }
            }
            if let Some(j) = &self.jet {
                for &c in &j.cells {
                    turb[c] = j.state.turb;
                    mu_t[c] = j.state.state[0] * j.state.turb[0] / j.state.turb[1];
                }
            }
            let shape = [self.ni, self.nj, self.nk];
            s[7] = up(&self.ctx, &turb.iter().map(|x| x[0]).collect::<Vec<_>>(), shape)?;
            s[8] = up(&self.ctx, &turb.iter().map(|x| x[1]).collect::<Vec<_>>(), shape)?;
            s[9] = up(&self.ctx, &mu_t, shape)?;
        }
        self.state = Some(s);
        self.iter = 0;
        Ok(())
    }

    /// The conserved state on the host, `ni * nj * nk` in the order of `Grid3::cell`.
    pub fn state_f64(&self) -> Result<Vec<Cons3>> {
        download_state3(self.state.as_ref().ok_or_else(no_state)?)
    }
}
