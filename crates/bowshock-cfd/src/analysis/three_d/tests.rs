use super::point::unphysical_cell;
use super::runner::{Cpu3, Runner3};
use super::start::Start;
use super::{take_facade_timings, Kind};
use crate::analysis::legacy_lift::lift_quality;
use crate::analysis::{Analysis, Backend, Condition, Engine, Quality, Resolution};
use crate::engine::meshing::Wake;
use crate::engine::three_d::case::{Case3, Tier, WallFlow};
use crate::engine::three_d::warm::Rescale;
use crate::spec::{AftSpec, BodySpec, NoseShape, NoseSpec};

/// The state guard flags the vacuum cell of the Rabia Coarse Mach 2.3 run (p 1e-5 of the free stream, Mach 900) and a non-positive state, and not the low-pressure expansions of a
/// converged run (the Yuska trailing edges: p 0.06, rho 0.04 of the free stream at Mach 3; even a cell at a thousandth in a slow flow).
#[test]
fn the_state_guard_flags_a_vacuum_at_hypersonic_speed_and_nothing_legitimate() {
    use crate::solver::three_d::gas::GAMMA;
    let fs = [1.0, 2.38, 0.0, 0.0, 1.0 / GAMMA];
    let sound = |rho: f64, p: f64| (GAMMA * p / rho).sqrt();
    assert!(unphysical_cell(&[1e-5, 900.0 * sound(1e-5, 1e-5 * fs[4]), 0.0, 0.0, 1e-5 * fs[4]], &fs), "vacuum cell at Mach 900");
    assert!(unphysical_cell(&[1.0, 0.0, 0.0, 0.0, -1e-3], &fs), "negative pressure");
    assert!(unphysical_cell(&[f64::NAN, 0.0, 0.0, 0.0, 1.0], &fs), "NaN density");
    assert!(!unphysical_cell(&[0.04, 3.0 * sound(0.04, 0.06 * fs[4]), 0.0, 0.0, 0.06 * fs[4]], &fs), "Yuska trailing-edge expansion");
    assert!(!unphysical_cell(&[1e-3, 1.0, 0.0, 0.0, 5e-4 * fs[4]], &fs), "slow flow at a thousandth");
}

#[test]
fn the_facades_area_factor_is_the_engines_nose_to_largest_area_for_the_default_reference() {
    // a nose of 0.1 m and a tube of 0.14 m: the largest section is the tube's
    let spec = BodySpec {
        nose: NoseSpec { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1 },
        aft: vec![AftSpec::Transition { length: 0.1, aft_diameter: 0.14 }, AftSpec::Tube { length: 0.5 }],
    };
    let a = Analysis::new(&spec).unwrap();
    assert!((a.area_ratio() - a.body.nose_to_largest_area()).abs() < 1e-12, "{} {}", a.area_ratio(), a.body.nose_to_largest_area());
    // an explicit reference diameter is the facade's own business
    let b = Analysis::new(&spec).unwrap().reference_diameter(0.1);
    assert!((b.area_ratio() - 1.0).abs() < 1e-12);
}

/// Each resolution maps to its own tier at zero incidence, and every one to the lift tier at an angle of attack.
#[test]
fn the_resolutions_map_to_their_tiers() {
    use crate::engine::three_d::case::SUTHERLAND_SEA_LEVEL;
    let flow = WallFlow { re_c: 1.7e6, mach_max: 3.0, ks_body: 0.0, ks_fin: 0.0, sutherland: SUTHERLAND_SEA_LEVEL };
    let tier = |alpha: f64, r: Resolution| Analysis::tier3(Condition::new(1.0, alpha), r, Some(flow));
    assert!(matches!(tier(0.0, Resolution::Draft), Tier::Draft(..)));
    assert!(matches!(tier(0.0, Resolution::Coarse), Tier::Coarse(_)));
    assert!(matches!(tier(0.0, Resolution::Medium), Tier::Fine(_)));
    assert!(matches!(tier(0.0, Resolution::Fine), Tier::Fine(_)));
    for r in [Resolution::Draft, Resolution::Coarse, Resolution::Medium, Resolution::Fine] {
        assert!(matches!(tier(2.0, r), Tier::Lift(_)));
        assert!(matches!(Analysis::tier3(Condition::new(1.0, 0.0), r, None), Tier::Euler));
    }
}

