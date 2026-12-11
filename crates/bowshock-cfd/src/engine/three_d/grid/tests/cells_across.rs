use super::*;
use crate::engine::three_d::grid::{Domain3, FinPhase, FinStack};
use crate::solver::three_d::grid::SolidBox;

/// The number of solid cells of the fin layers.
fn fin_cells(g: &Grid3) -> usize {
    let mut n = 0;
    for k in 0..g.nk {
        for j in 0..g.nj {
            for i in 0..g.ni {
                n += usize::from(matches!(g.part_of(i, j, k), Some(Part::Fin(_))));
            }
        }
    }
    n
}

/// A wide flat leading-edge face on a heavily swept fin (Byrum's, 68 degrees, 0.083 d thick, 64 chord cells) gets four cells across (two on the sector's half fin);
/// a thin one, a less swept one, a rounded one, the 32-chord-cell grid (the face is under 1.5 cells there) and a grid with the rule off keep their one cell.
#[test]
fn a_wide_swept_flat_face_gets_four_cells_across() {
    use crate::engine::three_d::case::{Case3, Tier};
    let byrum = Fins3 {
        count: 3,
        root_chord: 3.92,
        tip_chord: 0.625,
        span: 1.0625,
        sweep: 2.625,
        thickness: 0.0833,
        te_to_base: 0.4167,
        profile: FinProfile::Square,
        planform: None,
    };
    let across = |f: &Fins3, nf: usize, auto: bool| {
        let mut p = Case3::sector(2.0, Case3::anf_body(), f.clone(), Tier::Coarse(flow()), 0).grid;
        p.fin_chord_cells = Some(nf);
        p.fin_across_swept = auto;
        let g = body_grid3(&p).unwrap();
        assert_eq!(g.solid.iter().filter(|b| matches!(g.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Fin(_)))).count(), 1);
        g.solid.iter().find(|b| matches!(g.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Fin(_)))).unwrap().k.len()
    };
    assert_eq!(across(&byrum, 64, true), 2);
    assert_eq!(across(&byrum, 64, false), 1);
    assert_eq!(across(&byrum, 32, true), 1);
    assert_eq!(across(&Fins3 { thickness: 0.0417, ..byrum.clone() }, 64, true), 1);
    assert_eq!(across(&Fins3 { sweep: 1.5, ..byrum.clone() }, 64, true), 1);
    assert_eq!(across(&Fins3 { profile: FinProfile::Rounded, ..byrum.clone() }, 64, true), 1);
}

/// `n` cells across a fin, on the uniform half domain: every box is `n` cells thick, its faces are at the profile's half-thickness and the nodes between are
/// uniform over it (the fin of the first test, swept and tapered, every profile).
#[test]
fn n_cells_across_follow_the_profile_with_uniform_nodes() {
    for n in [2usize, 4] {
        for profile in [FinProfile::Airfoil, FinProfile::DoubleWedge, FinProfile::Square] {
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
            let mut p = params(0, Some(f.clone()));
            p.fin_cells_across = n;
            let g = body_grid3(&p).unwrap();
            assert_eq!(g.nk, p.nk);
            assert_eq!(g.solid.len(), 2);
            for (m, b) in g.solid.iter().enumerate() {
                assert_eq!(b.k.len(), n);
                let th = PI / 4.0 + PI / 2.0 * m as f64;
                for j in 0..=b.j.end {
                    for i in b.i.start..=b.i.end {
                        let p0 = node(&g, i, j, b.k.start);
                        let theta: Vec<f64> = (0..=g.nk).map(|k| node(&g, i, j, k)).map(|q| q[1].atan2(q[2])).collect();
                        let r = (p0[1] * p0[1] + p0[2] * p0[2]).sqrt() / polygon_scale_where(&theta, |k| !g.solid.iter().any(|s| s.k.contains(&k)))[b.k.start];
                        let frac = (r - R) / f.span;
                        let chord = f.root_chord + (f.tip_chord - f.root_chord) * frac;
                        let xi = (p0[0] - (g.x[b.i.start] + f.sweep * frac)) / chord;
                        let h = half_thickness(&profile, f.thickness, chord, xi);
                        for q in 0..=n {
                            let want = h * (-1.0 + 2.0 * q as f64 / n as f64);
                            let d = dist(&g, i, j, b.k.start + q, th);
                            assert!((d - want).abs() < 1e-8, "n {n} {profile:?} ({i},{j}) node {q}: {d} vs {want}");
                        }
                    }
                }
            }
        }
    }
}

