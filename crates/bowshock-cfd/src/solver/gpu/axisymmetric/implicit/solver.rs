impl LazySolver {
    /// The f32 view of the state `a` (the left-hand side runs in f32; see the module comment).
    fn lhs_rec(r: &Rec) -> V4 {
        std::array::from_fn(|k| lhs(&r[k]))
    }

    /// Number of cells along the lines of direction `dir` (0: i lines, 1: j lines).
    fn line_len(&self, dir: usize) -> usize {
        if dir == 0 {
            self.ni
        } else {
            self.nj
        }
    }

    /// `T = dU_ghost / dU_interior` of the first ghost layer of boundary `side`: exact for free stream (0), extrapolation (`I`) and slip wall; for the characteristic and
    /// pressure-outflow far fields a central difference with `h = 1e-3 (1 + |U_q|)` (`1e-7` is below f32 resolution). `implicit_bc = false`: `T = 0`.
    fn ghost_jacobian(&self, side: usize, edge: &V4, p: &ImplicitParams) -> Tj {
        if !p.implicit_bc {
            return Tj::Zero;
        }
        let e = &self.lg.edge[side];
        let fs = self.cfg.freestream;
        let ghost = |w: &V4| -> V4 {
            match self.cfg.bc[side] {
                Bc::Characteristic => characteristic_ghost_f(&fs, w, &e.onx, &e.onr),
                _ => pressure_outflow_ghost_f(fs[3], w, &e.onx, &e.onr),
            }
        };
        match self.cfg.bc[side] {
            Bc::Freestream => Tj::Zero,
            Bc::Extrapolate => Tj::Eye,
            Bc::SlipWall => Tj::Mat(self.wall_jacobian(side, e)),
            Bc::Characteristic | Bc::PressureOutflow => {
                let u0 = prim_to_cons_f(edge);
                let mut entries: [E; 16] = std::array::from_fn(|_| E::Z);
                for q in 0..4 {
                    let h = 1e-3f32 * (1.0f32 + u0[q].abs());
                    let ghost_at = |sign: f32| -> V4 {
                        let mut uq = u0.clone();
                        uq[q] = &u0[q] + sign * &h;
                        prim_to_cons_f(&ghost(&cons_to_prim_f(&uq)))
                    };
                    let (gp, gm) = (ghost_at(1.0), ghost_at(-1.0));
                    for r in 0..4 {
                        entries[4 * r + q] = E::A((&gp[r] - &gm[r]) / (2.0f32 * &h));
                    }
                }
                Tj::Mat(Blk(entries))
            }
        }
    }

    /// Local pseudo-time step from the cell primitives `wk` (f32): `dt = cfl A / (L_i + L_j)` (`DtMode::Sum`) or `cfl A / (2 min(L_i, L_j))` (`DtMode::MinDirection`),
    /// `L_d` half the sum of `(|u.n| + c) len` over the two faces of direction `d`; `cfl` is the one-element loop-state array.
    fn pseudo_dt(&self, wk: &V4, cfl: &F, mode: DtMode, xij: Option<(F, F)>, lm: Option<&LmGpu>) -> F {
        let g = &self.lg;
        let c2 = cf(GAMMA) * &wk[3] / &wk[0];
        let cs = c2.sqrt();
        // preconditioned: `U_r^2 / c^2 = b`, `|u'| + c'` with `u' = u_n (1 + b) / 2`, `c' = sqrt(u_n^2 (1 - b)^2 + 4 b c^2) / 2`
        let b = lm.map(|l| &l.ur2(&(&wk[1] * &wk[1] + &wk[2] * &wk[2]), &c2) / &c2);
        let lam = |dir: usize, upper: bool| -> F {
            let d = &g.dir[dir];
            let n = self.line_len(dir);
            let r = if upper { 1..n + 1 } else { 0..n };
            let un = &wk[1] * d.nx.slice(dir, r.clone()) + &wk[2] * d.nr.slice(dir, r.clone());
            let rad = match &b {
                Some(b) => {
                    let omb = 1.0f32 - b;
                    (0.5f32 * &un * (1.0f32 + b)).abs() + 0.5f32 * (&un * &un * &omb * &omb + 4.0f32 * b * &c2).sqrt()
                }
                None => un.abs() + &cs,
            };
            rad * d.len.slice(dir, r)
        };
        let li = 0.5f32 * (lam(0, false) + lam(0, true));
        let lj = 0.5f32 * (lam(1, false) + lam(1, true));
        // a viscous run adds the diffusive limits of the two directions (`diffusion_rates`)
        let (li, lj) = match xij {
            Some((xi, xj)) => (li + xi, lj + xj),
            None => (li, lj),
        };
        match mode {
            DtMode::Sum => cfl * &g.area / (&li + &lj),
            DtMode::MinDirection => cfl * &g.area / (2.0f32 * li.minimum(&lj)),
        }
    }

    /// Blocks `(lo, d, up)` of `I - dt J_dir` for every cell (`assemble`, `cell_blocks`) from the face matrices `FL = A(U_L) + D`, `FR = A(U_R) - D`: `lo = -s_l FL_lower`,
    /// `d = I + s_u FL_upper - s_l FR_lower` (+ source for j lines), `up = s_u FR_upper`; line ends fold `lo T` / `up T` into `d`; `lines = false`: `lo = up = 0`.
    fn factor(&self, wf: &V4, wk: &V4, dt: &F, p: &ImplicitParams, dir: usize, vf: Option<&VFlow>, lm: Option<&LmGpu>, pk: Option<&[F; 16]>) -> Factor {
        let (ni, nj) = (self.ni, self.nj);
        let g = &self.lg;
        let dg = &g.dir[dir];
        let n = self.line_len(dir);

        // face matrices: the states below / above every face of the direction, from the padded primitives (two ghost layers)
        let (l, r): (V4, V4) = if dir == 0 {
            let wi: V4 = std::array::from_fn(|k| wf[k].slice(1, 2..nj + 2));
            (std::array::from_fn(|k| wi[k].slice(0, 1..ni + 2)), std::array::from_fn(|k| wi[k].slice(0, 2..ni + 3)))
        } else {
            let wj: V4 = std::array::from_fn(|k| wf[k].slice(0, 2..ni + 2));
            (std::array::from_fn(|k| wj[k].slice(1, 1..nj + 2)), std::array::from_fn(|k| wj[k].slice(1, 2..nj + 3)))
        };
        // the base wall: the state below the face `i_end` of a row `j_sting..j_end` is the reflection of the first fluid cell about the face
        // (not the padded state there, which is solid or a j-direction block ghost)
        let l: V4 = match (&self.lb, dir) {
            (Some(lb), 0) => {
                let refl = self.base_wall_ghost_f(&r, &dg.nx, &dg.nr);
                let l: V4 = std::array::from_fn(|k| select(&lb.base, &refl[k], &l[k]));
                // the nozzle exit: the fixed jet state below the faces of the jet rows
                match (&lb.jet, self.nozzle) {
                    (Some(jet), Some(n)) => std::array::from_fn(|k| select(jet, cf(n.state[k]), &l[k])),
                    _ => l,
                }
            }
            _ => l,
        };
        let (first_bc, first_any) = match &self.lb {
            Some(lb) => (&lb.first_bc[dir], &lb.first[dir]),
            None => (&dg.first, &dg.first),
        };
        let dis = match lm {
            Some(lmc) => dissipation_pc_f(&l, &r, &dg.nx, &dg.nr, p, lmc),
            None => dissipation_f(&l, &r, &dg.nx, &dg.nr, p),
        };
        // a viscous run adds the diffusive spectral radius `2 lam I` to the dissipation matrix of every face
        let dis = match vf {
            Some(v) => dis.add_diag(&self.two_lambda(v, dir, &l[0], &r[0])),
            None => dis,
        };
        let fl = flux_jacobian_f(&l, &dg.nx, &dg.nr).add(&dis);
        let fr = flux_jacobian_f(&r, &dg.nx, &dg.nr).sub(&dis);
        // evaluate the face matrices once: the cell blocks read each of them at two cells
        let [fl, fr]: [[F; 16]; 2] = [fl.dense(&dg.zero, &dg.one), fr.dense(&dg.zero, &dg.one)].cache();
        let (fl, fr) = (Blk::of(&fl), Blk::of(&fr));

        // cell blocks
        let s = 0.5f32 * dt / &g.vol;
        let (s_l, s_u) = (&s * dg.w.slice(dir, 0..n), &s * dg.w.slice(dir, 1..n + 1));
        let mut d = pk.map_or_else(Blk::eye, Blk::of).add(&fl.slice(dir, 1..n + 1).scale(&s_u)).sub(&fr.slice(dir, 0..n).scale(&s_l));
        if dir == 1 {
            let c = -(dt * &g.src) * cf(G1);
            let src = [0.5f32 * &c * (&wk[1] * &wk[1] + &wk[2] * &wk[2]), -(&c * &wk[1]), -(&c * &wk[2]), c.clone()];
            for (k, x) in src.into_iter().enumerate() {
                d.0[8 + k] = d.0[8 + k].add(&E::A(x));
            }
        }
        let (mut lo, mut up) = if p.lines { (fl.slice(dir, 0..n).scale(&(-&s_l)), fr.slice(dir, 1..n + 1).scale(&s_u)) } else { (Blk::zero(), Blk::zero()) };

        // ends of the lines: fold `lo T` / `up T` into `d`
        let (lo_side, hi_side) = if dir == 0 { (0, 1) } else { (2, 3) };
        if p.lines {
            let edge = |at: std::ops::Range<usize>| -> V4 { std::array::from_fn(|k| wk[k].slice(dir, at.clone())) };
            let (t_lo, t_hi) = (self.ghost_jacobian(lo_side, &edge(0..1), p), self.ghost_jacobian(hi_side, &edge(n - 1..n), p));
            let folds = [times_t(&lo.slice(dir, 0..1), &t_lo), times_t(&up.slice(dir, n - 1..n), &t_hi)];
            let (z, o) = (g.zero.slice(dir, 0..1), g.one.slice(dir, 0..1));
            // the first fluid cell of a line that starts behind the solid (`k0 > 0`) sees the wall: `T` = reflection about its lower face
            let refl_fold = self.lb.as_ref().map(|_| lo.mm(&reflection_f(&dg.nx.slice(dir, 0..n), &dg.nr.slice(dir, 0..n))));
            // viscous run: the first fluid cell behind a no-slip wall sees `T = diag(1, -1, -1, 1)` instead
            let noslip_fold = self.visc.as_ref().and_then(|v| v.fold.as_ref()).map(|_| lo.noslip_cols());
            let present: [[bool; 16]; 2] = std::array::from_fn(|s| std::array::from_fn(|k| folds[s].as_ref().is_some_and(|b| !matches!(b.0[k], E::Z))));
            let dense: [[F; 16]; 2] = std::array::from_fn(|s| folds[s].as_ref().map_or_else(|| std::array::from_fn(|_| z.clone()), |b| b.dense(&z, &o)));
            let dense = dense.cache();
            let spread = |a: &F, low: bool| -> F {
                match (dir, low) {
                    (0, true) => a.pad([(0, n - 1)], PadMode::Edge),
                    (0, false) => a.pad([(n - 1, 0)], PadMode::Edge),
                    (_, true) => a.pad([(0, 0), (0, n - 1)], PadMode::Edge),
                    (_, false) => a.pad([(0, 0), (n - 1, 0)], PadMode::Edge),
                }
            };
            for k in 0..16 {
                for (s, mask) in [(0, first_bc), (1, &dg.last)] {
                    if present[s][k] {
                        let add = select(mask, spread(&dense[s][k], s == 0), 0.0f32);
                        d.0[k] = d.0[k].add(&E::A(add));
                    }
                }
                if let (Some(lb), Some(rf)) = (&self.lb, &refl_fold) {
                    if let E::A(x) = &rf.0[k] {
                        let slip = self.visc.as_ref().and_then(|v| v.fold.as_ref()).map_or(&lb.first_refl[dir], |f| &f[dir][0]);
                        d.0[k] = d.0[k].add(&E::A(select(slip, x, 0.0f32)));
                    }
                }
                if let (Some(f), Some(nf)) = (self.visc.as_ref().and_then(|v| v.fold.as_ref()), &noslip_fold) {
                    if let E::A(x) = &nf.0[k] {
                        d.0[k] = d.0[k].add(&E::A(select(&f[dir][1], x, 0.0f32)));
                    }
                }
                if let (E::A(a), E::A(b)) = (&lo.0[k], &up.0[k]) {
                    lo.0[k] = E::A(select(first_any, 0.0f32, a));
                    up.0[k] = E::A(select(&dg.last, 0.0f32, b));
                }
            }
        }

        // solid cells: `d = I`, `lo = up = 0` (selects, not multiplies: nothing computed inside the solid reaches the blocks)
        if let Some(lb) = &self.lb {
            let mask = |b: &Blk, diag: bool| -> Blk {
                Blk(std::array::from_fn(|k| match &b.0[k] {
                    E::A(a) => E::A(select(&lb.solid, if diag && k % 5 == 0 { 1.0f32 } else { 0.0f32 }, a)),
                    e => e.clone(),
                }))
            };
            (lo, d, up) = (mask(&lo, false), mask(&d, true), mask(&up, false));
        }
        let (z, o) = (&g.zero, &g.one);
        let [lo, d, up] = [lo.dense(z, o), d.dense(z, o), up.dense(z, o)].cache();
        Factor { lo, d, up }
    }

    /// `x <- (I - dt J_dir)^{-1} x` for every line of direction `dir` (block-tridiagonal solve, `solve_lines`); the sixteen block entries
    /// and the four components are passed as parts (no stacking).
    fn solve_lines(&self, fac: &Factor, dir: usize, x: &V4) -> V4 {
        let lo: [&F; 16] = std::array::from_fn(|k| &fac.lo[k]);
        let d: [&F; 16] = std::array::from_fn(|k| &fac.d[k]);
        let up: [&F; 16] = std::array::from_fn(|k| &fac.up[k]);
        let rhs: [&F; 4] = std::array::from_fn(|k| &x[k]);
        match &self.lb {
            // lines start at their first fluid cell; the cells before it (and whole solid lines) get 0
            Some(lb) => luma::solve_block_tridiagonal_parts_from(dir, lo, d, up, rhs, &lb.start[dir]),
            None => luma::solve_block_tridiagonal_parts(dir, lo, d, up, rhs),
        }
    }

    /// The approximate factorization `(I - dt J_j)^{-1} (I - dt J_i)^{-1} rhs`; preconditioned (`pm` = `P`):
    /// `(P - dt J_j)^{-1} P (P - dt J_i)^{-1} rhs`.
    fn approx_factor(&self, fi: &Factor, fj: &Factor, rhs: &V4, pm: Option<&[F; 16]>) -> V4 {
        let x = self.solve_lines(fi, 0, rhs);
        match pm {
            Some(pm) => self.solve_lines(fj, 1, &mv(pm, &x).cache()),
            None => self.solve_lines(fj, 1, &x),
        }
    }

    /// `(I - dt J_dir) x` (`apply_factor`): `d x + lo x_{k-1} + up x_{k+1}`, the missing neighbours at the ends of a line being 0 (their
    /// blocks are zero there).
    fn apply_factor(&self, fac: &Factor, dir: usize, x: &V4) -> V4 {
        let (lower, upper): ([isize; 2], [isize; 2]) = if dir == 0 { ([1, 0], [-1, 0]) } else { ([0, 1], [0, -1]) };
        let xm: V4 = std::array::from_fn(|k| x[k].shift_fill(lower, 0.0));
        let xp: V4 = std::array::from_fn(|k| x[k].shift_fill(upper, 0.0));
        let (dx, lx, ux) = (mv(&fac.d, x), mv(&fac.lo, &xm), mv(&fac.up, &xp));
        std::array::from_fn(|q| &dx[q] + &lx[q] + &ux[q])
    }

    /// Positivity damping: `alpha` is the first of `1, 1/2, .., 1/128` for which `U + alpha dU` has `rho > 0`, `p > 0` and four
    /// finite components (`is_finite`), `0` if there is none. Decided in f32 from the f32 view of `U`.
    fn damping(&self, u: &V4, du: &V4) -> F {
        let ok = |a: f32| -> Array<bool> {
            let q: V4 = std::array::from_fn(|k| &u[k] + a * &du[k]);
            let w = cons_to_prim_f(&q);
            let finite = q.iter().map(|x| x.is_finite()).reduce(|a, b| a & b).expect("the conserved state has four components");
            w[0].gt(0.0f32) & w[3].gt(0.0f32) & finite
        };
        let last = 1.0f32 / 128.0;
        let mut alpha = select(&ok(last), last, 0.0f32);
        for k in (0..7).rev() {
            let a = 0.5f32.powi(k);
            alpha = select(&ok(a), a, &alpha);
        }
        alpha
    }

    /// One implicit iteration of the loop state `s` (`implicit::step`): the new state and the density residual of `R` at the start of the iteration, CFL ramp advanced
    /// (`cfl <- min(growth cfl, cfl_max)`, `s[5]`); `X = AF^{-1} (dt R)`, defect corrections `sub_iters - 1` times, `U += alpha X`.
    fn implicit_step(&self, s: &State, p: &ImplicitParams, lim: Limiter) -> State {
        let (ni, nj) = (self.ni, self.nj);
        let u = unpack(s);
        let (prim, w) = self.padded(&u);
        let st = self.stage_from(prim, w, self.sst().then(|| &s[8]), lim, false);
        let (r0, w) = (&st.res, &st.w);
        let rn = self.residual_norm(&r0[0]);

        // the f32 left-hand side: primitives with ghosts, pseudo-time step, factors
        let wf: V4 = Self::lhs_rec(w).cache();
        let wk: V4 = std::array::from_fn(|k| wf[k].slice(0, 2..ni + 2).slice(1, 2..nj + 2));
        let cfl = lhs(&s[5]);
        let xij = st.vf.as_ref().map(|v| {
            let (xi, xj) = self.diffusion_rates(v, &st.p[0]);
            (lhs(&xi), lhs(&xj))
        });
        // low-Mach preconditioning (`ImplicitParams::low_mach_precond`): `P` of every cell, identity in solid cells
        let lm = LmGpu::of(p, &self.cfg.freestream);
        let pk: Option<[F; 16]> = lm.as_ref().map(|l| precond_p(&wk, l, self.lb.as_ref().map(|lb| &lb.solid)).cache());
        let dt = self.pseudo_dt(&wk, &cfl, p.dt_mode, xij, lm.as_ref());
        // solid cells: dt = 0 (as on the CPU), so that `dt R`, the right-hand side of the solves, is zero there
        let dt = match &self.lb {
            Some(lb) => select(&lb.solid, 0.0f32, &dt),
            None => dt,
        };
        let (fi, fj) = (
            self.factor(&wf, &wk, &dt, p, 0, st.vf.as_ref(), lm.as_ref(), pk.as_ref()),
            self.factor(&wf, &wk, &dt, p, 1, st.vf.as_ref(), lm.as_ref(), pk.as_ref()),
        );

        // right-hand side and defect correction
        let b: V4 = std::array::from_fn(|k| &lhs(&r0[k]) * &dt);
        let b = b.cache();
        let mut du = self.approx_factor(&fi, &fj, &b, pk.as_ref());
        for _ in 1..p.sub_iters.max(1) {
            let (ai, aj) = (self.apply_factor(&fi, 0, &du), self.apply_factor(&fj, 1, &du));
            // the defect operator `A_i + A_j - P` with the preconditioned factors
            let pdu = pk.as_ref().map_or_else(|| du.clone(), |pm| mv(pm, &du));
            let r: V4 = std::array::from_fn(|k| &b[k] - (&ai[k] + &aj[k] - &pdu[k]));
            let corr = self.approx_factor(&fi, &fj, &r.cache(), pk.as_ref());
            du = std::array::from_fn(|k| &du[k] + &corr[k]);
        }

        // update with positivity damping
        let alpha = self.damping(&Self::lhs_rec(&u), &du);
        let moved = match &self.lb {
            Some(lb) => alpha.gt(0.0f32) & &lb.fluid,
            None => alpha.gt(0.0f32),
        };
        let alpha = from_lhs(&alpha);
        let un: Rec = std::array::from_fn(|k| select(&moved, &u[k] + &alpha * from_lhs(&du[k]), &u[k]));
        let cfl_next = (&s[5] * c(p.growth)).minimum(c(p.cfl_max));
        pack(un, rn, cfl_next, self.turb_next(s, &st, &from_lhs(&dt)))
    }

    /// One iteration of the configured scheme from the loop state.
    fn step(&self, s: &State, lim: Limiter) -> State {
        match self.scheme {
            Scheme::Implicit(p) => self.implicit_step(s, &p, lim),
            _ => {
                let (u, rn, st) = self.rk3(&unpack(s), self.sst().then(|| &s[8]), lim);
                pack(u, rn, &s[5] * c(1.0), self.turb_next(s, &st, st.dt.as_ref().expect("rk3 computes dt")))
            }
        }
    }

    /// CFL of the first iteration after a restart of the ramp: `min(cfl0, cfl_max)` for the implicit scheme (the CFL of the explicit
    /// one is the constant `Config::cfl`).
    fn cfl_start(&self) -> f64 {
        match self.scheme {
            Scheme::Implicit(p) => p.cfl0.min(p.cfl_max),
            _ => self.cfg.cfl,
        }
    }

    /// Selects the scheme: `Scheme::Explicit` (SSP-RK3) or `Scheme::Implicit`; restarts the CFL ramp. The smoothed and multigrid
    /// schemes are not covered.
    pub fn set_scheme(&mut self, scheme: Scheme) -> Result<()> {
        if !matches!(scheme, Scheme::Explicit | Scheme::Implicit(_)) {
            return Err(luma::LumaError::Unsupported("the lazy solver covers Scheme::Explicit and Scheme::Implicit only".into()));
        }
        self.scheme = scheme;
        self.restart_ramp()?;
        Ok(())
    }

    /// Restarts the CFL ramp of the implicit scheme at `cfl0` (call at the start of a run and after a change of the free stream).
    pub fn restart_ramp(&mut self) -> Result<()> {
        let cfl = up(&self.ctx, &[self.cfl_start()], 1)?;
        if let Some(s) = &mut self.state {
            s[5] = cfl;
        }
        Ok(())
    }
}
