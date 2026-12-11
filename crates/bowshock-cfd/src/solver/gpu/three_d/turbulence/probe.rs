impl LazySolver3 {
    /// Uploads the arrays of the CPU `TurbIn` (the padded host primitives reduced to the cells; `dwall` clamped to a finite value, a non-finite primitive of a solid cell
    /// replaced by 1) as the device inputs of the update.
    fn upload_turb3<const N: usize>(&self, tg: &TGeo3, cx: &cpu3::TurbIn<N>) -> Result<(TDev3<N>, Rec3)> {
        let (ni, nj, nk) = (self.ni, self.nj, self.nk);
        let nc = ni * nj * nk;
        let shape = [ni, nj, nk];
        let ctx = &self.ctx;
        let fin = |x: f64| if x.is_finite() { x } else { 1.0 };
        let p: Rec3 = {
            let mut v: [Vec<f64>; 5] = std::array::from_fn(|_| Vec::with_capacity(nc));
            for c in 0..nc {
                let w = &cx.w[crate::solver::three_d::solver::pidx3(ni, nj, nk, (c % ni) as isize, ((c / ni) % nj) as isize, (c / (ni * nj)) as isize)];
                for q in 0..5 {
                    v[q].push(if cx.solid[c] { fin(w[q]) } else { w[q] });
                }
            }
            let mut a = Vec::with_capacity(5);
            for col in &v {
                a.push(up(ctx, col, shape)?);
            }
            a.try_into().unwrap_or_else(|_| unreachable!("five components"))
        };
        let per_cell = |f: &dyn Fn(usize) -> f64| up(ctx, &(0..nc).map(f).collect::<Vec<_>>(), shape);
        let grad: Grad12 = {
            let mut a = Vec::with_capacity(12);
            for q in 0..12 {
                a.push(per_cell(&|c| cx.grad[c][q])?);
            }
            a.try_into().unwrap_or_else(|_| unreachable!("twelve components"))
        };
        let mass = |dir: usize| -> Result<A> {
            let fl = [cx.fi, cx.fj, cx.fk][dir];
            up(ctx, &fl.iter().map(|f| f[0]).collect::<Vec<_>>(), cv3::face_shape(cx.grid, dir))
        };
        let dev = TDev3 {
            rho: p[0].clone(),
            pres: p[4].clone(),
            cell: VCell3 { grad, mu: per_cell(&|c| cx.mu[c])? },
            mu_t: per_cell(&|c| cx.mu_t[c])?,
            wall: [per_cell(&|c| cx.wall[c][0])?, per_cell(&|c| cx.wall[c][1])?, per_cell(&|c| cx.wall[c][2])?],
            dwall: per_cell(&|c| cx.dwall[c].min(DWALL_MAX3))?,
            mass: [mass(0)?, mass(1)?, mass(2)?],
            dt: per_cell(&|c| cx.dt[c])?,
            turb: {
                let mut a = Vec::with_capacity(N);
                for e in 0..N {
                    a.push(per_cell(&|c| cx.turb[c][e])?);
                }
                a.try_into().unwrap_or_else(|_| unreachable!("N scalars"))
            },
            speed: self.wall_speed_grid3(tg, &p)?,
            ks: if cx.ks.is_empty() { None } else { Some(per_cell(&|c| cx.ks[c])?) },
            gamma: if cx.gamma.is_empty() { None } else { Some(per_cell(&|c| cx.gamma[c])?) },
            law_strain: cx.law_strain,
            law: None,
        };
        Ok((dev, p))
    }

    /// The host geometry of the turbulence kernels of the grid of `cx` (`sym`: the symmetry sides of the domain box).
    fn geometry_turb3<const N: usize>(&self, cx: &cpu3::TurbIn<N>, sym: &cv3::SymSides) -> Result<(VGeo3, TGeo3)> {
        if (cx.grid.ni, cx.grid.nj, cx.grid.nk) != (self.ni, self.nj, self.nk) {
            return Err(luma::LumaError::Unsupported("the grid of the turbulence inputs differs from the grid of the solver".into()));
        }
        let visc = crate::solver::sst::Viscous { re_c: 1.0, sutherland: 0.368, turbulence: crate::solver::sst::Turbulence::Sst, wall_i_start: 0, roughness: 0.0 };
        let vg = VGeo3::new(&self.ctx, cx.grid, cx.solid, sym, visc, cx.iso)?;
        let tg = TGeo3::new(&self.ctx, cx.grid, cx.solid, sym, cx.bc, &vg, cx.law_i_walls)?;
        Ok((vg, tg))
    }

    /// Runs every stage of the update on the host arrays of the CPU `TurbIn` (`sym`: symmetry sides; `cx.ks`: roughness per cell, empty: smooth; `cx.law_strain`) and returns every
    /// intermediate in the layouts of the CPU functions, stages 2 to 5 chained from the `cx.wall` given: the kernel-level comparison with `bowshock_cfd::solver::three_d::turbulence`.
    pub fn turbulence_probe3<M: TurbModel3<N>, const N: usize>(&self, model: &M, cx: &cpu3::TurbIn<N>, sym: &cv3::SymSides) -> Result<TurbProbe<N>> {
        let (vg, tg) = self.geometry_turb3(cx, sym)?;
        let (dev, p) = self.upload_turb3(&tg, cx)?;
        let nc = self.ni * self.nj * self.nk;
        let wall_out = self.wall_state_pass3(&tg, &p, &dev.cell.mu, &dev.dwall, dev.ks.as_ref(), dev.gamma.as_ref())?;
        let dev = self.with_law3(&tg, &dev);
        let dev = &dev;
        let grad = self.scalar_gradients3(&tg, &vg, model, dev);
        let blend = self.blends3(&tg, model, dev, &grad);
        let tf = self.face_data3(&tg, &vg, model, dev, &grad, &blend);
        let ct = self.cell_terms3(&tg, model, dev, &grad, &blend, &tf);
        let upd = self.solve_and_update3(&tg, model, dev, &grad, &ct);
        let down = |a: &[A]| -> Result<Vec<Vec<f64>>> { a.iter().map(to_f64).collect() };
        let wall_cols = down(&wall_out)?;
        let grad_cols: Vec<Vec<f64>> = grad.iter().flat_map(|g| g.iter()).map(to_f64).collect::<Result<_>>()?;
        let (f1, x) = (to_f64(&blend.f1)?, to_f64(&blend.x)?);
        let faces: [Vec<cpu3::TFace<N>>; 3] = {
            let one = |t: &TFace3<N>| -> Result<Vec<cpu3::TFace<N>>> {
                let m = to_f64(&t.m)?;
                let (g, fl, l, r) = (down(&t.g)?, down(&t.flux)?, down(&t.l)?, down(&t.r)?);
                Ok((0..m.len())
                    .map(|q| cpu3::TFace { m: m[q], g: std::array::from_fn(|e| g[e][q]), flux: std::array::from_fn(|e| fl[e][q]), l: std::array::from_fn(|e| l[e][q]), r: std::array::from_fn(|e| r[e][q]) })
                    .collect())
            };
            [one(&tf[0])?, one(&tf[1])?, one(&tf[2])?]
        };
        let (r, d0) = (down(&ct.r)?, down(&ct.d0)?);
        let fam = |a: &[[A; N]; 3]| -> Result<Vec<Vec<Vec<f64>>>> { a.iter().map(|d| down(d)).collect() };
        let (lo, dd, upc) = (fam(&ct.lo)?, fam(&ct.dd)?, fam(&ct.up)?);
        let terms = (0..nc)
            .map(|c| cpu3::CellTerms {
                r: std::array::from_fn(|e| r[e][c]),
                d0: std::array::from_fn(|e| d0[e][c]),
                lo: std::array::from_fn(|d| std::array::from_fn(|e| lo[d][e][c])),
                dd: std::array::from_fn(|d| std::array::from_fn(|e| dd[d][e][c])),
                up: std::array::from_fn(|d| std::array::from_fn(|e| upc[d][e][c])),
            })
            .collect();
        let (turb, mu_t, rnorm) = (down(&upd.turb)?, to_f64(&upd.mu_t)?, down(&upd.rnorm)?);
        Ok(TurbProbe {
            wall: (0..nc).map(|c| [wall_cols[0][c], wall_cols[1][c], wall_cols[2][c]]).collect(),
            tg: (0..nc).map(|c| std::array::from_fn(|e| std::array::from_fn(|a| grad_cols[3 * e + a][c]))).collect(),
            blend: (0..nc).map(|c| cpu3::Blend { f1: f1[c], x: x[c] }).collect(),
            faces,
            terms,
            update: cpu3::Update { turb: (0..nc).map(|c| std::array::from_fn(|e| turb[e][c])).collect(), mu_t, rnorm: std::array::from_fn(|e| rnorm[e][0]) },
        })
    }

    /// Kernel launches and GPU time of the wall state pass and of one full turbulence update on the inputs of the CPU `TurbIn`: each part is compiled, warmed for half a second,
    /// then run `reps` times under the profiler; the run of least GPU time is returned as `(wall pass, update)`.
    pub fn turbulence_profile3<M: TurbModel3<N>, const N: usize>(&self, model: &M, cx: &cpu3::TurbIn<N>, sym: &cv3::SymSides, reps: usize) -> Result<(luma::Profile, luma::Profile)> {
        let (vg, tg) = self.geometry_turb3(cx, sym)?;
        let (dev, p) = self.upload_turb3(&tg, cx)?;
        let wall_run = || -> Result<()> {
            self.wall_state_pass3(&tg, &p, &dev.cell.mu, &dev.dwall, dev.ks.as_ref(), dev.gamma.as_ref())?.eval()?;
            self.ctx.sync()
        };
        let update_run = || -> Result<()> {
            let u = self.turbulence_update3(&tg, &vg, model, &dev);
            (u.turb.clone(), u.mu_t.clone(), u.rnorm.clone()).eval()?;
            self.ctx.sync()
        };
        wall_run()?;
        update_run()?;
        // the GPU idles at a low clock: half a second of the update before anything is measured
        let t0 = std::time::Instant::now();
        while t0.elapsed().as_secs_f64() < 0.5 {
            update_run()?;
            wall_run()?;
        }
        let ctx = self.ctx.clone();
        let best = |run: &dyn Fn() -> Result<()>| -> Result<luma::Profile> {
            let mut best: Option<luma::Profile> = None;
            for _ in 0..reps.max(1) {
                let (out, profile) = ctx.profile(run)?;
                out?;
                if best.as_ref().is_none_or(|b| profile.total() < b.total()) {
                    best = Some(profile);
                }
            }
            Ok(best.expect("at least one run"))
        };
        Ok((best(&wall_run)?, best(&update_run)?))
    }
}

/// The wall distance is clamped to this value on upload (`walldist3` returns `inf` in solid cells and without a wall; `d^2` must stay finite in f32).
const DWALL_MAX3: f64 = 1e10;

/// Every stage of a turbulence update, downloaded to f64 in the layouts of the CPU `bowshock_cfd::solver::three_d::turbulence` functions (`LazySolver3::turbulence_probe3`).
pub struct TurbProbe<const N: usize> {
    /// `wall_state_pass`: `[k_w, omega_w, mu_t,w]` per cell (zero without a no-slip face).
    pub wall: Vec<[f64; 3]>,
    /// `scalar_gradients`.
    pub tg: Vec<cpu3::SGrad<N>>,
    /// `blends`.
    pub blend: Vec<cpu3::Blend>,
    /// `face_data`.
    pub faces: [Vec<cpu3::TFace<N>>; 3],
    /// `cell_terms`.
    pub terms: Vec<cpu3::CellTerms<N>>,
    /// `solve_and_update`.
    pub update: cpu3::Update<N>,
}
