use super::plan::half_thickness;
use super::{body_grid3, Fins3, Grid3Params};
use crate::engine::axisymmetric::body_grid::{BaseBody, Body, LargeGridParams, Nose, Segment};
use crate::engine::axisymmetric::case::Case;
use crate::engine::meshing::Wake;
use crate::engine::numerics::Numerics;
use crate::solver::axisymmetric::grid::Grid;
use crate::solver::three_d::grid::{polygon_scale_where, AxisRun, Grid3, Part};
use crate::spec::FinProfile;
use std::f64::consts::PI;

mod base;
mod cells_across;
mod stack;

const R: f64 = 0.5;

fn anf_sting(level: u32) -> LargeGridParams {
    let nose = Nose::Cone { half_angle: 10f64.to_radians() };
    let body = Body { nose };
    let ln = body.nose_length();
    let bb = BaseBody::cylinder(body, 10.0 - ln);
    Case::new(2.0, bb, level, Wake::Sting, Numerics::auto(2.0, level, Wake::Sting)).grid_sting
}

fn anf_fins(profile: FinProfile) -> Fins3 {
    Fins3 { count: 4, root_chord: 1.0, tip_chord: 1.0, span: 1.0, sweep: 0.0, thickness: 0.08, te_to_base: 0.0, profile, planform: None }
}

fn params(level: u32, fins: Option<Fins3>) -> Grid3Params {
    Grid3Params::half(anf_sting(level), fins, Grid3Params::default_nk(level), level)
}

/// Distance of node `(i, j, k)` from the fin mid-plane at angle `th`.
fn dist(g: &Grid3, i: usize, j: usize, k: usize, th: f64) -> f64 {
    let id = (k * (g.nj + 1) + j) * (g.ni + 1) + i;
    g.y[id] * th.cos() - g.z[id] * th.sin()
}

fn node(g: &Grid3, i: usize, j: usize, k: usize) -> [f64; 3] {
    let id = (k * (g.nj + 1) + j) * (g.ni + 1) + i;
    [g.x[id], g.y[id], g.z[id]]
}

/// The azimuthal stack on the + side of the first fin of a grid, measured at the root row (`j = 0`) of the mid-chord column.
#[derive(Clone, Copy, Debug, PartialEq)]
struct StackReport {
    /// Height of the first cell next to the fin side, normal to the fin \[d\].
    y1: f64,
    /// Largest ratio of one cell's height to the previous one's, moving away from the fin.
    growth_max: f64,
    /// Cells from the fin to the next fin or symmetry plane.
    cells: usize,
}

/// [`StackReport`] of the first fin layer of `g` (at its root row, the body surface); `None` without fins.
fn fin_stack_report(g: &Grid3) -> Option<StackReport> {
    let b = g.solid.iter().find(|b| matches!(g.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Fin(_))))?;
    let (i, j) = ((b.i.start + b.i.end) / 2, b.j.start);
    let node = |k: usize| {
        let id = (k * (g.nj + 1) + j) * (g.ni + 1) + i;
        [g.y[id], g.z[id]]
    };
    // the fin's mid-plane azimuth: a half fin on the `theta = 0` plane or the end plane, else the middle of its two sides
    let th = if b.k.start == 0 {
        0.0
    } else if b.k.end == g.nk {
        let q = node(g.nk);
        q[0].atan2(q[1])
    } else {
        let (a, c) = (node(b.k.start), node(b.k.end));
        0.5 * (a[0].atan2(a[1]) + c[0].atan2(c[1]))
    };
    // distance of node `k` from the mid-plane, so the height of cell `k` normal to the fin is the difference of its two nodes' distances
    let off = |k: usize| {
        let q = node(k);
        q[0] * th.cos() - q[1] * th.sin()
    };
    let height = |k: usize| (off(k + 1) - off(k)).abs();
    let ks: Vec<usize> = (b.k.end..g.nk).take_while(|&k| !g.is_solid(i, j, k)).collect();
    let first = *ks.first()?;
    let growth_max = ks.windows(2).map(|w| height(w[1]) / height(w[0])).fold(1.0, f64::max);
    Some(StackReport { y1: height(first), growth_max, cells: ks.len() })
}

