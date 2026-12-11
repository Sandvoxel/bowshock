use super::*;
use crate::engine::three_d::grid::layers::stack_fractions;
use crate::engine::three_d::grid::plan::BLUNT_EDGE_FLOOR;
use crate::engine::three_d::grid::{Domain3, FinPhase, FinStack};
use crate::solver::three_d::grid::PartRoughness;

#[test]
fn a_stack_starts_at_the_wall_and_grows_at_the_design_rates() {
    let st = FinStack::from_flow(flow().re_c, 2.0, 1.5, 15.0);
    // the design's numbers for the example fin: first cell 6.1e-4 d, boundary layer 0.036 d
    assert!((st.y1 / 6.1e-4 - 1.0).abs() < 0.1 && (st.delta / 0.036 - 1.0).abs() < 0.1, "{st:?}");
    let (y1, delta) = (st.y1 / 0.5, st.delta / 0.5);
    for (lo, hi) in [(true, false), (false, true), (true, true)] {
        let f = stack_fractions(0.7, lo, hi, &st, y1, delta);
        assert!(f[0] == 0.0 && (f[f.len() - 1] - 1.0).abs() < 1e-15 && f.windows(2).all(|w| w[1] > w[0]));
        let sizes: Vec<f64> = f.windows(2).map(|w| 0.7 * (w[1] - w[0])).collect();
        // the wall end: the first cell, `y1`; away from it the cells grow by at most 1.35 (and by 1.25 inside the layer)
        let from_wall: Vec<f64> = if lo { sizes.clone() } else { sizes.iter().rev().copied().collect() };
        assert!((from_wall[0] / y1 - 1.0).abs() < 1e-9, "first cell {} vs {y1}", from_wall[0]);
        let half = if lo && hi { from_wall.len() / 2 } else { from_wall.len() };
        for w in from_wall[..half].windows(2) {
            assert!(w[1] / w[0] <= 1.35 + 1e-9 && w[1] / w[0] >= 1.0 - 1e-9, "growth {}", w[1] / w[0]);
        }
        let inside = from_wall
            .iter()
            .scan(0.0, |s, h| {
                *s += h;
                Some(*s)
            })
            .take_while(|&s| s < delta)
            .count();
        assert!(inside >= 8 && from_wall[..inside.min(half)].windows(2).all(|w| w[1] / w[0] <= 1.25 + 1e-9), "{inside} cells in the layer");
    }
}

#[test]
fn the_fin_stack_sets_the_azimuthal_count_and_keeps_the_fin_thickness() {
    let fl = flow();
    for (sector, phase) in [(true, FinPhase::Between), (false, FinPhase::Between), (false, FinPhase::InPlane)] {
        let mut p = params(0, Some(anf_fins(FinProfile::Square)));
        p.fin_stack = Some(FinStack::from_flow(fl.re_c, fl.mach_max, 1.0, 15.0));
        p.domain = if sector { Domain3::Sector } else { Domain3::Half { phase } };
        let g = body_grid3(&p).unwrap();
        let rep = fin_stack_report(&g).unwrap();
        eprintln!("sector {sector} {phase:?}: nk {} {rep:?}", g.nk);
        // the first cell is the design's, measured on the grid (the nodes sit at 1 + dtheta^2/12 of their radius)
        let y1 = p.fin_stack.unwrap().y1;
        assert!((rep.y1 / y1 - 1.0).abs() < 0.02, "first cell {} vs {y1}", rep.y1);
        assert!(rep.growth_max <= 1.35 + 1e-9, "growth {}", rep.growth_max);
        assert!(g.nk >= 12 && g.nk != p.nk, "nk {} is set by the stack, not by `nk` ({})", g.nk, p.nk);
        // the fin face is at the half-thickness 0.04 from the mid-plane, exactly (the scale of the nodes is taken out)
        let b = &g.solid[0];
        let th = if sector || phase == FinPhase::InPlane { 0.0 } else { PI / 4.0 };
        for (i, j) in [(b.i.start + 3, 0), (b.i.end - 2, b.j.end - 1)] {
            let hi = dist(&g, i, j, b.k.end, th);
            assert!((hi - 0.04).abs() < 1e-9, "face at {hi}");
        }
    }
}

#[test]
fn the_two_sided_gap_between_two_fins_is_symmetric() {
    let fl = flow();
    let mut p = params(0, Some(anf_fins(FinProfile::Square)));
    p.fin_stack = Some(FinStack::from_flow(fl.re_c, fl.mach_max, 1.0, 15.0));
    let g = body_grid3(&p).unwrap();
    // two fins at 45 and 135 degrees: the gap between them (90 degrees) has its stacks meeting at 90
    let (b0, b1) = (&g.solid[0], &g.solid[1]);
    let i = (b0.i.start + b0.i.end) / 2;
    let theta = |k: usize| {
        let id = (k * (g.nj + 1)) * (g.ni + 1) + i;
        g.y[id].atan2(g.z[id])
    };
    let (k0, k1) = (b0.k.end, b1.k.start);
    assert_eq!((k1 - k0) % 2, 0);
    let mid = theta(k0 + (k1 - k0) / 2);
    assert!((mid - PI / 2.0).abs() < 2e-3, "stacks meet at {mid}");
    for m in 0..(k1 - k0) / 2 {
        let (a, c) = (theta(k0 + m + 1) - theta(k0 + m), theta(k1 - m) - theta(k1 - m - 1));
        assert!((a / c - 1.0).abs() < 0.05, "cell {m}: {a} vs {c}");
    }
}

