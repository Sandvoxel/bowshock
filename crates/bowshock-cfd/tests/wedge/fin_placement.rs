//! Fins across tubes, boattails, steps and free-form outlines.

use super::*;

/// The Arcas of NASA TN D-4013 in nose diameters: a tangent ogive of 4.71 d, a tube of 12.68 d and a boattail of 0.80 d down to 0.65 d (12.2 degrees).
pub fn arcas_like() -> BaseBody {
    let nose = Body { nose: Nose::TangentOgive { fineness: 10.6 / 2.25 } };
    BaseBody::cylinder(nose, 28.54 / 2.25).with_boattail(1.81 / 2.25, f64::atan((0.5 - 0.5 * 1.47 / 2.25) / (1.81 / 2.25)))
}

/// The Arcas fins (root chord 1.5 d, tip 0.96 d, span 0.93 d, sweep 0.54 d, double wedge), `te_to_base` ahead of the base: 0 = flush, their root straddles the
/// tube and the boattail.
pub fn arcas_fins(n: u32, te_to_base: f64) -> Fins3 {
    Fins3 {
        count: n,
        root_chord: 3.38 / 2.25,
        tip_chord: 2.165 / 2.25,
        span: 2.103 / 2.25,
        sweep: 1.215 / 2.25,
        thickness: 0.123 / 2.25,
        te_to_base,
        profile: bowshock_cfd::FinProfile::DoubleWedge,
        planform: None,
    }
}

/// Fins whose root follows a conical segment and spans several (the Arcas fins flush with the base, root over the tube and the boattail), as a sector and a half domain on the base-wake and sting grids:
/// the grid builds, a gas at rest stays at rest, a uniform overpressure closes, tube and boattail are separate parts, the fin tip stands on one cylinder `r_tip = 0.5 + span`, and the tip faces are there.
#[test]
fn fins_straddling_a_tube_and_a_boattail_build_close_and_are_classed() {
    let mut sector = Case3::sector(0.5, arcas_like(), arcas_fins(4, 0.0), Tier::Euler, 0);
    sector.grid.nk = 5;
    let mut half = Case3::base_half(0.5, 0.0, arcas_like(), Some(arcas_fins(4, 0.0)), Tier::Euler, 0);
    half.grid.domain = Domain3::Half { phase: FinPhase::Between };
    // 8 cells of 22.5 degrees over the half domain fold a cell beside these 0.93 d fins (also on the tube alone, with the unmoved fin): 12 are enough
    half.grid.nk = 12;
    let mut sting = Case3::new(0.5, 0.0, arcas_like().with_sting(0.1), Some(arcas_fins(4, 0.0)), 0);
    sting.grid.domain = Domain3::Sector;
    sting.grid.nk = 5;
    let r_tip = 0.5 + 2.103 / 2.25;
    // the nodes of a line sit at 1 + d^2/12 of their radius (d the cell angle): 0.15 % at 9 degrees, 1 % at the 15 degree cells of the half domain
    for (case, what, tol) in [(sector, "sector, base grid", 5e-3), (half, "half domain, base grid", 1.5e-2), (sting, "sector, sting grid", 5e-3)] {
        rest_state_is_a_fixed_point(case.clone(), what);
        let s = case.build_solver().unwrap_or_else(|e| panic!("{what}: {e}"));
        let g = &s.grid;
        let p_inf = case.freestream()[4];
        let uniform = bowshock_cfd::solver::three_d::gas::prim_to_cons3(&[1.0, 0.0, 0.0, 0.0, 2.0 * p_inf]);
        let u = vec![uniform; g.ni * g.nj * g.nk];
        let w = wall_forces(g, &u, p_inf, f64::INFINITY);
        let classes: Vec<Wall> = w.by.iter().map(|c| c.0).collect();
        for want in [Wall::Body(0), Wall::Body(1), Wall::Body(2), Wall::FinSide, Wall::FinLe, Wall::FinTip] {
            assert!(classes.contains(&want), "{what}: no {want:?} among {classes:?}");
        }
        let fx: f64 = w.by.iter().filter(|(c, _)| *c != Wall::Sting).map(|(_, a)| a[0]).sum();
        let scale: f64 = w.by.iter().map(|(_, a)| a[0].abs()).fold(0.0, f64::max);
        // the sting grid's body is open at the base (the sting goes on): only the base-wake grids are closed surfaces
        if what.contains("base grid") {
            assert!(fx.abs() < 1e-11 * scale, "{what}: net axial force {fx:e} of a uniform pressure (largest class {scale:e})");
        }
        assert!(w.get(Wall::Body(2))[0] < 0.0, "{what}: the boattail pushes the body forward");
        // the tip faces lie on the cylinder r_tip (the polygon of the nodes sits at 1 + d^2/12 of the nominal radius)
        let tips: Vec<f64> = wall_samples(g, &u).iter().filter(|w| w.class == Wall::FinTip).map(|w| w.face.c[1].hypot(w.face.c[2])).collect();
        assert!(!tips.is_empty(), "{what}: no tip faces");
        let (lo, hi) = (tips.iter().cloned().fold(f64::INFINITY, f64::min), tips.iter().cloned().fold(0.0, f64::max));
        assert!((lo / r_tip - 1.0).abs() < tol && (hi / r_tip - 1.0).abs() < tol, "{what}: tip faces at r = {lo} .. {hi}, not {r_tip}");
        println!("{what}: {} x {} x {}, tip r {lo:.4} .. {hi:.4} (nominal {r_tip:.4})", g.ni, g.nj, g.nk);
    }
}

