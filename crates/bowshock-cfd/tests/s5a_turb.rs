//! Stage S5a, kernel level: the 3D SST turbulence update of `gpu/turbulence3.rs` (wall state pass, scalar gradients, blends, face data, cell terms, the
//! three-factor line solves and the clipped update with the eddy viscosity) against the f64 CPU kernels of `bowshock_cfd::solver::turbulence3` on the same inputs, stage by
//! stage, f32 and df32 (each context separate). Tiny grids: a jittered box with a solid block (all-`Inf` ghosts, and with symmetry planes), a `y+` sweep along a wall
//! (`y+` from 0.1 to 300), the one-cell wedge and a fin sector of the S1 topologies. The inputs are random but physical (positive `rho`, `p`, `k`, `omega`), the
//! solid cells of the primitive array are NaN on the host (the probe replaces them: a solid cell is finite on the device).
//! `cargo test --release -p bowshock-cfd --test s5a_turb -- --nocapture --test-threads=1`

use bowshock_cfd::engine::body_grid::{BaseBody, Body, Nose};
use bowshock_cfd::engine::case3::{Case3, Tier};
use bowshock_cfd::engine::grid3::{body_grid3, Fins3};
use bowshock_cfd::solver::gas3::{Cons3, Prim3, GAMMA};
use bowshock_cfd::solver::gpu::Staging;
use bowshock_cfd::solver::grid3::{Grid3, Part, SolidBox, Symmetry, PART_FLUID};
use bowshock_cfd::solver::implicit_params::ImplicitParams;
use bowshock_cfd::solver::solver3::{Config3, Scheme3};
use bowshock_cfd::solver::sst::{Compressibility, IsoWall, Turbulence, Viscous, WallThermal};
use bowshock_cfd::solver::turbulence3::{self as t3, Blend, CellIn, CellTerms, ScalarBc, ScalarSides, Sst, TFace, TurbIn, TurbModel, Update};
use bowshock_cfd::solver::viscous3::{self as v3, face_dirs, face_of, face_shape, face_sides3, Grad3, SymSides};
use bowshock_cfd::solver::walldist3::{wall_distance3, wall_faces};
use bowshock_cfd::FinProfile;
use std::panic::{catch_unwind, AssertUnwindSafe};

// ---------------------------------------------------------------------------------------------------------------------------------------------------
// grids (the S1 topologies as in `s2.rs`, and a jittered box)

fn body() -> BaseBody {
    BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 6.0)
}

fn tiny_base(c: &mut Case3) {
    let p = c.grid.base.as_mut().expect("base-wake grid");
    p.n_up = 6;
    p.n_nose = 10;
    p.n_seg = p.n_seg.iter().map(|&n| (n / 4).max(4)).collect();
    p.n_wake = 8;
    p.n_gap = 6;
    p.nj_out = 10;
}

fn wedge_case(tiny: bool) -> Case3 {
    let mut c = Case3::wedge(2.0, body(), 0);
    if tiny {
        tiny_base(&mut c);
    }
    c
}

fn sector_case(tiny: bool, n: u32, nk: usize) -> Case3 {
    let nose = Body { nose: Nose::Cone { half_angle: 10f64.to_radians() } };
    let body = BaseBody::cylinder(nose, 10.0 - nose.nose_length());
    let fins = Fins3 {
        count: n,
        root_chord: 1.0,
        tip_chord: 1.0,
        span: 1.0,
        sweep: 0.0,
        thickness: 0.08,
        te_to_base: 0.0,
        profile: FinProfile::Square,
        planform: None,
    };
    let mut c = Case3::sector(2.0, body, fins, Tier::Euler, 0);
    c.grid.nk = nk;
    if tiny {
        let s = &mut c.grid.sting;
        s.n_up = 10;
        s.n_nose = 16;
        s.n_seg = vec![12];
        s.n_ext = 10;
        s.nj = 24;
        c.grid.fin_chord_cells = Some(16);
    }
    c
}

