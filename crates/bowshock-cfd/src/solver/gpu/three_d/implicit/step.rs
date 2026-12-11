impl LazySolver3 {
    /// Positivity damping: `alpha` is the first of `1, 1/2, .., 1/128` for which `U + alpha dU` has `rho > 0`, `p > 0` and five finite components, `0` if there is none;
    /// decided in f32 from the f32 view of `U`.
    fn damping3(&self, u: &V5, du: &V5) -> F {
        let ok = |a: f32| -> Array<bool> {
            let q: V5 = v5(|k| &u[k] + a * &du[k]);
            let w = cons_to_prim_f5(&q);
            let finite = q.iter().map(|x| x.is_finite()).reduce(|a, b| a & b).expect("the conserved state has five components");
            w[0].gt(0.0f32) & w[4].gt(0.0f32) & finite
        };
        let last = 1.0f32 / 128.0;
        let mut alpha = select(&ok(last), last, 0.0f32);
        for k in (0..7).rev() {
            let a = 0.5f32.powi(k);
            alpha = select(&ok(a), a, &alpha);
        }
        alpha
    }

    /// One implicit iteration of the loop state `s` (`implicit::step`): the new state and the density residual of `R` at the start of the iteration, CFL ramp advanced (`cfl <- min(growth cfl, cfl_max)`, `s[6]`);
    /// `X = AF^{-1} (dt R)`, defect corrections `sub_iters - 1` times (the first from the solve intermediates, see [`LazySolver3::n_apply3`]), `U += alpha X`.
    fn implicit_step3(&self, s: &State3, p: &ImplicitParams, lim: Limiter) -> State3 {
        let u = unpack3(s);
        let mu_t = self.turb.as_ref().map(|_| s[9].clone());
        let rs = self.residual3(&u, mu_t.as_ref(), lim, false);
        let (prim, w, r0) = (&rs.p, &rs.w, &rs.res);
        let rn = self.residual_norm3(&r0[0]);

        // the f32 left-hand side: primitives with ghosts, pseudo-time step, factors
        let wf: V5 = Self::lhs_rec3(w).cache();
        // low-Mach preconditioning (`ImplicitParams::low_mach_precond`, the CPU `implicit::step`): `P` of every cell from the f32 primitives
        let pc: Option<Pc3> = LmGpu3::of(p, &self.cfg.freestream).map(|lm| {
            let wk: V5 = v5(|k| wf[k].slice(0, 2..self.ni + 2).slice(1, 2..self.nj + 2).slice(2, 2..self.nk + 2));
            Pc3 { p: self.p_cells3(&wk, &lm), lm }
        });
        let wk: V5 = v5(|k| wf[k].slice(0, 2..self.ni + 2).slice(1, 2..self.nj + 2).slice(2, 2..self.nk + 2));
        // the capped phase starts at its own `cfl_max` at once (`ImplicitParams::at_iter`; the CPU step takes the ramp's value capped by it)
        let cfl = if p.dt_k_cap.is_some() { lhs(&s[6]).minimum(cf(p.cfl_max)) } else { lhs(&s[6]) };
        // a viscous run: the diffusive rates of the directions in the time step and the diffusive spectral radius of every face in the dissipation
        let (diff, lam): (Option<[F; 3]>, Option<[F; 3]>) = match (&self.visc, &rs.vis) {
            (Some(vg), Some(vis)) => {
                let d = self.diffusion_rates3(&vis.cell, &vis.mu_t, &prim[0]);
                let lam = self.lambda_pass3(vg, w, &vis.cell, &vis.mu_t, vis.wall.as_ref().map(|w| &w[2]));
                (Some(std::array::from_fn(|k| lhs(&d[k]).cache())), Some(std::array::from_fn(|k| lhs(&lam[k]).cache())))
            }
            _ => (None, None),
        };
        let dt = self.pseudo_dt3(&wk, &cfl, p.dt_mode, p.dt_k_cap.map_or(f64::INFINITY, |k| k.cap), diff.as_ref(), pc.as_ref().map(|c| &c.lm)).cache();
        let b: V5 = v5(|k| &lhs(&r0[k]) * &dt);
        let lam = lam.as_ref();
        let du = match p.line_solve {
            LineSolve3::DiagonalCorrected => self.diag_du3(&wf, &wk, &dt, p, &b),
            LineSolve3::Block => {
                let nd = self.n_dirs3();
                let fac: Vec<Factor3> = (0..nd).map(|dir| self.factor3(&wf, &wk, &dt, p, dir, lam, pc.as_ref())).collect();
                let pm = pc.as_ref().map(|c| &c.p);
                // DDADI (`ImplicitParams::ddadi`): every factor gets the full diagonal `D` and `D` stands where `P` stood (the CPU `dd_diagonal`)
                let mut fac = fac;
                let dd: Option<[F; 25]> = p.ddadi.map(|_| self.dd_diagonal3(&mut fac, pm));
                let centre: Option<&[F; 25]> = dd.as_ref().or(pm);
                // right-hand side and defect correction
                let (x, y, mut du) = self.approx_factor3_parts(&fac, &b, centre);
                let mut passes = 1;
                if p.lines && p.sub_iters >= 2 {
                    // the first defect, from the intermediates of the solve: `r = N_i (X - dU) + N_j (Y - dU)` (wedge mode: `Y = dU`, so `r = N_i (X - dU)`); with the full
                    // diagonal the same expansion holds with the off-diagonal parts `O_d` for `N_d` (`(D + O_i) X = b`, `(D + O_j) Y = D X`, `(D + O_k) dU = D Y`)
                    let nop = |dir: usize, z: &V5| if dd.is_some() { self.off_diag3(&fac[dir], dir, z) } else { self.n_apply3(&fac[dir], dir, z, p) };
                    let ni_ = nop(0, &v5(|k| &x[k] - &du[k]));
                    let r: V5 = if nd == 3 {
                        let nj_ = nop(1, &v5(|k| &y[k] - &du[k]));
                        v5(|k| &ni_[k] + &nj_[k])
                    } else {
                        ni_
                    };
                    let corr = self.approx_factor3(&fac, &r.cache(), centre);
                    du = v5(|k| &du[k] + &corr[k]);
                    passes = 2;
                }
                for _ in passes..p.sub_iters.max(1) {
                    // `r = b - (A_i + A_j + A_k - 2 P) du` (two factors: `A_i + A_j - P`), `P = I` without the preconditioning, `D` for DDADI
                    let a: Vec<V5> = (0..nd).map(|dir| self.apply_factor3(&fac[dir], dir, &du)).collect();
                    let pdu: Option<V5> = centre.map(|m| mv5(m, &du).cache());
                    let r: V5 = v5(|k| {
                        let pk = pdu.as_ref().map_or_else(|| du[k].clone(), |p| p[k].clone());
                        &b[k] - (a.iter().fold(&pk * -((nd - 1) as f32), |acc, x| acc + &x[k]))
                    });
                    let corr = self.approx_factor3(&fac, &r.cache(), centre);
                    du = v5(|k| &du[k] + &corr[k]);
                }
                // the correction of DDADI is relaxed by `omega`
                match p.ddadi.filter(|&w| w != 1.0) {
                    Some(omega) => v5(|k| &du[k] * cf(omega)),
                    None => du,
                }
            }
        };

        // update with positivity damping
        let alpha = self.damping3(&Self::lhs_rec3(&u), &du);
        let moved = match &self.geo.fluid {
            Some(fluid) => alpha.gt(0.0f32) & fluid,
            None => alpha.gt(0.0f32),
        };
        let alpha = from_lhs(&alpha);
        let un: Rec3 = rec3(|k| select(&moved, &u[k] + &alpha * from_lhs(&du[k]), &u[k]));
        let cfl_next = (&s[6] * c(p.growth)).minimum(c(p.cfl_max));
        let turb = self.turb_step3(s, &from_lhs(&dt), &rs);
        // the forces of the state this step started from, from the pressure and the viscous face fluxes evaluated above (the force monitor of the loop)
        let mon = self.force_monitor3(&rs.p[4], rs.vis.as_ref().map(|v| &v.fv)).unwrap_or_else(|| &s[10] * c(1.0));
        pack3(un, rn, cfl_next, turb, mon)
    }
}
