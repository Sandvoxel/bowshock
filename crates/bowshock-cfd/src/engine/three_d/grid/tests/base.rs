use super::*;
use crate::engine::three_d::grid::{Domain3, FinPhase, FinStack};
use crate::solver::three_d::grid::SolidBox;

/// ANF sector on the base-wake grid (level 0) with `nk` cells and the fins' trailing edge `te_to_base` ahead of the base.
fn base_fin_grid(profile: FinProfile, te_to_base: f64, nk: usize) -> (Grid3Params, Grid3) {
    use crate::engine::three_d::case::{Case3, Tier};
    let mut f = anf_fins(profile);
    f.te_to_base = te_to_base;
    let mut p = Case3::sector(2.0, Case3::anf_body(), f, Tier::Euler, 0).grid;
    p.nk = nk;
    let g = body_grid3(&p).unwrap();
    (p, g)
}

/// `(base plane node, first row above the body)` of a base-wake grid with fins.
fn base_plane(g: &Grid3) -> (usize, usize) {
    let body: Vec<&SolidBox> = g.solid.iter().filter(|b| matches!(g.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Body(_)))).collect();
    (body.iter().map(|b| b.i.end).max().unwrap(), body.iter().map(|b| b.j.end).max().unwrap())
}

#[test]
fn the_axial_nodes_grow_smoothly_through_both_fin_edges_on_the_base_grid() {
    for nf in [32usize, 48, 64] {
        let mut f = anf_fins(FinProfile::Square);
        f.te_to_base = 0.0;
        let mut p =
            crate::engine::three_d::case::Case3::sector(2.0, crate::engine::three_d::case::Case3::anf_body(), f, crate::engine::three_d::case::Tier::Euler, 0)
                .grid;
        p.nk = 6;
        p.fin_chord_cells = Some(nf);
        let g = body_grid3(&p).unwrap();
        let (i_end, j_off) = base_plane(&g);
        let fin = g.solid.iter().find(|b| matches!(g.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Fin(0)))).unwrap();
        let x = |i: usize| g.x[(fin.k.start * (g.nj + 1) + j_off) * (g.ni + 1) + i];
        let worst = (fin.i.start.saturating_sub(15)..i_end + 20).map(|i| (x(i + 1) - x(i)) / (x(i) - x(i - 1))).map(|r| r.max(1.0 / r)).fold(0.0, f64::max);
        let all: Vec<String> = (fin.i.start.saturating_sub(15)..i_end + 20).map(|i| format!("{i}:{:.2}", (x(i + 1) - x(i)) / (x(i) - x(i - 1)))).collect();
        assert!(worst <= 1.25, "nf {nf} i_end {i_end}: largest neighbour ratio {worst}; {}", all.join(" "));
    }
}

#[test]
fn flush_fins_on_the_base_grid_end_on_the_base_plane_and_taper_behind_it() {
    let (p, g) = base_fin_grid(FinProfile::Square, 0.0, 6);
    let (i_end, j_off) = base_plane(&g);
    let fin = g.solid.iter().find(|b| matches!(g.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Fin(0)))).unwrap();
    assert_eq!((fin.i.end, fin.j.start, fin.k.len()), (i_end, j_off, 1), "the fin ends on the base plane and stands on the body surface row");
    // the trailing-edge face of the fin and the base face are one plane `x = x_base`, normal +x
    let x_base = p.base.as_ref().unwrap().body.x_base();
    let mut faces = 0;
    for j in (0..j_off).chain(fin.j.clone()) {
        let f = &g.iface[(fin.k.start * g.nj + j) * (g.ni + 1) + i_end];
        if f.area > 1e-14 {
            assert!((f.c[0] - x_base).abs() < 1e-12 && (f.n[0] - 1.0).abs() < 1e-12, "row {j}: x {} normal {:?}", f.c[0], f.n);
            faces += 1;
        }
    }
    assert!(faces >= j_off - 2 + fin.j.len(), "{faces} faces on the plane");
    // behind the plane: the layer is the fin's angle on every wake row below the surface (a sector to the axis) and tapers over the next columns
    let theta = |i: usize, j: usize, k: usize| {
        let id = (k * (g.nj + 1) + j) * (g.ni + 1) + i;
        g.y[id].atan2(g.z[id])
    };
    let width = |i: usize, j: usize| theta(i, j, fin.k.end) - theta(i, j, fin.k.start);
    let mut last = f64::INFINITY;
    for i in i_end..i_end + 6 {
        let w = width(i, j_off);
        assert!(w > 0.0 && w <= last + 1e-12, "column {i}: width {w} after {last}");
        last = w;
        for j in 1..j_off {
            // the surface row's side nodes are placed at the scaled offset (`1 + d^2/12`, here 0.2 %), the rows below at the plain angle
            assert!((width(i, j) / w - 1.0).abs() < 5e-3, "column {i} row {j}: {} vs {w}", width(i, j));
        }
    }
    // the layer at the base plane is the fin's: its full angle
    assert!(width(i_end, j_off) > 0.07, "{}", width(i_end, j_off));
}