/// The Draft tier takes its safe subsonic variant (`Case3::draft_subsonic`: the full domain and wake) below Mach 0.8, in the case of the facade and in the wedge that seeds a
/// sector, and keeps the Draft grid (5 L / 3 L domain) from Mach 0.8 up; the other tiers are not touched.
#[test]
fn the_draft_tier_is_safe_below_mach_08() {
    use crate::engine::three_d::case::SUTHERLAND_SEA_LEVEL;
    let a = tiny_finned().wake(Wake::Base);
    let flow = WallFlow { re_c: 1.7e6, mach_max: 3.0, ks_body: 0.0, ks_fin: 0.0, sutherland: SUTHERLAND_SEA_LEVEL };
    let domain = |c: &Case3| {
        let b = c.grid.base.as_ref().expect("the base-wake grid");
        (b.x_up, b.x_down)
    };
    let draft = |mach: f64| a.solver3_case(Condition::from(mach), 0, Tier::draft(flow), false).unwrap();
    let (slow, fast) = (draft(0.5), draft(0.8));
    assert!(domain(&slow).0 > domain(&fast).0 && domain(&slow).1 > domain(&fast).1, "{:?} {:?}", domain(&slow), domain(&fast));
    assert_eq!(domain(&slow), domain(&a.seed_case(&slow, Condition::from(0.5), 0).unwrap()));
    let coarse = |mach: f64| a.solver3_case(Condition::from(mach), 0, Tier::Coarse(flow), false).unwrap();
    assert_eq!(domain(&coarse(0.5)), domain(&coarse(0.8)));
    assert_eq!(domain(&slow), domain(&coarse(0.5)), "the safe variant is the full domain of the wall-resolved tiers");
}

/// The ANF-like rocket on the tiny sting grid (20 k cells), Euler, CPU: a sector at zero incidence and a half domain at 4 degrees.
fn tiny_finned() -> Analysis {
    const D: f64 = 0.04;
    let nose_len = 0.5 * D / 10f64.to_radians().tan();
    let spec = BodySpec { nose: NoseSpec { shape: NoseShape::Cone, length: nose_len, diameter: D }, aft: vec![AftSpec::Tube { length: 10.0 * D - nose_len }] };
    let fins = crate::spec::FinSpec {
        count: 4,
        root_chord: D,
        tip_chord: D,
        span: D,
        sweep: 0.0,
        thickness: 0.08 * D,
        roughness: 0.0,
        root_te_to_base: 0.0,
        profile: crate::spec::FinProfile::Square,
    };
    Analysis::new(&spec)
        .unwrap()
        .fins(fins)
        .engine(Engine::Solver3)
        .backend(Backend::Cpu)
        .wake(Wake::Sting)
        .resolution(Resolution::Coarse)
        .case3_hook(|c| {
            let s = &mut c.grid.sting;
            s.n_up = 10;
            s.n_nose = 16;
            s.n_seg = vec![12];
            s.n_ext = 10;
            s.nj = 24;
            c.grid.nk = 8;
        })
        .max_iterations(3000)
}

