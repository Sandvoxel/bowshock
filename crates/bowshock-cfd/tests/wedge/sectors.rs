//! Fin sectors against the half domain and their grids on the base-wake grid.

use super::*;

/// Fins of the tiny ANF case with `n` of them.
pub fn tiny_fins(n: u32) -> Fins3 {
    let mut f = Case3::anf_fins();
    f.count = n;
    f
}

/// G-W3: a sector of `n` fins gives the same drag as the half domain (the whole body's mirror half) at zero incidence on grids that are the sector replicated; `nk_half` is the half domain's cell count.
/// The `Err` says which band (`tol` of the total, and of the fins) failed.
pub fn sector_vs_half(n: u32, phase: FinPhase, nk_sector: usize, nk_half: usize, mach: f64, tol: f64) -> Result<(), String> {
    let mut sector = Case3::tiny_anf(mach, 0.0);
    sector.grid.fins = Some(tiny_fins(n));
    sector.grid.domain = Domain3::Sector;
    sector.grid.nk = nk_sector;
    let mut half = Case3::tiny_anf(mach, 0.0);
    half.grid.fins = Some(tiny_fins(n));
    half.grid.domain = Domain3::Half { phase };
    half.grid.nk = nk_half;
    let (ps, its, whys) = converged(&sector);
    let (ph, ith, whyh) = converged(&half);
    println!(
        "N {n} {phase:?} M {mach}: sector (nk {nk_sector}) fin sides {:+.5} edges {:+.5} tips {:+.5} nose {:+.5} total {:+.5} ({its} it, {whys});  half (nk {nk_half}) fin sides {:+.5} edges {:+.5} tips {:+.5} nose {:+.5} total {:+.5} ({ith} it, {whyh});  d total {:+.2} %",
        ps.fin_sides, ps.fin_edges, ps.fin_tips, ps.nose, ps.total, ph.fin_sides, ph.fin_edges, ph.fin_tips, ph.nose, ph.total, 100.0 * (ps.total / ph.total - 1.0)
    );
    let near = |a: f64, b: f64| (a - b).abs() <= tol * ph.total.abs().max(1e-3);
    let (fs, fh) = (ps.fin_sides + ps.fin_edges + ps.fin_tips, ph.fin_sides + ph.fin_edges + ph.fin_tips);
    if !near(ps.total, ph.total) {
        return Err(format!("N {n} {phase:?} M {mach}: total {} vs half {}", ps.total, ph.total));
    }
    if !near(fs, fh) {
        return Err(format!("N {n} {phase:?} M {mach}: fins {fs} vs half {fh}"));
    }
    Ok(())
}

/// Two fins in the pitch plane: the half domain has a half fin on each plane, exactly two sectors (same cells, same fin treatment; even n, same-cell axis
/// ghost against the half domain's mirror): 1 %.
#[test]
#[ignore = "validation: CPU, minutes"]
fn two_fin_sectors_match_the_half_domain() {
    let failed: Vec<String> = [0.8, 2.0].iter().filter_map(|&mach| sector_vs_half(2, FinPhase::InPlane, 4, 8, mach, 0.01).err()).collect();
    assert!(failed.is_empty(), "{failed:?}");
}

/// Four fins "x" (even n) and three fins with one in the pitch plane (odd n): the half domain's fins are full layer cells straddling the plane, the sector's a half cell on it; the totals differ by +1.4 % and +1.1 % at Mach 2 (band 2 %)
/// and -3.5 % and -1.3 % at Mach 0.8 (band 5 %); the polygon bias is not the cause and a refined sector did not close it (cause not established).
#[test]
#[ignore = "validation: CPU, minutes"]
fn four_and_three_fin_sectors_match_the_half_domain() {
    let mut failed = Vec::new();
    for (mach, tol) in [(0.8, 0.05), (2.0, 0.02)] {
        failed.extend(sector_vs_half(4, FinPhase::Between, 4, 14, mach, tol).err());
        failed.extend(sector_vs_half(3, FinPhase::InPlane, 4, 11, mach, tol).err());
    }
    assert!(failed.is_empty(), "{failed:?}");
}

