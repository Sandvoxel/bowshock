//! What a [`Prepared3`](super::Prepared3) derives from its field: the colour ranges, the wall mesh, the vehicle's bounds and the sheet meshes.

use super::super::map::{quantile, GRADIENT_FLOOR, SCHLIEREN_DECADES};
use super::mesh::{SheetMesh, SheetVertex, WallMesh, WallVertex};
use super::window::Window;
use super::{world, NEXT_ID};
use bowshock_cfd::{Field3, Part, Tile};
use std::collections::HashMap;
use std::sync::atomic::Ordering;

pub(super) fn cell_values(f: &Field3, i: usize, j: usize, k: usize) -> [f32; 4] {
    let c = f.cell_index(i, j, k);
    if f.solid[c] {
        return [f32::NAN; 4];
    }
    [f.mach_number(c), f.pressure_coefficient(c), f.density_gradient_at(i, j, k).max(GRADIENT_FLOOR).log10(), f.eddy_ratio.get(c).copied().unwrap_or(0.0)]
}

pub(super) fn scalar_ranges(f: &Field3) -> [(f32, f32); 4] {
    let (mut mach_max, mut cp_max) = (0.0f32, 0.0f32);
    let mut eddy: Vec<f32> = Vec::new();
    for c in 0..f.cells() {
        if f.solid[c] {
            continue;
        }
        let (m, cp) = (f.mach_number(c), f.pressure_coefficient(c));
        if m.is_finite() {
            mach_max = mach_max.max(m);
        }
        if cp.is_finite() {
            cp_max = cp_max.max(cp.abs());
        }
        if let Some(&e) = f.eddy_ratio.get(c) {
            if e.is_finite() {
                eddy.push(e);
            }
        }
    }
    // the 95th percentile of the fluid cells sets the top (the wake's ratios in the thousands would leave the boundary layers one colour), rounded up
    let eddy_max = quantile(&mut eddy, 0.95).map_or(0.0, |top| {
        let decade = 10f32.powf(top.max(1.0).log10().floor());
        (top / decade).ceil() * decade
    });
    // the schlieren range from a thin sample of the cells: the gradient is the one costly scalar
    let step = ((f.cells() as f32 / 40_000.0).cbrt().ceil() as usize).max(1);
    let mut g: Vec<f32> = Vec::new();
    for k in (0..f.nk).step_by(step) {
        for j in (0..f.nj).step_by(step) {
            for i in (0..f.ni).step_by(step) {
                let v = f.density_gradient_at(i, j, k);
                if v.is_finite() {
                    g.push(v);
                }
            }
        }
    }
    // the strongest gradients (a shock in one cell) set the top; the last half per cent is left to saturate
    let top = quantile(&mut g, 0.995).unwrap_or(1.0);
    let hi = top.max(10.0).log10();
    let cp = ((cp_max * 10.0).ceil() / 10.0).max(0.2);
    [(0.0, ((mach_max * 4.0).ceil() / 4.0).max(1.0)), (-cp, cp), (hi - SCHLIEREN_DECADES, hi), (0.0, eddy_max.max(1.0))]
}

/// The colour ranges of the wall scalars: Cp symmetric about 0 and |Cf| from 0, each holding 95 % of the wall faces so that the blunt fin edges
/// and the nose tip do not set the scale.
pub(super) fn wall_ranges_of(f: &Field3) -> [(f32, f32); 2] {
    let body = || f.walls.iter().filter(|w| w.part != Part::Other);
    let mut cp: Vec<f32> = body().map(|w| w.cp.abs()).filter(|c| c.is_finite()).collect();
    let top = quantile(&mut cp, 0.95).unwrap_or(0.0);
    let mut cf: Vec<f32> = body().map(|w| w.cf.iter().map(|c| c * c).sum::<f32>().sqrt()).filter(|c| c.is_finite()).collect();
    let cf_max = quantile(&mut cf, 0.95).unwrap_or(0.0);
    let cp = ((top * 20.0).ceil() / 20.0).max(0.05);
    [(-cp, cp), (0.0, if cf_max > 0.0 { cf_max } else { 1e-3 })]
}

pub(super) fn wall_mesh(f: &Field3) -> WallMesh {
    #[derive(Default, Clone, Copy)]
    struct Acc {
        normal: [f32; 3],
        cp: f32,
        cf: f32,
        n: f32,
    }
    let mut index: HashMap<(u32, Part), u32> = HashMap::new();
    let mut accs: Vec<Acc> = Vec::new();
    let mut sources: Vec<u32> = Vec::new();
    let mut mesh = WallMesh::default();
    let area = |nodes: [u32; 4]| {
        let p = |n: u32| f.nodes[n as usize];
        let (a, b) = ([0, 1, 2].map(|m| p(nodes[2])[m] - p(nodes[0])[m]), [0, 1, 2].map(|m| p(nodes[3])[m] - p(nodes[1])[m]));
        [0.5 * (a[1] * b[2] - a[2] * b[1]), 0.5 * (a[2] * b[0] - a[0] * b[2]), 0.5 * (a[0] * b[1] - a[1] * b[0])]
    };
    for pass in 0..2 {
        for (fi, w) in f.walls.iter().enumerate() {
            if (w.part == Part::Other) != (pass == 1) {
                continue;
            }
            let a = area(w.nodes);
            let cf = w.cf.iter().map(|c| c * c).sum::<f32>().sqrt();
            let mut ids = [0u32; 4];
            for (slot, &n) in w.nodes.iter().enumerate() {
                let id = *index.entry((n, w.part)).or_insert_with(|| {
                    accs.push(Acc::default());
                    sources.push(n);
                    (accs.len() - 1) as u32
                });
                let acc = &mut accs[id as usize];
                for m in 0..3 {
                    acc.normal[m] += a[m];
                }
                acc.cp += w.cp;
                acc.cf += cf;
                acc.n += 1.0;
                ids[slot] = id;
            }
            mesh.triangles.extend([ids[0], ids[1], ids[2], ids[0], ids[2], ids[3]]);
            mesh.face_of.extend([fi as u32, fi as u32]);
        }
        if pass == 0 {
            mesh.body_indices = mesh.triangles.len() as u32;
        }
    }
    mesh.vertices = accs
        .iter()
        .zip(&sources)
        .map(|(a, &n)| {
            let len = a.normal.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-30);
            WallVertex { pos: f.nodes[n as usize], normal: a.normal.map(|c| c / len), values: [a.cp / a.n, a.cf / a.n] }
        })
        .collect();
    mesh
}

