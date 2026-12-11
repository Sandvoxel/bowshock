//! The host inputs of one case and the case list.

use super::*;

pub struct Case {
    pub name: String,
    pub grid: Grid3,
    pub cfg: Config3,
    pub solid: Vec<bool>,
    pub w: Vec<Prim3>,
    pub dirs: v3::FaceDirs3,
    pub bc: ScalarSides,
    pub sym: SymSides,
    pub mu: Vec<f64>,
    pub mu_t: Vec<f64>,
    pub grad: Vec<Grad3>,
    pub wall: Vec<[f64; 3]>,
    pub dwall: Vec<f64>,
    pub ks: Vec<f64>,
    /// `TurbIn::gamma`: the prescribed intermittency per cell (empty: all turbulent).
    pub gamma: Vec<f64>,
    /// `TurbIn::law_strain`: the wall cells take the law of the wall for `S^2` and the `k` cap (the wall cases), or the 2D treatment (the wedge / sector parity cases).
    pub law_strain: bool,
    /// `TurbIn::law_i_walls`: the no-slip faces of the `i` family take the law of the wall too (else a cell with only such faces is a plain wall cell).
    pub law_i_walls: bool,
    pub f: [Vec<Cons3>; 3],
    pub dt: Vec<f64>,
    pub turb: Vec<[f64; 2]>,
    pub re_c: f64,
    pub iso: Option<IsoWall>,
    /// The dilatation-dissipation correction of the model under test.
    pub comp: Compressibility,
}

/// How the speed of the first cell row above the solid row `j = 0` is set: random, or a sweep of the `y+` of the wall cells over `i` (0.1 to 300).
#[derive(Clone, Copy, PartialEq)]
pub enum Flow {
    Random,
    YPlusSweep,
}

