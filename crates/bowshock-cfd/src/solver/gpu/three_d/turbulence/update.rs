impl LazySolver3 {
    /// The scalars on the two sides of every face of `dir` (`TurbIn::side_phi`): the cells, the free-stream values in an `Inf` domain ghost, the wall ghost
    /// `2 phi_w - phi` of a no-slip face, a ghost of kind `Cell` the value of its cell.
    fn phi_sides3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, vg: &VGeo3, model: &M, turb: &[A; N], wall: &[A; 3], dir: usize) -> ([A; N], [A; N]) {
        let (l, r) = vg.cell_sides3(turb, dir);
        let (wl, wr) = vg.cell_sides3(wall, dir);
        let (f, t) = (&vg.dir[dir], &tg.dir[dir]);
        let inf = model.inf();
        let side = |ph: &[A; N], wc: &[A; 3], s: usize| -> [A; N] {
            std::array::from_fn(|e| {
                let v = match model.wall_value(e, wc) {
                    Some(fv) => select(&f.wall[s], c(2.0) * &fv - &ph[e], &ph[e]),
                    None => ph[e].clone(),
                };
                select(&t.inf[s], c(inf[e]), v)
            })
        };
        (side(&l, &wl, 0), side(&r, &wr, 1))
    }

    /// Cell data of a model (`TurbIn::cell_in`) from the scalars `phi` and their gradients.
    fn cell_in3<const N: usize>(&self, dev: &TDev3<N>, phi: &[A; N], grad: &[[A; 3]; N]) -> CellIn3<N> {
        CellIn3 {
            rho: dev.rho.clone(),
            nu: &dev.cell.mu / &dev.rho,
            d: dev.dwall.clone(),
            phi: phi.clone(),
            grad: grad.clone(),
            s2: match &dev.law {
                Some(l) => select(&l.smooth.gt(c(0.5)), &l.s2, strain2_3(&dev.cell.grad)),
                None => strain2_3(&dev.cell.grad),
            },
            mu_t: dev.mu_t.clone(),
            a2: c(GAMMA) * &dev.pres / &dev.rho,
        }
    }

    /// Kernel 1 (`turbulence::scalar_gradients`): the Green-Gauss gradient `(1 / V) sum_faces phi_f S_f`, `phi_f = (phi_c + phi_neighbour) / 2`, of every scalar of every
    /// fluid cell (zero in solid cells).
    pub(crate) fn scalar_gradients3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, vg: &VGeo3, model: &M, dev: &TDev3<N>) -> [[A; 3]; N] {
        let n = [self.ni, self.nj, self.nk];
        let g = &self.geo;
        let mut acc: Vec<Option<A>> = vec![None; 3 * N];
        for dir in 0..3 {
            let (f, fg) = (&vg.dir[dir], &g.f[dir]);
            let (l, r) = self.phi_sides3(tg, vg, model, &dev.turb, &dev.wall, dir);
            let na: Vec3 = std::array::from_fn(|a| &fg.n[a] * &fg.area);
            for e in 0..N {
                let (lo, hi) = (pad_edge3(&dev.turb[e], dir, 1, 0), pad_edge3(&dev.turb[e], dir, 0, 1));
                // the face value seen from the cell below (through its upper face) and from the cell above (through its lower face)
                let from_below = select(&f.fc, c(0.5) * (&lo + &r[e]), c(0.0));
                let from_above = select(&f.fc, c(0.5) * (&hi + &l[e]), c(0.0));
                for a in 0..3 {
                    let term = (&from_below * &na[a]).slice(dir, 1..n[dir] + 1) - (&from_above * &na[a]).slice(dir, 0..n[dir]);
                    let q = 3 * e + a;
                    acc[q] = Some(match acc[q].take() {
                        None => term,
                        Some(x) => x + term,
                    });
                }
            }
        }
        let out: [[A; 3]; N] = std::array::from_fn(|e| std::array::from_fn(|a| select(&tg.fluid, acc[3 * e + a].take().expect("six faces") * &tg.inv_v, c(0.0))));
        self.staged3(out)
    }

    /// Kernel 2 (`turbulence::blends`): `F1` and the cross diffusion `X` of every fluid cell (zero in solid cells).
    pub(crate) fn blends3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, model: &M, dev: &TDev3<N>, grad: &[[A; 3]; N]) -> Blend3 {
        let b = model.blend(&self.cell_in3(dev, &dev.turb, grad));
        let (f1, x) = self.staged3((select(&tg.fluid, &b.f1, c(0.0)), select(&tg.fluid, &b.x, c(0.0))));
        Blend3 { f1, x }
    }

    /// Kernel 3 (`turbulence::face_data`): the scalar face data of every face of the three families (zero where the face carries no flux).
    pub(crate) fn face_data3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, vg: &VGeo3, model: &M, dev: &TDev3<N>, grad: &[[A; 3]; N], blend: &Blend3) -> [TFace3<N>; 3] {
        let g = &self.geo;
        let wall_mut = &dev.wall[2];
        let scal: [A; 3] = [dev.cell.mu.clone(), dev.mu_t.clone(), wall_mut.clone()];
        std::array::from_fn(|dir| {
            let (f, fg, t) = (&vg.dir[dir], &g.f[dir], &tg.dir[dir]);
            let (l, r) = self.phi_sides3(tg, vg, model, &dev.turb, &dev.wall, dir);
            let m = &dev.mass[dir] * &fg.area;
            let (sl, sr) = vg.cell_sides3(&scal, dir);
            let (mu_f, mut_f) = self.face_mu3(vg, dir, &sl, &sr);
            let (f1l, f1r) = vg.cell_sides3(&blend.f1, dir);
            // the gradient of a scalar across a symmetry plane: `R g = g - 2 (g.n) n` on the ghost side
            let reflect = |gr: &[A; 3], mask: &Array<bool>| -> [A; 3] {
                let dn = &gr[0] * &fg.n[0] + &gr[1] * &fg.n[1] + &gr[2] * &fg.n[2];
                std::array::from_fn(|a| select(mask, &gr[a] - c(2.0) * &dn * &fg.n[a], &gr[a]))
            };
            let (mut g_flux, mut g_cond) = (Vec::with_capacity(N), Vec::with_capacity(N));
            for e in 0..N {
                let [s1, s2] = model.sigmas(e);
                let sigma = c(0.5) * (&f1l * c(s1) + (c(1.0) - &f1l) * c(s2) + &f1r * c(s1) + (c(1.0) - &f1r) * c(s2));
                let coef = &mu_f + sigma * &mut_f;
                let (gl, gr) = vg.cell_sides3(&grad[e], dir);
                let (gl, gr) = (reflect(&gl, &t.sym[0]), reflect(&gr, &t.sym[1]));
                let gb: [A; 3] = std::array::from_fn(|a| c(0.5) * (&gl[a] + &gr[a]));
                let corr = (&r[e] - &l[e]) * &f.inv_d - (&gb[0] * &f.e[0] + &gb[1] * &f.e[1] + &gb[2] * &f.e[2]);
                let gn = (&gb[0] + &corr * &f.e[0]) * &fg.n[0] + (&gb[1] + &corr * &f.e[1]) * &fg.n[1] + (&gb[2] + &corr * &f.e[2]) * &fg.n[2];
                g_flux.push(select(&f.flux, &coef * &gn * &fg.area, c(0.0)));
                g_cond.push(select(&f.flux, &coef * &fg.area * &f.inv_d, c(0.0)));
            }
            let zero = |x: &A| select(&f.flux, x, c(0.0));
            let out = TFace3 {
                m: zero(&m),
                g: std::array::from_fn(|e| g_cond[e].clone()),
                flux: std::array::from_fn(|e| g_flux[e].clone()),
                l: std::array::from_fn(|e| zero(&l[e])),
                r: std::array::from_fn(|e| zero(&r[e])),
            };
            let (m, gg, flux, l, r) = self.staged3((out.m, out.g, out.flux, out.l, out.r));
            TFace3 { m, g: gg, flux, l, r }
        })
    }

    /// Kernel 4 (`turbulence::cell_terms`): the residual `R = rho dphi/dt`, `diag0` and the line coefficients of every fluid cell (solid cells: zero and `d0 = 1`).
    pub(crate) fn cell_terms3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, model: &M, dev: &TDev3<N>, grad: &[[A; 3]; N], blend: &Blend3, tf: &[TFace3<N>; 3]) -> CellTerms3<N> {
        let n = [self.ni, self.nj, self.nk];
        let (sources, dest) = model.terms(&self.cell_in3(dev, &dev.turb, grad), blend);
        let mut rate: Vec<Option<A>> = vec![None; N];
        let blank = || -> [[Option<A>; N]; 3] { std::array::from_fn(|_| std::array::from_fn(|_| None)) };
        let (mut lo, mut up, mut dd) = (blank(), blank(), blank());
        for dir in 0..3 {
            let (f, t) = (&tf[dir], &tg.dir[dir]);
            // a neighbour that is a ghost, a solid cell or across a face without flux is not coupled; a ghost that follows its cell adds nothing to the diagonal
            let lower = t.coupled[0].slice(dir, 0..n[dir]);
            let upper = t.coupled[1].slice(dir, 1..n[dir] + 1);
            let lower_id = t.follows[0].slice(dir, 0..n[dir]);
            let upper_id = t.follows[1].slice(dir, 1..n[dir] + 1);
            let a_lo = f.m.slice(dir, 0..n[dir]).maximum(c(0.0));
            let a_up = (-f.m.slice(dir, 1..n[dir] + 1)).maximum(c(0.0));
            for e in 0..N {
                let (g_lo, g_up) = (f.g[e].slice(dir, 0..n[dir]), f.g[e].slice(dir, 1..n[dir] + 1));
                let term = &a_lo * (f.l[e].slice(dir, 0..n[dir]) - &dev.turb[e]) + &a_up * (f.r[e].slice(dir, 1..n[dir] + 1) - &dev.turb[e]) + f.flux[e].slice(dir, 1..n[dir] + 1)
                    - f.flux[e].slice(dir, 0..n[dir]);
                rate[e] = Some(match rate[e].take() {
                    None => term,
                    Some(x) => x + term,
                });
                let (c_lo, c_up) = (&a_lo + &g_lo, &a_up + &g_up);
                lo[dir][e] = Some(select(&lower, -&c_lo, c(0.0)));
                up[dir][e] = Some(select(&upper, -&c_up, c(0.0)));
                dd[dir][e] = Some(select(&lower_id, c(0.0), &c_lo) + select(&upper_id, c(0.0), &c_up));
            }
        }
        let rho_vol = &dev.rho * &tg.vol;
        let solid_to = |x: A, other: f64| select(&tg.fluid, x, c(other));
        let take = |o: &mut [[Option<A>; N]; 3]| -> [[A; N]; 3] { std::array::from_fn(|dir| std::array::from_fn(|e| solid_to(o[dir][e].take().expect("every coefficient is set"), 0.0))) };
        let r: [A; N] = std::array::from_fn(|e| solid_to(rate[e].take().expect("three directions") * &tg.inv_v + &sources[e], 0.0));
        let d0: [A; N] = std::array::from_fn(|e| solid_to(&rho_vol / &dev.dt + &rho_vol * &dest[e], 1.0));
        let (lo, dd, upc) = (take(&mut lo), take(&mut dd), take(&mut up));
        // evaluated in four groups (the residual and `diag0`, then the coefficients of each direction): the residual feeds the line solves and the norm, the coefficients
        // the solves, and a `Df32` cell term is expensive to evaluate twice
        let (r, d0) = self.staged3((r, d0));
        let per_dir: Vec<([A; N], [A; N], [A; N])> = (0..3).map(|d| self.staged3((lo[d].clone(), dd[d].clone(), upc[d].clone()))).collect();
        CellTerms3 {
            r,
            d0,
            lo: std::array::from_fn(|d| per_dir[d].0.clone()),
            dd: std::array::from_fn(|d| per_dir[d].1.clone()),
            up: std::array::from_fn(|d| per_dir[d].2.clone()),
        }
    }

    /// Kernel 5 (`turbulence::solve_and_update`): the three-factor line solves (i, j, k; no k line on a wedge), the clipped update and the new eddy viscosity. Solid rows are the
    /// identity.
    pub(crate) fn solve_and_update3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, model: &M, dev: &TDev3<N>, grad: &[[A; 3]; N], ct: &CellTerms3<N>) -> TUpdate3<N> {
        let fluid = &tg.fluid;
        let mut x: [A; N] = std::array::from_fn(|e| select(fluid, &tg.vol * &ct.r[e], c(0.0)));
        for dir in 0..(if self.skip_k { 2 } else { 3 }) {
            let lo: [A; N] = std::array::from_fn(|e| if dir == 0 { ct.lo[0][e].clone() } else { &ct.lo[dir][e] / &ct.d0[e] });
            let up: [A; N] = std::array::from_fn(|e| if dir == 0 { ct.up[0][e].clone() } else { &ct.up[dir][e] / &ct.d0[e] });
            let d: [A; N] = std::array::from_fn(|e| select(fluid, if dir == 0 { &ct.d0[e] + &ct.dd[0][e] } else { c(1.0) + &ct.dd[dir][e] / &ct.d0[e] }, c(1.0)));
            let (lo, up) = (lo.map(|a| select(fluid, a, c(0.0))), up.map(|a| select(fluid, a, c(0.0))));
            x = tridiag3(dir, &lo, &d, &up, &x);
        }
        let turb: [A; N] = std::array::from_fn(|e| select(fluid, model.clip(e, &dev.turb[e], &(&dev.turb[e] + &x[e])), c(0.0)));
        // the smooth wall cells of a `law_strain` update take the cap of the model (the CPU `wall_cell`)
        let turb: [A; N] = match &dev.law {
            Some(l) => {
                let smooth = l.smooth.gt(c(0.5));
                std::array::from_fn(|e| select(&smooth, model.wall_cell(e, &turb[e], &l.yp, &l.u_tau, &l.nu), &turb[e]))
            }
            None => turb,
        };
        let mu_t = model.eddy_viscosity(&self.cell_in3(dev, &turb, grad));
        // a laminar cell (prescribed transition) has no eddy viscosity, hence no production (`turbulence::solve_and_update`)
        let mu_t = match &dev.gamma {
            Some(g) => mu_t * g,
            None => mu_t,
        };
        let mu_t = select(fluid, mu_t, c(0.0));
        let n_active = c(tg.n_active as f64);
        let rnorm: [A; N] = std::array::from_fn(|e| (select(fluid, &ct.r[e] * &ct.r[e], c(0.0)).sum() / n_active).sqrt());
        TUpdate3 { turb, mu_t, rnorm }
    }

    /// The law of the wall at the smooth wall cells (`wall_law`): `u_tau`, `y+`, `strain_law^2` and the mask, computed on the gathered wall cells and put back on the grid;
    /// `None` without `law_strain` or wall cells.
    pub(crate) fn wall_law3<const N: usize>(&self, tg: &TGeo3, dev: &TDev3<N>) -> Option<WallLaw3> {
        if !dev.law_strain {
            return None;
        }
        let (idx, pos) = (tg.wall_idx.as_ref()?, tg.wall_pos.as_ref()?);
        let at = |a: &A| a.take(idx);
        let (rho, mu, speed, d, w1) = (at(&dev.rho), at(&dev.cell.mu), at(&dev.speed), at(&dev.dwall), at(&dev.wall[1]));
        let nu = match tg.iso {
            None => &mu / &rho,
            Some(i) => c(i.mu_w * i.t_w) / (c(GAMMA) * at(&dev.pres)),
        };
        let u_tau = self.u_tau3(&nu, &speed, &d);
        let yp = &d * &u_tau / &nu;
        let (_, dup) = law3(&yp);
        let strain = &u_tau * &u_tau / &nu * &dup;
        let counted = tg.wall_counted.as_ref()?;
        let smooth = match &dev.ks {
            Some(ks) => w1.gt(c(0.0)) & at(ks).eq(c(0.0)) & counted,
            None => w1.gt(c(0.0)) & counted,
        };
        // a laminar cell of a prescribed transition takes neither the strain of the law nor its cap
        let smooth = match &dev.gamma {
            Some(g) => smooth & at(g).ge(c(0.5)),
            None => smooth,
        };
        let (smooth, s2, yp, u_tau, nu) = self.staged3((select(&smooth, c(1.0), c(0.0)), &strain * &strain, yp, u_tau, nu));
        let full = |a: &A| select(&tg.wall_cell, a.take(pos), c(0.0));
        let (smooth, s2, yp, u_tau, nu) = self.staged3((full(&smooth), full(&s2), full(&yp), full(&u_tau), full(&nu)));
        Some(WallLaw3 { smooth, s2, yp, u_tau, nu })
    }

    /// `dev` with its [`WallLaw3`] filled.
    fn with_law3<const N: usize>(&self, tg: &TGeo3, dev: &TDev3<N>) -> TDev3<N> {
        TDev3 {
            rho: dev.rho.clone(),
            pres: dev.pres.clone(),
            cell: VCell3 { grad: dev.cell.grad.clone(), mu: dev.cell.mu.clone() },
            mu_t: dev.mu_t.clone(),
            wall: dev.wall.clone(),
            dwall: dev.dwall.clone(),
            mass: dev.mass.clone(),
            dt: dev.dt.clone(),
            turb: dev.turb.clone(),
            speed: dev.speed.clone(),
            ks: dev.ks.clone(),
            gamma: dev.gamma.clone(),
            law_strain: dev.law_strain,
            law: self.wall_law3(tg, dev),
        }
    }

    /// One turbulence update from explicit device inputs (`turbulence::update`): the law of the wall at the smooth wall cells, gradients, blends, face data, cell terms,
    /// solves and update.
    pub(crate) fn turbulence_update3<M: TurbModel3<N>, const N: usize>(&self, tg: &TGeo3, vg: &VGeo3, model: &M, dev: &TDev3<N>) -> TUpdate3<N> {
        let dev = &self.with_law3(tg, dev);
        let grad = self.scalar_gradients3(tg, vg, model, dev);
        let blend = self.blends3(tg, model, dev, &grad);
        let tf = self.face_data3(tg, vg, model, dev, &grad, &blend);
        let ct = self.cell_terms3(tg, model, dev, &grad, &blend, &tf);
        self.solve_and_update3(tg, model, dev, &grad, &ct)
    }

    // -----------------------------------------------------------------------------------------------------------------
    // host probe
}
