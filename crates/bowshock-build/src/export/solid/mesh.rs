//! Indexed triangle meshes and solids of revolution (the lathe).

use super::*;

/// An indexed triangle mesh, mm.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

pub fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `a` scaled to length 1 (`+z` when it has none).
pub fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = dot3(a, a).sqrt();
    if l > 0.0 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

impl Mesh {
    pub(super) fn push(&mut self, v: [f64; 3]) -> u32 {
        self.vertices.push(v);
        (self.vertices.len() - 1) as u32
    }

    /// Adds triangle `t`, turned round if its normal points against `outward`.
    pub(super) fn push_triangle(&mut self, t: [u32; 3], outward: [f64; 3]) {
        let v = |i: u32| self.vertices[i as usize];
        let n = cross3(sub(v(t[1]), v(t[0])), sub(v(t[2]), v(t[0])));
        if dot3(n, n) <= 0.0 {
            return;
        }
        self.triangles.push(if dot3(n, outward) < 0.0 { [t[0], t[2], t[1]] } else { t });
    }

    /// Adds every triangle of `other` (a separate shell).
    pub fn append(&mut self, other: &Mesh) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&other.vertices);
        self.triangles.extend(other.triangles.iter().map(|t| t.map(|i| i + base)));
    }

    /// The least and greatest corner of the mesh, `None` when it is empty.
    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        let first = *self.vertices.first()?;
        Some(self.vertices.iter().fold((first, first), |(lo, hi), v| (std::array::from_fn(|i| lo[i].min(v[i])), std::array::from_fn(|i| hi[i].max(v[i])))))
    }

    /// Moves every vertex by `d`.
    pub fn translate(&mut self, d: [f64; 3]) {
        for v in &mut self.vertices {
            *v = [v[0] + d[0], v[1] + d[1], v[2] + d[2]];
        }
    }

    /// Turns the mesh half a turn about the X axis, `(x, y, z) -> (x, -y, -z)`: the axis' ends swap and the handedness stays.
    pub(super) fn flip_axis(&mut self) {
        for v in &mut self.vertices {
            *v = [v[0], -v[1], -v[2]];
        }
    }

    /// Moves the mesh so its bounding box starts at the origin.
    pub(super) fn move_to_origin(&mut self) {
        if let Some((lo, _)) = self.bounds() {
            self.translate([-lo[0], -lo[1], -lo[2]]);
        }
    }

    /// The enclosed volume, mm³ (negative for a mesh wound inside out).
    pub fn volume(&self) -> f64 {
        self.triangles
            .iter()
            .map(|t| {
                let v = |i: u32| self.vertices[i as usize];
                dot3(v(t[0]), cross3(v(t[1]), v(t[2]))) / 6.0
            })
            .sum()
    }

    /// Whether every edge is used by exactly two triangles, once in each direction: a closed, consistently wound surface.
    pub fn is_watertight(&self) -> bool {
        use std::collections::HashMap;
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        for t in &self.triangles {
            for i in 0..3 {
                *edges.entry((t[i], t[(i + 1) % 3])).or_default() += 1;
            }
        }
        !edges.is_empty() && edges.iter().all(|(&(a, b), &n)| n == 1 && edges.get(&(b, a)) == Some(&1))
    }

    /// How many separate shells the mesh has (triangles that share a vertex are one shell).
    pub fn shells(&self) -> usize {
        let mut parent: Vec<usize> = (0..self.vertices.len()).collect();
        fn find(parent: &mut [usize], mut i: usize) -> usize {
            while parent[i] != i {
                parent[i] = parent[parent[i]];
                i = parent[i];
            }
            i
        }
        let mut used = vec![false; self.vertices.len()];
        for t in &self.triangles {
            for &i in t {
                used[i as usize] = true;
            }
            for (a, b) in [(t[0], t[1]), (t[1], t[2])] {
                let (ra, rb) = (find(&mut parent, a as usize), find(&mut parent, b as usize));
                parent[rb] = ra;
            }
        }
        (0..self.vertices.len()).filter(|&i| used[i] && find(&mut parent, i) == i).count()
    }
}

/// `profile` without a vertex repeated next to itself (the wrap-around included), points within [`AXIS`] of the axis put on it.
pub(super) fn clean(profile: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(profile.len());
    for &(r, z) in profile {
        let p = (if r.abs() <= AXIS { 0.0 } else { r }, z);
        if out.last().is_none_or(|q| (q.0 - p.0).abs() > 1e-9 || (q.1 - p.1).abs() > 1e-9) {
            out.push(p);
        }
    }
    while out.len() > 1 && (out[0].0 - out[out.len() - 1].0).abs() <= 1e-9 && (out[0].1 - out[out.len() - 1].1).abs() <= 1e-9 {
        out.pop();
    }
    out
}

pub(super) fn area2(points: &[(f64, f64)]) -> f64 {
    (0..points.len()).map(|i| (points[i].0 * points[(i + 1) % points.len()].1) - (points[(i + 1) % points.len()].0 * points[i].1)).sum()
}

/// The solid swept by the closed `profile` of `(radius, z)` points turned once about the Z axis. The profile is one simple loop in
/// the half plane of positive radius; the parts of it on the axis are not drawn.
pub fn lathe(profile: &[(f64, f64)]) -> Mesh {
    let mut pts = clean(profile);
    if pts.len() < 3 {
        return Mesh::default();
    }
    if area2(&pts) < 0.0 {
        pts.reverse();
    }
    let angles: Vec<(f64, f64)> = (0..SEGMENTS)
        .map(|j| {
            let (s, c) = (TAU * j as f64 / SEGMENTS as f64).sin_cos();
            (if c.abs() < 1e-12 { 0.0 } else { c }, if s.abs() < 1e-12 { 0.0 } else { s })
        })
        .collect();
    let mut mesh = Mesh::default();
    let rings: Vec<Vec<u32>> = pts
        .iter()
        .map(|&(r, z)| if r == 0.0 { vec![mesh.push([0.0, 0.0, z])] } else { angles.iter().map(|&(c, s)| mesh.push([r * c, r * s, z])).collect() })
        .collect();
    let at = |ring: &[u32], j: usize| if ring.len() == 1 { ring[0] } else { ring[j] };
    for k in 0..pts.len() {
        let (a, b) = (pts[k], pts[(k + 1) % pts.len()]);
        if a.0 == 0.0 && b.0 == 0.0 {
            continue;
        }
        let (ra, rb) = (&rings[k], &rings[(k + 1) % pts.len()]);
        // The outward side of an edge of a counter-clockwise loop is on its right: `(dz, -dr)` in the (radius, z) plane.
        let (dr, dz) = (b.0 - a.0, b.1 - a.1);
        for j in 0..SEGMENTS {
            let j1 = (j + 1) % SEGMENTS;
            let mid = TAU * (j as f64 + 0.5) / SEGMENTS as f64;
            let outward = [dz * mid.cos(), dz * mid.sin(), -dr];
            let (a0, a1, b0, b1) = (at(ra, j), at(ra, j1), at(rb, j), at(rb, j1));
            if a.0 == 0.0 {
                mesh.push_triangle([a0, b0, b1], outward);
            } else if b.0 == 0.0 {
                mesh.push_triangle([a0, a1, b0], outward);
            } else {
                mesh.push_triangle([a0, a1, b1], outward);
                mesh.push_triangle([a0, b1, b0], outward);
            }
        }
    }
    mesh
}