#[test]
fn the_sector_of_one_fin_is_the_half_domain() {
    // `n = 1` sector spans `[0, pi]` with the symmetry of the half domain
    let mut c = Case3::tiny_anf(2.0, 0.0);
    c.grid.fins = Some(tiny_fins(1));
    c.grid.domain = Domain3::Sector;
    c.grid.nk = 6;
    let g = bowshock_cfd::engine::three_d::grid::body_grid3(&c.grid).unwrap();
    assert_eq!(g.sym, Symmetry::Sector { n: 1 });
    assert!((g.theta_span - std::f64::consts::PI).abs() < 1e-14);
    assert_eq!(g.solid.len(), 1);
    assert_eq!(g.solid[0].k, 0..1);
}

/// The mesher builds a valid grid (positive fluid volumes, the layers where they should be) for every fin count up to 16, as a sector and as a half domain
/// in both fin phases.
#[test]
fn every_fin_count_builds_a_valid_sector_and_half_domain() {
    use bowshock_cfd::engine::three_d::grid::body_grid3;
    for n in 1..=16u32 {
        let mut c = Case3::tiny_anf(2.0, 0.0);
        c.grid.fins = Some(tiny_fins(n));
        c.grid.domain = Domain3::Sector;
        c.grid.nk = 6;
        let g = body_grid3(&c.grid).unwrap_or_else(|e| panic!("sector N {n}: {e}"));
        assert_eq!(g.sym, Symmetry::Sector { n });
        assert!((g.theta_span - std::f64::consts::PI / f64::from(n)).abs() < 1e-14);
        assert_eq!((g.solid.len(), g.solid[0].k.clone()), (1, 0..1), "N {n}");
        // the last node plane is the mid-gap plane at theta = pi/n
        let top = (g.nk * (g.nj + 1) + g.nj) * (g.ni + 1) + g.ni;
        let th = g.y[top].atan2(g.z[top]);
        assert!((th - g.theta_span).abs() < 1e-12, "N {n}: mid-gap plane at {th}");
        for phase in [FinPhase::Between, FinPhase::InPlane] {
            c.grid.domain = Domain3::Half { phase };
            c.grid.nk = 8 + 6 * n as usize;
            let g = body_grid3(&c.grid).unwrap_or_else(|e| panic!("half N {n} {phase:?}: {e}"));
            let phi0 = if phase == FinPhase::Between { std::f64::consts::PI / f64::from(n) } else { 0.0 };
            let want = (0..n).filter(|m| phi0 + 2.0 * std::f64::consts::PI * f64::from(*m) / f64::from(n) <= std::f64::consts::PI + 1e-9).count();
            assert_eq!(g.solid.len(), want, "N {n} {phase:?}");
            assert_eq!(g.solid.iter().any(|b| b.k.start == 0), phase == FinPhase::InPlane, "N {n} {phase:?}: half fin on the pitch plane");
        }
    }
}