#[test]
fn planform_area_of_a_swept_tapered_fin_set() {
    let f = Fins3 {
        count: 4,
        root_chord: 1.0,
        tip_chord: 0.6,
        span: 1.0,
        sweep: 0.3,
        thickness: 0.08,
        te_to_base: 0.0,
        profile: FinProfile::Square,
        planform: None,
    };
    let g = body_grid3(&params(0, Some(f))).unwrap();
    assert_eq!(g.solid.len(), 2);
    for b in &g.solid {
        let k = b.k.start;
        let a: f64 = (b.j.clone()).flat_map(|j| b.i.clone().map(move |i| (i, j))).map(|(i, j)| g.kface[(k * g.nj + j) * g.ni + i].area).sum();
        assert!((a / 0.8 - 1.0).abs() < 0.01, "planform area {a} vs 0.8");
    }
}

#[test]
fn fin_faces_follow_the_profile() {
    for profile in [FinProfile::Rounded, FinProfile::Airfoil, FinProfile::DoubleWedge, FinProfile::Square] {
        let f = Fins3 {
            count: 4,
            root_chord: 1.0,
            tip_chord: 0.6,
            span: 1.0,
            sweep: 0.3,
            thickness: 0.08,
            te_to_base: 0.0,
            profile: profile.clone(),
            planform: None,
        };
        let g = body_grid3(&params(0, Some(f.clone()))).unwrap();
        for (m, b) in g.solid.iter().enumerate() {
            let th = PI / 4.0 + PI / 2.0 * m as f64;
            for j in 0..=b.j.end {
                for i in b.i.start..=b.i.end {
                    let p = node(&g, i, j, b.k.start);
                    // the nodes of a `k` line are scaled out by `polygon_scale`: the nominal radius is the node's over that scale
                    let theta: Vec<f64> = (0..=g.nk).map(|k| node(&g, i, j, k)).map(|q| q[1].atan2(q[2])).collect();
                    let r = (p[1] * p[1] + p[2] * p[2]).sqrt() / polygon_scale_where(&theta, |k| !g.solid.iter().any(|s| s.k.contains(&k)))[b.k.start];
                    let frac = (r - R) / f.span;
                    let x_le = f.sweep * frac;
                    let x_le0 = g.x[b.i.start]; // wall row (k = 0, j = 0) at the root leading edge
                    let chord = f.root_chord + (f.tip_chord - f.root_chord) * frac;
                    let xi = (p[0] - (x_le0 + x_le)) / chord;
                    let h = half_thickness(&profile, f.thickness, chord, xi);
                    let (lo, hi) = (dist(&g, i, j, b.k.start, th), dist(&g, i, j, b.k.end, th));
                    assert!((lo + h).abs() < 1e-9 && (hi - h).abs() < 1e-9, "{profile:?} ({i},{j}): {lo} {hi} vs {h}");
                }
            }
        }
    }
}

#[test]
fn odd_count_gives_a_half_fin_in_the_symmetry_plane() {
    let mut f = anf_fins(FinProfile::Square);
    f.count = 3;
    let p = params(0, Some(f));
    let g = body_grid3(&p).unwrap();
    assert_eq!(g.solid.len(), 2);
    assert_eq!(g.solid[1].k, p.nk - 1..p.nk);
    let b = &g.solid[1];
    let (i, j) = (b.i.start + 3, 2);
    assert!(node(&g, i, j, p.nk)[1].abs() < 1e-12);
    let id = |k: usize| (k * (g.nj + 1) + j) * (g.ni + 1) + i;
    assert!(g.y[id(p.nk - 1)] > 0.03);
    // the full fin is not a half fin
    assert!(g.solid[0].k.end < p.nk - 1);
}