#[test]
fn fins_ahead_of_the_boattail_and_half_domains_build_on_the_base_grid() {
    use crate::engine::three_d::case::{Case3, Tier};
    // a tube of 6 d then a 1 d boattail: the fins' trailing edge 1.2 d ahead of the base is on the tube
    let body = BaseBody::cylinder(Body { nose: Nose::TangentOgive { fineness: 3.0 } }, 6.0).with_boattail(1.0, 5f64.to_radians());
    let mut f = anf_fins(FinProfile::DoubleWedge);
    f.te_to_base = 1.2;
    f.span = 0.6;
    let g = body_grid3(&Case3::sector(2.0, body.clone(), f.clone(), Tier::Euler, 0).grid).unwrap();
    let (i_end, j_off) = base_plane(&g);
    let fin = g.solid.iter().find(|b| matches!(g.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Fin(0)))).unwrap();
    assert!(fin.i.end < i_end && fin.j.start == j_off, "fin {:?} base plane {i_end}", fin);
    for count in [4, 3, 2] {
        let mut f = anf_fins(FinProfile::Square);
        f.count = count;
        let g = body_grid3(&Case3::base_half(2.0, 0.0, Case3::anf_body(), Some(f), Tier::Euler, 0).grid).unwrap();
        let fins = g.solid.iter().filter(|b| matches!(g.part_of(b.i.start, b.j.start, b.k.start), Some(Part::Fin(0)))).count();
        assert_eq!(fins, (count as usize).div_ceil(2), "N {count}: fin layers in the half domain");
    }
}

#[test]
fn the_fin_stack_grid_on_the_base_grid_is_as_smooth_as_on_the_sting_grid() {
    use crate::engine::three_d::case::{Case3, Tier};
    let fl = flow();
    let sting = {
        let mut p = params(0, Some(anf_fins(FinProfile::DoubleWedge)));
        p.domain = Domain3::Sector;
        p.fin_stack = Some(FinStack::from_flow(fl.re_c, fl.mach_max, 1.0, 15.0));
        body_grid3(&p).unwrap()
    };
    let mut f = anf_fins(FinProfile::DoubleWedge);
    f.count = 4;
    let case = Case3::sector(2.0, Case3::anf_body(), f, Tier::Coarse(fl), 0);
    let g = body_grid3(&case.grid).unwrap();
    let (a, b) = (fin_stack_report(&sting).unwrap(), fin_stack_report(&g).unwrap());
    eprintln!("stack on the sting grid {a:?} (nk {}), on the base grid {b:?} (nk {})", sting.nk, g.nk);
    assert!((b.y1 / a.y1 - 1.0).abs() < 0.01 && b.growth_max <= 1.35 + 1e-9 && b.cells == a.cells, "{a:?} {b:?}");
    assert_eq!(g.nk, sting.nk);
}

/// FNV-1a of the node coordinates (rounded to a 1e-5 d lattice with an odd scale, so that libm last-bit differences do not change it), the part flags and the solid boxes of a grid.
/// A real mesher change is far above the rounding: a one-ulp difference crosses a lattice boundary with probability of about 1e-10.
fn fingerprint(g: &Grid3) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |v: u64| {
        for b in v.to_le_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    [g.ni, g.nj, g.nk].iter().for_each(|&n| eat(n as u64));
    g.x.iter().chain(&g.y).chain(&g.z).for_each(|v| eat((v * 99_991.0).round() as i64 as u64));
    g.part.iter().for_each(|&p| eat(p as u64));
    g.solid.iter().for_each(|b| [b.i.start, b.i.end, b.j.start, b.j.end, b.k.start, b.k.end].iter().for_each(|&n| eat(n as u64)));
    h
}

/// The grids of the default `fin_cells_across = 1` (uniform and stacked, half domain and sector, half fins in the planes, the base-wake grid) as the first
/// (one-cell-layer) mesher built them: the fingerprints were taken before the parameter existed.
#[test]
fn one_cell_across_reproduces_the_first_grids_exactly() {
    use crate::engine::three_d::case::{Case3, Tier};
    let fl = flow();
    let stack = FinStack::from_flow(fl.re_c, fl.mach_max, 1.0, 15.0);
    let mut three = anf_fins(FinProfile::Square);
    three.count = 3;
    let mut sector = params(0, Some(anf_fins(FinProfile::DoubleWedge)));
    sector.domain = Domain3::Sector;
    sector.nk = 20;
    let mut stacked_sector = sector.clone();
    stacked_sector.fin_stack = Some(stack);
    let mut stacked_half = params(0, Some(anf_fins(FinProfile::Airfoil)));
    stacked_half.fin_stack = Some(stack);
    let mut stacked_in_plane = params(0, Some(anf_fins(FinProfile::Square)));
    stacked_in_plane.fin_stack = Some(stack);
    stacked_in_plane.domain = Domain3::Half { phase: FinPhase::InPlane };
    // the fingerprint is the one-cell grid of the first mesher: its 32 chord cells are pinned (the Coarse tier's default is 64)
    let mut coarse = Case3::sector(2.0, Case3::anf_body(), Case3::anf_fins(), Tier::Coarse(fl), 0).grid;
    coarse.fin_chord_cells = Some(32);
    let all = [params(0, Some(anf_fins(FinProfile::Square))), params(0, Some(three)), sector, stacked_sector, stacked_half, stacked_in_plane, coarse];
    let got: Vec<u64> = all.iter().map(|p| fingerprint(&body_grid3(p).unwrap())).collect();
    eprintln!("fingerprints {got:x?}");
    assert!(all.iter().all(|p| p.fin_cells_across == 1));
    let expected: [u64; 7] =
        [14057037326834242678, 10688397063708268931, 9208573530962096701, 2405939481951600490, 13858543057217682318, 14266802391916213331, 3202411852899531600];
    assert_eq!(got, expected);
}