/// Grid quality of a wall-resolved sector: the azimuthal cells of a gap grow by at most the design's ratio everywhere, the fin layer cell against its first neighbour is the one jump
/// (bounded by the ratio of its width to the first cell), and no cell is folded or flat.
#[test]
fn the_wall_resolved_sector_is_smooth_in_the_gaps_and_reports_the_fin_jump() {
    let fl = flow();
    let mut p = params(0, Some(anf_fins(FinProfile::DoubleWedge)));
    p.domain = Domain3::Sector;
    p.fin_stack = Some(FinStack::from_flow(fl.re_c, fl.mach_max, 1.0, 15.0));
    let g = body_grid3(&p).unwrap();
    let width = |i: usize, j: usize, k: usize| {
        let (id0, id1) = (((k * (g.nj + 1)) + j) * (g.ni + 1) + i, (((k + 1) * (g.nj + 1)) + j) * (g.ni + 1) + i);
        (g.y[id0] - g.y[id1]).hypot(g.z[id0] - g.z[id1])
    };
    let layer = &g.solid[0].k;
    let (mut gap_growth, mut jump) = (1.0f64, 1.0f64);
    for j in 1..g.nj {
        for i in p.sting.n_up..g.ni {
            for k in 0..g.nk - 1 {
                let (w0, w1) = (width(i, j, k), width(i, j, k + 1));
                if w0 < 1e-12 || w1 < 1e-12 {
                    continue;
                }
                let q = (w1 / w0).max(w0 / w1);
                if layer.contains(&k) || layer.contains(&(k + 1)) {
                    jump = jump.max(q);
                } else {
                    gap_growth = gap_growth.max(q);
                }
            }
        }
    }
    eprintln!("sector stack: gap growth {gap_growth:.3}, layer cell against its neighbour at most {jump:.1}");
    assert!(gap_growth <= 1.45, "gap growth {gap_growth}");
    // the layer is as wide as the fin (0.08 d) next to a first cell of 6e-4 d at the root: the jump is by design, bounded by their ratio
    assert!(jump < 0.08 * 1.5 / (0.9 * p.fin_stack.unwrap().y1), "layer jump {jump}");
}

#[test]
fn sharp_edges_keep_their_needle_and_blunt_ones_their_floor() {
    let (t, chord) = (0.08, 1.0);
    let r = 0.5 * t;
    // a double wedge: both ends sharp, the floor 2 % of the half thickness, no flat face
    assert!((half_thickness(&FinProfile::DoubleWedge, t, chord, 0.0) - 0.02 * r).abs() < 1e-15);
    assert!((half_thickness(&FinProfile::DoubleWedge, t, chord, 1.0) - 0.02 * r).abs() < 1e-15);
    // the rounded edge: the node at the nose is a point, the next one on the circle
    assert!((half_thickness(&FinProfile::Rounded, t, chord, 0.0) - 0.02 * r).abs() < 1e-15);
    let s = 0.01;
    assert!((half_thickness(&FinProfile::Rounded, t, chord, s / chord) - (r * r - (r - s) * (r - s)).sqrt()).abs() < 1e-15);
    // the ANF section: sharp leading edge, blunt trailing edge of the full thickness
    let anf = FinProfile::Custom { section: vec![[0.0, 0.0], [0.1, 1.0], [1.0, 1.0]] };
    assert!((half_thickness(&anf, t, chord, 0.0) - 0.02 * r).abs() < 1e-15);
    assert!((half_thickness(&anf, t, chord, 1.0) - r).abs() < 1e-15);
    // a square section and a blunt end are not touched
    assert!((half_thickness(&FinProfile::Square, t, chord, 0.0) - r).abs() < 1e-15);
    let blunt = FinProfile::Custom { section: vec![[0.0, 0.1], [0.5, 1.0], [1.0, 0.1]] };
    assert!((half_thickness(&blunt, t, chord, 0.0) - BLUNT_EDGE_FLOOR * r).abs() < 1e-15, "{}", half_thickness(&blunt, t, chord, 0.0));
    // the floor of a blunt edge went from 25 % to 10 % of t/2: no built-in profile and no section with a sharp or full-thickness end changes, only a section whose end is blunt
    // but thinner than t/4 (the old rule re-implemented here)
    let old = |profile: &FinProfile, xi: f64| {
        let raw = |x: f64| half_thickness(profile, t, chord, x.clamp(0.0, 1.0));
        let sharp_end = raw(if xi < 0.5 { 0.0 } else { 1.0 }) < 0.05 * r;
        half_thickness(profile, t, chord, xi).max(if sharp_end { 0.0 } else { 0.25 * r })
    };
    let hexagon = FinProfile::Hexagonal { wedge_fraction: 0.25 };
    for profile in [FinProfile::Square, FinProfile::Rounded, FinProfile::Airfoil, FinProfile::DoubleWedge, hexagon, FinProfile::Biconvex, anf.clone()] {
        for n in 0..=200 {
            let xi = n as f64 / 200.0;
            assert_eq!(half_thickness(&profile, t, chord, xi), old(&profile, xi), "{profile:?} at {xi}");
        }
    }
    // on the grid the leading-edge face of a double wedge is a sliver: its area against a square fin's
    let area = |profile: FinProfile| {
        let g = body_grid3(&params(0, Some(anf_fins(profile)))).unwrap();
        let b = &g.solid[0];
        (b.j.start..b.j.end).map(|j| g.iface[(b.k.start * g.nj + j) * (g.ni + 1) + b.i.start].area).sum::<f64>()
    };
    let (wedge, square) = (area(FinProfile::DoubleWedge), area(FinProfile::Square));
    assert!(wedge < 0.1 * square, "double wedge LE face {wedge} vs square {square}");
}

