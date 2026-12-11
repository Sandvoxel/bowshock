impl LazySolver3 {
    /// One SSP-RK3 step with local time stepping; returns the new state and the first-stage density residual `sqrt(sum (d rho / dt)^2 / N)`.
    /// `u1 = u0 + dt L(u0)`, `u2 = 3/4 u0 + 1/4 (u1 + dt L(u1))`, `u3 = 1/3 u0 + 2/3 (u2 + dt L(u2))`.
    fn rk3_3(&self, u0: &Rec3, mu_t: Option<&A>, lim: Limiter) -> (Rec3, A, A, Resid3) {
        let r0 = self.residual3(u0, mu_t, lim, true);
        let dt = r0.dt.clone().expect("the residual stage was called with compute_dt = true");
        let rn = self.residual_norm3(&r0.res[0]);
        let u1 = self.keep_solid3(rec3(|k| &u0[k] + &dt * &r0.res[k]), u0);
        let r1 = self.residual3(&u1, mu_t, lim, false);
        let u2 = self.keep_solid3(rec3(|k| c(0.25) * (&u1[k] + &dt * &r1.res[k]) + c(0.75) * &u0[k]), u0);
        let r2 = self.residual3(&u2, mu_t, lim, false);
        let u3 = self.keep_solid3(rec3(|k| c(2.0 / 3.0) * (&u2[k] + &dt * &r2.res[k]) + c(1.0 / 3.0) * &u0[k]), u0);
        // the turbulence update reads the last evaluation (`Solver3::turbulence_update` after the stages) and the time step of the first
        (u3, rn, dt, r2)
    }

    fn limiter3(&self, iter: usize) -> Limiter {
        if iter < self.cfg.first_order_iters {
            Limiter::FirstOrder
        } else {
            self.cfg.limiter
        }
    }

    /// Number of iterations from `self.iter` that use the same limiter (the traced step is specific to the limiter).
    fn phase_len3(&self, left: usize) -> usize {
        let mut left = left;
        if self.iter < self.cfg.first_order_iters {
            left = left.min(self.cfg.first_order_iters - self.iter);
        }
        // the capped `k` rate of the pseudo-time step starts at `KCap::from_iter` (the traced step is specific to it too)
        if let Scheme3::Implicit(crate::solver::implicit_params::ImplicitParams { dt_k_cap: Some(k), .. }) = self.cfg.scheme {
            if self.iter < k.from_iter {
                left = left.min(k.from_iter - self.iter);
            }
        }
        left
    }

    /// Whether the pseudo-time step of iteration `self.iter` has the capped `k` rate ([`ImplicitParams::at_iter`]).
    fn k_capped3(&self) -> bool {
        matches!(self.cfg.scheme, Scheme3::Implicit(p) if p.at_iter(self.iter).dt_k_cap.is_some())
    }

    /// One iteration of the configured scheme from the loop state.
    fn step3(&self, s: &State3, lim: Limiter) -> State3 {
        match self.cfg.scheme {
            Scheme3::Implicit(p) => self.implicit_step3(s, &p.at_iter(self.iter), lim),
            Scheme3::Explicit => {
                let mu_t = self.turb.as_ref().map(|_| s[9].clone());
                let (u, rn, dt, last) = self.rk3_3(&unpack3(s), mu_t.as_ref(), lim);
                let turb = self.turb_step3(s, &dt, &last);
                pack3(u, rn, &s[6] * c(1.0), turb, &s[10] * c(1.0))
            }
        }
    }

    /// `n` iterations as one `iterate_until_all` loop per limiter phase (the step is traced once and its kernels replayed, the density residual
    /// recorded on the GPU every iteration, the host waits once per `sync` iterations); returns the residual history.
    pub fn run(&mut self, n: usize, sync: usize) -> Result<Vec<f64>> {
        Ok(self.run_monitored(n, sync)?.0)
    }

    /// [`LazySolver3::run`] that also returns the force monitor of every iteration (`[Fx, Fz, Mz]` summed over the monitored classes, see
    /// [`LazySolver3::set_force_monitor`]; empty without a monitor): entry `i` belongs to the state the step `i` started from, one iteration behind the residual.
    pub fn run_monitored(&mut self, n: usize, sync: usize) -> Result<(Vec<f64>, Vec<[f64; 3]>)> {
        let mut history = Vec::with_capacity(n);
        let mut forces = Vec::new();
        let monitor = self.monitor.is_some();
        let mut left = n;
        while left > 0 {
            let seg = self.phase_len3(left);
            let lim = self.limiter3(self.iter);
            let key = (lim, self.staging, [self.skip_k, self.no_dt_k, self.k_wall_flux, self.k_src, self.k_capped3()], sync);
            // the loop is traced once per (limiter, configuration): a chunk then costs only its launches (`luma::compile_until_all`; the setters that change what the step
            // reads drop the compiled loop). A step Luma cannot compile (a read-back inside it) runs through `iterate_until_all`, traced again every call
            if self.compiled.as_ref().is_none_or(|c| c.key != key || c.max < seg) {
                // the plan being replaced is dropped before the new trace; no `Context::trim` around the trace: with Luma 620c688 it lowers neither the compile peak nor the steady figure
                // (the trim of 231c986 saved a plan's worth of exact-size buffers that no longer exist)
                self.compiled = None;
                let init = self.state.as_ref().ok_or_else(no_state)?;
                match luma::compile_until_all(init, records3(luma::Until::new(seg).check_every(sync), monitor), |s, _| self.step3(s, lim)) {
                    Ok(run) => self.compiled = Some(CompiledLoop3 { key, max: seg, run }),
                    Err(luma::LumaError::Unsupported(_)) => {}
                    Err(e) => return Err(e),
                }
            }
            let init = self.state.take().ok_or_else(no_state)?;
            let run = match &mut self.compiled {
                Some(c) => c.run.run_steps(init, seg)?,
                None => luma::iterate_until_all(init, records3(luma::Until::new(seg).check_every(sync), monitor), |s, _| self.step3(s, lim))?,
            };
            history.extend(read_history(&run)?);
            if monitor {
                forces.extend(read_forces3(&run)?);
            }
            self.state = Some(run.state);
            self.iter += seg;
            left -= seg;
        }
        Ok((history, forces))
    }

    /// `n` iterations as one `iterate_all` replay per limiter phase (no residual history).
    pub fn run_replay(&mut self, n: usize) -> Result<()> {
        let mut left = n;
        while left > 0 {
            let seg = self.phase_len3(left);
            let lim = self.limiter3(self.iter);
            let init = self.state.take().ok_or_else(no_state)?;
            self.state = Some(luma::iterate_all(init.each_ref(), seg, |s| self.step3(s, lim)));
            self.iter += seg;
            left -= seg;
        }
        Ok(())
    }

    /// `n` iterations calling the step every iteration and evaluating the new state with `eval_all` (no replay). Returns the evaluated residual
    /// scalars (read them with [`Residuals::read`]).
    pub fn run_eval(&mut self, n: usize) -> Result<Residuals> {
        let mut history = Vec::with_capacity(n);
        let mut s = self.state.take().ok_or_else(no_state)?;
        for _ in 0..n {
            s = self.step3(&s, self.limiter3(self.iter));
            luma::eval_all(&s.iter().collect::<Vec<_>>())?;
            history.push(s[5].clone());
            self.iter += 1;
        }
        self.state = Some(s);
        Ok(Residuals(history))
    }

    /// Waits for the GPU.
    pub fn sync(&self) -> Result<()> {
        self.ctx.sync()
    }

    /// The residual `dU/dt` and time step of the current state, on the host (`ni * nj * nk` records, `dt`).
    pub fn residual_f64(&self, lim: Limiter) -> Result<(Vec<Cons3>, Vec<f64>)> {
        let u = unpack3(self.state.as_ref().ok_or_else(no_state)?);
        let (r, dt) = self.eval_residual(&u, lim, true);
        let r: Vec<Vec<f64>> = r.iter().map(to_f64).collect::<Result<_>>()?;
        let dt = to_f64(&dt.ok_or_else(|| luma::LumaError::Unsupported("residual stage returned no time step".into()))?)?;
        Ok(((0..self.ni * self.nj * self.nk).map(|q| [r[0][q], r[1][q], r[2][q], r[3][q], r[4][q]]).collect(), dt))
    }

    /// GPU time per kernel of one full SSP-RK3 step (three residual evaluations and the stage updates) as the `eval` loop launches it, and where
    /// fusion cut the expressions.
    pub fn profile_step(&mut self) -> Result<luma::Profile> {
        self.run_eval(1)?;
        self.ctx.sync()?;
        let ctx = self.ctx.clone();
        let (out, profile) = ctx.profile(|| -> Result<()> {
            self.run_eval(1)?;
            self.ctx.sync()
        })?;
        out?;
        Ok(profile)
    }

    /// GPU time per kernel of `n` iterations of the `iterate_all` replay (the profile adds up all `n`), after a warm-up call that traces and
    /// compiles it.
    pub fn profile_replay(&mut self, n: usize) -> Result<luma::Profile> {
        self.run_replay(n)?;
        self.ctx.sync()?;
        let ctx = self.ctx.clone();
        let (out, profile) = ctx.profile(|| -> Result<()> {
            self.run_replay(n)?;
            self.ctx.sync()
        })?;
        out?;
        Ok(profile)
    }

    /// Host seconds to build the lazy expression of one SSP-RK3 step from the current state, `n` times, without evaluating anything.
    pub fn trace_seconds(&self, n: usize) -> f64 {
        let u = unpack3(self.state.as_ref().expect("trace_seconds needs a state: GpuSolver3::from_host sets it"));
        let lim = self.cfg.limiter;
        let t0 = std::time::Instant::now();
        for _ in 0..n {
            std::hint::black_box(self.rk3_3(&u, None, lim));
        }
        t0.elapsed().as_secs_f64()
    }

    /// Host seconds to build the lazy expression of one step of the configured scheme (the implicit step when `Scheme3::Implicit`) from the current state, `n` times, without
    /// evaluating anything: what the loop's one trace costs, and what an eval-per-iteration loop pays every iteration.
    pub fn trace_step_seconds(&self, n: usize) -> f64 {
        let s = self.state.as_ref().expect("trace_step_seconds needs a state");
        let lim = self.limiter3(self.iter);
        let t0 = std::time::Instant::now();
        for _ in 0..n {
            std::hint::black_box(self.step3(s, lim));
        }
        t0.elapsed().as_secs_f64()
    }
}
