impl LazySolver3 {
    /// The f32 view of the state `a` (the left-hand side runs in f32; see the module comment).
    fn lhs_rec3(r: &Rec3) -> V5 {
        v5(|k| lhs(&r[k]))
    }

    fn dims3(&self) -> [usize; 3] {
        [self.ni, self.nj, self.nk]
    }

    /// `T = dU_ghost / dU_interior` of the first ghost layer at the `lower` / upper end of the lines of direction `dir`: slip wall and symmetry planes the reflection about the boundary face;
    /// the characteristic far field a frozen ghost (`T = 0`, as on the CPU: a f32 finite-difference Jacobian destabilised the left-hand side). `implicit_bc = false` freezes the wall ghosts too.
    fn ghost_jacobian3(&self, dir: usize, lower: bool, edge: &V5, p: &ImplicitParams) -> Tj5 {
        if !p.implicit_bc {
            return Tj5::Zero;
        }
        let e = &self.lg.edge[dir][!lower as usize];
        // a viscous run: the static-pressure outflow at `i = ni` (`implicit::pressure_outflow_t`): the ghost of a subsonic face is
        // `(rho, rho u, rho v, rho w, p_b / (gamma - 1) + rho |u|^2 / 2)`, the cell itself on a supersonic face
        if dir == 0 && !lower && self.p_out.is_some() {
            let un = &edge[1] * &e.raw[0] + &edge[2] * &e.raw[1] + &edge[3] * &e.raw[2];
            let sup = un.ge((cf(GAMMA) * &edge[4] / &edge[0]).sqrt());
            let mut m = Blk5::eye();
            let q2 = &edge[1] * &edge[1] + &edge[2] * &edge[2] + &edge[3] * &edge[3];
            let (z, one) = (0.0f32 * &q2, 1.0f32 + 0.0f32 * &q2);
            m.0[24] = E::A(select(&sup, &one, &z));
            m.0[20] = E::A(select(&sup, &z, -0.5f32 * &q2));
            for a in 0..3 {
                m.0[21 + a] = E::A(select(&sup, &z, &edge[1 + a]));
            }
            return Tj5::Mat(m);
        }
        if dir == 1 && lower {
            // a viscous run: the columns of `Grid3::wall_j0` are the no-slip wall (`diag(1, -1, -1, -1, 1)`), the others the reflection (`implicit::assemble3`)
            let refl = reflection_f3(&e.raw);
            return Tj5::Mat(match (&self.wall_j0_cols, self.visc.is_some()) {
                (Some(cols), true) => {
                    let (z, one) = (0.0f32 * &edge[0], 1.0f32 + 0.0f32 * &edge[0]);
                    let noslip = self.wall_jac_f3(&e.raw, &one);
                    let (r, nsl) = (refl.dense(&z, &one), noslip.dense(&z, &one));
                    Blk5::of(&std::array::from_fn(|k| select(cols, &nsl[k], &r[k])))
                }
                _ => refl,
            });
        }
        if dir == 2 {
            return Tj5::Mat(reflection_f3(&e.raw));
        }
        Tj5::Zero
    }

    /// Number of line-implicit directions: 3, or 2 without the k factor (`skip_k`, see [`LazySolver3::skip_k`]).
    fn n_dirs3(&self) -> usize {
        if self.skip_k {
            2
        } else {
            3
        }
    }

    /// The rates `L_d` of the first `n_dirs` directions of every cell (f32): half the sum of `(|u.n| + c) S` over the two faces (the low-Mach `|u'| + c'` with `lm`), plus the
    /// diffusive rate `diff[d]` of a viscous run.
    fn dt_rates3(&self, wk: &V5, diff: Option<&[F; 3]>, lm: Option<&LmGpu3>, n_dirs: usize) -> Vec<F> {
        let g = &self.lg;
        let dims = self.dims3();
        let c2 = cf(GAMMA) * &wk[4] / &wk[0];
        let cs = c2.sqrt();
        // low-Mach: `|u'| + c'` of the state, `b = U_r^2 / c^2`, `u' = u_n (1 + b) / 2`, `c' = sqrt(u_n^2 (1 - b)^2 + 4 b c^2) / 2` (`lowmach::spectral_pc3`)
        let b = lm.map(|l| l.ur2(&(&wk[1] * &wk[1] + &wk[2] * &wk[2] + &wk[3] * &wk[3]), &c2) / &c2);
        let lam = |dir: usize, upper: bool| -> F {
            let d = &g.dir[dir];
            let r = if upper { 1..dims[dir] + 1 } else { 0..dims[dir] };
            let s = |a: &F| a.slice(dir, r.clone());
            let un = &wk[1] * s(&d.n[0]) + &wk[2] * s(&d.n[1]) + &wk[3] * s(&d.n[2]);
            match &b {
                None => (un.abs() + &cs) * s(&d.area),
                Some(b) => {
                    let omb = 1.0f32 - b;
                    ((0.5f32 * &un * (1.0f32 + b)).abs() + 0.5f32 * (&un * &un * &omb * &omb + 4.0f32 * b * &c2).sqrt()) * s(&d.area)
                }
            }
        };
        (0..n_dirs).map(|dir| 0.5f32 * (lam(dir, false) + lam(dir, true)) + diff.map_or_else(|| 0.0f32 * &g.one, |d| d[dir].clone())).collect()
    }