#[test]
fn the_roughness_of_the_parts_reaches_the_cells_that_touch_them() {
    let mut p = params(0, Some(anf_fins(FinProfile::Square)));
    p.roughness = PartRoughness { body: 1e-4, fin: 5e-4 };
    let g = body_grid3(&p).unwrap();
    let ks = g.wall_ks();
    let b = &g.solid[0];
    let i = (b.i.start + b.i.end) / 2;
    // beside a fin side, away from the body: the fin's; on the body wall under no fin: the body's; at the root next to the fin: the larger
    assert_eq!(ks[g.cell(i, b.j.end / 2 + 1, b.k.end)], 5e-4);
    assert_eq!(ks[g.cell(p.sting.n_up + 2, 0, 1)], 1e-4);
    assert_eq!(ks[g.cell(i, 0, b.k.end)], 5e-4);
    // far from every wall, on the axis rows and in solid cells: 0
    assert_eq!(ks[g.cell(i, g.nj - 1, 3)], 0.0);
    assert_eq!(ks[g.cell(2, 0, 3)], 0.0, "axis row");
    assert_eq!(ks[g.cell(i, 2, b.k.start)], 0.0, "solid cell");
}

#[test]
fn the_wall_resolved_tiers_size_the_grid_from_the_flow() {
    use crate::engine::three_d::case::{Case3, Tier};
    let fl = flow();
    let body = Case3::anf_body();
    let euler = Case3::sector(2.0, body.clone(), Case3::anf_fins(), Tier::Euler, 0);
    let coarse = Case3::sector(2.0, body.clone(), Case3::anf_fins(), Tier::Coarse(fl), 0);
    let fine = Case3::sector(2.0, body.clone(), Case3::anf_fins(), Tier::Fine(fl), 0);
    assert!(euler.grid.fin_stack.is_none() && euler.grid.roughness == PartRoughness::default());
    let (sc, sf) = (coarse.grid.fin_stack.unwrap(), fine.grid.fin_stack.unwrap());
    // fin y+ 15 against 1: 15 times the first cell; the body wall spacing is the 2D case's for y+ 1 on both
    assert!((sc.y1 / sf.y1 - 15.0).abs() < 1e-9);
    let viscous = Case::viscous(2.0, body.clone(), 0, Wake::Sting, fl.re_c, 0.5, fl.mach_max);
    assert_eq!(coarse.grid.sting.dr_wall, viscous.grid_sting.dr_wall);
    assert_eq!(coarse.grid.sting.nj, viscous.grid_sting.nj);
    assert_eq!(coarse.grid.roughness, PartRoughness { body: 2e-5, fin: 1e-4 });
    let (gc, gf) = (body_grid3(&coarse.grid).unwrap(), body_grid3(&fine.grid).unwrap());
    eprintln!("sector N=4: Euler nk {}, coarse nk {}, fine nk {}; coarse {} x {} x {}", euler.grid.nk, gc.nk, gf.nk, gc.ni, gc.nj, gc.nk);
    // the design's estimate for the example fin: nk 18 (y+ 15) and 30 (y+ 1)
    assert!(gf.nk > gc.nk && (12..=30).contains(&gc.nk) && gf.nk >= 20, "nk {} {}", gc.nk, gf.nk);
    // the lift tier keeps uniform cells on the half domain
    let lift = Case3::base_half(2.0, 0.0, body, None, Tier::Lift(fl), 0);
    assert_eq!(lift.grid.nk, 32);
    assert!(lift.grid.base.as_ref().unwrap().dr_wall > 30.0 * viscous.grid_base.dr_wall);
}
