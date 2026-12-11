//! Rest state, wall classes and the wedge of 2D cases on every domain.

use super::*;

/// Tangent ogive (fineness 3), 6 d cylinder, 1 d boattail of 5 degrees: nose, one tube and one cone, a base smaller than the body.
pub fn boattailed() -> BaseBody {
    BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 6.0).with_boattail(1.0, 5f64.to_radians())
}

/// A plain 10 degree cone-cylinder (the ANF body).
pub fn cone_cylinder() -> BaseBody {
    Case3::anf_body()
}

/// Whole grid (base-wake grid, level 0 in `j`/`i`) at `nk = 8` where the case has an azimuth.
pub fn small(mut c: Case3) -> Case3 {
    c.grid.nk = 8;
    c
}

pub fn max_change(a: &Solver3, b: &[[f64; 5]]) -> f64 {
    a.u.iter().zip(b).map(|(x, y)| (0..5).map(|q| (x[q] - y[q]).abs()).fold(0.0, f64::max)).fold(0.0, f64::max)
}

/// A gas at rest stays at rest to round-off on every topology (walls, axis runs, dead cells, symmetry planes, zero-area faces): the geometry closes and the
/// ghosts are consistent.
pub fn rest_state_is_a_fixed_point(case: Case3, what: &str) {
    let mut s = case.build_solver().unwrap_or_else(|e| panic!("{what}: {e}"));
    s.cfg.freestream = freestream3(0.0, 0.0);
    let q = bowshock_cfd::solver::three_d::gas::prim_to_cons3(&s.cfg.freestream);
    s.u.iter_mut().for_each(|u| *u = q);
    let before = s.u.clone();
    for _ in 0..3 {
        s.step();
    }
    let change = max_change(&s, &before);
    let res = s.density_residual();
    println!("{what}: {} x {} x {}  max |dU| {change:.2e}  density residual {res:.2e}", s.grid.ni, s.grid.nj, s.grid.nk);
    assert!(change < 1e-12 && res < 1e-12, "{what}: the rest state moved by {change:e} (residual {res:e})");
}

#[test]
fn a_gas_at_rest_stays_at_rest_on_every_domain() {
    rest_state_is_a_fixed_point(Case3::wedge(0.5, boattailed(), 0), "wedge on the base grid");
    rest_state_is_a_fixed_point(small(Case3::base_half(0.5, 0.0, boattailed(), None, Tier::Euler, 0)), "half domain on the base grid");
    let mut sector = Case3::tiny_anf(0.5, 0.0);
    sector.grid.domain = Domain3::Sector;
    sector.grid.nk = 5;
    rest_state_is_a_fixed_point(sector, "N = 4 sector on the sting grid");
    let mut three = Case3::tiny_anf(0.5, 0.0);
    three.grid.fins.as_mut().unwrap().count = 3;
    three.grid.domain = Domain3::Sector;
    three.grid.nk = 5;
    rest_state_is_a_fixed_point(three, "N = 3 sector (odd) on the sting grid");
    let mut inplane = Case3::tiny_anf(0.5, 0.0);
    inplane.grid.domain = Domain3::Half { phase: FinPhase::InPlane };
    rest_state_is_a_fixed_point(inplane, "N = 4 half domain, fins in the pitch plane");
}

/// The wall classes partition a closed surface: a uniform pressure above the free stream's gives no net axial force, whatever the topology, and the base and the
/// nose are found by part and direction.
#[test]
fn wall_classes_partition_the_closed_body() {
    for (case, what) in [(Case3::wedge(0.5, boattailed(), 0), "wedge"), (small(Case3::base_half(0.5, 0.0, boattailed(), None, Tier::Euler, 0)), "half domain")]
    {
        let s = case.build_solver().unwrap();
        let g = &s.grid;
        let p_inf = case.freestream()[4];
        let uniform = bowshock_cfd::solver::three_d::gas::prim_to_cons3(&[1.0, 0.0, 0.0, 0.0, 2.0 * p_inf]);
        let u = vec![uniform; g.ni * g.nj * g.nk];
        let w = wall_forces(g, &u, p_inf, f64::INFINITY);
        let classes: Vec<Wall> = w.by.iter().map(|c| c.0).collect();
        println!("{what}: classes {classes:?}");
        assert!(classes.contains(&Wall::Body(0)) && classes.contains(&Wall::Body(1)) && classes.contains(&Wall::Body(2)) && classes.contains(&Wall::Base));
        let fx: f64 = w.by.iter().map(|(_, a)| a[0]).sum();
        let scale: f64 = w.by.iter().map(|(_, a)| a[0].abs()).fold(0.0, f64::max);
        assert!(fx.abs() < 1e-12 * scale, "{what}: net axial force {fx:e} of a uniform pressure (largest class {scale:e})");
        // the base faces the wake: a pressure above the free stream's pushes the body forward (negative axial force)
        assert!(w.get(Wall::Base)[0] < 0.0 && w.get(Wall::Body(0))[0] > 0.0, "{what}: signs of the base and nose forces");
    }
}