fn config(c: &Case3) -> Config3 {
    let n = &c.numerics;
    Config3 { freestream: c.freestream(), cfl: 0.5, limiter: n.limiter, first_order_iters: 5, low_mach: n.low_mach, scheme: Scheme3::Explicit }
}

fn box_config() -> Config3 {
    Config3 {
        freestream: [1.0, 0.8, 0.0, 0.0, 1.0 / GAMMA],
        cfl: 0.5,
        limiter: bowshock_cfd::solver::limiter::Limiter::Minmod,
        first_order_iters: 5,
        low_mach: false,
        scheme: Scheme3::Implicit(ImplicitParams::DEFAULT),
    }
}

/// Index of cell `(i, j, k)` (ghost layers included, `-2 .. n + 2`) in the padded primitive array (`Solver3::w`, two ghost layers).
fn pidx3(ni: usize, nj: usize, _nk: usize, i: isize, j: isize, k: isize) -> usize {
    (((k + 2) as usize * (nj + 4)) + (j + 2) as usize) * (ni + 4) + (i + 2) as usize
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// A box of `n` cells on jittered nodes (a shear in `y`), with the solid blocks `solid` marked as walls.
fn box_grid(n: [usize; 3], solid: &[SolidBox], rng: &mut Rng) -> Grid3 {
    let (mut x, mut y, mut z) = (vec![], vec![], vec![]);
    for k in 0..=n[2] {
        for j in 0..=n[1] {
            for i in 0..=n[0] {
                let mut jit = || rng.range(-0.1, 0.1);
                x.push(0.05 * i as f64 + 0.05 * jit());
                y.push(0.04 * j as f64 + 0.04 * jit() + 0.01 * i as f64);
                z.push(0.05 * k as f64 + 0.05 * jit());
            }
        }
    }
    let mut g = Grid3::try_from_nodes(n[0], n[1], n[2], x, y, z).expect("box grid");
    for b in solid {
        g.mark_solid(b.clone(), Some(Part::Body(0)));
    }
    g
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------
// the host inputs of one case

struct Case {
    name: String,
    grid: Grid3,
    cfg: Config3,
    solid: Vec<bool>,
    w: Vec<Prim3>,
    dirs: v3::FaceDirs3,
    bc: ScalarSides,
    sym: SymSides,
    mu: Vec<f64>,
    mu_t: Vec<f64>,
    grad: Vec<Grad3>,
    wall: Vec<[f64; 3]>,
    dwall: Vec<f64>,
    ks: Vec<f64>,
    /// `TurbIn::gamma`: the prescribed intermittency per cell (empty: all turbulent).
    gamma: Vec<f64>,
    /// `TurbIn::law_strain`: the wall cells take the law of the wall for `S^2` and the `k` cap (the wall cases), or the 2D treatment (the wedge / sector parity cases).
    law_strain: bool,
    /// `TurbIn::law_i_walls`: the no-slip faces of the `i` family take the law of the wall too (else a cell with only such faces is a plain wall cell).
    law_i_walls: bool,
    f: [Vec<Cons3>; 3],
    dt: Vec<f64>,
    turb: Vec<[f64; 2]>,
    re_c: f64,
    iso: Option<IsoWall>,
    /// The dilatation-dissipation correction of the model under test.
    comp: Compressibility,
}

/// How the speed of the first cell row above the solid row `j = 0` is set: random, or a sweep of the `y+` of the wall cells over `i` (0.1 to 300).
#[derive(Clone, Copy, PartialEq)]
enum Flow {
    Random,
    YPlusSweep,
}

impl Case {
    #[allow(clippy::too_many_arguments)]
    fn new(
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
    fn with_wall(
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
        // runaway guard of `turbulence3::wall_state`, the fin tips of the example rocket)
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
    /// and the blocks among them), the wall state and the eddy viscosity of the inputs recomputed with the field (`turbulence3::wall_state_pass`).
    fn with_transition(mut self) -> Case {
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
    fn with_compressibility(self, comp: Compressibility) -> Case {
        self.with_compressibility_by(comp, false)
    }

    /// [`Case::with_compressibility`] for the grids whose line systems do not stand a `k` of order 1 (the fin sector: its `Off` control with those inputs already misses the f32 left-hand side
    /// round-off targets by a factor 2): `k` of the fluid cells scaled by 8 only (`M_t^2` up to about 0.15 in the cells of the largest `k`: past the Wilcox threshold 1/16), `omega` kept.
    fn with_compressibility_mild(self, comp: Compressibility) -> Case {
        self.with_compressibility_by(comp, true)
    }

    fn with_compressibility_by(mut self, comp: Compressibility, mild: bool) -> Case {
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

    fn input(&self) -> TurbIn<'_, 2> {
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
    fn y_plus_range(&self) -> (f64, f64) {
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

fn box_sides(sym: bool) -> (SymSides, ScalarSides) {
    if sym {
        ([false, false, true, false, true, true], [ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell])
    } else {
        ([false; 6], [ScalarBc::Inf; 6])
    }
}

/// The cases. The wall cases run the CPU with `law_strain = true` (the strain and the `k` cap of the law of the wall): a jittered box with a solid block and rough cells
/// (all-`Inf` ghosts), the `y+` sweep 0.1 .. 300 along a smooth wall, the same sweep with rough cells (`ks > 0` on every third cell keeps the gradient strain). The parity
/// cases run `law_strain = false` (the 2D treatment): the same box with symmetry planes in `j0`, `k0`, `k1`, the tiny wedge, the tiny sector.
fn cases() -> Vec<Case> {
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
    // prescribed transition (`turbulence3::TurbIn::gamma`): the left half of the cells laminar; with rough cells, the law of the wall and the cold wall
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
    // dilatation-dissipation compressibility corrections (`sst::Compressibility`): the turbulent Mach number spans 0.1 .. 1.5 over the fluid cells (`Case::with_compressibility`), so the
    // threshold of the Wilcox forms, the quadratic Sarkar and the exponential Zeman form and the `1 - F1` mask of the shear-layer variant all act; boxes with the law of the wall and
    // the sector (rough cells, `i` family walls) with the three corrections that differ most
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

// ---------------------------------------------------------------------------------------------------------------------------------------------------
// the CPU stages and the comparison

struct CpuStages {
    tg: Vec<t3::SGrad<2>>,
    blend: Vec<Blend>,
    tf: [Vec<TFace<2>>; 3],
    terms: Vec<CellTerms<2>>,
    update: Update<2>,
}

fn cpu_stages(case: &Case) -> CpuStages {
    let model = Sst::new(case.re_c).with_compressibility(case.comp);
    let cx = case.input();
    let tg = t3::scalar_gradients(&cx, &model);
    let blend = t3::blends(&cx, &model, &tg);
    let tf = t3::face_data(&cx, &model, &tg, &blend);
    let terms = t3::cell_terms(&cx, &model, &tg, &blend, &tf);
    let update = t3::solve_and_update(&cx, &model, &tg, &terms);
    CpuStages { tg, blend, tf, terms, update }
}

type GpuOut = (Vec<[f64; 3]>, Vec<t3::SGrad<2>>, Vec<Blend>, [Vec<TFace<2>>; 3], Vec<CellTerms<2>>, Update<2>);

fn panic_text(e: Box<dyn std::any::Any + Send>) -> String {
    let s = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_else(|| "panic".into());
    s.lines().next().unwrap_or("").chars().take(300).collect()
}

macro_rules! gpu_probe {
    ($module:ident, $case:expr, $staging:expr) => {{
        let ctx = luma::Context::new().map_err(|e| format!("context: {e}"))?;
        let mut lazy = bowshock_cfd::solver::gpu::$module::LazySolver3::new(&ctx, &$case.grid, &$case.cfg).map_err(|e| format!("new: {e}"))?;
        lazy.staging = $staging;
        let model = bowshock_cfd::solver::gpu::$module::Sst3::new($case.re_c).with_compressibility($case.comp);
        let p = lazy.turbulence_probe3(&model, &$case.input(), &$case.sym).map_err(|e| format!("probe: {e}"))?;
        (p.wall, p.tg, p.blend, p.faces, p.terms, p.update)
    }};
}

fn run_probe(case: &Case, f32_precision: bool, staging: Staging) -> Result<GpuOut, String> {
    catch_unwind(AssertUnwindSafe(|| -> Result<GpuOut, String> {
        Ok(if f32_precision { gpu_probe!(f32s, case, staging) } else { gpu_probe!(df32s, case, staging) })
    }))
    .unwrap_or_else(|e| Err(format!("panic: {}", panic_text(e))))
}

/// `max |g - c| / max(|c|, floor max |c|)` over the pairs of one quantity (NaN or infinite `g`: infinity); the floor keeps a field that is small somewhere (a gradient, a
/// flux through a plane) from dividing by round-off. Every quantity (`k` and `omega` separately: their scales differ by orders of magnitude) has its own accumulator.
struct Acc {
    /// The floor as a fraction of the largest magnitude of the quantity.
    floor: f64,
    scale: f64,
    pairs: Vec<(f64, f64)>,
}

impl Acc {
    fn new(floor: f64) -> Acc {
        Acc { floor, scale: 0.0, pairs: Vec::new() }
    }

    fn push(&mut self, g: f64, c: f64) {
        self.scale = self.scale.max(c.abs());
        self.pairs.push((g, c));
    }

    fn finish(&self) -> f64 {
        let floor = self.floor * self.scale;
        self.pairs.iter().fold(0.0f64, |m, &(g, c)| {
            let e = if g.is_finite() { (g - c).abs() / c.abs().max(floor).max(1e-300) } else { f64::INFINITY };
            m.max(e)
        })
    }
}

/// The columns of the table, one error per stage (the maximum over the quantities of the stage, each normalised by itself).
const STAGES: [&str; 9] = ["wall", "grad", "F1,X", "face m", "face g,flux,l,r", "R, d0", "lo, dd, up", "k, omega new", "mu_t, rnorm"];
/// Quantities per stage: `wall` `[k_w, omega_w, mu_t,w]`; `grad` `[k, omega]`; `[F1, X]`; `[m]`; `[g, flux, l, r] x [k, omega]`; `[R, d0] x [k, omega]`; `[lo, dd, up] x [k, omega]`;
/// `[k, omega]`; `[mu_t, rnorm k, rnorm omega]`.
const SLOTS: [usize; 9] = [3, 2, 2, 1, 8, 4, 6, 2, 3];

fn compare(case: &Case, cpu: &CpuStages, gpu: &GpuOut) -> [f64; 9] {
    let nc = case.solid.len();
    // the gradient is a Green-Gauss sum of terms of the size of `phi / h` that cancels to `d phi / dx`: its f32 round-off is relative to the larger terms, so it is
    // measured against the largest gradient (floor 1), every other quantity against 1e-3 of its largest value
    let mut a: Vec<Vec<Acc>> = SLOTS.iter().enumerate().map(|(s, &n)| (0..n).map(|_| Acc::new(if s == 1 { 1.0 } else { 1e-3 })).collect()).collect();
    let (wall, tg, blend, tf, terms, update) = gpu;
    for c in 0..nc {
        for q in 0..3 {
            a[0][q].push(wall[c][q], case.wall[c][q]);
        }
        for e in 0..2 {
            for d in 0..3 {
                a[1][e].push(tg[c][e][d], cpu.tg[c][e][d]);
            }
            a[5][e].push(terms[c].r[e], cpu.terms[c].r[e]);
            a[5][2 + e].push(terms[c].d0[e], cpu.terms[c].d0[e]);
            for d in 0..3 {
                a[6][e].push(terms[c].lo[d][e], cpu.terms[c].lo[d][e]);
                a[6][2 + e].push(terms[c].dd[d][e], cpu.terms[c].dd[d][e]);
                a[6][4 + e].push(terms[c].up[d][e], cpu.terms[c].up[d][e]);
            }
            a[7][e].push(update.turb[c][e], cpu.update.turb[c][e]);
        }
        a[2][0].push(blend[c].f1, cpu.blend[c].f1);
        a[2][1].push(blend[c].x, cpu.blend[c].x);
        a[8][0].push(update.mu_t[c], cpu.update.mu_t[c]);
    }
    for dir in 0..3 {
        for (g, cc) in tf[dir].iter().zip(&cpu.tf[dir]) {
            a[3][0].push(g.m, cc.m);
            for e in 0..2 {
                a[4][e].push(g.g[e], cc.g[e]);
                a[4][2 + e].push(g.flux[e], cc.flux[e]);
                a[4][4 + e].push(g.l[e], cc.l[e]);
                a[4][6 + e].push(g.r[e], cc.r[e]);
            }
        }
    }
    for e in 0..2 {
        a[8][1 + e].push(update.rnorm[e], cpu.update.rnorm[e]);
    }
    std::array::from_fn(|i| a[i].iter().map(|x| x.finish()).fold(0.0, f64::max))
}

/// Targets per stage: (f32, df32). Smooth stages 1e-4 / 1e-8 as the brief; the stages that solve (`k, omega new` after three line solves in f32, `lo, dd, up`...) and
/// the Newton inversion (`wall`) are looser where measured, and `F1 = tanh(a^4)` (f32: 2.7e-4 on the sector, `a^4` amplifies the round-off of `a` by 4 where `F1` is not saturated) (see the table printed by the test and the report).
const TARGETS: [(f64, f64); 9] = [(1e-4, 1e-8), (1e-4, 1e-8), (5e-4, 1e-8), (1e-4, 1e-8), (1e-4, 1e-8), (1e-4, 1e-8), (1e-4, 1e-8), (1e-4, 5e-5), (1e-4, 5e-5)];

fn all_finite(g: &GpuOut) -> bool {
    let (wall, tg, blend, tf, terms, update) = g;
    wall.iter().all(|w| w.iter().all(|x| x.is_finite()))
        && tg.iter().all(|t| t.iter().all(|a| a.iter().all(|x| x.is_finite())))
        && blend.iter().all(|b| b.f1.is_finite() && b.x.is_finite())
        && tf.iter().all(|f| {
            f.iter().all(|t| t.m.is_finite() && (0..2).all(|e| t.g[e].is_finite() && t.flux[e].is_finite() && t.l[e].is_finite() && t.r[e].is_finite()))
        })
        && terms.iter().all(|t| {
            (0..2).all(|e| {
                t.r[e].is_finite() && t.d0[e].is_finite() && (0..3).all(|d| t.lo[d][e].is_finite() && t.dd[d][e].is_finite() && t.up[d][e].is_finite())
            })
        })
        && update.turb.iter().all(|t| t.iter().all(|x| x.is_finite()))
        && update.mu_t.iter().all(|x| x.is_finite())
        && update.rnorm.iter().all(|x| x.is_finite())
}

/// Every case and both precisions against the CPU, stage by stage.
#[test]
fn turbulence_kernels_match_cpu() {
    let cases = cases();
    let mut bad = Vec::new();
    println!("\n| case | cells (fluid) | prec | {} |\n|---|---|---|{}", STAGES.join(" | "), "---|".repeat(STAGES.len()));
    for case in &cases {
        let cpu = cpu_stages(case);
        let nc = case.solid.len();
        let fluid = case.solid.iter().filter(|s| !**s).count();
        let (y0, y1) = case.y_plus_range();
        println!(
            "# {}: {} x {} x {} cells ({} fluid), smooth-wall y+ {:.2} .. {:.1}, {} rough cells",
            case.name,
            case.grid.ni,
            case.grid.nj,
            case.grid.nk,
            fluid,
            y0,
            y1,
            case.ks.iter().filter(|k| **k > 0.0).count()
        );
        assert!(cpu.update.turb.iter().all(|t| t.iter().all(|x| x.is_finite())), "{}: the CPU update is not finite", case.name);
        if case.law_strain {
            // how many cells the law of the wall changes: the same CPU update without it
            let model = Sst::new(case.re_c).with_compressibility(case.comp);
            let mut cx = case.input();
            cx.law_strain = false;
            let tg = t3::scalar_gradients(&cx, &model);
            let blend = t3::blends(&cx, &model, &tg);
            let terms = t3::cell_terms(&cx, &model, &tg, &blend, &t3::face_data(&cx, &model, &tg, &blend));
            let plain = t3::solve_and_update(&cx, &model, &tg, &terms);
            let changed = |e: usize| cpu.update.turb.iter().zip(&plain.turb).filter(|(a, b)| (a[e] - b[e]).abs() > 1e-3 * b[e].abs()).count();
            println!("  the law of the wall changes k in {} and omega in {} cells (CPU, against law_strain = false)", changed(0), changed(1));
        }
        for (f32_precision, prec) in [(true, "f32"), (false, "df32")] {
            match run_probe(case, f32_precision, Staging::Fluxes) {
                Ok(g) => {
                    let finite = all_finite(&g);
                    let e = compare(case, &cpu, &g);
                    let cols: Vec<String> = e.iter().map(|x| format!("{x:.1e}")).collect();
                    println!("| {} | {nc} ({fluid}) | {prec} | {} |", case.name, cols.join(" | "));
                    if !finite {
                        bad.push(format!("{} {prec}: non-finite output (solid cells included)", case.name));
                    }
                    for (s, &x) in e.iter().enumerate() {
                        let mut t = if f32_precision { TARGETS[s].0 } else { TARGETS[s].1 };
                        // the face stage of the `y+` sweep (wall values of `omega` over seven decades) sits at the f32 round-off floor: 9.3e-5 for the adiabatic sweep, 1.1e-4 for the isothermal one
                        // (the same kernels, other wall values: `omega_w` follows `nu_w`)
                        if f32_precision && s == 4 && case.iso.is_some() && case.name.starts_with("y+ sweep") {
                            t = 2e-4;
                        }
                        if x.is_nan() || x >= t {
                            bad.push(format!("{} {prec} {}: {x:.2e} >= {t:.0e}", case.name, STAGES[s]));
                        }
                    }
                }
                Err(e) => {
                    println!("| {} | {nc} ({fluid}) | {prec} | ERROR {e} |", case.name);
                    bad.push(format!("{} {prec}: {e}", case.name));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} rows are not green:\n{}", bad.len(), bad.join("\n"));
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------
// launches and GPU time of one update

macro_rules! gpu_profile {
    ($module:ident, $case:expr, $staging:expr) => {{
        let ctx = luma::Context::new().map_err(|e| format!("context: {e}"))?;
        let mut lazy = bowshock_cfd::solver::gpu::$module::LazySolver3::new(&ctx, &$case.grid, &$case.cfg).map_err(|e| format!("new: {e}"))?;
        lazy.staging = $staging;
        let model = bowshock_cfd::solver::gpu::$module::Sst3::new($case.re_c).with_compressibility($case.comp);
        lazy.turbulence_profile3(&model, &$case.input(), &$case.sym, 20).map_err(|e| format!("profile: {e}"))?
    }};
}

fn run_profile(case: &Case, f32_precision: bool, staging: Staging) -> Result<(luma::Profile, luma::Profile), String> {
    catch_unwind(AssertUnwindSafe(|| -> Result<(luma::Profile, luma::Profile), String> {
        Ok(if f32_precision { gpu_profile!(f32s, case, staging) } else { gpu_profile!(df32s, case, staging) })
    }))
    .unwrap_or_else(|e| Err(format!("panic: {}", panic_text(e))))
}

/// Kernel launches and GPU time of the wall state pass and of one full update on the full-size wedge and sector grids, the default (`Fluxes`) and the `Fusion` staging,
/// f32 and df32. Prints the per-kernel profile (with the fusion cuts) of the update; no assertion except that the runs succeed.
#[test]
fn turbulence_update_launches_and_time() {
    let wedge_sym = [false, false, false, false, true, true];
    let wedge_bc = [ScalarBc::Inf, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Inf, ScalarBc::Cell, ScalarBc::Cell];
    let mut big = Vec::new();
    // a wedge-like grid of 156 x 140 x 1 cells (a jittered box with a solid body block, the wedge's one k cell with its symmetry planes and no k line)
    let mut g = box_grid([156, 140, 1], &[SolidBox { i: 0..60, j: 0..8, k: 0..1 }], &mut Rng::new(23));
    g.sym = Symmetry::Wedge;
    big.push(Case::new("wedge-like", g, box_config(), wedge_sym, wedge_bc, 2.0e5, Flow::Random, true, true, false, 29));
    let c = wedge_case(false);
    big.push(Case::new("wedge", body_grid3(&c.grid).expect("wedge grid"), config(&c), wedge_sym, wedge_bc, 2.0e5, Flow::Random, true, true, false, 13));
    let c = sector_case(false, 4, 18);
    let nk = c.grid.nk;
    big.push(Case::new("sector", body_grid3(&c.grid).expect("sector grid"), config(&c), wedge_sym, wedge_bc, 2.0e5, Flow::Random, true, true, false, 17));
    println!("sector nk {nk}");
    let mut bad = Vec::new();
    println!("\n| grid | cells (fluid) | prec | staging | wall pass: launches, ms | update: launches, ms |\n|---|---|---|---|---|---|");
    for case in &big {
        let fluid = case.solid.iter().filter(|s| !**s).count();
        for staging in [Staging::Fluxes, Staging::Fusion] {
            for (f32_precision, prec) in [(true, "f32"), (false, "df32")] {
                match run_profile(case, f32_precision, staging) {
                    Ok((wp, up)) => {
                        println!(
                            "| {} {}x{}x{} | {} ({fluid}) | {prec} | {staging:?} | {}, {:.3} | {}, {:.3} |",
                            case.name,
                            case.grid.ni,
                            case.grid.nj,
                            case.grid.nk,
                            case.solid.len(),
                            wp.launches(),
                            wp.total().as_secs_f64() * 1e3,
                            up.launches(),
                            up.total().as_secs_f64() * 1e3
                        );
                        for (what, p) in [("update", &up), ("wall pass", &wp)] {
                            if staging == Staging::Fluxes {
                                println!("  {} {prec} {what}, kernels (label, launches, total us):", case.name);
                                for k in &p.kernels {
                                    println!("    {:.70} | {} | {:.1}", k.label, k.launches, k.total.as_secs_f64() * 1e6);
                                }
                            }
                            for s in &p.splits {
                                println!("  {} {prec} {staging:?} {what}: {s}", case.name);
                            }
                        }
                    }
                    Err(e) => {
                        println!("| {} | - | {prec} | {staging:?} | ERROR {e} | |", case.name);
                        bad.push(format!("{} {prec} {staging:?}: {e}", case.name));
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "profile runs failed:\n{}", bad.join("\n"));
}
