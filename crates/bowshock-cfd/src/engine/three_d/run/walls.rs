//! Wall faces of a 3-D grid, their wall pressure and shear, and the wall diagnostics `y+` and the base pressure coefficient.

use crate::engine::three_d::case::Case3;
use crate::engine::three_d::run::forces::{wall_class, Wall, WallForces};
use crate::solver::three_d::gas::{cons_to_prim3, Cons3};
use crate::solver::three_d::grid::{Face3, Grid3, Part, PART_FLUID};
use crate::solver::three_d::solver::Solver3;

/// One wall face for the force integration: its class, the part of the wall behind it, the first fluid cell `a`, the fluid cell `b` behind it (if any), the
/// face, `sign` (+1 when the face normal points into the body) and the four nodes `(i, j, k)` of the face in the order [`Grid3`] builds its faces from.
#[derive(Clone, Debug)]
pub(crate) struct WallFaceRef {
    pub class: Wall,
    pub part: Part,
    pub corners: [(usize, usize, usize); 4],
    pub a: usize,
    pub b: Option<usize>,
    pub face: Face3,
    pub sign: f64,
}

/// The wall faces of `g` in the order the force integration visits them: the `j = 0` boundary faces inside the grid's `wall_j0` runs (not on the axis) and
/// every face between a fluid cell and a wall cell (a solid cell that has a part; dead cells are no walls). The GPU runner builds its device face list from it.
pub(crate) fn wall_faces(g: &Grid3) -> Vec<WallFaceRef> {
    let (ni, nj, nk) = (g.ni, g.nj, g.nk);
    let solid = |i: usize, j: usize, k: usize| g.is_solid(i, j, k);
    let mut list: Vec<WallFaceRef> = Vec::new();
    let j0_part: Vec<Option<Part>> = (0..ni).map(|i| g.wall_j0.iter().find(|(r, _)| r.contains(&i)).map(|(_, p)| *p)).collect();
    for k in 0..nk {
        for i in 0..ni {
            let Some(part) = j0_part[i] else { continue };
            // normal points into the fluid: into the body is its negative
            if !solid(i, 0, k) && !g.is_axis(i, 0) {
                let (a, b) = (g.cell(i, 0, k), (nj > 1 && !solid(i, 1, k)).then(|| g.cell(i, 1, k)));
                let corners = [(i, 0, k), (i, 0, k + 1), (i + 1, 0, k + 1), (i + 1, 0, k)];
                list.push(WallFaceRef { class: wall_class(part, 1, false), part, corners, a, b, face: g.jface[k * (nj + 1) * ni + i], sign: -1.0 });
            }
        }
    }
    // the faces of direction `dir` (0, 1, 2 = `i`, `j`, `k`) between a fluid and a wall cell: `sign` +1 when the face normal points into the body, `b` the fluid cell behind `a`
    let mut between = |dir: usize, at: [usize; 3], face: &Face3, corners: [(usize, usize, usize); 4]| {
        let n = [ni, nj, nk][dir];
        let node_at = |d: isize| -> (usize, usize, usize) {
            let mut c = at;
            c[dir] = (c[dir] as isize + d) as usize;
            (c[0], c[1], c[2])
        };
        let solid_at = |d: isize| {
            let (i, j, k) = node_at(d);
            solid(i, j, k)
        };
        let cell_at = |d: isize| {
            let (i, j, k) = node_at(d);
            g.cell(i, j, k)
        };
        let part_at = |d: isize| {
            let (i, j, k) = node_at(d);
            g.part_of(i, j, k)
        };
        if let (false, Some(part)) = (solid_at(-1), part_at(0)) {
            let b = (at[dir] >= 2 && !solid_at(-2)).then(|| cell_at(-2));
            list.push(WallFaceRef { class: wall_class(part, dir, false), part, corners, a: cell_at(-1), b, face: *face, sign: 1.0 });
        } else if let (Some(part), false) = (part_at(-1), solid_at(0)) {
            let b = (at[dir] + 1 < n && !solid_at(1)).then(|| cell_at(1));
            list.push(WallFaceRef { class: wall_class(part, dir, true), part, corners, a: cell_at(0), b, face: *face, sign: -1.0 });
        }
    };
    for k in 0..nk {
        for j in 0..nj {
            for i in 1..ni {
                between(0, [i, j, k], &g.iface[(k * nj + j) * (ni + 1) + i], [(i, j, k), (i, j + 1, k), (i, j + 1, k + 1), (i, j, k + 1)]);
            }
        }
    }
    for k in 0..nk {
        for j in 1..nj {
            for i in 0..ni {
                between(1, [i, j, k], &g.jface[(k * (nj + 1) + j) * ni + i], [(i, j, k), (i, j, k + 1), (i + 1, j, k + 1), (i + 1, j, k)]);
            }
        }
    }
    for k in 1..nk {
        for j in 0..nj {
            for i in 0..ni {
                between(2, [i, j, k], &g.kface[(k * nj + j) * ni + i], [(i, j, k), (i + 1, j, k), (i + 1, j + 1, k), (i, j + 1, k)]);
            }
        }
    }
    list
}

