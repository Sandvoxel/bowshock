//! Prescribed (fixed-location) transition of the 3D SST model: a per-cell intermittency `gamma` in `{0, 1}` (empty field: turbulent everywhere), laminar upstream of a station.
//! Where `gamma = 0`: `mu_t = 0` (no production), wall cells take the laminar wall state and `S^2` comes from the velocity gradient; see [`gamma_field`].

use crate::solver::three_d::grid::{Grid3, Part};
use crate::solver::three_d::walldist::{wall_nearest_face3, WallFace};
use std::collections::HashMap;

/// Prescribed transition locations (see the module documentation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    /// Station of the transition on the body (and the sting), nose diameters from the nose tip: laminar upstream, turbulent downstream. `0`: turbulent from the tip.
    pub x_tr: f64,
    /// Fraction of the local chord of a fin that is laminar from the leading edge: `0` turbulent from the leading edge, `1` laminar everywhere.
    pub fin_frac: f64,
}

/// Is the wall face `f` laminar? `part` of the solid cell behind it, `rows` the `x` extent `(x_le, x_te)` of the fin cells by `(fin set, j)`.
fn laminar(grid: &Grid3, f: &WallFace, tr: Transition, rows: &HashMap<(u16, usize), (f64, f64)>) -> bool {
    let (ni, nj) = (grid.ni, grid.nj);
    let [i, j, _] = f.idx;
    let n = [ni, nj, grid.nk][f.dir];
    // the solid cell of the face: behind it (index - 1) or at it; a `j = 0` boundary wall has none (its part is the run's)
    let cell = |lo: bool| {
        let mut c = f.idx;
        if lo {
            c[f.dir] -= 1;
        }
        c
    };
    let solid_cell = if f.idx[f.dir] == 0 || f.idx[f.dir] >= n { None } else { [cell(true), cell(false)].into_iter().find(|c| grid.is_wall(c[0], c[1], c[2])) };
    let part = match solid_cell {
        Some(c) => grid.part_of(c[0], c[1], c[2]),
        None if f.dir == 1 && j == 0 => grid.wall_j0.iter().find(|(r, _)| r.contains(&i)).map(|(_, p)| *p),
        None => None,
    };
    let xf = f.corners.iter().map(|p| p[0]).sum::<f64>() / 4.0;
    match part {
        Some(Part::Body(_)) | Some(Part::Sting) => xf < tr.x_tr,
        Some(Part::Fin(s)) => {
            if tr.fin_frac >= 1.0 {
                return true;
            }
            let row = solid_cell.map_or(j, |c| c[1]);
            match rows.get(&(s, row)) {
                Some(&(x_le, x_te)) => xf < x_le + tr.fin_frac * (x_te - x_le),
                None => false,
            }
        }
        _ => false,
    }
}

/// The `x` extent of the fin cells by `(fin set, j)`.
fn fin_rows(grid: &Grid3) -> HashMap<(u16, usize), (f64, f64)> {
    let (ni, nj, nk) = (grid.ni, grid.nj, grid.nk);
    let mut rows: HashMap<(u16, usize), (f64, f64)> = HashMap::new();
    for k in 0..nk {
        for j in 0..nj {
            for i in 0..ni {
                if let Some(Part::Fin(s)) = grid.part_of(i, j, k) {
                    let e = rows.entry((s, j)).or_insert((f64::INFINITY, f64::NEG_INFINITY));
                    for (di, dj, dk) in [(0, 0, 0), (1, 0, 0), (0, 1, 0), (1, 1, 0), (0, 0, 1), (1, 0, 1), (0, 1, 1), (1, 1, 1)] {
                        let x = grid.x[((k + dk) * (nj + 1) + j + dj) * (ni + 1) + i + di];
                        e.0 = e.0.min(x);
                        e.1 = e.1.max(x);
                    }
                }
            }
        }
    }
    rows
}

