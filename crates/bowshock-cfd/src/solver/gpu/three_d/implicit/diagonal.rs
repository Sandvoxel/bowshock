impl LazySolver3 {
    /// The diagonal factor of direction `dir` (`LineSolve3::DiagonalCorrected`, the CPU `diag::assemble_d3`): the eigensystem of `A(w_k, n_k)` and the scalar line coefficients of the three distinct
    /// eigenvalues `u_n`, `u_n + c`, `u_n - c`; line ends and neighbours of solid cells frozen (`lo` / `up` dropped), solid cells the identity.
    fn diag_factor3(&self, wf: &V5, wk: &V5, dt: &F, p: &ImplicitParams, dir: usize) -> DiagFac3 {
        let g = &self.lg;
        let dg = &g.dir[dir];
        let n = self.dims3()[dir];
        let (l, r) = self.face_states3(wf, dir);
        let cs = |w: &V5| (cf(GAMMA) * &w[4] / &w[0]).sqrt();
        let th = |w: &V5| &w[1] * &dg.n[0] + &w[2] * &dg.n[1] + &w[3] * &dg.n[2];
        let (thl, cl, thr, cr) = (th(&l), cs(&l), th(&r), cs(&r));
        let lamf = spectral_f5(&l, &dg.n).maximum(spectral_f5(&r, &dg.n));
        let [d1, d2, d3]: [F; 3] = if p.roe {
            let [e1, e2, e3] = roe_eigs_f5(&l, &r, &dg.n, cf(p.eps_fix));
            let t = shock_weight_f(&l[4], &r[4]);
            let blend = |e: F| (1.0f32 - &t) * e + &t * &lamf;
            [blend(e1), blend(e2), blend(e3)]
        } else {
            [lamf.clone(), lamf.clone(), lamf.clone()]
        };
        let fl = [&thl + &d1, &thl + &cl + &d2, &thl - &cl + &d3];
        let fr = [&thr - &d1, &thr + &cr - &d2, &thr - &cr - &d3];
        // evaluated once: the cells read each face at two cells
        let [fl, fr]: [[F; 3]; 2] = [fl, fr].cache();

        let s = 0.5f32 * dt / &g.vol;
        let (s_l, s_u) = (&s * dg.area.slice(dir, 0..n), &s * dg.area.slice(dir, 1..n + 1));
        let solid = |a: F, diag: bool| -> F {
            match &g.solid {
                Some(solid) => select(solid, if diag { 1.0f32 } else { 0.0f32 }, &a),
                None => a,
            }
        };
        let lo: [F; 3] = std::array::from_fn(|q| {
            if p.lines { solid(select(&dg.cut_lo, 0.0f32, -&s_l * fl[q].slice(dir, 0..n)), false) } else { g.zero.clone() }
        });
        let up: [F; 3] = std::array::from_fn(|q| {
            if p.lines { solid(select(&dg.cut_up, 0.0f32, &s_u * fr[q].slice(dir, 1..n + 1)), false) } else { g.zero.clone() }
        });
        let d: [F; 3] = std::array::from_fn(|q| solid(1.0f32 + &s_u * fl[q].slice(dir, 1..n + 1) - &s_l * fr[q].slice(dir, 0..n), true));

        // the eigensystem of the cell: normalised mean of the face normals (the lower face normal if that is zero)
        let nl: N3 = std::array::from_fn(|q| dg.n[q].slice(dir, 0..n));
        let nm: N3 = std::array::from_fn(|q| &nl[q] + dg.n[q].slice(dir, 1..n + 1));
        let nn = (&nm[0] * &nm[0] + &nm[1] * &nm[1] + &nm[2] * &nm[2]).sqrt();
        let big = nn.gt(1e-12f32);
        let nc: N3 = std::array::from_fn(|q| select(&big, &nm[q] / &nn, &nl[q]));
        DiagFac3 { eig: Eig::new(wk, &nc), lo, d, up }
    }

    /// `x <- T diag(...)^{-1} T^{-1} x` of direction `dir`: transform to the characteristic variables, the five scalar tridiagonal systems in one call
    /// (fields 0-2 share their coefficients), transform back. Solid cells keep `x`.
    fn diag_dir3(&self, fac: &DiagFac3, dir: usize, x: &V5) -> V5 {
        let solid = &self.lg.solid;
        let pick = |keep: &V5, a: V5| -> V5 {
            match solid {
                Some(sol) => v5(|k| select(sol, &keep[k], &a[k])),
                None => a,
            }
        };
        let y = pick(x, fac.eig.cons_to_char(x));
        // evaluated before the solve: the five systems and the neighbours of a line read it several times (measured: 1.0 ms -> 0.74 ms a step)
        let y = y.cache();
        let sys = |q: usize, g: usize| (&fac.lo[g], &fac.d[g], &fac.up[g], &y[q]);
        let sol = luma::solve_tridiagonal_parts(dir, [sys(0, 0), sys(1, 0), sys(2, 0), sys(3, 1), sys(4, 2)]);
        let sol: V5 = v5(|k| sol[k].clone());
        pick(&sol, fac.eig.char_to_cons(&sol))
    }

    /// `D_2^{-1} D_1^{-1} D_0^{-1} rhs`: the diagonal factorisation (wedge mode: `D_1^{-1} D_0^{-1} rhs`).
    fn diag_af3(&self, fac: &[DiagFac3], rhs: &V5) -> V5 {
        let x = self.diag_dir3(&fac[0], 0, rhs);
        let y = self.diag_dir3(&fac[1], 1, &x);
        match fac.get(2) {
            Some(f) => self.diag_dir3(f, 2, &y),
            None => y,
        }
    }

    /// The correction of the diagonal scheme for `b = dt R` (`diag::du3`): `dU0 = D^{-1} b` and one defect-correction pass against the unfactored block operator `I + N_i + N_j + N_k`
    /// (`n_apply3`): `dU = dU0 + D^{-1} (b - (I + N_i + N_j + N_k) dU0)` (wedge mode: without `N_k`).
    fn diag_du3(&self, wf: &V5, wk: &V5, dt: &F, p: &ImplicitParams, b: &V5) -> V5 {
        let nd = self.n_dirs3();
        let dfac: Vec<DiagFac3> = (0..nd).map(|dir| self.diag_factor3(wf, wk, dt, p, dir)).collect();
        let du0 = self.diag_af3(&dfac, b);
        let du0 = v5(|k| du0[k].clone()).cache();
        let fac: Vec<Factor3> = (0..nd).map(|dir| self.factor3(wf, wk, dt, p, dir, None, None)).collect();
        let nz: Vec<V5> = (0..nd).map(|dir| self.n_apply3(&fac[dir], dir, &du0, p)).collect();
        let r: V5 = v5(|k| nz.iter().fold(&b[k] - &du0[k], |acc, z| acc - &z[k]));
        let corr = self.diag_af3(&dfac, &r.cache());
        v5(|k| &du0[k] + &corr[k])
    }
}