/// Wall forces of the state `u` of `g` by class over the faces of [`wall_faces`]; faces with centroid `x > x_max` are left out except the base.
pub fn wall_forces(g: &Grid3, u: &[Cons3], p_inf: f64, x_max: f64) -> WallForces {
    let mut acc = WallForces::default();
    for w in wall_samples(g, u) {
        let (f, class) = (&w.face, w.class);
        if f.c[0] > x_max + 1e-9 && class != Wall::Base {
            continue;
        }
        let d = (w.pw - p_inf) * f.area * w.sign;
        acc.add(class, [d * f.n[0], d * f.n[2], d * f.n[2] * f.c[0]]);
    }
    acc
}

/// A wall face with the wall pressure of the state: `pw = p0 + (p0 - p1) d0 / (d1 - d0)`, `p0`, `p1` the pressures of the first two fluid cells normal to the
/// wall and `d` their distances from the face centre; the first-cell pressure when the second cell is solid or outside the grid.
#[derive(Clone, Debug)]
pub struct WallSample {
    pub class: Wall,
    pub face: Face3,
    /// +1 when the face normal points into the body.
    pub sign: f64,
    pub pw: f64,
    /// Pressure of the first fluid cell.
    pub p0: f64,
}

/// The wall pressure of the wall face `w` in the state whose cell pressures are `p`: `pw = p0 + (p0 - p1) d0 / (d1 - d0)` (see [`WallSample`]). The one rule
/// the force integration and the viewer's wall field share.
pub(crate) fn wall_pressure(g: &Grid3, w: &WallFaceRef, p: impl Fn(usize) -> f64) -> f64 {
    let dist = |c: usize, f: &Face3| {
        let x = g.xc[c];
        ((x[0] - f.c[0]).powi(2) + (x[1] - f.c[1]).powi(2) + (x[2] - f.c[2]).powi(2)).sqrt()
    };
    let p0 = p(w.a);
    match w.b {
        Some(b) => {
            let (d0, d1) = (dist(w.a, &w.face), dist(b, &w.face));
            p0 + (p0 - p(b)) * d0 / (d1 - d0)
        }
        None => p0,
    }
}

/// The [`wall_faces`] of `g` with their wall pressures in the state `u` (index `Grid3::cell`).
pub fn wall_samples(g: &Grid3, u: &[Cons3]) -> Vec<WallSample> {
    let p = |c: usize| cons_to_prim3(&u[c])[4];
    wall_faces(g)
        .into_iter()
        .map(|w| {
            let pw = wall_pressure(g, &w, p);
            WallSample { class: w.class, face: w.face, sign: w.sign, pw, p0: p(w.a) }
        })
        .collect()
}

/// The shear force of the no-slip wall faces of a viscous solver per wall class: `Solver3::wall_tractions` (force per area the fluid exerts on the wall) times
/// the face area, `[Fx, Fz, Mz]` with `Mz = x Fz` at the face centre; faces with centroid `x > x_max` are left out except the base. Empty for Euler.
pub fn wall_shear(s: &Solver3, x_max: f64) -> Vec<(Wall, [f64; 3])> {
    let t = s.wall_tractions();
    if t.is_empty() {
        return Vec::new();
    }
    let g = &s.grid;
    let class_of = wall_classes(g);
    let mut acc = WallForces::default();
    for tr in &t {
        let [i, j, k] = tr.idx;
        let Some(&class) = class_of.get(&(tr.dir, i, j, k)) else { continue };
        let f = face_at(g, tr.dir, i, j, k);
        if f.c[0] > x_max + 1e-9 && class != Wall::Base {
            continue;
        }
        let d = [tr.tau[0] * tr.area, tr.tau[2] * tr.area];
        acc.add_shear(class, [d[0], d[1], d[1] * f.c[0]]);
    }
    acc.shear
}

/// The wall forces of the solver state: the pressure of [`wall_forces`] and, for a viscous solver, the shear of [`wall_shear`].
pub(super) fn wall_forces_on(s: &Solver3, x_max: f64) -> WallForces {
    let mut w = wall_forces(&s.grid, &s.u, s.cfg.freestream[4], x_max);
    w.shear = wall_shear(s, x_max);
    w
}