/// A fin on the boattail only (root chord inside the 0.8 d cone) and a fin on a flare-free cone-cylinder behind the boattail start: the root follows the cone, the
/// tip stays on its cylinder (`r_tip` above the largest root radius, the leading-edge radius here), the fin's span fraction rows sit between the surface and the tip.
#[test]
fn a_fin_on_a_conical_segment_has_its_tip_on_one_cylinder() {
    let mut f = arcas_fins(4, 0.1);
    f.root_chord = 0.5;
    f.tip_chord = 0.3;
    f.sweep = 0.1;
    let mut case = Case3::sector(0.5, arcas_like(), f.clone(), Tier::Euler, 0);
    case.grid.nk = 5;
    rest_state_is_a_fixed_point(case.clone(), "fin on the boattail only");
    let s = case.build_solver().expect("grid");
    let g = &s.grid;
    let u = vec![bowshock_cfd::solver::three_d::gas::prim_to_cons3(&[1.0, 0.0, 0.0, 0.0, 2.0 * case.freestream()[4]]); g.ni * g.nj * g.nk];
    let p_inf = case.freestream()[4];
    let w = wall_forces(g, &u, p_inf, f64::INFINITY);
    let fx: f64 = w.by.iter().map(|(_, a)| a[0]).sum();
    assert!(fx.abs() < 1e-11 * w.by.iter().map(|(_, a)| a[0].abs()).fold(0.0, f64::max), "net axial force {fx:e}");
    // the largest root radius is the one under the leading edge: the body radius at x_te_root - chord
    let body = arcas_like();
    let r_ref = body.r(body.x_base() - 0.1 - 0.5);
    let tips: Vec<f64> = wall_samples(g, &u).iter().filter(|w| w.class == Wall::FinTip).map(|w| w.face.c[1].hypot(w.face.c[2])).collect();
    assert!(!tips.is_empty());
    for r in &tips {
        assert!((r / (r_ref + f.span) - 1.0).abs() < 5e-3, "tip at r = {r}, nominal {}", r_ref + f.span);
    }
}

/// What the mesher cannot do is refused with the reason: a fin whose root starts on the nose, and a fin on a steep boattail or flare (its exposed span changes
/// by more than a factor 3 along the root).
#[test]
fn unsupported_fin_placements_are_rejected_with_the_reason() {
    // root leading edge on the nose: te_to_base so large that the chord starts ahead of the aft body
    let mut c = Case3::sector(0.5, arcas_like(), arcas_fins(4, 15.0), Tier::Euler, 0);
    c.grid.nk = 5;
    let e = c.build_solver().err().expect("a fin on the nose is refused").to_string();
    assert!(e.contains("ahead of the aft body") && e.contains("nose"), "{e}");
    // trailing edge behind the base
    let mut c = Case3::sector(0.5, arcas_like(), arcas_fins(4, -0.1), Tier::Euler, 0);
    c.grid.nk = 5;
    assert!(c.build_solver().is_err(), "a negative te_to_base is invalid");
    // a flare under the fin: its exposed span changes by more than a factor 3 along the root
    let flared = |growth: f64| BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 6.0).with_boattail(1.0, -f64::atan(growth));
    let mut f = arcas_fins(4, 0.0);
    f.span = 0.3;
    let mut c = Case3::sector(0.5, flared(0.85), f.clone(), Tier::Euler, 0);
    c.grid.nk = 5;
    let e = c.build_solver().err().expect("a fin on a steep flare is refused").to_string();
    assert!(e.contains("exposed span of the fin varies"), "{e}");
}