impl Case {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        name: &str,
        grid: Grid3,
        cfg: Config3,
        sym: SymSides,
        bc: ScalarSides,
        re_c: f64,
        flow: Flow,
        rough: bool,
        law_strain: bool,
        law_i_walls: bool,
        seed: u64,
    ) -> Case {
        Case::with_wall(name, grid, cfg, sym, bc, re_c, flow, rough, law_strain, law_i_walls, seed, WallThermal::Adiabatic)
    }

    /// [`Case::new`] with the thermal condition of the no-slip walls.
    #[allow(clippy::too_many_arguments)]
    pub fn with_wall(
        name: &str,
        grid: Grid3,
        cfg: Config3,
        sym: SymSides,
        bc: ScalarSides,
        re_c: f64,
        flow: Flow,
        rough: bool,
        law_strain: bool,
        law_i_walls: bool,
        seed: u64,
        thermal: WallThermal,
    ) -> Case {
        let mut rng = Rng::new(seed);
        let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
        let nc = ni * nj * nk;
        let solid: Vec<bool> = grid.part.iter().map(|&p| p != PART_FLUID).collect();
        let visc = Viscous { re_c, sutherland: 0.368, turbulence: Turbulence::Sst, wall_i_start: 0, roughness: 0.0 };
        let iso = thermal.iso(&visc);
        let model = Sst::new(re_c);
        let mut cells: Vec<Prim3> =
            (0..nc).map(|_| [rng.range(0.8, 1.2), rng.range(-0.3, 0.9), rng.range(-0.3, 0.3), rng.range(-0.3, 0.3), rng.range(0.6, 1.1)]).collect();
        let dirs = face_dirs(&grid, &solid, &sym);
        let dwall = wall_distance3(&grid, &solid, &wall_faces(&grid, &solid));
        let mut u_stars: Vec<(usize, f64)> = Vec::new();
        if flow == Flow::YPlusSweep {
            // the first row above the wall row: speed `u* U+(y+)` of the target `y+` (`nu` from the state of the cell, `d` the distance to the wall)
            for i in 0..ni {
                let c = grid.cell(i, 1, 0);
                let yp = 0.1 * (300.0f64 / 0.1).powf(i as f64 / (ni - 1) as f64);
                let nu = t3::wall_props(&cells[c], visc.mu(GAMMA * cells[c][4] / cells[c][0]), iso).1;
                let u_star = yp * nu / dwall[c];
                cells[c][1] = u_star * t3::law_uplus(yp);
                cells[c][2] = 0.0;
                cells[c][3] = 0.0;
                u_stars.push((c, u_star));
            }
        }
        // the padded array: every ghost a copy of the nearest interior cell, solid cells NaN (the probe replaces them on the device)
        let ng = 2isize;
        let mut w = vec![[f64::NAN; 5]; (ni + 4) * (nj + 4) * (nk + 4)];
        for k in -ng..nk as isize + ng {
            for j in -ng..nj as isize + ng {
                for i in -ng..ni as isize + ng {
                    let c = grid.cell(i.clamp(0, ni as isize - 1) as usize, j.clamp(0, nj as isize - 1) as usize, k.clamp(0, nk as isize - 1) as usize);
                    if !solid[c] {
                        w[pidx3(ni, nj, nk, i, j, k)] = cells[c];
                    }
                }
            }
        }
        let (mut grad, mut mu) = (vec![[0.0; 12]; nc], vec![0.0; nc]);
        v3::cell_pass(&visc, &grid, &solid, &w, iso, &mut grad, &mut mu);
        // roughness on two cells of three: `d / ks` of 3.3 (the blend band of the rough law of the wall), 100 and 1000 (a cell far above the roughness: the rough law and the
        // runaway guard of `three_d::turbulence::wall_state`, the fin tips of the example rocket)
        let ks: Vec<f64> = (0..nc)
            .map(|c| match (rough, c % 3) {
                (true, 0) if dwall[c].is_finite() => 0.3 * dwall[c],
                (true, 1) if dwall[c].is_finite() => dwall[c] / if c % 2 == 0 { 100.0 } else { 1000.0 },
                _ => 0.0,
            })
            .collect();
        let mut wall = vec![[0.0; 3]; nc];
        t3::wall_state_pass(&grid, &solid, &dirs, &w, &mu, &dwall, &ks, &[], iso, law_i_walls, &mut wall);
        let mut turb: Vec<[f64; 2]> = (0..nc).map(|_| [10f64.powf(rng.range(-6.0, -2.0)), 10f64.powf(rng.range(0.0, 2.0))]).collect();
        // the wall cells of the sweep carry `k+ = k / u_tau^2` from 0.3 to 40, so that the `k` cap of the law of the wall acts where its weight is not small (`y+ >~ 3`)
        for &(c, u_star) in &u_stars {
            turb[c][0] = rng.range(0.3, 40.0) * u_star * u_star;
        }
        let rho_of = |c: usize| w[pidx3(ni, nj, nk, (c % ni) as isize, ((c / ni) % nj) as isize, (c / (ni * nj)) as isize)][0];
        let mu_t: Vec<f64> = (0..nc)
            .map(|c| {
                if solid[c] {
                    return 0.0;
                }
                let rho = rho_of(c);
                model.eddy_viscosity(&CellIn {
                    rho,
                    nu: mu[c] / rho,
                    d: dwall[c],
                    phi: turb[c],
                    grad: [[0.0; 3]; 2],
                    s2: t3::strain2(&grad[c]),
                    mu_t: 0.0,
                    a2: 1.0,
                })
            })
            .collect();
        // the mass flux of a face: the central `rho u.n` of its two sides (a far-field ghost carries the state of its cell)
        let f = [0, 1, 2].map(|dir| {
            let [n0, n1, n2] = face_shape(&grid, dir);
            let mut v = vec![[0.0; 5]; n0 * n1 * n2];
            let one = |i: usize, j: usize, k: usize, q: usize| match face_sides3(&grid, &solid, &w, iso, dir, i, j, k) {
                Some(s) => {
                    let n = face_of(&grid, dir, i, j, k).1.n;
                    let mf = |w: &Prim3| w[0] * (w[1] * n[0] + w[2] * n[1] + w[3] * n[2]);
                    let st = |sd: &v3::Side3| {
                        if sd.ghost && !s.noslip && !dirs.family(dir)[q].sym {
                            w[pidx3(ni, nj, nk, (sd.cell % ni) as isize, ((sd.cell / ni) % nj) as isize, (sd.cell / (ni * nj)) as isize)]
                        } else {
                            sd.w
                        }
                    };
                    [0.5 * (mf(&st(&s.l)) + mf(&st(&s.r))), 0.0, 0.0, 0.0, 0.0]
                }
                None => [0.0; 5],
            };
            for k in 0..n2 {
                for j in 0..n1 {
                    for i in 0..n0 {
                        let q = (k * n1 + j) * n0 + i;
                        v[q] = one(i, j, k, q);
                    }
                }
            }
            v
        });
        let dt: Vec<f64> = (0..nc).map(|_| rng.range(0.02, 0.2)).collect();
        Case {
            name: name.into(),
            grid,
            cfg,
            solid,
            w,
            dirs,
            bc,
            sym,
            mu,
            mu_t,
            grad,
            wall,
            dwall,
            ks,
            gamma: Vec::new(),
            law_strain,
            law_i_walls,
            f,
            dt,
            turb,
            re_c,
            comp: Compressibility::Off,
            iso,
        }
    }

    /// This case with a prescribed transition: the cells with `x` below the median `x` of the fluid cells are laminar (`gamma = 0`, a station that cuts the wall cells, the rough ones
    /// and the blocks among them), the wall state and the eddy viscosity of the inputs recomputed with the field (`three_d::turbulence::wall_state_pass`).
    pub fn with_transition(mut self) -> Case {
        let mut xs: Vec<f64> = (0..self.solid.len()).filter(|&c| !self.solid[c]).map(|c| self.grid.xc[c][0]).collect();
        xs.sort_by(f64::total_cmp);
        let x_tr = xs[xs.len() / 2];
        self.gamma = (0..self.solid.len()).map(|c| if self.grid.xc[c][0] < x_tr { 0.0 } else { 1.0 }).collect();
        t3::wall_state_pass(
            &self.grid,
            &self.solid,
            &self.dirs,
            &self.w,
            &self.mu,
            &self.dwall,
            &self.ks,
            &self.gamma,
            self.iso,
            self.law_i_walls,
            &mut self.wall,
        );
        for c in 0..self.mu_t.len() {
            self.mu_t[c] *= self.gamma[c];
        }
        self.name = format!("{}, transition", self.name);
        self
    }

    /// This case run with the compressibility correction `comp`: `k` of the fluid cells reset so that the turbulent Mach number `M_t^2 = 2 k / a^2` spans 0.01 .. 2.25 (`M_t`
    /// 0.1 .. 1.5, geometrically over the cell index: below, around and above the Wilcox threshold 0.25) and the eddy viscosity recomputed from it.
    pub fn with_compressibility(self, comp: Compressibility) -> Case {
        self.with_compressibility_by(comp, false)
    }

    /// [`Case::with_compressibility`] for the grids whose line systems do not stand a `k` of order 1 (the fin sector: its `Off` control with those inputs already misses the f32 left-hand side
    /// round-off targets by a factor 2): `k` of the fluid cells scaled by 8 only (`M_t^2` up to about 0.15 in the cells of the largest `k`: past the Wilcox threshold 1/16), `omega` kept.
    pub fn with_compressibility_mild(self, comp: Compressibility) -> Case {
        self.with_compressibility_by(comp, true)
    }

    pub fn with_compressibility_by(mut self, comp: Compressibility, mild: bool) -> Case {
        self.comp = comp;
        let model = Sst::new(self.re_c);
        let nc = self.solid.len();
        let (ni, nj, nk) = (self.grid.ni, self.grid.nj, self.grid.nk);
        for c in 0..nc {
            // the wall cells keep their plain `k`, `omega`: with `k` above the law-of-the-wall value the `k` cap (`Sst::wall_cell`) is active and its `y+`-dependent kink amplifies the round-off of
            // the wall state; the corrections are exercised in every other cell
            if self.solid[c] || self.wall[c][1] > 0.0 {
                continue;
            }
            let w = self.w[pidx3(ni, nj, nk, (c % ni) as isize, ((c / ni) % nj) as isize, (c / (ni * nj)) as isize)];
            let a2 = GAMMA * w[4] / w[0];
            let mt = 0.1 * 15f64.powf(((c * 7919) % nc) as f64 / nc as f64);
            if mild {
                self.turb[c][0] *= 8.0;
            } else {
                self.turb[c][0] = 0.5 * mt * mt * a2;
                // `omega` reset with it so that `mu_t / mu` stays about 2 (the plain cases' level) (a random `omega` of 1 to 100 under `k` of order 1 caps `mu_t` at `1e5 / re_c`: a diffusion-dominated, ill-conditioned
                // line system whose f32 left-hand side amplifies its round-off 10 times in the updated scalars, which says nothing about the corrections)
                self.turb[c][1] = self.turb[c][0] / 2.0 * w[0] / self.mu[c];
            }
            self.mu_t[c] = model.eddy_viscosity(&CellIn {
                rho: w[0],
                nu: self.mu[c] / w[0],
                d: self.dwall[c],
                phi: self.turb[c],
                grad: [[0.0; 3]; 2],
                s2: t3::strain2(&self.grad[c]),
                mu_t: 0.0,
                a2,
            });
        }
        self.name = format!("{}, {comp:?}", self.name);
        self
    }

    pub fn input(&self) -> TurbIn<'_, 2> {
        TurbIn {
            grid: &self.grid,
            solid: &self.solid,
            w: &self.w,
            dirs: &self.dirs,
            bc: &self.bc,
            mu: &self.mu,
            mu_t: &self.mu_t,
            grad: &self.grad,
            wall: &self.wall,
            iso: self.iso,
            ks: &self.ks,
            gamma: &self.gamma,
            law_strain: self.law_strain,
            law_i_walls: self.law_i_walls,
            dwall: &self.dwall,
            fi: &self.f[0],
            fj: &self.f[1],
            fk: &self.f[2],
            dt: &self.dt,
            turb: &self.turb,
        }
    }

    /// `y+` of the wall cells (the CPU law of the wall) : `(min, max)`.
    pub fn y_plus_range(&self) -> (f64, f64) {
        let (ni, nj, nk) = (self.grid.ni, self.grid.nj, self.grid.nk);
        let mut r = (f64::INFINITY, 0.0f64);
        for c in 0..ni * nj * nk {
            if self.wall[c][2] == 0.0 && self.wall[c][0] == 0.0 && self.wall[c][1] == 0.0 {
                continue;
            }
            if self.ks[c] > 0.0 {
                continue;
            }
            let w = &self.w[pidx3(ni, nj, nk, (c % ni) as isize, ((c / ni) % nj) as isize, (c / (ni * nj)) as isize)];
            let nu = t3::wall_props(w, self.mu[c], self.iso).1;
            let speed = (w[1] * w[1] + w[2] * w[2] + w[3] * w[3]).sqrt();
            let yp = self.dwall[c] * t3::u_tau_law(nu, speed, self.dwall[c]) / nu;
            r = (r.0.min(yp), r.1.max(yp));
        }
        r
    }
}

