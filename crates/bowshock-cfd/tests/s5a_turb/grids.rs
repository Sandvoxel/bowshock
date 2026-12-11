//! Tiny grids of the S1 topologies (wedge, sector) and a jittered box.

use super::*;

pub fn body() -> BaseBody {
    BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 6.0)
}

pub fn tiny_base(c: &mut Case3) {
    let p = c.grid.base.as_mut().expect("base-wake grid");
    p.n_up = 6;
    p.n_nose = 10;
    p.n_seg = p.n_seg.iter().map(|&n| (n / 4).max(4)).collect();
    p.n_wake = 8;
    p.n_gap = 6;
    p.nj_out = 10;
}

pub fn wedge_case(tiny: bool) -> Case3 {
    let mut c = Case3::wedge(2.0, body(), 0);
    if tiny {
        tiny_base(&mut c);
    }
    c
}

pub fn sector_case(tiny: bool, n: u32, nk: usize) -> Case3 {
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

pub fn config(c: &Case3) -> Config3 {
    let n = &c.numerics;
    Config3 { freestream: c.freestream(), cfl: 0.5, limiter: n.limiter, first_order_iters: 5, low_mach: n.low_mach, scheme: Scheme3::Explicit }
}

pub fn box_config() -> Config3 {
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
pub fn pidx3(ni: usize, nj: usize, _nk: usize, i: isize, j: isize, k: isize) -> usize {
    (((k + 2) as usize * (nj + 4)) + (j + 2) as usize) * (ni + 4) + (i + 2) as usize
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn next(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// A box of `n` cells on jittered nodes (a shear in `y`), with the solid blocks `solid` marked as walls.
pub fn box_grid(n: [usize; 3], solid: &[SolidBox], rng: &mut Rng) -> Grid3 {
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