/// The revolved base-wake grid as a half domain (zero incidence, mirror axis ghost) gives the wedge's drag within 1 %: the area-preserving nodes put 22.5 degree cells (8 over the half domain)
/// +0.7 % (Mach 1.3) and +0.3 % (Mach 2) off; 24 cells of 7.5 degrees: -0.01 % and -0.02 %.
#[test]
#[ignore = "validation: CPU, minutes"]
fn the_half_domain_on_the_base_grid_matches_the_wedge() {
    let mut failed = Vec::new();
    for (mach, nk) in [(1.3, 8), (2.0, 8), (1.3, 24), (2.0, 24)] {
        let (w, itw, whyw) = converged(&Case3::wedge(mach, boattailed(), 0));
        let mut half = Case3::base_half(mach, 0.0, boattailed(), None, Tier::Euler, 0);
        half.grid.nk = nk;
        let (h, ith, whyh) = converged(&half);
        println!(
            "M {mach}: wedge nose {:+.5} aft {:+.5} base {:+.5} total {:+.5} ({itw} it, {whyw});  half nose {:+.5} aft {:+.5} base {:+.5} total {:+.5} ({ith} it, {whyh});  d total {:+.2} %",
            w.nose,
            w.aft.iter().sum::<f64>(),
            w.base,
            w.total,
            h.nose,
            h.aft.iter().sum::<f64>(),
            h.base,
            h.total,
            100.0 * (h.total / w.total - 1.0)
        );
        println!("M {mach}, nk {nk}: d total {:+.2} %", 100.0 * (h.total / w.total - 1.0));
        if (h.total / w.total - 1.0).abs() >= 0.01 {
            failed.push(format!("M {mach}, nk {nk}: half {} vs wedge {}", h.total, w.total));
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}

/// G-W3, odd `n`: the per-fin drag of a three-fin sector is not that of a one-fin sector (+8 % per fin at Mach 2: the fins interfere through the body flow); the invariant is the supersonic nose drag,
/// which every fin count 1..=6 gives within 3 % of the mean on cells of about 18 degrees (the spread is the `O(d^2)` of the cell angle).
#[test]
#[ignore = "validation: CPU, minutes"]
fn the_nose_drag_does_not_depend_on_the_fin_count_or_the_axis_ghost_kind() {
    let noses: Vec<f64> = (1..=6u32)
        .map(|n| {
            let mut c = Case3::tiny_anf(2.0, 0.0);
            c.grid.fins = Some(tiny_fins(n));
            c.grid.domain = Domain3::Sector;
            c.grid.nk = ((10.0 / f64::from(n)).round() as usize).max(2) + 1;
            let nk = c.grid.nk;
            let (p, it, why) = converged(&c);
            println!("N {n}: sector nk {nk}: nose {:+.5}, total {:+.5} ({it} it, {why})", p.nose, p.total);
            p.nose
        })
        .collect();
    let mean = noses.iter().sum::<f64>() / noses.len() as f64;
    for (n, x) in noses.iter().enumerate() {
        assert!((x / mean - 1.0).abs() < 0.03, "N {}: nose {x} vs mean {mean}", n + 1);
    }
}

/// G-W3: a half domain at zero incidence has no normal force (symmetric fins, Mach 2 and 0.8): `|CN| <= 1e-4`.
#[test]
#[ignore = "validation: CPU, tens of seconds"]
fn a_half_domain_at_zero_incidence_has_no_normal_force() {
    for mach in [0.8, 2.0] {
        for (n, phase, nk) in [(4, FinPhase::Between, 14), (2, FinPhase::InPlane, 8)] {
            let mut c = Case3::tiny_anf(mach, 0.0);
            c.grid.fins = Some(tiny_fins(n));
            c.grid.domain = Domain3::Half { phase };
            c.grid.nk = nk;
            let mut s = c.build_solver().expect("grid");
            let r = run3_on(&c, &mut s, false);
            println!("N {n} {phase:?} M {mach}: CN {:+.2e} ({} it, {})", r.cn, r.iterations, r.stop_reason);
            assert!(r.cn.abs() <= 1e-4, "N {n} {phase:?} M {mach}: CN {}", r.cn);
        }
    }
}

/// Fins on the base-wake grid, Euler, Mach 2 (level 0, double-wedge ANF-size fins flush with the base): the finned sector against the finless wedge on the same body; the fin drag is positive
/// and of the order of Ackeret's wave drag of the fin set (`bowshock_gasdynamics::fin_wave`), and so is the difference of the totals.
#[test]
#[ignore = "validation: CPU, minutes"]
fn finned_sector_on_the_base_grid_adds_the_fin_wave_drag() {
    let mach = 2.0;
    let fins = |n| {
        let mut f = tiny_fins(n);
        f.profile = bowshock_cfd::FinProfile::DoubleWedge;
        f
    };
    let (wedge, itw, whyw) = converged(&Case3::wedge(mach, cone_cylinder(), 0));
    let mut sector = Case3::sector(mach, cone_cylinder(), fins(4), Tier::Euler, 0);
    sector.grid.nk = 6;
    sector.numerics.max_iter = 3000;
    let (s, its, whys) = converged(&sector);
    let f = fins(4);
    let ackeret = f64::from(f.count)
        * bowshock_gasdynamics::fin_wave::wave_drag_coefficient(
            bowshock_gasdynamics::fin_wave::double_wedge_slope_integral(),
            f.thickness / f.root_chord,
            mach,
        )
        * (f.root_chord * f.span)
        / std::f64::consts::FRAC_PI_4;
    let fin_drag = s.fin_sides + s.fin_edges + s.fin_tips;
    println!(
        "M {mach}: wedge total {:+.5} ({itw} it, {whyw});  sector total {:+.5} (nose {:+.5} aft {:+.5} base {:+.5}; fin sides {:+.5} edges {:+.5} tips {:+.5}; {its} it, {whys});  \
         fin drag {fin_drag:+.5} vs Ackeret {ackeret:.5} ({:+.1} %);  total difference {:+.5} ({:+.1} % of Ackeret)",
        wedge.total,
        s.total,
        s.nose,
        s.aft.iter().sum::<f64>(),
        s.base,
        s.fin_sides,
        s.fin_edges,
        s.fin_tips,
        100.0 * (fin_drag / ackeret - 1.0),
        s.total - wedge.total,
        100.0 * ((s.total - wedge.total) / ackeret - 1.0)
    );
    assert!(fin_drag > 0.0 && (0.6..1.6).contains(&(fin_drag / ackeret)), "fin drag {fin_drag} vs Ackeret {ackeret}");
    assert!(
        s.total - wedge.total > 0.0 && (0.5..2.0).contains(&((s.total - wedge.total) / ackeret)),
        "difference {} vs Ackeret {ackeret}",
        s.total - wedge.total
    );
}

/// The sector of four fins on the base-wake grid against the half domain (3, 6, 3 gap cells per 45 degrees, the same cells), Mach 2, 2 % of the total drag.
#[test]
#[ignore = "validation: CPU, minutes"]
fn the_sector_matches_the_half_domain_on_the_base_grid() {
    let mach = 2.0;
    let mut f = tiny_fins(4);
    f.profile = bowshock_cfd::FinProfile::DoubleWedge;
    let mut sector = Case3::sector(mach, cone_cylinder(), f.clone(), Tier::Euler, 0);
    sector.grid.nk = 4;
    let mut half = Case3::base_half(mach, 0.0, cone_cylinder(), Some(f), Tier::Euler, 0);
    half.grid.nk = 14;
    let (s, its, whys) = converged(&sector);
    let (h, ith, whyh) = converged(&half);
    println!(
        "M {mach}: sector total {:+.5} (fins {:+.5}, nose {:+.5}, base {:+.5}; {its} it, {whys});  half total {:+.5} (fins {:+.5}, nose {:+.5}, base {:+.5}; {ith} it, {whyh});  d total {:+.2} %",
        s.total,
        s.fin_sides + s.fin_edges + s.fin_tips,
        s.nose,
        s.base,
        h.total,
        h.fin_sides + h.fin_edges + h.fin_tips,
        h.nose,
        h.base,
        100.0 * (s.total / h.total - 1.0)
    );
    assert!((s.total / h.total - 1.0).abs() < 0.02, "sector {} vs half {}", s.total, h.total);
}

/// Fins of vanishing thickness (0.002 d) on the base-wake grid leave the body's own parts (nose, base) where the finless wedge has them, to 1 % of the total, and their own drag is tiny;
/// a fin-induced base drag change would be a grid artefact of the rebuilt fin segment or the wake rows below the layer.
#[test]
#[ignore = "validation: CPU, minutes"]
fn vanishing_fins_leave_the_wedge_drag() {
    let mach = 2.0;
    let (wedge, _, _) = converged(&Case3::wedge(mach, cone_cylinder(), 0));
    let mut f = tiny_fins(4);
    f.profile = bowshock_cfd::FinProfile::DoubleWedge;
    f.thickness = 0.002;
    let mut sector = Case3::sector(mach, cone_cylinder(), f, Tier::Euler, 0);
    sector.grid.nk = 6;
    let (s, its, whys) = converged(&sector);
    println!(
        "M {mach}: wedge nose {:+.5} base {:+.5} total {:+.5};  sector nose {:+.5} base {:+.5} fins {:+.5} total {:+.5} ({its} it, {whys})",
        wedge.nose,
        wedge.base,
        wedge.total,
        s.nose,
        s.base,
        s.fin_sides + s.fin_edges + s.fin_tips,
        s.total
    );
    assert!(
        (s.nose / wedge.nose - 1.0).abs() < 0.02 && (s.base / wedge.base - 1.0).abs() < 0.02,
        "nose {} vs {}, base {} vs {}",
        s.nose,
        wedge.nose,
        s.base,
        wedge.base
    );
    assert!((s.total - wedge.total).abs() < 0.01 * wedge.total, "total {} vs {}", s.total, wedge.total);
}

/// The wall-resolved fin sector on the base-wake grid builds (no cell folds) at every Reynolds number: the body block rows under the fin root keep the surface row's node angles and polygon scale
/// (grids sized for `Re_c` >= 5e5 once failed with `negative cell volume` at the fin's leading-edge bevel).
#[test]
fn wall_resolved_fin_grids_build_on_the_base_grid_at_every_reynolds_number() {
    for re_c in [2.0e5, 1.0e6, 1.0e7] {
        for tier in [Tier::Coarse, Tier::Fine] {
            let flow = WallFlow { re_c, mach_max: 3.0, ks_body: 0.0, ks_fin: 0.0, sutherland: 0.368 };
            let c = Case3::sector(2.0, Case3::anf_body(), Case3::anf_fins(), tier(flow), 0);
            let g = &bowshock_cfd::engine::three_d::grid::body_grid3(&c.grid).unwrap_or_else(|e| panic!("Re_c {re_c:e}: {e}"));
            assert!(g.vol.iter().all(|v| *v >= 0.0), "Re_c {re_c:e}: a negative volume");
        }
    }
}

/// The half domain at incidence on the base-wake grid with its fins builds for both roll phases on the Lift tier (fin stack at y+ 60) and the Coarse tier (y+ 15) at the example flights' Reynolds numbers;
/// the fin boxes stand on the body in every phase (`Between`: whole fins; `InPlane`: a half fin on each plane).
#[test]
fn half_domains_at_incidence_on_the_base_grid_build_for_both_roll_phases_and_tiers() {
    for re_c in [2.0e5, 1.0e6] {
        let flow = WallFlow { re_c, mach_max: 3.0, ks_body: 0.0, ks_fin: 0.0, sutherland: 0.368 };
        for (tier, name) in [(Tier::Lift(flow), "lift"), (Tier::Coarse(flow), "coarse")] {
            for phase in [FinPhase::Between, FinPhase::InPlane] {
                let mut c = Case3::base_half(0.8, 3f64.to_radians(), Case3::anf_body(), Some(Case3::anf_fins()), tier, 0);
                c.grid.domain = Domain3::Half { phase };
                let g = &bowshock_cfd::engine::three_d::grid::body_grid3(&c.grid).unwrap_or_else(|e| panic!("Re_c {re_c:e} {name} {phase:?}: {e}"));
                assert!(g.vol.iter().all(|v| *v >= 0.0), "Re_c {re_c:e} {name} {phase:?}: a negative volume");
                let u = vec![bowshock_cfd::solver::three_d::gas::prim_to_cons3(&c.freestream()); g.ni * g.nj * g.nk];
                let fin_faces = wall_samples(g, &u).iter().filter(|w| w.class == Wall::FinSide).count();
                assert!(fin_faces >= 1, "Re_c {re_c:e} {name} {phase:?}: no fin wall faces");
                // both wall-resolved tiers carry the fin stack (the lift tier at y+ 60); the cells of its gaps set the azimuthal count
                assert!(g.nk >= 2 * 3 + 2, "Re_c {re_c:e} {name} {phase:?}: {} azimuthal cells", g.nk);
            }
        }
    }
}