/// `n` = 2 and 4 on the wall-resolved sector, the half domain and the in-plane half domain: positive volumes, fin faces at the half-thickness, uniform nodes between them, `n` times the
/// solid cells (a half fin in a plane: half, at least one), the stack unchanged and the azimuthal count the stack's plus the extra layer cells.
#[test]
fn n_cells_across_in_a_sector_and_a_half_domain() {
    let fl = flow();
    let st = FinStack::from_flow(fl.re_c, fl.mach_max, 1.0, 15.0);
    for (label, domain) in
        [("sector", Domain3::Sector), ("half", Domain3::Half { phase: FinPhase::Between }), ("in plane", Domain3::Half { phase: FinPhase::InPlane })]
    {
        let build = |n: usize| {
            let mut p = params(0, Some(anf_fins(FinProfile::Square)));
            p.domain = domain;
            p.fin_stack = Some(st);
            p.fin_cells_across = n;
            body_grid3(&p).unwrap()
        };
        let n_up = anf_sting(0).n_up;
        let g1 = build(1);
        let per_layer = fin_cells(&g1) / g1.solid.iter().filter(|b| matches!(g1.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Fin(_)))).count();
        let rep1 = fin_stack_report(&g1).unwrap();
        for n in [2usize, 4] {
            let g = build(n);
            let layers: Vec<&SolidBox> = g.solid.iter().filter(|b| matches!(g.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Fin(_)))).collect();
            // a half fin on a symmetry plane (k = 0, or the last cell of the half domain at pi) owns half the cells
            let half = |b: &SolidBox| b.k.start == 0 || b.k.end == g.nk;
            let cells: usize = layers.iter().map(|b| b.k.len()).sum();
            for b in &layers {
                assert_eq!(b.k.len(), if half(b) { n / 2 } else { n }, "{label} n {n}: {b:?}");
            }
            assert_eq!(fin_cells(&g), per_layer * cells, "{label} n {n}: solid cells");
            let (c1, c): (usize, usize) = (g1.solid.iter().map(|b| b.k.len()).sum(), cells);
            assert_eq!(g.nk, g1.nk + c - c1, "{label} n {n}: the extra layer cells are extra k cells");
            if label == "sector" {
                assert_eq!(fin_cells(&g), per_layer * (n / 2).max(1));
            }
            if label == "half" {
                assert_eq!(fin_cells(&g), n * fin_cells(&g1), "half domain: n times today's solid cells");
            }
            for k in 0..g.nk {
                for j in 0..g.nj {
                    for i in 0..g.ni {
                        if !g.is_solid(i, j, k) && i >= n_up {
                            assert!(g.vol[g.cell(i, j, k)] > 0.0, "{label} n {n}: volume at ({i},{j},{k})");
                        }
                    }
                }
            }
            // faces at the half-thickness 0.04 and uniform nodes between (a half fin: from its mid-plane), mid-chord, root row and a row near the tip
            for b in &layers {
                let th = if b.k.start == 0 {
                    0.0
                } else if b.k.end == g.nk {
                    PI
                } else if matches!(domain, Domain3::Half { .. }) {
                    let node = |k: usize| node(&g, (b.i.start + b.i.end) / 2, 0, k);
                    0.5 * (node(b.k.start)[1].atan2(node(b.k.start)[2]) + node(b.k.end)[1].atan2(node(b.k.end)[2]))
                } else {
                    unreachable!()
                };
                let (lo, hi) = (if half(b) && b.k.start == 0 { 0.0 } else { -0.04 }, if half(b) && b.k.end == g.nk { 0.0 } else { 0.04 });
                for (i, j) in [((b.i.start + b.i.end) / 2, 0), (b.i.end - 2, b.j.end - 1)] {
                    for q in 0..=b.k.len() {
                        let want = lo + (hi - lo) * q as f64 / b.k.len() as f64;
                        let d = dist(&g, i, j, b.k.start + q, th);
                        assert!((d - want).abs() < 1e-8, "{label} n {n} ({i},{j}) node {q}: {d} vs {want}");
                    }
                }
            }
            let rep = fin_stack_report(&g).unwrap();
            assert!((rep.y1 / rep1.y1 - 1.0).abs() < 0.02 && rep.growth_max <= 1.35 + 1e-9 && rep.cells == rep1.cells, "{label} n {n}: {rep:?} vs {rep1:?}");
        }
    }
}