pub fn box_sides(sym: bool) -> (SymSides, ScalarSides) {
    if sym {
        ([false, false, true, false, true, true], [ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell])
    } else {
        ([false; 6], [ScalarBc::Inf; 6])
    }
}

/// The cases. Wall cases run the CPU with `law_strain = true` (strain and `k` cap of the law of the wall): a jittered box with a solid block and rough cells, the `y+` sweep 0.1 .. 300 along a smooth wall and with rough cells.
/// Parity cases run `law_strain = false` (the 2D treatment): the box with symmetry planes in `j0`, `k0`, `k1`, the tiny wedge, the tiny sector.
pub fn cases() -> Vec<Case> {
    let mut v = Vec::new();
    let re_box = 5.0e4;
    let block = [SolidBox { i: 3..5, j: 0..3, k: 2..4 }];
    for (name, sym, law, law_i) in [
        ("box, Inf ghosts, law_strain (plain i walls)", false, true, false),
        ("box, Inf ghosts, law_strain, law_i_walls", false, true, true),
        ("box, symmetry planes", true, false, false),
    ] {
        let (s, bc) = box_sides(sym);
        v.push(Case::new(name, box_grid([8, 7, 6], &block, &mut Rng::new(11)), box_config(), s, bc, re_box, Flow::Random, true, law, law_i, 3));
    }
    // a wall row `j = 0` along 24 columns, 3 cells deep in k: the first cell row is the `y+` sweep (a rectangular box: one wall distance per column)
    let (s, bc) = box_sides(false);
    let n = [24, 5, 3];
    let (mut x, mut y, mut z) = (vec![], vec![], vec![]);
    for k in 0..=n[2] {
        for j in 0..=n[1] {
            for i in 0..=n[0] {
                x.push(0.05 * i as f64);
                y.push(0.0008 * j as f64);
                z.push(0.05 * k as f64);
            }
        }
    }
    for (name, rough) in [("y+ sweep 0.1 .. 300, smooth, law_strain", false), ("y+ sweep 0.1 .. 300, rough cells, law_strain", true)] {
        let mut g = Grid3::try_from_nodes(n[0], n[1], n[2], x.clone(), y.clone(), z.clone()).expect("sweep grid");
        g.mark_solid(SolidBox { i: 0..n[0], j: 0..1, k: 0..n[2] }, Some(Part::Body(0)));
        v.push(Case::new(name, g, box_config(), s, bc, 5.0e4, Flow::YPlusSweep, rough, true, false, 7));
    }
    // prescribed transition (`three_d::turbulence::TurbIn::gamma`): the left half of the cells laminar; with rough cells, the law of the wall and the cold wall
    let (s, bc) = box_sides(false);
    let block = [SolidBox { i: 3..5, j: 0..3, k: 2..4 }];
    v.push(
        Case::new(
            "box, Inf ghosts, law_strain",
            box_grid([8, 7, 6], &block, &mut Rng::new(11)),
            box_config(),
            s,
            bc,
            re_box,
            Flow::Random,
            true,
            true,
            false,
            3,
        )
        .with_transition(),
    );
    v.push(
        Case::with_wall(
            "box, Inf ghosts, law_strain, isothermal wall",
            box_grid([8, 7, 6], &block, &mut Rng::new(11)),
            box_config(),
            s,
            bc,
            re_box,
            Flow::Random,
            true,
            true,
            true,
            3,
            WallThermal::Isothermal(1.2),
        )
        .with_transition(),
    );
    for rough in [false, true] {
        let mut g = Grid3::try_from_nodes(n[0], n[1], n[2], x.clone(), y.clone(), z.clone()).expect("sweep grid");
        g.mark_solid(SolidBox { i: 0..n[0], j: 0..1, k: 0..n[2] }, Some(Part::Body(0)));
        let name = if rough { "y+ sweep 0.1 .. 300, rough cells, law_strain" } else { "y+ sweep 0.1 .. 300, smooth, law_strain" };
        v.push(Case::new(name, g, box_config(), s, bc, 5.0e4, Flow::YPlusSweep, rough, true, false, 7).with_transition());
    }
    let wedge_sym = [false, false, false, false, true, true];
    let wedge_bc = [ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell];
    let c = wedge_case(true);
    v.push(Case::new("wedge (tiny)", body_grid3(&c.grid).expect("wedge grid"), config(&c), wedge_sym, wedge_bc, 2.0e5, Flow::Random, true, false, false, 13));
    let c = sector_case(true, 4, 6);
    v.push(Case::new(
        "sector N 4 (tiny)",
        body_grid3(&c.grid).expect("sector grid"),
        config(&c),
        wedge_sym,
        wedge_bc,
        2.0e5,
        Flow::Random,
        true,
        false,
        false,
        17,
    ));
    // isothermal walls (`T_w = 1.2`; the noisy states have `T` of 0.7 to 1.9, so cells hotter than `2 T_w` have a ghost temperature below zero in a few cells): the ghost of the viscous
    // kernels, the wall viscosity of the face, the law of the wall at the wall temperature (`wall_props`: `rho_w`, `nu_w`) in the wall state, the strain and the `k` pin
    let cold = WallThermal::Isothermal(1.2);
    let block = [SolidBox { i: 3..5, j: 0..3, k: 2..4 }];
    let (s, bc) = box_sides(false);
    for (name, law_i) in [("box, Inf ghosts, law_strain, isothermal wall", false), ("box, Inf ghosts, law_strain, law_i_walls, isothermal wall", true)] {
        v.push(Case::with_wall(name, box_grid([8, 7, 6], &block, &mut Rng::new(11)), box_config(), s, bc, re_box, Flow::Random, true, true, law_i, 3, cold));
    }
    for (name, rough) in
        [("y+ sweep 0.1 .. 300, smooth, law_strain, isothermal wall", false), ("y+ sweep 0.1 .. 300, rough cells, law_strain, isothermal wall", true)]
    {
        let mut g = Grid3::try_from_nodes(n[0], n[1], n[2], x.clone(), y.clone(), z.clone()).expect("sweep grid");
        g.mark_solid(SolidBox { i: 0..n[0], j: 0..1, k: 0..n[2] }, Some(Part::Body(0)));
        v.push(Case::with_wall(name, g, box_config(), s, bc, 5.0e4, Flow::YPlusSweep, rough, true, false, 7, cold));
    }
    let c = sector_case(true, 4, 6);
    v.push(Case::with_wall(
        "sector N 4 (tiny), isothermal wall",
        body_grid3(&c.grid).expect("sector grid"),
        config(&c),
        wedge_sym,
        wedge_bc,
        2.0e5,
        Flow::Random,
        true,
        false,
        false,
        17,
        cold,
    ));
    // dilatation-dissipation compressibility corrections (`sst::Compressibility`): the turbulent Mach number spans 0.1 .. 1.5 over the fluid cells (`Case::with_compressibility`), so the Wilcox, Sarkar, Zeman forms and the `1 - F1` mask all act;
    // boxes with the law of the wall and the sector (rough cells, `i` family walls) with the three corrections that differ most
    let block = [SolidBox { i: 3..5, j: 0..3, k: 2..4 }];
    let (s, bc) = box_sides(false);
    for comp in [Compressibility::Off, Compressibility::Sarkar, Compressibility::Wilcox, Compressibility::Zeman, Compressibility::WilcoxShear] {
        v.push(
            Case::new(
                "box, Inf ghosts, law_strain",
                box_grid([8, 7, 6], &block, &mut Rng::new(11)),
                box_config(),
                s,
                bc,
                re_box,
                Flow::Random,
                true,
                true,
                false,
                3,
            )
            .with_compressibility(comp),
        );
    }
    for comp in [Compressibility::Wilcox, Compressibility::WilcoxShear] {
        let c = sector_case(true, 4, 6);
        v.push(
            Case::new(
                "sector N 4 (tiny)",
                body_grid3(&c.grid).expect("sector grid"),
                config(&c),
                wedge_sym,
                wedge_bc,
                2.0e5,
                Flow::Random,
                true,
                false,
                false,
                17,
            )
            .with_compressibility_mild(comp),
        );
    }
    v
}
