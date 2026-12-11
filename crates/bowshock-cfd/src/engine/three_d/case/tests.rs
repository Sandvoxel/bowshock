use super::*;

/// `with_refinement(1)` changes nothing; `with_refinement(2)` doubles every cell count of the base-wake grid and of the fin chord, halves the wall spacings and the stack's first
/// cell and takes the excess of the stack's growth over 1 to half.
#[test]
fn refinement_scales_counts_spacings_and_growths_uniformly() {
    let flow = WallFlow { re_c: 7.0e5, mach_max: 3.0, ks_body: 0.0, ks_fin: 0.0, sutherland: SUTHERLAND_SEA_LEVEL };
    let base = Case3::sector(2.0, Case3::anf_body(), Case3::anf_fins(), Tier::Coarse(flow), 0);
    let same = base.clone().with_refinement(1.0);
    let (b0, b1) = (base.grid.base.as_ref().unwrap(), same.grid.base.as_ref().unwrap());
    assert_eq!((b0.n_up, b0.n_nose, &b0.n_seg, b0.n_wake, b0.n_gap, b0.nj_out), (b1.n_up, b1.n_nose, &b1.n_seg, b1.n_wake, b1.n_gap, b1.nj_out));
    assert_eq!(same.grid.fin_stack, base.grid.fin_stack);
    assert_eq!(same.grid.fin_chord_cells, Some(64));
    let fine = base.clone().with_refinement(2.0);
    let b2 = fine.grid.base.as_ref().unwrap();
    assert_eq!(
        (b2.n_up, b2.n_nose, b2.n_seg[0], b2.n_wake, b2.n_gap, b2.nj_out),
        (2 * b0.n_up, 2 * b0.n_nose, 2 * b0.n_seg[0], 2 * b0.n_wake, 2 * b0.n_gap, 2 * b0.nj_out)
    );
    assert_eq!(fine.grid.fin_chord_cells, Some(128));
    assert!((b2.dr_wall - 0.5 * b0.dr_wall).abs() < 1e-18 && (b2.dx_tip - 0.5 * b0.dx_tip).abs() < 1e-18);
    let (s0, s2) = (base.grid.fin_stack.unwrap(), fine.grid.fin_stack.unwrap());
    assert!((s2.y1 - 0.5 * s0.y1).abs() < 1e-18);
    assert!((s2.growth_bl - 1.0 - 0.5 * (s0.growth_bl - 1.0)).abs() < 1e-12 && (s2.growth_out - 1.0 - 0.5 * (s0.growth_out - 1.0)).abs() < 1e-12);
    assert_eq!(fine.grid.fin_cells_across, base.grid.fin_cells_across);
}

/// Prescribed transition is opt-in: the default case and `with_transition(0, 0)` hand the solver no intermittency field (fully turbulent, bit-identical to the solver without the
/// feature); `with_transition(x_tr, f)` gives the near-wall cells of the body upstream of `x_tr` calibers `gamma = 0` and those downstream `1`, `RansOpts3::transition`.
#[test]
fn transition_is_opt_in_and_reaches_the_solver() {
    let flow = WallFlow { re_c: 7.0e5, mach_max: 3.0, ks_body: 0.0, ks_fin: 0.0, sutherland: SUTHERLAND_SEA_LEVEL };
    let base = Case3::sector(2.0, Case3::anf_body(), Case3::anf_fins(), Tier::Coarse(flow), 0);
    assert_eq!(base.transition, None);
    let gamma_of = |c: &Case3| {
        let s = c.build_solver().unwrap();
        let r = s.rans().expect("viscous");
        let near: Vec<(f64, f64)> =
            (0..s.grid.vol.len()).filter(|&i| r.dwall[i] < 0.02).map(|i| (s.grid.xc[i][0], r.gamma.get(i).copied().unwrap_or(1.0))).collect();
        (r.gamma.is_empty(), near)
    };
    assert!(gamma_of(&base).0);
    assert!(gamma_of(&base.clone().with_transition(0.0, 0.0)).0);
    let (empty, near) = gamma_of(&base.with_transition(2.0, 0.0));
    assert!(!empty);
    assert!(near.iter().filter(|&&(x, _)| x < 1.5).all(|&(_, g)| g == 0.0), "the body wall cells upstream of the trip are laminar");
    assert!(near.iter().filter(|&&(x, _)| x > 2.5 && x < 8.5).all(|&(_, g)| g == 1.0), "and the ones downstream turbulent");
    assert!(near.iter().any(|&(x, _)| x < 1.5) && near.iter().any(|&(x, _)| x > 2.5 && x < 8.5));
}

/// Every viscous 3D domain (half domain, sector) starts at [`DDADI_CFL_MAX`] with the DDADI line solve and the rollback controller on; the wedge at the engine's `cfl_max` (50 below Mach 1, 20 above);
/// [`Case3::without_cfl_control`] takes the fixed [`VISCOUS_3D_CFL_MAX`] on a half domain or a sector, Euler keeps its own.
#[test]
fn viscous_3d_grids_start_at_the_engine_cfl_with_the_controller() {
    let flow = WallFlow { re_c: 7.0e5, mach_max: 3.0, ks_body: 0.0, ks_fin: 0.0, sutherland: SUTHERLAND_SEA_LEVEL };
    let cfl = |c: &Case3| c.numerics.implicit.cfl_max;
    for (mach, engine) in [(0.8, 50.0), (2.0, 20.0)] {
        let half = Case3::base_half(mach, 2f64.to_radians(), Case3::anf_body(), Some(Case3::anf_fins()), Tier::Lift(flow), 0);
        let finless = Case3::base_half(mach, 0.0, Case3::anf_body(), None, Tier::Lift(flow), 0);
        let sectors: Vec<Case3> =
            [Tier::Coarse(flow), Tier::draft(flow)].into_iter().map(|tier| Case3::sector(mach, Case3::anf_body(), Case3::anf_fins(), tier, 0)).collect();
        for c in [&half, &finless].into_iter().chain(&sectors) {
            assert_eq!(cfl(c), DDADI_CFL_MAX, "Mach {mach}");
            assert_eq!((c.numerics.implicit.ddadi, c.numerics.implicit.lhs_dis_boost), (Some(1.0), DDADI_DIS_BOOST), "Mach {mach}");
            assert!(c.numerics.cfl_control);
            let fixed = c.clone().without_cfl_control();
            assert_eq!((cfl(&fixed), fixed.numerics.cfl_control), (VISCOUS_3D_CFL_MAX, false), "Mach {mach}");
        }
        let on_wedge = Case3::wedge(mach, Case3::anf_body(), 0).with_tier(Tier::Coarse(flow));
        assert_eq!(cfl(&on_wedge), engine, "wedge at Mach {mach}");
        assert_eq!(on_wedge.numerics.implicit.ddadi, None, "the wedge keeps the plain factors");
        assert_eq!(cfl(&on_wedge.clone().without_cfl_control()), engine, "the wedge keeps the engine's limit");
        let euler = Case3::base_half(mach, 0.0, Case3::anf_body(), Some(Case3::anf_fins()), Tier::Euler, 0);
        assert_eq!(cfl(&euler), Numerics3::auto(mach, 0).implicit.cfl_max, "Euler half domain at Mach {mach}");
    }
}