/// `(family, i, j, k)` of every wall face of the grid -> its class: the key is the first node of the face, which is its index in its family
/// (`Grid3::{iface, jface, kface}`: `(k nj + j)(ni + 1) + i`, `(k (nj + 1) + j) ni + i`, `(k nj + j) ni + i`).
pub(crate) fn wall_classes(g: &Grid3) -> std::collections::HashMap<(usize, usize, usize, usize), Wall> {
    wall_faces(g)
        .into_iter()
        .map(|w| {
            let c = w.corners;
            let dir = if c.iter().all(|n| n.0 == c[0].0) {
                0
            } else if c.iter().all(|n| n.1 == c[0].1) {
                1
            } else {
                2
            };
            ((dir, c[0].0, c[0].1, c[0].2), w.class)
        })
        .collect()
}

fn face_at(g: &Grid3, dir: usize, i: usize, j: usize, k: usize) -> Face3 {
    match dir {
        0 => g.iface[(k * g.nj + j) * (g.ni + 1) + i],
        1 => g.jface[(k * (g.nj + 1) + j) * g.ni + i],
        _ => g.kface[(k * g.nj + j) * g.ni + i],
    }
}

/// Largest `y+` of the resolved streamwise no-slip walls (faces with normal `j` or `k`: body surface and fin sides; not the `i` faces of the base and blunt fin edges, nor the fin tips,
/// whose far-field cell has `y+` in the thousands by design; [`y_plus_max_of`] gives them): `d_n sqrt(rho |tau|) / mu` of the first cell, `0` for Euler.
pub fn y_plus_max(s: &Solver3) -> f64 {
    y_plus_max_of(s, |w| w != Wall::FinTip)
}

/// [`y_plus_max`] over the faces of the wall classes for which `keep` holds (the body surface, the fin sides, the fin tips).
pub fn y_plus_max_of(s: &Solver3, keep: impl Fn(Wall) -> bool) -> f64 {
    y_plus_at(s).into_iter().filter(|w| keep(w.4)).map(|w| w.0).fold(0.0, f64::max)
}

/// The `y+` of the first cell at every streamwise no-slip wall face: `(y+, family, [i, j, k] of the face, first fluid cell, wall class)`; empty for Euler.
pub fn y_plus_at(s: &Solver3) -> Vec<(f64, usize, [usize; 3], usize, Wall)> {
    let Some(rans) = s.rans() else { return Vec::new() };
    let g = &s.grid;
    let classes = wall_classes(g);
    let mut out = Vec::new();
    for t in s.wall_tractions() {
        if t.dir == 0 {
            continue;
        }
        let [i, j, k] = t.idx;
        let Some(&class) = classes.get(&(t.dir, i, j, k)) else { continue };
        let f = face_at(g, t.dir, i, j, k);
        // the fluid cell of the face: the cell at the face's own index, or the one below it
        let own = g.cell(i.min(g.ni - 1), j.min(g.nj - 1), k.min(g.nk - 1));
        let cell = if g.part[own] == PART_FLUID {
            own
        } else if t.dir == 1 {
            g.cell(i, j - 1, k)
        } else {
            g.cell(i, j, k - 1)
        };
        let x = g.xc[cell];
        let d_n = ((x[0] - f.c[0]) * t.n[0] + (x[1] - f.c[1]) * t.n[1] + (x[2] - f.c[2]) * t.n[2]).abs();
        let tau = (t.tau[0] * t.tau[0] + t.tau[1] * t.tau[1] + t.tau[2] * t.tau[2]).sqrt();
        out.push((d_n * (s.u[cell][0] * tau).sqrt() / rans.mu[cell], t.dir, t.idx, cell, class));
    }
    out
}

/// Mean pressure coefficient of the base face (area weighted over the `Wall::Base` faces, wall pressure as the force integration has it); `NaN` without a base.
pub fn base_cp(case: &Case3, s: &Solver3) -> f64 {
    let p_inf = s.cfg.freestream[4];
    let q = 0.5 * case.mach * case.mach;
    let (mut num, mut den) = (0.0, 0.0);
    for w in wall_samples(&s.grid, &s.u) {
        if w.class == Wall::Base {
            let a = w.face.area * w.face.n[0].abs();
            num += (w.pw - p_inf) * a;
            den += a;
        }
    }
    if den > 0.0 {
        num / den / q
    } else {
        f64::NAN
    }
}