    /// Local pseudo-time step from the cell primitives `wk` (f32): `dt = cfl V / (L_i + L_j + L_k)` (`DtMode::Sum`) or `cfl V / (3 min(L_i, L_j, L_k))` (`DtMode::MinDirection`), zero in solid cells;
    /// `no_dt_k` leaves `L_k` out; a finite `k_cap` (`ImplicitParams::dt_k_cap`, `Sum` only) caps `L_k` at `k_cap (L_i + L_j)`.
    fn pseudo_dt3(&self, wk: &V5, cfl: &F, mode: DtMode, k_cap: f64, diff: Option<&[F; 3]>, lm: Option<&LmGpu3>) -> F {
        let g = &self.lg;
        let cs = (cf(GAMMA) * &wk[4] / &wk[0]).sqrt();
        let l = self.dt_rates3(wk, diff, lm, if self.no_dt_k { 2 } else { 3 });
        let dt = match (mode, l.as_slice()) {
            (DtMode::Sum, [a, b, c]) if k_cap.is_finite() => {
                let ab = a + b;
                cfl * &g.vol / (&ab + c.minimum(&(cf(k_cap) * &ab)))
            }
            (DtMode::Sum, [a, b, c]) => cfl * &g.vol / (a + b + c),
            (DtMode::Sum, [a, b]) => cfl * &g.vol / (a + b),
            (DtMode::MinDirection, [a, b, c]) => cfl * &g.vol / (3.0f32 * a.minimum(b).minimum(c)),
            (DtMode::MinDirection, [a, b]) => cfl * &g.vol / (2.0f32 * a.minimum(b)),
            _ => unreachable!("two or three directions"),
        };
        // the axis cells of a wedge: at most `WEDGE_AXIS_DT r_c / c` (`Solver3::compute_dt`)
        let dt = match &self.axis_dt {
            Some(a) => select(&a.mask, dt.minimum(&a.cap_f / &cs), &dt),
            None => dt,
        };
        match &g.solid {
            Some(solid) => select(solid, 0.0f32, &dt),
            None => dt,
        }
    }

    /// The entries of `P = I + kappa a g^T` of every cell (the identity in solid cells) from the f32 cell primitives `wk` (`LowMach::p_matrix`; `kappa = 0`, i.e.
    /// `P = I`, where `U_r = c`).
    fn p_cells3(&self, wk: &V5, lm: &LmGpu3) -> [F; 25] {
        let [rho, u, v, w, p] = wk;
        let c2 = cf(GAMMA) * p / rho;
        let q2 = u * u + v * v + w * w;
        let kappa = kappa_f(&lm.ur2(&q2, &c2), &c2);
        let h = cf(GAMMA) * p / (cf(G1) * rho) + 0.5f32 * &q2;
        let g = pressure_row5(u, v, w);
        let ca = scaled_a5(&kappa, u, v, w, &h);
        // the identity as arrays: the constant entries of `Blk5::eye` cannot be scaled (`E::muls`)
        let eye = Blk5::of(&Blk5::eye().dense(&self.lg.zero, &self.lg.one));
        let dense = left_rank1_5(&eye, &ca, &g).dense(&self.lg.zero, &self.lg.one);
        let dense: [F; 25] = match &self.lg.solid {
            Some(solid) => std::array::from_fn(|k| select(solid, if k % 6 == 0 { 1.0f32 } else { 0.0f32 }, &dense[k])),
            None => dense,
        };
        dense.cache()
    }