/// The ANF's fins with the outline `pf` (double wedge, thickness 0.04 d, flush with the base).
pub fn anf_fins_with(pf: Planform) -> Fins3 {
    Fins3 { thickness: 0.04, profile: bowshock_cfd::FinProfile::DoubleWedge, ..Case3::anf_fins() }.with_planform(pf)
}

pub fn sector_on(grid: &str, fins: Fins3) -> Case3 {
    let mut c = match grid {
        "base" => Case3::sector(0.5, cone_cylinder(), fins, Tier::Euler, 0),
        _ => {
            let mut c = Case3::new(0.5, 0.0, cone_cylinder(), Some(fins), 0);
            c.grid.domain = Domain3::Sector;
            c
        }
    };
    c.grid.nk = 5;
    c
}

/// A freeform outline that is a trapezoid (a swept, tapered one) reproduces the grid of the trapezoid's four numbers to round-off, on the sting grid and on the
/// base-wake grid.
#[test]
fn a_freeform_outline_that_is_a_trapezoid_reproduces_the_trapezoid_grid() {
    let poly = Planform::from_polygon(&[(0.0, 0.0), (0.3, 1.0), (0.9, 1.0), (1.0, 0.0)]).unwrap();
    for grid in ["base", "sting"] {
        let with = anf_fins_with(poly.clone());
        let mut without = with.clone();
        without.planform = None;
        let (a, b) = (sector_on(grid, with).build_solver().unwrap().grid, sector_on(grid, without).build_solver().unwrap().grid);
        assert_eq!((a.ni, a.nj, a.nk), (b.ni, b.nj, b.nk));
        let worst = [(&a.x, &b.x), (&a.y, &b.y), (&a.z, &b.z)].iter().flat_map(|(p, q)| p.iter().zip(q.iter()).map(|(u, v)| (u - v).abs())).fold(0.0, f64::max);
        println!("{grid} grid: {} x {} x {}, largest node difference {worst:e}", a.ni, a.nj, a.nk);
        assert!(worst < 1e-12, "{grid}: the freeform trapezoid differs from the trapezoid by {worst:e}");
    }
}

/// Outlines beyond the trapezoid: an ellipse (cut at the tip where the chord is 4 % of the root's), a delta and a forward-swept polygon build on both grids, a gas
/// at rest stays at rest, a uniform overpressure closes, and the fin side faces have the area of the outline (3 %: the rows sample the curved tip).
#[test]
fn elliptical_and_freeform_fins_build_close_and_have_the_area_of_their_outline() {
    let outlines = [
        ("ellipse", Planform::ellipse(0.8, 0.9).unwrap()),
        ("delta", Planform::from_polygon(&[(0.0, 0.0), (0.7, 0.9), (0.8, 0.0)]).unwrap()),
        ("forward swept", Planform::from_polygon(&[(0.0, 0.0), (-0.1, 0.9), (0.5, 0.9), (0.8, 0.0)]).unwrap()),
    ];
    for (name, pf) in outlines {
        let fins = anf_fins_with(pf.clone());
        for grid in ["base", "sting"] {
            let case = sector_on(grid, fins.clone());
            let what = format!("{name} on the {grid} grid");
            rest_state_is_a_fixed_point(case.clone(), &what);
            let s = case.build_solver().unwrap_or_else(|e| panic!("{what}: {e}"));
            let g = &s.grid;
            let p_inf = case.freestream()[4];
            let u = vec![bowshock_cfd::solver::three_d::gas::prim_to_cons3(&[1.0, 0.0, 0.0, 0.0, 2.0 * p_inf]); g.ni * g.nj * g.nk];
            let w = wall_forces(g, &u, p_inf, f64::INFINITY);
            if grid == "base" {
                let fx: f64 = w.by.iter().map(|(_, a)| a[0]).sum();
                let scale: f64 = w.by.iter().map(|(_, a)| a[0].abs()).fold(0.0, f64::max);
                assert!(fx.abs() < 1e-11 * scale, "{what}: net axial force {fx:e} (largest class {scale:e})");
            }
            // one side of one fin: the faces of the sector's half fin
            let side: f64 = wall_samples(g, &u).iter().filter(|w| w.class == Wall::FinSide).map(|w| w.face.area).sum();
            let cut = pf.height_with_chord_at_least(bowshock_cfd::engine::three_d::grid::TIP_CHORD_FLOOR * pf.root_chord());
            let rows: Vec<[f64; 3]> = pf.rows().iter().copied().filter(|r| r[0] < cut).chain([[cut, pf.x_le(cut), pf.x_te(cut)]]).collect();
            let expected = Planform::new(rows).unwrap().area();
            println!("{what}: fin side area {side:.5} vs outline {expected:.5} ({:+.2} %)", 100.0 * (side / expected - 1.0));
            assert!((side / expected - 1.0).abs() < 0.03, "{what}: side area {side} vs outline {expected}");
        }
    }
}