/// Only the finned sector at zero incidence is seeded, unless `seed_axisymmetric(false)`: not the half domain at incidence (slower than its cold run), not a finless body,
/// not the wedge; and a half-domain point is the cold run whatever the flag says.
#[test]
fn only_the_finned_sector_is_seeded_and_the_opt_out_is_cold() {
    let on = tiny_finned();
    let off = tiny_finned().seed_axisymmetric(false);
    assert!(on.seed_axisymmetric && !off.seed_axisymmetric);
    assert_eq!([Kind::Wedge, Kind::Sector, Kind::Half].map(|k| on.seeded(k)), [false, true, false]);
    assert_eq!([Kind::Wedge, Kind::Sector, Kind::Half].map(|k| off.seeded(k)), [false, false, false]);
    let mut finless = tiny_finned();
    finless.fins = None;
    assert_eq!([Kind::Wedge, Kind::Sector, Kind::Half].map(|k| finless.seeded(k)), [false, false, false]);

    let conditions = [Condition::new(2.0, 4.0)];
    let _ = take_facade_timings();
    let a = on.run(&conditions).unwrap();
    let b = off.run(&conditions).unwrap();
    let timings = take_facade_timings();
    assert!(timings.iter().all(|t| t.seed.is_empty() && t.seed_iters == 0), "{timings:?}");
    assert_eq!(format!("{:?}", a.points[0].forces), format!("{:?}", b.points[0].forces));
    assert_eq!(a.points[0].detail.iterations, b.points[0].detail.iterations);
}

/// The same on the sector at zero incidence (the Euler tiny ANF sector, CPU): its wedge is the body's on the same meridian, its coefficient the axial force, and a
/// seeded run carries on from the wedge's field without the first-order start-up.
#[test]
fn a_seeded_sector_reaches_the_axial_force_of_the_cold_run() {
    let mut sector = Case3::tiny_anf(2.0, 0.0);
    sector.grid.domain = crate::engine::three_d::grid::Domain3::Sector;
    let mut wedge = sector.clone();
    wedge.grid.fins = None;
    let wedge = wedge.on_wedge();
    let seed = Cpu3.seed(&wedge).unwrap().expect("the wedge converges");
    let (cold, _) = Cpu3.cold(&sector).unwrap();
    let (seeded, _) = Cpu3.cold_from(&sector, &Start::Seed(&seed)).unwrap();
    println!(
        "wedge {} iterations; sector cold {} ({:?}) CA {:.5}, seeded {} ({:?}) CA {:.5}",
        seed.iterations, cold.iterations, cold.stop_reason, cold.ca, seeded.iterations, seeded.stop_reason, seeded.ca
    );
    assert!(matches!(lift_quality(&seeded), Quality::Converged | Quality::Stationary));
    assert!((seeded.ca / cold.ca - 1.0).abs() < 0.01, "CA {} vs {}", seeded.ca, cold.ca);
}

/// A sector started from the converged field of a neighbouring Mach number (`Start::Neighbour`, either rescale) reaches the axial force of its own cold run, and a carried
/// field only fits a case on the same grid and incidence.
#[test]
fn a_sector_started_from_a_neighbouring_mach_number_reaches_the_axial_force_of_the_cold_run() {
    let sector = |mach: f64| {
        let mut c = Case3::tiny_anf(mach, 0.0);
        c.grid.domain = crate::engine::three_d::grid::Domain3::Sector;
        c
    };
    let (near, far) = (sector(2.0), sector(1.6));
    let (r_near, s_near) = Cpu3.cold(&near).unwrap();
    let carried = Cpu3.carry(&s_near, &near, near.numerics.implicit.cfl_max).unwrap().expect("a sound field");
    assert!(carried.fits(&far) && !carried.fits(&Case3::tiny_anf(1.6, 0.1)));
    let (cold, _) = Cpu3.cold(&far).unwrap();
    for mode in [Rescale::Perturbation, Rescale::Velocity] {
        let start = Start::Neighbour {
            from: &carried,
            rescale: mode,
            #[cfg(feature = "gpu")]
            cfl: None,
        };
        let (warm, _) = Cpu3.cold_from(&far, &start).unwrap();
        println!(
            "M 2.0 cold {} its CA {:.5}; M 1.6 cold {} its CA {:.5}, from M 2.0 ({mode:?}) {} its ({:?}) CA {:.5}",
            r_near.iterations, r_near.ca, cold.iterations, cold.ca, warm.iterations, warm.stop_reason, warm.ca
        );
        assert!(matches!(lift_quality(&warm), Quality::Converged | Quality::Stationary), "{:?}", warm.stop_reason);
        assert!((warm.ca / cold.ca - 1.0).abs() < 0.01, "CA {} vs {}", warm.ca, cold.ca);
    }
}