/// The box of the vehicle's wall nodes over all tiles, in the world frame.
pub(super) fn bounds_of(f: &Field3, tiles: &[Tile]) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    let mut grow = |p: [f32; 3]| {
        for t in tiles {
            let q = world(t.apply(p));
            for a in 0..3 {
                lo[a] = lo[a].min(q[a]);
                hi[a] = hi[a].max(q[a]);
            }
        }
    };
    let mut any = false;
    for w in f.walls.iter().filter(|w| w.part != Part::Other) {
        any = true;
        for &n in &w.nodes {
            grow(f.nodes[n as usize]);
        }
    }
    if !any {
        let (a, b) = f.bounds();
        for c in 0..8 {
            grow([if c & 1 == 0 { a[0] } else { b[0] }, if c & 2 == 0 { a[1] } else { b[1] }, if c & 4 == 0 { a[2] } else { b[2] }]);
        }
    }
    (lo, hi)
}

/// The mean of the finite values of `cells` (each of four scalars separately; NaN when there is none).
fn mean_of(cells: impl IntoIterator<Item = [f32; 4]>) -> [f32; 4] {
    let (mut sum, mut n) = ([0.0f32; 4], 0u32);
    for v in cells.into_iter().filter(|v| v[0].is_finite()) {
        sum.iter_mut().zip(v).for_each(|(s, v)| *s += v);
        n += 1;
    }
    if n == 0 {
        [f32::NAN; 4]
    } else {
        sum.map(|s| s / n as f32)
    }
}

/// Mid-surface point between nodes `a` and `b`.
pub(super) fn mid(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|m| 0.5 * (a[m] + b[m]))
}

/// A sheet over the `nu x nv` cells of a layer: `cell(u, v)` is a cell's `(i, j, k)` and `node(u, v)` the mid-surface point of a node. A node takes the
/// mean of the flow cells around it; flow cells that touch `window` get two triangles.
fn layer_sheet(
    f: &Field3,
    (nu, nv): (usize, usize),
    cell: impl Fn(usize, usize) -> (usize, usize, usize),
    node: impl Fn(usize, usize) -> [f32; 3],
    window: Window,
) -> SheetMesh {
    let values: Vec<[f32; 4]> = (0..nu * nv)
        .map(|c| {
            let (i, j, k) = cell(c % nu, c / nu);
            cell_values(f, i, j, k)
        })
        .collect();
    let mut mesh = SheetMesh { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), vertices: Vec::with_capacity((nu + 1) * (nv + 1)), ..Default::default() };
    for v in 0..=nv {
        for u in 0..=nu {
            let around = [(u.wrapping_sub(1), v.wrapping_sub(1)), (u, v.wrapping_sub(1)), (u.wrapping_sub(1), v), (u, v)]
                .into_iter()
                .filter(|&(cu, cv)| cu < nu && cv < nv)
                .map(|(cu, cv)| values[cv * nu + cu]);
            mesh.vertices.push(SheetVertex { pos: node(u, v), values: mean_of(around) });
        }
    }
    let vertex = |u: usize, v: usize| (v * (nu + 1) + u) as u32;
    for v in 0..nv {
        for u in 0..nu {
            let (i, j, k) = cell(u, v);
            let index = f.cell_index(i, j, k);
            if f.solid[index] {
                continue;
            }
            let (a, b, c, d) = (vertex(u, v), vertex(u + 1, v), vertex(u + 1, v + 1), vertex(u, v + 1));
            if !window.overlaps([a, b, c, d].map(|n| mesh.vertices[n as usize].pos)) {
                continue;
            }
            mesh.triangles.extend([a, b, c, a, c, d]);
            mesh.cell_of.extend([index as u32; 2]);
        }
    }
    mesh
}

/// The meridian sheet: cell layer `k` around the axis.
pub(super) fn meridian_sheet(f: &Field3, k: usize, window: Window) -> SheetMesh {
    layer_sheet(f, (f.ni, f.nj), |i, j| (i, j, k), |i, j| mid(f.node(i, j, k), f.node(i, j, k + 1)), window)
}

/// The cross-flow sheet: cell layer `i` along the axis.
pub(super) fn cross_sheet(f: &Field3, i: usize, window: Window) -> SheetMesh {
    layer_sheet(f, (f.nj, f.nk), |j, k| (i, j, k), |j, k| mid(f.node(i, j, k), f.node(i + 1, j, k)), window)
}