/// What the mesher cannot do with an outline is refused with the reason: an overhang past the base of a flush fin, a notched outline, an outline ahead of the
/// aft segments.
#[test]
fn unsupported_outlines_are_rejected_with_the_reason() {
    // swept tip trailing edge behind the root's, flush with the base
    let over = Planform::from_polygon(&[(0.0, 0.0), (0.5, 0.9), (1.4, 0.9), (1.0, 0.0)]).unwrap();
    let e = sector_on("base", anf_fins_with(over)).build_solver().err().expect("an overhanging fin is refused").to_string();
    assert!(e.contains("behind its root trailing edge") && e.contains("flush with the base"), "{e}");
    let notched = Planform::from_polygon(&[(0.0, 0.0), (0.0, 1.0), (0.4, 1.0), (0.4, 0.5), (0.6, 0.5), (0.6, 1.0), (1.0, 1.0), (1.0, 0.0)]);
    assert!(notched.unwrap_err().to_string().contains("chordwise intervals"));
    // a root longer than the aft body leaves the segments ahead
    let mut long = anf_fins_with(Planform::trapezoid(8.0, 6.0, 0.9, 0.5).unwrap());
    long.te_to_base = 5.0;
    let e = sector_on("base", long).build_solver().err().expect("a fin that starts on the nose is refused").to_string();
    assert!(e.contains("ahead of the aft body"), "{e}");
}

/// 8 azimuthal cells of 22.5 degrees over the half domain fold a cell beside the 0.93 d Arcas fins: the mesher refuses with the cause and the smallest `nk` that builds, never with a bare
/// "negative cell volume", and that `nk` builds.
#[test]
fn a_fold_beside_wide_fins_is_refused_naming_the_cause_and_the_nk() {
    let mut c = Case3::base_half(0.5, 0.0, arcas_like(), Some(arcas_fins(4, 0.0)), Tier::Euler, 0);
    c.grid.domain = Domain3::Half { phase: FinPhase::Between };
    c.grid.nk = 8;
    let e = c.build_solver().err().expect("8 cells fold beside these fins").to_string();
    assert!(e.contains("22.5 degrees wide") && e.contains("two sides of the fin") && !e.starts_with("negative"), "{e}");
    let nk: usize =
        e.split("use nk >= ").nth(1).and_then(|t| t.split_whitespace().next()).and_then(|n| n.parse().ok()).unwrap_or_else(|| panic!("no nk in `{e}`"));
    c.grid.nk = nk;
    c.build_solver().unwrap_or_else(|e| panic!("the suggested nk = {nk} does not build: {e}"));
}

