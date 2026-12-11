impl LazySolver3 {
    /// Uploads the wall faces of the force integration (see [`bowshock_cfd::solver::gpu::WallFace3`]) for `n_classes` classes.
    pub fn set_wall_faces(&mut self, faces: &[crate::solver::gpu::WallFace3], n_classes: usize) -> Result<()> {
        let ctx = &self.ctx;
        let n = faces.len().max(1);
        let pad = |v: Vec<f64>| -> Vec<f64> {
            let mut v = v;
            v.resize(n, 0.0);
            v
        };
        let idx = |f: &dyn Fn(&crate::solver::gpu::WallFace3) -> usize| -> Result<Array<u32>> {
            let mut v: Vec<u32> = faces.iter().map(|x| f(x) as u32).collect();
            v.resize(n, 0);
            Array::from_slice_on(ctx, &v, [n])
        };
        let val = |f: &dyn Fn(&crate::solver::gpu::WallFace3) -> f64| up(ctx, &pad(faces.iter().map(f).collect()), [n]);
        let mask = |f: &dyn Fn(&crate::solver::gpu::WallFace3) -> bool| -> Result<Array<bool>> {
            let mut v: Vec<bool> = faces.iter().map(f).collect();
            v.resize(n, false);
            Array::from_slice_on(ctx, &v, [n])
        };
        let class = (0..n_classes).map(|c| mask(&|x| x.class == c)).collect::<Result<Vec<_>>>()?;
        let cut_class = (0..n_classes).map(|c| mask(&|x| x.class == c && x.cut)).collect::<Result<Vec<_>>>()?;
        self.forces = Some(ForceGeo3 {
            ia: idx(&|x| x.a)?,
            ib: idx(&|x| x.b.unwrap_or(x.a))?,
            k: val(&|x| if x.b.is_some() { x.k } else { 0.0 })?,
            cx: val(&|x| x.cx)?,
            cz: val(&|x| x.cz)?,
            cm: val(&|x| x.cm)?,
            class,
            cut_class,
        });
        Ok(())
    }

    /// The force monitor: forces `[Fx, Fz, Mz]` of the classes `keep` (pressure on the cut faces, shear of the no-slip traction faces) summed in every step from the face fluxes the step evaluates anyway
    /// and recorded in the history of [`LazySolver3::run_monitored`]; `faces` / `tfaces` are those given to `set_wall_faces` / `set_traction_faces` (classes `n..2n` are the cut copies of `0..n`, `n = keep.len()`).
    pub fn set_force_monitor(&mut self, faces: &[crate::solver::gpu::WallFace3], tfaces: &[crate::solver::gpu::TractionFace3], keep: &[bool]) -> Result<()> {
        self.compiled = None;
        let ctx = &self.ctx;
        let n = faces.len().max(1);
        let sel = |f: &crate::solver::gpu::WallFace3| f64::from(u8::from(f.cut && keep[f.class]));
        let padded = |g: &dyn Fn(&crate::solver::gpu::WallFace3) -> f64| -> Vec<f64> {
            let mut v: Vec<f64> = faces.iter().map(g).collect();
            v.resize(n, 0.0);
            v
        };
        let mut idx_a: Vec<u32> = faces.iter().map(|f| f.a as u32).collect();
        let mut idx_b: Vec<u32> = faces.iter().map(|f| f.b.unwrap_or(f.a) as u32).collect();
        idx_a.resize(n, 0);
        idx_b.resize(n, 0);
        let mut fam: [Option<MonitorFam3>; 3] = [None, None, None];
        for (dir, slot) in fam.iter_mut().enumerate() {
            let list: Vec<&crate::solver::gpu::TractionFace3> = tfaces.iter().filter(|f| f.dir == dir && f.class >= keep.len() && keep[f.class - keep.len()]).collect();
            if list.is_empty() {
                continue;
            }
            let m = list.len();
            let w: Vec<f64> = list.iter().map(|f| -f.sigma * f.area).collect();
            *slot = Some(MonitorFam3 {
                idx: Array::from_slice_on(ctx, &list.iter().map(|f| f.q as u32).collect::<Vec<_>>(), [m])?,
                wm: up(ctx, &list.iter().zip(&w).map(|(f, w)| w * f.cx).collect::<Vec<_>>(), [m])?,
                w: up(ctx, &w, [m])?,
            });
        }
        self.monitor = Some(MonitorGeo3 {
            ia: Array::from_slice_on(ctx, &idx_a, [n])?,
            ib: Array::from_slice_on(ctx, &idx_b, [n])?,
            k: up(ctx, &padded(&|f| if f.b.is_some() { f.k } else { 0.0 }), [n])?,
            wx: up(ctx, &padded(&|f| sel(f) * f.cx), [n])?,
            wz: up(ctx, &padded(&|f| sel(f) * f.cz), [n])?,
            wm: up(ctx, &padded(&|f| sel(f) * f.cm), [n])?,
            fam,
        });
        Ok(())
    }

    /// The force monitor of the state whose primitive pressure is `pressure` and whose viscous face fluxes are `fv` (`None` without a monitor): `[Fx, Fz, Mz]`.
    fn force_monitor3(&self, pressure: &A, fv: Option<&[Vec4; 3]>) -> Option<A> {
        let m = self.monitor.as_ref()?;
        let (pa, pb) = (pressure.take(&m.ia), pressure.take(&m.ib));
        let d = &pa + &m.k * (&pa - &pb) - c(self.cfg.freestream[4]);
        let (mut x, mut z, mut mm) = (vec![&d * &m.wx], vec![&d * &m.wz], vec![&d * &m.wm]);
        if let Some(fv) = fv {
            for (dir, f) in m.fam.iter().enumerate() {
                let Some(f) = f else { continue };
                let (fx, fz) = (fv[dir][0].take(&f.idx), fv[dir][2].take(&f.idx));
                x.push(&fx * &f.w);
                mm.push(&fz * &f.wm);
                z.push(&fz * &f.w);
            }
        }
        let sum = |v: Vec<A>| luma::concat_slice(0, &v).sum().reshape([1]);
        Some(luma::concat_slice(0, &[sum(x), sum(z), sum(mm)]))
    }
    /// The smallest density and pressure of the state, `[rho_min, p_min]` over every cell (the solid ones hold the free stream), reduced on the device: two numbers are
    /// downloaded, the state is not. The health check of the CFL controller ([`bowshock_cfd::solver::gpu::GpuSolver3::state_extrema`]).
    pub fn state_extrema(&self) -> Result<[f64; 2]> {
        let s = self.state.as_ref().ok_or_else(no_state)?;
        let w = cons_to_prim3(unpack3(s));
        let v = to_f64(&luma::concat_slice(0, &[w[0].min().reshape([1]), w[4].min().reshape([1])]))?;
        Ok([v[0], v[1]])
    }

    /// Pressure forces of the wall faces by class, `[Fx, Fz, Mz]` as the CPU `wall_forces`, reduced on the device to `2 n_classes` triples (all faces, then the faces flagged `cut`);
    /// the wall pressure of a face is `p_a + k (p_a - p_b)`. No state download.
    pub fn wall_forces(&self, p_inf: f64) -> Result<Vec<[f64; 3]>> {
        let fg = self.forces.as_ref().ok_or_else(|| luma::LumaError::Unsupported("wall faces are not set".into()))?;
        let s = self.state.as_ref().ok_or_else(no_state)?;
        let u = unpack3(s);
        let pall = cons_to_prim3(u)[4].clone();
        let (pa, pb) = (pall.take(&fg.ia), pall.take(&fg.ib));
        let pw = &pa + &fg.k * (&pa - &pb);
        let d = pw - c(p_inf);
        let comps = [&d * &fg.cx, &d * &fg.cz, &d * &fg.cm];
        let mut sums: Vec<A> = Vec::new();
        for m in fg.class.iter().chain(&fg.cut_class) {
            for comp in &comps {
                sums.push(comp.sum_where(m).reshape([1]));
            }
        }
        if sums.is_empty() {
            return Ok(Vec::new());
        }
        let flat = to_f64(&luma::concat_slice(0, &sums))?;
        Ok(flat.chunks(3).map(|t| [t[0], t[1], t[2]]).collect())
    }
}