/// ANF body with its fins on the base-wake grid: a sector of `n` fins (`nk` cells) or the half domain, fins flush with the base.
pub fn finned_base_case(n: u32, half: Option<FinPhase>, nk: usize) -> Case3 {
    let mut f = tiny_fins(n);
    f.profile = bowshock_cfd::FinProfile::DoubleWedge;
    let mut c = match half {
        None => Case3::sector(0.5, cone_cylinder(), f, Tier::Euler, 0),
        Some(phase) => {
            let mut c = Case3::base_half(0.5, 0.0, cone_cylinder(), Some(f), Tier::Euler, 0);
            c.grid.domain = Domain3::Half { phase };
            c
        }
    };
    c.grid.nk = nk;
    c
}

#[test]
fn a_gas_at_rest_stays_at_rest_with_fins_on_the_base_grid() {
    rest_state_is_a_fixed_point(finned_base_case(4, None, 5), "N = 4 sector on the base grid");
    rest_state_is_a_fixed_point(finned_base_case(3, None, 5), "N = 3 sector (odd) on the base grid");
    rest_state_is_a_fixed_point(finned_base_case(4, Some(FinPhase::InPlane), 8), "N = 4 half domain on the base grid, fins in the pitch plane");
    rest_state_is_a_fixed_point(finned_base_case(4, Some(FinPhase::Between), 8), "N = 4 half domain on the base grid, fins between");
}

/// Fins flush with the base: the walls of body, base and fins are one closed surface (a uniform overpressure gives no net force), the fin classes are found by
/// part and face direction, and the trailing-edge face of a fin pushes the body forward like the base does.
#[test]
fn the_walls_of_flush_fins_on_the_base_grid_close_and_are_classed() {
    for (case, what) in [(finned_base_case(4, None, 5), "sector"), (finned_base_case(4, Some(FinPhase::Between), 8), "half domain")] {
        let s = case.build_solver().unwrap();
        let g = &s.grid;
        let p_inf = case.freestream()[4];
        let uniform = bowshock_cfd::solver::three_d::gas::prim_to_cons3(&[1.0, 0.0, 0.0, 0.0, 2.0 * p_inf]);
        let u = vec![uniform; g.ni * g.nj * g.nk];
        let w = wall_forces(g, &u, p_inf, f64::INFINITY);
        let classes: Vec<Wall> = w.by.iter().map(|c| c.0).collect();
        println!("{what}: classes {classes:?}");
        for want in [Wall::Body(0), Wall::Body(1), Wall::Base, Wall::FinSide, Wall::FinLe, Wall::FinTe, Wall::FinTip] {
            assert!(classes.contains(&want), "{what}: no {want:?} among {classes:?}");
        }
        let fx: f64 = w.by.iter().map(|(_, a)| a[0]).sum();
        let scale: f64 = w.by.iter().map(|(_, a)| a[0].abs()).fold(0.0, f64::max);
        assert!(fx.abs() < 1e-12 * scale, "{what}: net axial force {fx:e} of a uniform pressure (largest class {scale:e})");
        assert!(w.get(Wall::FinLe)[0] > 0.0 && w.get(Wall::FinTe)[0] < 0.0 && w.get(Wall::Base)[0] < 0.0, "{what}: signs of the edge and base forces");
    }
}