#[test]
fn body_alone_volume_matches_the_revolved_2d_grid() {
    let mut p = params(0, None);
    p.nk = 48;
    let g = body_grid3(&p).unwrap();
    let g2: Grid = crate::engine::axisymmetric::body_grid::large_domain_grid(&p.sting).unwrap();
    let v2: f64 = g2.vol.iter().sum();
    let v3: f64 = g.vol.iter().sum();
    // area-preserving rings: the volume is the revolved 2D grid's
    assert!((v3 / (PI * v2) - 1.0).abs() < 1e-10, "{v3} vs {}", PI * v2);
    assert_eq!(g.axis, vec![AxisRun { j: 0, i: 0..p.sting.n_up }]);
    assert!(g.solid.is_empty());
}

#[test]
fn anf_like_grids_have_positive_fluid_volumes() {
    for level in [0, 1] {
        let p = params(level, Some(anf_fins(FinProfile::Square)));
        let g = body_grid3(&p).unwrap();
        assert_eq!(g.solid.len(), 2);
        eprintln!("level {level}: {} x {} x {} cells", g.ni, g.nj, g.nk);
    }
}

#[test]
fn k_stretching_next_to_the_fin_layers() {
    for nk in [24usize, 32] {
        let mut p = params(0, Some(anf_fins(FinProfile::Square)));
        p.nk = nk;
        let g = body_grid3(&p).unwrap();
        let width = |i: usize, j: usize, k: usize| {
            let (a, b) = (node(&g, i, j, k), node(&g, i, j, k + 1));
            ((a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
        };
        let (mut all, mut foot) = (1.0f64, 1.0f64);
        for b in &g.solid {
            let kf = b.k.start;
            for j in 1..g.nj {
                for i in 0..g.ni {
                    for (k0, k1) in [(kf - 1, kf), (kf + 1, kf)] {
                        if k0 + 1 > g.nk - 1 || width(i, j, k1) < 1e-12 || width(i, j, k0) < 1e-12 {
                            continue;
                        }
                        let q = (width(i, j, k0) / width(i, j, k1)).max(width(i, j, k1) / width(i, j, k0));
                        all = all.max(q);
                        if b.i.contains(&i) && j < b.j.end {
                            foot = foot.max(q);
                        }
                    }
                }
            }
        }
        eprintln!("nk = {nk}: max k stretching ratio next to fin layers: {all:.3} (footprint cells: {foot:.3})");
    }
}

/// A swept fin that starts where its segment starts spreads the sweep over the cells ahead of the leading edge instead of stretching the one cell next to it (it was
/// 2 400 times the volume of the fin cell behind it for the delta fin of the Rabia fixture).
#[test]
fn the_sweep_of_a_fin_at_the_start_of_its_segment_is_spread_over_many_cells() {
    let mut p = params(
        0,
        Some(Fins3 {
            count: 4,
            root_chord: 3.0,
            tip_chord: 0.0,
            span: 1.0,
            sweep: 2.4,
            thickness: 0.08,
            te_to_base: 0.0,
            profile: FinProfile::Rounded,
            planform: None,
        }),
    );
    let nose = Nose::Cone { half_angle: 10f64.to_radians() };
    p.sting.body =
        BaseBody { body: Body { nose }, segments: vec![Segment { length: 6.0, slope: 0.0 }, Segment { length: 3.0, slope: 0.0 }], sting_radius: 0.0 };
    p.sting.n_seg = vec![24, 16];
    let g = body_grid3(&p).unwrap();
    let j_tip = g.solid[0].j.end;
    let first = p.sting.n_up + p.sting.n_nose;
    let mut worst = (1.0f64, 0, 0);
    // the rows up to half the span: near a pointed tip the fin piece itself shrinks to nothing
    for j in 1..j_tip / 2 {
        let xs: Vec<f64> = (0..=g.ni).map(|i| g.x[j * (g.ni + 1) + i]).collect();
        // up to the trailing edge: behind it the one cell takes the move of the taper, as it always did
        let (q, i) = max_ratio(&xs[..=g.solid[0].i.end], first);
        if q > worst.0 {
            worst = (q, i, j);
        }
    }
    eprintln!("sweep at a segment start: widest neighbour ratio {:.2} at i {} row {}", worst.0, worst.1, worst.2);
    // the cell ahead of the edge is the segment's own, 3 times the finer edge cell of the round section (more in the rows of a tapering chord): it was 2 400
    assert!(worst.0 < 6.0, "neighbouring cell widths differ by {:.1} at i {} of row {}", worst.0, worst.1, worst.2);
}

/// The swept rounded fin of the Cancer Descending fixture (60 degrees, tip chord 0.29 of the root's, tip trailing edge behind the root's) builds without a fold at 63 % span,
/// and the first chord cell of its round edge keeps its size down the span.
#[test]
fn a_swept_tapered_rounded_fin_does_not_fold_and_keeps_its_edge_cell() {
    for level in [0u32, 1] {
        let mut p = params(
            level,
            Some(Fins3 {
                count: 3,
                root_chord: 3.167,
                tip_chord: 0.917,
                span: 1.5,
                sweep: 2.667,
                thickness: 0.0625,
                te_to_base: 0.84,
                profile: FinProfile::Rounded,
                planform: None,
            }),
        );
        let nose = Nose::Cone { half_angle: 10f64.to_radians() };
        p.sting.body = BaseBody { body: Body { nose }, segments: vec![Segment { length: 14.0, slope: 0.0 }], sting_radius: 0.0 };
        p.sting.n_seg = vec![56 << level];
        p.fin_le_rows = true;
        let g = body_grid3(&p).expect("the grid builds without a negative volume");
        let (le_root, j0, j_tip) = (g.solid[0].i.start, g.solid[0].j.start, g.solid[0].j.len());
        let k_side = if g.solid[0].k.start > 0 { g.solid[0].k.start - 1 } else { g.solid[0].k.end };
        let node = |i: usize, j: usize| g.x[(k_side * (g.nj + 1) + j) * (g.ni + 1) + i];
        // the first chord cell of the row at 60 % of the span against the root's
        let j60 = j0 + 3 * j_tip / 5;
        let cell = |j: usize| node(le_root + 1, j) - node(le_root, j);
        eprintln!("level {level}: first chord cell {:.5} at the root, {:.5} at row {j60} of {j_tip}", cell(j0), cell(j60));
        assert!(cell(j60) > 0.7 * cell(j0), "the edge cell shrank from {:.5} to {:.5}", cell(j0), cell(j60));
    }
}

/// Axial node positions along the wall row of a 3D grid.
fn wall_x(g: &Grid3) -> Vec<f64> {
    (0..=g.ni).map(|i| g.x[i]).collect()
}

/// `(max ratio, index of the larger cell's left node)` of adjacent cell widths.
fn max_ratio(xs: &[f64], from: usize) -> (f64, usize) {
    let mut m = (1.0, 0);
    for i in from..xs.len() - 2 {
        let (a, b) = (xs[i + 1] - xs[i], xs[i + 2] - xs[i + 1]);
        let q = (a / b).max(b / a);
        if q > m.0 {
            m = (q, i);
        }
    }
    m
}
#[test]
fn axial_spacing_is_smooth_around_the_fins() {
    for level in [0, 1] {
        let p = params(level, Some(anf_fins(FinProfile::Square)));
        let g2 = crate::engine::axisymmetric::body_grid::large_domain_grid(&p.sting).unwrap();
        let x2: Vec<f64> = (0..=g2.ni).map(|i| g2.x[i]).collect();
        let g = body_grid3(&p).unwrap();
        let xs = wall_x(&g);
        let (le, te) = (g.solid[0].i.start, g.solid[0].i.end);
        let (q2, i2) = max_ratio(&x2, 0);
        let (q2_aft, _) = max_ratio(&x2, p.sting.n_up);
        let (q, iq) = max_ratio(&xs, 0);
        let (q_aft, iqa) = max_ratio(&xs, p.sting.n_up);
        let ratio = |i: usize| ((xs[i + 1] - xs[i]) / (xs[i] - xs[i - 1])).max((xs[i] - xs[i - 1]) / (xs[i + 1] - xs[i]));
        let (q_fin, _) = max_ratio(&xs[le..=te], 0);
        eprintln!(
            "level {level}: ni 2D {} 3D {}; 2D max {q2:.3} at {i2} (from tip {q2_aft:.3}); 3D max {q:.3} at {iq} (from tip {q_aft:.3} at {iqa}); junctions LE {:.3} TE {:.3}; inside fin piece {q_fin:.3}",
            g2.ni, g.ni, ratio(le), ratio(te)
        );
        assert!(q <= 1.5 && q_aft <= 1.5, "level {level}: ratio {q} at {iq}, from the tip {q_aft} at {iqa}");
    }
}

#[test]
fn refinement_knobs_change_only_what_they_name() {
    let base = params(0, Some(anf_fins(FinProfile::Square)));
    let g0 = body_grid3(&base).unwrap();
    let j0 = g0.solid[0].j.end;
    let mut p = base.clone();
    p.span_cells = Some(2 * j0);
    let g = body_grid3(&p).unwrap();
    assert_eq!(g.solid[0].j.end, 2 * j0);
    assert_eq!(g.ni, g0.ni);
    assert!(g.nj >= g0.nj + j0 - 2, "nj {} vs {}", g.nj, g0.nj);
    let tip = |g: &Grid3| {
        let id = g.solid[0].j.end * (g.ni + 1) + g.solid[0].i.start;
        (g.y[id].powi(2) + g.z[id].powi(2)).sqrt()
    };
    // the nodes of a `k` line sit at `polygon_scale` times their nominal radius (`1 + dtheta^2 / 12`, 0.14 % for the 24 cells of 7.5 degrees)
    assert!((tip(&g) / 1.5 - 1.0).abs() < 5e-3 && (tip(&g0) / 1.5 - 1.0).abs() < 5e-3 && (tip(&g) - tip(&g0)).abs() < 1e-9);
    let mut p = base.clone();
    p.fin_chord_cells = Some(16);
    assert_eq!(body_grid3(&p).unwrap().solid[0].i.len(), 16);
    assert_eq!(g0.solid[0].i.len(), 32);
    let mut p = base;
    p.nk = 48;
    assert_eq!(body_grid3(&p).unwrap().nk, 48);
    for (label, nk, fc, sc) in [
        ("base", 24, None, None),
        ("nk32", 32, None, None),
        ("nk48", 48, None, None),
        ("span2x", 24, None, Some(2 * j0)),
        ("chord16", 24, Some(16), None),
        ("all", 48, None, Some(2 * j0)),
    ] {
        let mut p = params(0, Some(anf_fins(FinProfile::Square)));
        (p.nk, p.fin_chord_cells, p.span_cells) = (nk, fc, sc);
        let g = body_grid3(&p).unwrap();
        eprintln!("{label}: ni {} nj {} nk {} cells {} span cells {}", g.ni, g.nj, g.nk, g.ni * g.nj * g.nk, g.solid[0].j.end);
    }
}

fn flow() -> crate::engine::three_d::case::WallFlow {
    // the example rocket at Mach 2: Re/m 9.84e6, d = 0.0572 m
    crate::engine::three_d::case::WallFlow { re_c: 9.84e6 * 0.0572 / 2.0, mach_max: 2.0, ks_body: 2e-5, ks_fin: 1e-4, sutherland: 0.368 }
}