/// The prescribed intermittency of every cell (index `Grid3::cell`), `0` laminar, `1` turbulent, from the wall `faces` ([`bowshock_cfd::solver::three_d::walldist::wall_faces`]).
/// Empty when no cell is laminar; the solver treats an empty field as fully turbulent.
pub fn gamma_field(grid: &Grid3, solid: &[bool], faces: &[WallFace], tr: Transition) -> Vec<f64> {
    assert!(tr.x_tr >= 0.0 && (0.0..=1.0).contains(&tr.fin_frac), "transition: x_tr >= 0 and 0 <= fin_frac <= 1");
    if tr.x_tr <= 0.0 && tr.fin_frac <= 0.0 {
        return Vec::new();
    }
    let rows = fin_rows(grid);
    let lam: Vec<bool> = faces.iter().map(|f| laminar(grid, f, tr, &rows)).collect();
    let near = wall_nearest_face3(grid, solid, faces);
    let gamma: Vec<f64> = near.iter().map(|&f| if f != u32::MAX && lam[f as usize] { 0.0 } else { 1.0 }).collect();
    if gamma.iter().all(|&g| g == 1.0) {
        Vec::new()
    } else {
        gamma
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solver::three_d::grid::SolidBox;
    use crate::solver::three_d::walldist::wall_faces;

    /// A box of 12 x 8 x 6 cubes of side 0.1 with a body floor (`j < 2`, every `i`: `Part::Body`) and a fin on it (`i` 6..10, `j` 2..6, `k` 2..3: `Part::Fin`, chord `x` 0.6 to 1.0).
    fn grid() -> (Grid3, Vec<bool>) {
        let n = [12usize, 8, 6];
        let (mut x, mut y, mut z) = (vec![], vec![], vec![]);
        for k in 0..=n[2] {
            for j in 0..=n[1] {
                for i in 0..=n[0] {
                    x.push(0.1 * i as f64);
                    y.push(0.1 * j as f64);
                    z.push(0.1 * k as f64);
                }
            }
        }
        let mut g = Grid3::try_from_nodes(n[0], n[1], n[2], x, y, z).unwrap();
        g.mark_solid(SolidBox { i: 0..12, j: 0..2, k: 0..6 }, Some(Part::Body(0)));
        g.mark_solid(SolidBox { i: 6..10, j: 2..6, k: 2..3 }, Some(Part::Fin(0)));
        let solid = (0..g.part.len()).map(|c| g.part[c] != crate::solver::three_d::grid::PART_FLUID).collect();
        (g, solid)
    }

    /// The field is the property of the nearest wall: body walls laminar upstream of `x_tr`, fin walls upstream of the chord fraction of their row; no transition (`0`, `0`) is an
    /// empty field (the fully turbulent solver, untouched).
    #[test]
    fn gamma_follows_the_nearest_wall_station() {
        let (g, solid) = grid();
        let faces = wall_faces(&g, &solid);
        assert!(gamma_field(&g, &solid, &faces, Transition { x_tr: 0.0, fin_frac: 0.0 }).is_empty());
        let at = |gm: &[f64], i, j, k| gm[g.cell(i, j, k)];
        // body only (fin turbulent from the leading edge): cells above the floor upstream of x = 0.5 are laminar, downstream turbulent
        let gm = gamma_field(&g, &solid, &faces, Transition { x_tr: 0.5, fin_frac: 0.0 });
        assert_eq!((at(&gm, 1, 2, 0), at(&gm, 4, 2, 0), at(&gm, 5, 2, 0), at(&gm, 9, 2, 0)), (0.0, 0.0, 1.0, 1.0));
        // the cells beside the fin (k = 1, nearest wall the fin side) are turbulent from the leading edge
        assert_eq!((at(&gm, 6, 3, 1), at(&gm, 9, 3, 1)), (1.0, 1.0));
        // the fin laminar over 0.5 of its chord (x 0.6 to 0.8) and the body trip behind it (x_tr = 0.1): the cells beside the fin follow the fin
        let gm = gamma_field(&g, &solid, &faces, Transition { x_tr: 0.1, fin_frac: 0.5 });
        assert_eq!((at(&gm, 6, 3, 1), at(&gm, 7, 3, 1), at(&gm, 8, 3, 1), at(&gm, 9, 3, 1)), (0.0, 0.0, 1.0, 1.0));
        assert_eq!((at(&gm, 7, 5, 1), at(&gm, 8, 5, 1)), (0.0, 1.0));
        // a fully laminar fin
        let gm = gamma_field(&g, &solid, &faces, Transition { x_tr: 0.1, fin_frac: 1.0 });
        assert_eq!((at(&gm, 6, 3, 1), at(&gm, 9, 3, 1), at(&gm, 11, 2, 0)), (0.0, 0.0, 1.0));
    }
}