    /// The states below / above every face of direction `dir` (`[.., n + 1, ..]` arrays), from the padded primitives `wf` (two ghost layers; ghost states
    /// at the line ends); at a face of a solid box the solid side is the reflection of the fluid side.
    fn face_states3(&self, wf: &V5, dir: usize) -> (V5, V5) {
        let dg = &self.lg.dir[dir];
        let dims = self.dims3();
        let n = dims[dir];
        let line: V5 = v5(|k| (0..3).filter(|&a| a != dir).fold(wf[k].clone(), |a, ax| a.slice(ax, 2..dims[ax] + 2)));
        let (l, r): (V5, V5) = (v5(|k| line[k].slice(dir, 1..n + 2)), v5(|k| line[k].slice(dir, 2..n + 3)));
        match (&dg.wall_l, &dg.wall_r) {
            (Some(wl), Some(wr)) => {
                let (r_of_r, r_of_l) = (self.wall_ghost_f3(&r, &dg.n), self.wall_ghost_f3(&l, &dg.n));
                (v5(|k| select(wl, &r_of_r[k], &l[k])), v5(|k| select(wr, &r_of_l[k], &r[k])))
            }
            _ => (l, r),
        }
    }

    /// Blocks `(lo, d, up)` of `I - dt J_dir` for every cell (`assemble3`, `cell_blocks3`) from the face matrices `FL = A(U_L) + D`, `FR = A(U_R) - D`: `lo = -s_l FL_lower`, `d = I + s_u FL_upper - s_l FR_lower`,
    /// `up = s_u FR_upper`; line ends fold `lo T` / `up T` into `d`, fluid cells next to solid ones fold `lo R` / `up R`; solid cells: `d = I`; `lines = false`: point-implicit.
    fn factor3(&self, wf: &V5, wk: &V5, dt: &F, p: &ImplicitParams, dir: usize, lam: Option<&[F; 3]>, pc: Option<&Pc3>) -> Factor3 {
        let edge = |at: std::ops::Range<usize>| -> V5 { v5(|k| wk[k].slice(dir, at.clone())) };
        let g = &self.lg;
        let dg = &g.dir[dir];
        let dims = self.dims3();
        let n = dims[dir];

        let (l, r) = self.face_states3(wf, dir);
        let dis = dissipation_f5(&l, &r, &dg.n, p, pc.map(|c| &c.lm));
        // a viscous run: `2 lam_f I` on the dissipation of every face (`lam_f` the diffusive spectral radius of the face)
        let dis = match lam {
            Some(l) => dis.add_diag(&(2.0f32 * &l[dir])),
            None => dis,
        };
        // `ImplicitParams::lhs_dis_boost`: the face dissipation of the left-hand side times `1 + delta` (the CPU `cell_blocks3`)
        let dis = if p.lhs_dis_boost != 0.0 { dis.muls(cf(1.0 + p.lhs_dis_boost)) } else { dis };
        let fl = flux_jacobian_f5(&l, &dg.n).add(&dis);
        let fr = flux_jacobian_f5(&r, &dg.n).sub(&dis);
        // evaluate the face matrices once: the cell blocks read each of them at two cells
        let [fl_faces, fr_faces]: [[F; 25]; 2] = [fl.dense(&dg.zero, &dg.one), fr.dense(&dg.zero, &dg.one)].cache();
        let (fl, fr) = (Blk5::of(&fl_faces), Blk5::of(&fr_faces));

        // cell blocks
        let s = 0.5f32 * dt / &g.vol;
        let (s_l, s_u) = (&s * dg.area.slice(dir, 0..n), &s * dg.area.slice(dir, 1..n + 1));
        let pmat = pc.map_or_else(Blk5::eye, |c| Blk5::of(&c.p));
        let mut d = pmat.add(&fl.slice(dir, 1..n + 1).scale(&s_u)).sub(&fr.slice(dir, 0..n).scale(&s_l));
        // the wedge's point-implicit pressure Jacobian (`implicit::assemble3`, `if wedge && dir == 1`; the 2D `cell_blocks` `src`): the pressure of the k faces is the
        // radial-momentum source `-(1/V) (A1 n1 - A0 n0) p`, so `d_{(r + 1) q} += dt/V (A1 n1[r] - A0 n0[r]) dp[q]`, `dp = (g - 1) (|u|^2 / 2, -u, -v, -w, 1)`
        let src = if dir == 1 && self.k_src {
            g.ksrc.as_ref().map(|ks| {
                let f = dt / &g.vol;
                let ar: [F; 3] = std::array::from_fn(|r| &f * &ks[r]);
                let (u, v, ww) = (&wk[1], &wk[2], &wk[3]);
                let dp: [F; 5] = [cf(G1) * (0.5f32 * (u * u + v * v + ww * ww)), -(cf(G1) * u), -(cf(G1) * v), -(cf(G1) * ww), cf(G1) * &g.one];
                for r in 0..3 {
                    for q in 0..5 {
                        d.0[5 * (r + 1) + q] = d.0[5 * (r + 1) + q].add(&E::A(&ar[r] * &dp[q]));
                    }
                }
                (ar, dp)
            })
        } else {
            None
        };
        let (mut lo, mut up) = if p.lines { (fl.slice(dir, 0..n).scale(&(-&s_l)), fr.slice(dir, 1..n + 1).scale(&s_u)) } else { (Blk5::zero(), Blk5::zero()) };

        if p.lines {
            // ends of the lines: fold `lo T` / `up T` into `d`
            let (t_lo, t_hi) = (self.ghost_jacobian3(dir, true, &edge(0..1), p), self.ghost_jacobian3(dir, false, &edge(n - 1..n), p));
            let folds = [times_t5(&lo.slice(dir, 0..1), &t_lo), times_t5(&up.slice(dir, n - 1..n), &t_hi)];
            let (z, o) = (g.zero.slice(dir, 0..1), g.one.slice(dir, 0..1));
            // a fluid cell next to a solid cell sees the wall: `T` = the reflection about the face towards the solid cell
            let walls = [
                dg.lower_solid.as_ref().map(|m| (m, lo.mm(&self.wall_jac_f3(&std::array::from_fn(|q| dg.n[q].slice(dir, 0..n)), &dg.one.slice(dir, 0..n))))),
                dg.upper_solid.as_ref().map(|m| (m, up.mm(&self.wall_jac_f3(&std::array::from_fn(|q| dg.n[q].slice(dir, 1..n + 1)), &dg.one.slice(dir, 1..n + 1))))),
            ];
            let present: [[bool; 25]; 2] = std::array::from_fn(|s| std::array::from_fn(|k| folds[s].as_ref().is_some_and(|b| !matches!(b.0[k], E::Z))));
            let dense: [[F; 25]; 2] = std::array::from_fn(|s| folds[s].as_ref().map_or_else(|| std::array::from_fn(|_| z.clone()), |b| b.dense(&z, &o)));
            let dense = dense.cache();
            let spread = |a: &F, low: bool| -> F {
                if low {
                    pad_dir(a, dir, 0, n - 1)
                } else {
                    pad_dir(a, dir, n - 1, 0)
                }
            };
            for k in 0..25 {
                for (s, mask) in [(0, &dg.first), (1, &dg.last)] {
                    if present[s][k] {
                        let add = select(mask, spread(&dense[s][k], s == 0), 0.0f32);
                        d.0[k] = d.0[k].add(&E::A(add));
                    }
                }
                for (m, blk) in walls.iter().flatten() {
                    if let E::A(x) = &blk.0[k] {
                        d.0[k] = d.0[k].add(&E::A(select(*m, x, 0.0f32)));
                    }
                }
                if let (E::A(a), E::A(b)) = (&lo.0[k], &up.0[k]) {
                    lo.0[k] = E::A(select(&dg.cut_lo, 0.0f32, a));
                    up.0[k] = E::A(select(&dg.cut_up, 0.0f32, b));
                }
            }
        }

        // solid cells: `d = I`, `lo = up = 0` (selects, not multiplies: nothing computed inside the solid reaches the blocks)
        if let Some(solid) = &g.solid {
            let mask = |b: &Blk5, diag: bool| -> Blk5 {
                Blk5(std::array::from_fn(|k| match &b.0[k] {
                    E::A(a) => E::A(select(solid, if diag && k % 6 == 0 { 1.0f32 } else { 0.0f32 }, a)),
                    e => e.clone(),
                }))
            };
            (lo, d, up) = (mask(&lo, false), mask(&d, true), mask(&up, false));
        }
        // the blocks stay lazy: the line solve computes them from the (evaluated) face matrices where it reads the coefficients of a cell, so the 75 block
        // arrays of a direction are never written and read back (the solves cost 7 % more, the three assembly kernels, 0.84 ms, are gone)
        let (z, o) = (&g.zero, &g.one);
        let [lo, d, up] = [lo.dense(z, o), d.dense(z, o), up.dense(z, o)];
        Factor3 { lo, d, up, fl: fl_faces, fr: fr_faces, s_l, s_u, src, edge: [edge(0..1), edge(n - 1..n)] }
    }
}