/// A diameter step is one cell, a chamfer of `width` and slope `|dr| / width`: bodies with a forward and a backward step (radius changes by 0.15 d) build on the sting and base-wake grids,
/// as a wedge and as a half domain at incidence, at two levels; the step is one cell of the meridian grid and every volume is positive.
#[test]
fn a_diameter_step_is_one_cell_and_the_grids_build_around_it() {
    for (dr, name) in [(0.15, "forward"), (-0.15, "backward")] {
        for level in [0u32, 1] {
            let width = 0.1 / (1usize << level) as f64;
            let body = BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 3.0).with_step(dr, width);
            let body = BaseBody {
                segments: [body.segments, vec![bowshock_cfd::engine::axisymmetric::body_grid::Segment { length: 3.0, slope: 0.0 }]].concat(),
                ..body
            };
            assert!(body.segments[1].is_step() && !body.segments[0].is_step());
            let c = Case3::wedge(2.0, body.clone(), level);
            let base = c.grid.base.as_ref().unwrap();
            assert_eq!(base.n_seg[1], 1, "{name} level {level}: the step is one cell");
            let s = c.build_solver().unwrap_or_else(|e| panic!("{name} level {level}: {e}"));
            let g = &s.grid;
            assert!(g.vol.iter().all(|v| *v >= 0.0), "{name} level {level}: a negative volume");
            assert!(dr.abs() / width >= bowshock_cfd::engine::axisymmetric::body_grid::STEP_SLOPE, "{name} level {level}: not a step");
            // the sting grid builds too
            let c = Case3::new(2.0, 0.0, body.clone(), None, level);
            bowshock_cfd::engine::three_d::grid::body_grid3(&c.grid).unwrap_or_else(|e| panic!("{name} level {level} sting grid: {e}"));
            let mut h = Case3::base_half(2.0, 2f64.to_radians(), body.clone(), None, Tier::Euler, level);
            h.grid.nk = 8;
            h.build_solver().unwrap_or_else(|e| panic!("{name} level {level} half domain: {e}"));
        }
    }
}

/// The facade's steps (`AftSpec::Step`: a chamfer as tall as the step, at most a tenth of a diameter, one cell) build on the base-wake grid behind the nose, between tubes and
/// before a boattail, forward and backward, tiny to tall, with positive volumes.
#[test]
fn the_facades_steps_build_for_every_height_and_place() {
    use bowshock_cfd::{AftSpec, BodySpec, NoseShape, NoseSpec};
    let d = 0.1;
    let nose = NoseSpec { shape: NoseShape::TangentOgive, length: 0.3, diameter: d };
    for aft_diameter in [0.102, 0.11, 0.14, 0.2, 0.06, 0.09, 0.0501] {
        for (place, aft) in [
            ("behind the nose", vec![AftSpec::Step { aft_diameter }, AftSpec::Tube { length: 0.8 }]),
            ("between tubes", vec![AftSpec::Tube { length: 0.4 }, AftSpec::Step { aft_diameter }, AftSpec::Tube { length: 0.6 }]),
            (
                "before a boattail",
                vec![AftSpec::Tube { length: 0.4 }, AftSpec::Step { aft_diameter }, AftSpec::Transition { length: 0.1, aft_diameter: 0.9 * aft_diameter }],
            ),
            ("at the base", vec![AftSpec::Tube { length: 0.8 }, AftSpec::Step { aft_diameter }]),
        ] {
            let spec = BodySpec { nose, aft };
            let (body, _) = spec.to_internal().unwrap_or_else(|e| panic!("{aft_diameter} {place}: {e}"));
            for level in [0u32, 1] {
                let s = Case3::wedge(2.0, body.clone(), level).build_solver().unwrap_or_else(|e| panic!("{aft_diameter} {place} level {level}: {e}"));
                assert!(s.grid.vol.iter().all(|v| *v >= 0.0), "{aft_diameter} {place} level {level}: a negative volume");
            }
        }
    }
}

/// Fins refuse a root across a diameter step, naming it; fins beside the step (on the tube behind it) build.
#[test]
fn fins_across_a_diameter_step_are_refused_and_fins_behind_it_build() {
    let step = |dr: f64| {
        let b = BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 3.0).with_step(dr, 0.1);
        BaseBody { segments: [b.segments, vec![bowshock_cfd::engine::axisymmetric::body_grid::Segment { length: 4.0, slope: 0.0 }]].concat(), ..b }
    };
    let fins = |chord: f64| Fins3 { root_chord: chord, tip_chord: 0.4 * chord, span: 0.8, sweep: 0.3 * chord, thickness: 0.05, ..Case3::anf_fins() };
    // root chord 2 d on the 4 d tube behind the step: builds
    let mut c = Case3::sector(2.0, step(0.15), fins(2.0), Tier::Euler, 0);
    c.grid.nk = 8;
    c.build_solver().expect("fins behind the step build");
    // root chord 5 d starts ahead of the step's end
    let c = Case3::sector(2.0, step(0.15), fins(5.0), Tier::Euler, 0);
    let e = c.build_solver().err().expect("refused").to_string();
    assert!(e.contains("diameter step"), "{e}");
}
