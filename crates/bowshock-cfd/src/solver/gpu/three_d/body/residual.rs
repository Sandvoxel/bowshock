impl LazySolver3 {
    pub fn set_low_mach(&mut self, on: bool) {
        self.cfg.low_mach = on;
        self.compiled = None;
    }

    /// `sqrt(sum (d rho / dt)^2 / N)`, `N` the number of fluid cells off the axis runs, the cells of an axis run left out of the sum (`Solver3::density_residual`).
    fn residual_norm3(&self, r0: &A) -> A {
        let sq = r0 * r0;
        let sq = match &self.norm {
            Some(m) => select(m, sq, c(0.0)),
            None => sq,
        };
        (sq.sum() / c(self.n_norm as f64)).sqrt()
    }

    /// Writes the ghost layers into the padded primitives `w` by region assigns (as `Solver3::fill_ghosts`); `p` is the unpadded state. `w` stays a lazy expression, so nothing is launched;
    /// layers are outermost first and there are no corner ghosts.
    fn assign_ghosts3(&self, p: &Rec3, w: &mut Rec3) {
        let (ni, nj, nk) = (self.ni, self.nj, self.nk);
        let g = &self.geo;
        let fs = self.cfg.freestream;
        let ok = "ghost layer assign: ghost shapes fixed by the grid";

        // i = 0 and i = ni: characteristic far field, both layers the same state
        let edge_lo = rec3(|f| p[f].pad([(2, 0)], PadMode::Edge).slice(0, 0..2));
        w.slice_mut(0, ..2).slice(1, 2..nj + 2).slice(2, 2..nk + 2).assign(characteristic_ghost3(&fs, &edge_lo, &g.imin)).expect(ok);
        let edge_hi = rec3(|f| p[f].pad([(0, 2)], PadMode::Edge).slice(0, ni..ni + 2));
        // a viscous run: the static-pressure outflow at `i = ni` (`bc::pressure_outflow_ghost3`; the characteristic ghost would impose the free-stream normal
        // velocity on the boundary layer), subsonic faces take `rho, u, v, w` from the cell and `p = p_back`, supersonic faces extrapolate
        let ghost_hi = match self.p_out {
            Some(pb) => {
                let un = &edge_hi[1] * &g.imax[0] + &edge_hi[2] * &g.imax[1] + &edge_hi[3] * &g.imax[2];
                let ci = (c(GAMMA) * &edge_hi[4] / &edge_hi[0]).sqrt();
                let sub = (&un / &ci).lt(c(1.0));
                rec3(|k| if k == 4 { select(&sub, c(pb), &edge_hi[4]) } else { edge_hi[k].clone() })
            }
            None => characteristic_ghost3(&fs, &edge_hi, &g.imax),
        };
        w.slice_mut(0, ni + 2..).slice(1, 2..nj + 2).slice(2, 2..nk + 2).assign(ghost_hi).expect(ok);

        // j = nj: characteristic far field
        let edge_top = rec3(|f| p[f].pad([(0, 0), (0, 2)], PadMode::Edge).slice(1, nj..nj + 2));
        w.slice_mut(1, nj + 2..).slice(0, 2..ni + 2).slice(2, 2..nk + 2).assign(characteristic_ghost3(&fs, &edge_top, &g.jmax)).expect(ok);

        // the axis runs (`Solver3::fill_ghosts`): ghost row `j - m` of a run at row `j` is `sum_s w_s (m_s . (v, w))` of the cell `(i, j + m - 1, k_s)`, the other
        // primitives copied (`AxisGhost::state`)
        for run in &g.axis {
            let (a, b) = (p.take(&run.idx[0]), p.take(&run.idx[1]));
            let (w0, w1) = (&run.w[0], &run.w[1]);
            let (m0, m1) = (&run.m[0], &run.m[1]);
            let mix = |f: usize| w0 * &a[f] + w1 * &b[f];
            let ghost: Rec3 = [
                mix(0),
                mix(1),
                w0 * (&m0[0] * &a[2] + &m0[1] * &a[3]) + w1 * (&m1[0] * &b[2] + &m1[1] * &b[3]),
                w0 * (&m0[2] * &a[2] + &m0[3] * &a[3]) + w1 * (&m1[2] * &b[2] + &m1[3] * &b[3]),
                mix(4),
            ];
            w.slice_mut(0, 2 + run.i0..2 + run.i1).slice(1, run.j..run.j + 2).slice(2, 2..nk + 2).assign(ghost).expect(ok);
        }
        // the rest of j = 0: slip wall, except the columns of `Grid3::wall_j0` of a viscous run (the body surface: the no-slip ghost `(rho, -u, -v, -w, p)`)
        for (i0, i1, n) in &g.slip {
            let mut cuts = vec![*i0, *i1];
            for r in &self.wall_j0 {
                cuts.extend([r.start, r.end].into_iter().filter(|b| b > i0 && b < i1));
            }
            cuts.sort_unstable();
            cuts.dedup();
            for seg in cuts.windows(2) {
                let (a, b) = (seg[0], seg[1]);
                let mirror = rec3(|f| p[f].pad([(0, 0), (2, 0)], PadMode::Mirror).slice(1, 0..2).slice(0, a..b));
                let ghost = if self.visc.is_some() && self.wall_j0.iter().any(|r| r.contains(&a)) {
                    [mirror[0].clone(), -&mirror[1], -&mirror[2], -&mirror[3], mirror[4].clone()]
                } else {
                    let nn: Vec3 = std::array::from_fn(|q| n[q].slice(0, a - i0..b - i0));
                    reflect3(&mirror, &nn)
                };
                w.slice_mut(0, 2 + a..2 + b).slice(1, 0..2).slice(2, 2..nk + 2).assign(ghost).expect(ok);
            }
        }

        // k = 0 and k = nk: symmetry planes
        if nk == 1 {
            // One cell between the two planes: the CPU fills layer 1 of both planes from the cell, then layer 2 from the first ghost layer of the other plane (a double reflection), which
            // `PadMode::Mirror` cannot express (a mirror of a one-cell axis repeats the cell), so the four layers are built here.
            let n = |side: usize, layer: usize| -> Vec3 { std::array::from_fn(|q| g.ksym[side][q].slice(2, layer..layer + 1)) };
            let (lo1, hi1) = (reflect3(p, &n(0, 1)), reflect3(p, &n(1, 0)));
            let (lo2, hi2) = (reflect3(&hi1, &n(0, 0)), reflect3(&lo1, &n(1, 1)));
            let lo = rec3(|f| luma::concat(2, [&lo2[f], &lo1[f]]));
            let hi = rec3(|f| luma::concat(2, [&hi1[f], &hi2[f]]));
            w.slice_mut(2, ..2).slice(0, 2..ni + 2).slice(1, 2..nj + 2).assign(lo).expect(ok);
            w.slice_mut(2, nk + 2..).slice(0, 2..ni + 2).slice(1, 2..nj + 2).assign(hi).expect(ok);
        } else {
            let mirror_lo = rec3(|f| p[f].pad([(0, 0), (0, 0), (2, 0)], PadMode::Mirror).slice(2, 0..2));
            w.slice_mut(2, ..2).slice(0, 2..ni + 2).slice(1, 2..nj + 2).assign(reflect3(&mirror_lo, &g.ksym[0])).expect(ok);
            let mirror_hi = rec3(|f| p[f].pad([(0, 0), (0, 0), (0, 2)], PadMode::Mirror).slice(2, nk..nk + 2));
            w.slice_mut(2, nk + 2..).slice(0, 2..ni + 2).slice(1, 2..nj + 2).assign(reflect3(&mirror_hi, &g.ksym[1])).expect(ok);
        }
    }

    /// `res = dU/dt` of the conserved state `u` and, if asked, the local time step: `dU/dt = -(1/V) sum_faces S F.n`, `dt = cfl V / (1/2 sum_faces (|u.n| + c) S)` (zero in solid cells).
    pub fn eval_residual(&self, u: &Rec3, lim: Limiter, compute_dt: bool) -> (Rec3, Option<A>) {
        let mu_t = self.state_mu_t();
        let r = self.residual3(u, mu_t.as_ref(), lim, compute_dt);
        (r.res, r.dt)
    }

    /// Step 1 of `eval_residual`: the primitives `p = cons_to_prim3(u)` and the padded primitives `w` with the ghosts (the `Staging` cache applied).
    fn padded3(&self, u: &Rec3) -> (Rec3, Rec3) {
        let p = cons_to_prim3(u.clone());
        let mut w = p.pad([(2, 2), (2, 2), (2, 2)], PadMode::Edge);
        self.assign_ghosts3(&p, &mut w);
        let w = if self.staging == Staging::Fusion { w } else { w.cache() };
        (p, w)
    }

    /// The region of the cells `lo..hi` of every axis of a padded record, the stencil cell `off` (0..4: `m2, m1, p0, p1`) of the faces `lo..hi` along `dir`.
    fn stencil3(w: &Rec3, dir: usize, off: usize, lo: [usize; 3], hi: [usize; 3]) -> Rec3 {
        let mut v = w.clone();
        for a in 0..3 {
            v = if a == dir { v.slice(a, lo[a] + off..hi[a] + off) } else { v.slice(a, lo[a] + 2..hi[a] + 2) };
        }
        v
    }

    /// Steps 2 and 3 of `eval_residual`: the face fluxes of the padded primitives `w`, as `[fi, fj, fk]` in the face layouts of the grid. Face `f` of a
    /// line sees the cells `f - 2 .. f + 1`. The faces next to solid cells are recomputed from the wall stencils (`SolidFaces3`) and written over.
    fn face_fluxes3(&self, w: &Rec3, lim: Limiter) -> [Rec3; 3] {
        let (ni, nj, nk) = (self.ni, self.nj, self.nk);
        let g = &self.geo;
        let split = self.staging == Staging::Split;
        let cached = matches!(self.staging, Staging::Fluxes | Staging::Split);
        let n = [ni, nj, nk];
        let lm = self.cfg.low_mach;
        std::array::from_fn(|dir| {
            // the cells along each grid line with their ghosts, the other axes cut to the interior
            let mut line = w.clone();
            for a in (0..3).filter(|&a| a != dir) {
                line = line.slice(a, 2..n[a] + 2);
            }
            let cell = |off: usize| line.slice(dir, off..n[dir] + 1 + off);
            let fg = &g.f[dir];
            let mut f = if dir == 2 && self.k_wall_flux {
                // the two planes of a one-cell wedge: the pressure of the cell on the face normal, nothing else (no mass, no energy)
                let p = w[4].slice(0, 2..ni + 2).slice(1, 2..nj + 2).slice(2, 2..3);
                let pp = luma::concat(2, [&p, &p]);
                // two distinct expressions for the zero mass and energy fluxes (a region assign refuses records that share an array)
                let (z_mass, z_energy) = (c(0.0) * &pp, &pp * &fg.n[0] * c(0.0));
                [z_mass, &pp * &fg.n[0], &pp * &fg.n[1], &pp * &fg.n[2], z_energy]
            } else {
                face_flux_lm3(&cell(0), &cell(1), &cell(2), &cell(3), lim, &fg.n, &fg.rot, lm, split)
            };
            // `Fluxes` and up: evaluate the face fluxes before the solid faces are written over them (a lazy write would make every face pay for both
            // expressions); the residual and the stage update then fuse into the next stage's padded record
            if cached {
                f = f.cache();
            }
            if let Some(sf) = &g.solid_faces[dir] {
                self.solid_fluxes3(dir, sf, w, lim, &mut f);
            }
            f
        })
    }

    /// The fluxes of the faces of the box `sf` (see [`SolidFaces3`]), written into the flux record `f` of direction `dir`.
    fn solid_fluxes3(&self, dir: usize, sf: &SolidFaces3, w: &Rec3, lim: Limiter, f: &mut Rec3) {
        let g = &self.geo;
        let (lo, hi) = (sf.lo, sf.hi);
        let split = self.staging == Staging::Split;
        let region = |a: &A| {
            let mut v = a.clone();
            for ax in 0..3 {
                v = v.slice(ax, lo[ax]..hi[ax]);
            }
            v
        };
        let fg = &g.f[dir];
        let n: Vec3 = std::array::from_fn(|q| region(&fg.n[q]));
        let rot: [A; 2] = std::array::from_fn(|q| region(&fg.rot[q]));
        // the normals of the previous and the next face of the line (`pad` repeats the edge face: those are used only where the neighbour exists)
        let widths = |a: &A| match dir {
            0 => a.pad([(1, 1)], PadMode::Edge),
            1 => a.pad([(0, 0), (1, 1)], PadMode::Edge),
            _ => a.pad([(0, 0), (0, 0), (1, 1)], PadMode::Edge),
        };
        let shifted = |q: usize, s: usize| {
            let mut v = widths(&fg.n[q]);
            for ax in 0..3 {
                v = if ax == dir { v.slice(ax, lo[ax] + s..hi[ax] + s) } else { v.slice(ax, lo[ax]..hi[ax]) };
            }
            v
        };
        let n_prev: Vec3 = std::array::from_fn(|q| shifted(q, 0));
        let n_next: Vec3 = std::array::from_fn(|q| shifted(q, 2));
        let (wm2, wm1, wp0, wp1) =
            (Self::stencil3(w, dir, 0, lo, hi), Self::stencil3(w, dir, 1, lo, hi), Self::stencil3(w, dir, 2, lo, hi), Self::stencil3(w, dir, 3, lo, hi));
        let (r_p0, r_p1) = (self.wall_ghost3(&wp0, &n), self.wall_ghost3(&wp1, &n));
        let (r_m1, r_m2) = (self.wall_ghost3(&wm1, &n), self.wall_ghost3(&wm2, &n));
        let m1 = select3(&sf.ma, &r_p0, &wm1);
        let m2 = select3(&sf.ma, &select3(&sf.mc, &r_p0, &r_p1), &select3(&sf.m2s, &self.wall_ghost3(&wm1, &n_prev), &wm2));
        let p0 = select3(&sf.mb, &r_m1, &wp0);
        let p1 = select3(&sf.mb, &select3(&sf.md, &r_m1, &r_m2), &select3(&sf.m1s, &self.wall_ghost3(&wp0, &n_next), &wp1));
        // the exit face of a motor jet: the stencil behind it is the jet state, `(jet, jet, p0, p1)` (the CPU `Family::jet_at`); the same two cells on the other side of a
        // face whose upper cell is a jet cell
        let (m1, m2, p0, p1) = match &self.jet {
            Some(j) => {
                let jp: Rec3 = rec3(|q| &wm1[q] * c(0.0) + c(j.state.state[q]));
                (select3(&sf.ja, &jp, &m1), select3(&sf.ja, &jp, &m2), select3(&sf.jb, &jp, &p0), select3(&sf.jb, &jp, &p1))
            }
            None => (m1, m2, p0, p1),
        };
        let flux = face_flux_lm3(&m2, &m1, &p0, &p1, lim, &n, &rot, self.cfg.low_mach, split);
        let flux = rec3(|k| select(&sf.z, c(0.0), &flux[k]));
        let mut dest = f.slice_mut(0, lo[0]..hi[0]).slice(1, lo[1]..hi[1]).slice(2, lo[2]..hi[2]);
        dest.assign(flux).expect("solid face flux assign: shapes fixed by the grid");
    }

    /// Steps 4 and 5 of `eval_residual`: the cell residual and the time step from the face fluxes `f = [fi, fj, fk]` and the primitives `p`; both are
    /// zero in solid cells (selects, so nothing computed inside the solid reaches the state or the residual norm).
    fn cell_residual3(&self, p: &Rec3, f: &[Rec3; 3], compute_dt: bool, diff: Option<&[A; 3]>) -> (Rec3, Option<A>) {
        let (ni, nj, nk) = (self.ni, self.nj, self.nk);
        let g = &self.geo;
        let (ai, aj, ak) = (&g.f[0].area, &g.f[1].area, &g.f[2].area);
        let (air, ail) = (ai.slice(0, 1..ni + 1), ai.slice(0, 0..ni));
        let (ajr, ajl) = (aj.slice(1, 1..nj + 1), aj.slice(1, 0..nj));
        let (akr, akl) = (ak.slice(2, 1..nk + 1), ak.slice(2, 0..nk));

        // 4. cell residual
        let res = rec3(|k| {
            let (fir, fil) = (f[0][k].slice(0, 1..ni + 1), f[0][k].slice(0, 0..ni));
            let (fjr, fjl) = (f[1][k].slice(1, 1..nj + 1), f[1][k].slice(1, 0..nj));
            let (fkr, fkl) = (f[2][k].slice(2, 1..nk + 1), f[2][k].slice(2, 0..nk));
            let r = -((&fir * &air - &fil * &ail) + (&fjr * &ajr - &fjl * &ajl) + (&fkr * &akr - &fkl * &akl)) * &g.inv_v;
            match &g.fluid {
                Some(fluid) => select(fluid, r, c(0.0)),
                None => r,
            }
        });

        // 5. local time step
        let dt = compute_dt.then(|| {
            let cs = (c(GAMMA) * &p[4] / &p[0]).sqrt();
            let lam = |fg: &FaceGeo3, ax: usize, r: usize| {
                let side = |a: &A| a.slice(ax, r..r + [ni, nj, nk][ax]);
                let un = &p[1] * side(&fg.n[0]) + &p[2] * side(&fg.n[1]) + &p[3] * side(&fg.n[2]);
                (un.abs() + &cs) * side(&fg.area)
            };
            let mut sum = lam(&g.f[0], 0, 0) + lam(&g.f[0], 0, 1) + lam(&g.f[1], 1, 0) + lam(&g.f[1], 1, 1);
            if !self.no_dt_k {
                sum = sum + lam(&g.f[2], 2, 0) + lam(&g.f[2], 2, 1);
            }
            // the viscous run adds the diffusive rates `2 lv A^2 / V` of the directions (`compute_dt`: `1 / dt = (sum L + sum d) / (cfl V)`)
            let mut den = c(0.5) * &sum;
            if let Some(d) = diff {
                den = den + &d[0] + &d[1];
                if !self.no_dt_k {
                    den += &d[2];
                }
            }
            let dt = c(self.cfg.cfl) * &g.vol / den;
            // the axis cells of a wedge: at most `WEDGE_AXIS_DT r_c / c` (`Solver3::compute_dt`)
            let dt = match &self.axis_dt {
                Some(a) => select(&a.mask, dt.minimum(&a.cap / &cs), &dt),
                None => dt,
            };
            match &g.fluid {
                Some(fluid) => select(fluid, dt, c(0.0)),
                None => dt,
            }
        });
        (res, dt)
    }

    /// Fluid cells take `new`, solid cells keep `old` (they are never updated).
    fn keep_solid3(&self, new: Rec3, old: &Rec3) -> Rec3 {
        match &self.geo.fluid {
            Some(fluid) => rec3(|k| select(fluid, &new[k], &old[k])),
            None => new,
        }
    }
}