/// Pressure drag parts of a converged run of `case` (cold start): the parts and the iterations.
pub fn converged(case: &Case3) -> (DragParts, usize, String) {
    let mut s = case.build_solver().expect("grid");
    let r = run3_on(case, &mut s, false);
    let p = drag_parts(case, &s.grid, &s.u, s.cfg.freestream[4]);
    (p, r.iterations, format!("{}", r.stop_reason))
}

/// G-W2: the wedge angle does not matter (the nodes are area-preserving, `polygon_scale`): against the 2 degree default, 1, 6 and 12 degrees within 0.3 %.
#[test]
#[ignore = "validation: CPU, minutes"]
fn the_wedge_angle_does_not_matter() {
    let mut failed = Vec::new();
    for mach in [0.9, 2.0] {
        let total = |deg: f64| {
            let mut c = Case3::wedge(mach, boattailed(), 0);
            c.grid.domain = Domain3::Wedge { dtheta: deg.to_radians() };
            let (p, it, why) = converged(&c);
            println!("M {mach}: {deg} deg: total CD {:.5} ({it} it, {why})", p.total);
            p.total
        };
        let base = total(2.0);
        for deg in [1.0, 6.0, 12.0] {
            let t = total(deg);
            println!("M {mach}: {deg} deg against 2 deg: {:+.3} %", 100.0 * (t / base - 1.0));
            if (t / base - 1.0).abs() >= 3e-3 {
                failed.push(format!("M {mach}: {deg} deg {t} vs 2 deg {base}"));
            }
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// The wall-resolved wedge of a 2D case (`Case3::wedge_of`) and the wedge built directly (`Case3::wedge` with the coarse tier of the same flow) are one case: the same grids, viscous parameters and numerics,
/// so the frozen 2D table is reproduced by either form (G-V3 / G-V4 in `wedge_gates.rs`).
#[test]
fn the_wedge_of_a_2d_rans_case_is_the_wedge_built_with_the_tier() {
    use bowshock_cfd::engine::axisymmetric::case::Case;
    use bowshock_cfd::engine::meshing::Wake;
    let body = BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 6.0);
    for (mach, level) in [(0.5, 0u32), (2.3, 0), (0.9, 1)] {
        let (re_c, sutherland, mach_max) = (6.989e5, 0.368, 3.0);
        let mut case2 = Case::viscous(mach, body.clone(), level, Wake::Base, re_c, sutherland, mach_max);
        case2.numerics.drag_rel_tol = Some(2e-3);
        let via2d = Case3::wedge_of(&case2, level);
        let flow = WallFlow { re_c, mach_max, ks_body: 0.0, ks_fin: 0.0, sutherland };
        let direct = Case3::wedge(mach, body.clone(), level).with_tier(Tier::Coarse(flow)).with_drag_tolerance(2e-3);
        assert_eq!(format!("{:?}", via2d.grid.base), format!("{:?}", direct.grid.base), "M {mach} level {level}: base grid");
        assert_eq!(format!("{:?}", via2d.grid.sting), format!("{:?}", direct.grid.sting), "M {mach} level {level}: sting grid");
        assert_eq!(
            via2d.viscous.map(|v| (v.re_c, v.sutherland, v.turbulence)),
            direct.viscous.map(|v| (v.re_c, v.sutherland, v.turbulence)),
            "M {mach}: viscous"
        );
        assert_eq!(via2d.numerics, direct.numerics, "M {mach} level {level}: numerics");
        assert_eq!(via2d.grid.domain, direct.grid.domain);
    }
    // the Euler wedge of a 2D case (`Numerics::auto`) is `Case3::wedge`
    for (mach, level) in [(0.5, 0u32), (0.9, 0), (2.3, 1)] {
        let case2 = Case::new(mach, body.clone(), level, Wake::Base, bowshock_cfd::engine::numerics::Numerics::auto(mach, level, Wake::Base));
        let via2d = Case3::wedge_of(&case2, level);
        let direct = Case3::wedge(mach, body.clone(), level);
        assert_eq!(format!("{:?}", via2d.grid.base), format!("{:?}", direct.grid.base), "Euler M {mach} level {level}: base grid");
        assert_eq!(format!("{:?}", via2d.grid.sting), format!("{:?}", direct.grid.sting), "Euler M {mach} level {level}: sting grid");
        assert_eq!(via2d.numerics, direct.numerics, "Euler M {mach} level {level}: numerics");
    }
}
