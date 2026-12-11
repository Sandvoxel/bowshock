use super::*;
use crate::solver::axisymmetric::gas::freestream;

const BLOCK: Block = Block { i_end: 12, j_end: 8, j_sting: 0 };

fn jet() -> Nozzle {
    let p = 1.0 / crate::solver::axisymmetric::gas::GAMMA;
    let c = sound_speed(&[0.5, 0.0, 0.0, p]);
    Nozzle { j_end: 4, state: [0.5, 2.5 * c, 0.0, p], turb: [1e-4, 50.0] }
}

fn config() -> Config {
    Config {
        cfl: 0.5,
        limiter: Limiter::VanAlbada,
        freestream: freestream(2.0),
        bc: [Bc::Freestream, Bc::Extrapolate, Bc::SlipWall, Bc::Freestream],
        first_order_iters: 0,
    }
}

#[test]
fn nozzle_jet_flux_is_the_jet_flux() {
    let (ni, nj) = (24, 16);
    let mut s = Solver::new(tests::curved_grid(ni, nj), config());
    s.set_block(Some(BLOCK));
    s.set_nozzle(Some(jet()));
    s.eval_residual(false);
    let n = jet();
    for j in 0..BLOCK.j_end {
        let f = &s.grid.iface[j * (ni + 1) + BLOCK.i_end];
        let mass = s.fi[j * (ni + 1) + BLOCK.i_end][0];
        if j < n.j_end {
            let want = n.state[0] * (n.state[1] * f.nx + n.state[2] * f.nr);
            assert!((mass - want).abs() <= 1e-12 * want.abs(), "jet row {j}: {mass} vs {want}");
        } else {
            assert!(mass.abs() < 1e-12, "wall row {j}: {mass}");
        }
    }
}

#[test]
#[should_panic(expected = "nozzle needs Scheme::Explicit or Scheme::Implicit")]
fn nozzle_rejects_multigrid() {
    let mut s = Solver::new(tests::curved_grid(24, 16), config());
    s.set_block(Some(BLOCK));
    s.set_nozzle(Some(jet()));
    s.set_scheme(Scheme::Multigrid(MgParams::DEFAULT));
}

#[test]
fn nozzle_faces_are_not_walls_for_the_wall_distance() {
    let (ni, nj) = (24, 16);
    let mut s = Solver::new(tests::curved_grid(ni, nj), config());
    s.set_block(Some(BLOCK));
    s.set_nozzle(Some(jet()));
    s.set_viscous(Some(Viscous { re_c: 1e5, sutherland: 0.38, turbulence: Turbulence::Sst, wall_i_start: 0, roughness: 0.0 }));
    let g = &s.grid;
    let dist = |p: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        let (ex, er) = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * ex + (p.1 - a.1) * er) / (ex * ex + er * er)).clamp(0.0, 1.0);
        (p.0 - (a.0 + t * ex)).hypot(p.1 - (a.1 + t * er))
    };
    let c = BLOCK.i_end;
    let p = (g.xc[c], g.rc[c]);
    let mut want = f64::INFINITY;
    for j in 4..BLOCK.j_end {
        want = want.min(dist(p, g.node(BLOCK.i_end, j), g.node(BLOCK.i_end, j + 1)));
    }
    for i in 0..BLOCK.i_end {
        want = want.min(dist(p, g.node(i, BLOCK.j_end), g.node(i + 1, BLOCK.j_end)));
    }
    let to_jet = dist(p, g.node(BLOCK.i_end, 0), g.node(BLOCK.i_end, 1));
    let got = s.dwall[c];
    assert!((got - want).abs() <= 1e-12 * want, "dwall {got} vs brute force {want}");
    assert!(got > to_jet, "dwall {got} must exceed the distance {to_jet} to the jet face");
}
