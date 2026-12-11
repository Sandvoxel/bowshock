impl LazySolver3 {
    /// `x <- (I - dt J_dir)^{-1} x` for every line of direction `dir` (block-tridiagonal solve, `solve_lines3`); the twenty-five block entries and the
    /// five components are passed as parts (no stacking).
    fn solve_lines3(&self, fac: &Factor3, dir: usize, x: &V5) -> V5 {
        let lo: [&F; 25] = std::array::from_fn(|k| &fac.lo[k]);
        let d: [&F; 25] = std::array::from_fn(|k| &fac.d[k]);
        let up: [&F; 25] = std::array::from_fn(|k| &fac.up[k]);
        let rhs: [&F; 5] = std::array::from_fn(|k| &x[k]);
        luma::solve_block_tridiagonal_parts(dir, lo, d, up, rhs)
    }

    /// The approximate factorization `(I - dt J_k)^{-1} (I - dt J_j)^{-1} (I - dt J_i)^{-1} rhs` (wedge mode: without the k factor).
    fn approx_factor3(&self, fac: &[Factor3], rhs: &V5, pm: Option<&[F; 25]>) -> V5 {
        self.approx_factor3_parts(fac, rhs, pm).2
    }

    /// [`LazySolver3::approx_factor3`] with the intermediates: `(X, Y, dU)`, `X = A_i^{-1} rhs`, `Y = A_j^{-1} P X`, `dU = A_k^{-1} P Y` (`A_d = P - dt J_d`, `P = I`
    /// without the preconditioning, `pm` the entries of `P`); in wedge mode (`fac` has two factors) `dU = Y`.
    fn approx_factor3_parts(&self, fac: &[Factor3], rhs: &V5, pm: Option<&[F; 25]>) -> (V5, V5, V5) {
        let apply_p = |x: &V5| -> V5 { pm.map_or_else(|| x.clone(), |m| mv5(m, x)) };
        let x = self.solve_lines3(&fac[0], 0, rhs);
        let y = self.solve_lines3(&fac[1], 1, &apply_p(&x));
        let du = match fac.get(2) {
            Some(f) => self.solve_lines3(f, 2, &apply_p(&y)),
            None => y.clone(),
        };
        (x, y, du)
    }

    /// `N_dir z = (A_dir - I) z` of a five-array vector `z` in flux-difference form, the operator of the blocks of [`LazySolver3::factor3`] (`lines = true`) in one pass over the face matrices;
    /// the first defect pass needs only `N_i`, `N_j`: the residual of `A_i A_j A_k` is `N_i (X - dU) + N_j (Y - dU)`.
    fn n_apply3(&self, fac: &Factor3, dir: usize, z: &V5, p: &ImplicitParams) -> V5 {
        let g = &self.lg;
        let dg = &g.dir[dir];
        let n = self.dims3()[dir];
        let (zero, one) = (g.zero.slice(dir, 0..1), g.one.slice(dir, 0..1));
        let end = |lower: bool| -> V5 {
            match self.ghost_jacobian3(dir, lower, &fac.edge[!lower as usize], p) {
                Tj5::Mat(t) => {
                    let e: V5 = v5(|k| if lower { z[k].slice(dir, 0..1) } else { z[k].slice(dir, n - 1..n) });
                    mv5(&t.dense(&zero, &one), &e)
                }
                Tj5::Zero => v5(|_| zero.clone()),
            }
        };
        let (lo_end, hi_end) = (end(true), end(false));
        let zl: V5 = v5(|k| luma::concat(dir, [&lo_end[k], &z[k]]));
        let zr: V5 = v5(|k| luma::concat(dir, [&z[k], &hi_end[k]]));
        let (zl, zr) = match (&dg.wall_l, &dg.wall_r) {
            (Some(wl), Some(wr)) => {
                let (r_of_r, r_of_l) = (self.wall_ghost_f3(&zr, &dg.n), self.wall_ghost_f3(&zl, &dg.n));
                (v5(|k| select(wl, &r_of_r[k], &zl[k])), v5(|k| select(wr, &r_of_l[k], &zr[k])))
            }
            _ => (zl, zr),
        };
        let (a, b) = (mv5(&fac.fl, &zl), mv5(&fac.fr, &zr));
        let gf: V5 = v5(|q| &a[q] + &b[q]).cache();
        // the wedge's pressure-source block (the diagonal of the j factor, `factor3`): rows 1..=3 get `a_r dp . z`
        let dpz = fac.src.as_ref().filter(|_| dir == 1).map(|(_, dp)| &dp[0] * &z[0] + &dp[1] * &z[1] + &dp[2] * &z[2] + &dp[3] * &z[3] + &dp[4] * &z[4]);
        v5(|q| {
            let mut nz = &fac.s_u * gf[q].slice(dir, 1..n + 1) - &fac.s_l * gf[q].slice(dir, 0..n);
            if let (Some((ar, _)), Some(dpz), 1..=3) = (fac.src.as_ref().filter(|_| dir == 1), dpz.as_ref(), q) {
                nz = nz + &ar[q - 1] * dpz;
            }
            match &g.solid {
                Some(solid) => select(solid, 0.0f32, &nz),
                None => nz,
            }
        })
    }

    /// The off-diagonal part of `(D + O_dir) x`: `lo x_{m-1} + up x_{m+1}` (the missing neighbours at the ends of a line being 0).
    fn off_diag3(&self, fac: &Factor3, dir: usize, x: &V5) -> V5 {
        let mut lower = [0isize; 3];
        lower[dir] = 1;
        let upper = lower.map(|s| -s);
        let xm: V5 = v5(|k| x[k].shift_fill(lower, 0.0));
        let xp: V5 = v5(|k| x[k].shift_fill(upper, 0.0));
        let (lx, ux) = (mv5(&fac.lo, &xm), mv5(&fac.up, &xp));
        v5(|q| &lx[q] + &ux[q])
    }

    /// The full diagonal `D = sum_d d_d - (nd - 1) P` of the unfactored operator of every cell (`P = I` without preconditioning), written as the diagonal of every factor: the diagonally dominant
    /// factors `D + O_d` of `ImplicitParams::ddadi` (the CPU `dd_diagonal`), evaluated once.
    fn dd_diagonal3(&self, facs: &mut [Factor3], pm: Option<&[F; 25]>) -> [F; 25] {
        let nd = facs.len();
        let g = &self.lg;
        let dfull: [F; 25] = std::array::from_fn(|k| {
            let sum = facs.iter().skip(1).fold(facs[0].d[k].clone(), |a, f| &a + &f.d[k]);
            match pm {
                Some(m) => sum - ((nd - 1) as f32) * &m[k],
                None if k % 6 == 0 => sum - ((nd - 1) as f32) * &g.one,
                None => sum,
            }
        })
        .cache();
        for f in facs.iter_mut() {
            f.d = dfull.clone();
        }
        dfull
    }

    /// `(I - dt J_dir) x` (`apply_factor3`): `d x + lo x_{m-1} + up x_{m+1}`, the missing neighbours at the ends of a line being 0 (their blocks are
    /// zero there).
    fn apply_factor3(&self, fac: &Factor3, dir: usize, x: &V5) -> V5 {
        let mut lower = [0isize; 3];
        lower[dir] = 1;
        let upper = lower.map(|s| -s);
        let xm: V5 = v5(|k| x[k].shift_fill(lower, 0.0));
        let xp: V5 = v5(|k| x[k].shift_fill(upper, 0.0));
        let (dx, lx, ux) = (mv5(&fac.d, x), mv5(&fac.lo, &xm), mv5(&fac.up, &xp));
        v5(|q| &dx[q] + &lx[q] + &ux[q])
    }
}
