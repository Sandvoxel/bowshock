//! Watertight solids of the parts a user 3D prints, built from the model's own geometry (not from the viewport's mesh, which holds
//! parts a hair inside what they sit in): a nose cone or transition as a surface of revolution of one closed profile, with its
//! shoulders, the ring that joins a shoulder to the body (or the lip of a shoulder printed apart), an eye-bolt hole, an open tip and
//! the split to a print bed's height; and a flat plate (a fin, a ring, a bulkhead, a bay's disc) as an outline with round holes
//! extruded to the part's thickness.
//!
//! Everything is in millimetres in the print frame: each piece's bounding box starts at the origin, an axisymmetric part stands
//! with its axis along +Z (a nose with its tip up, a shoulder with its end down) and a plate lies flat on the XY plane. Every mesh is
//! indexed (a vertex is shared by the triangles around it) and wound counter-clockwise seen from outside, so that every edge is
//! used once in each direction ([`Mesh::is_watertight`]).

use std::f64::consts::TAU;
use std::fmt::Write;

use bowshock_model::{Joint, PartId, PartKind, Pieces, PrintOptions, Rocket};

/// Facets around the axis of a revolved part (a multiple of 4, so the bounding box is the true diameter).
pub const SEGMENTS: usize = 96;
/// Facets of a round hole in a plate.
const HOLE_SEGMENTS: usize = 64;
/// A radius at or below this is on the axis, mm.
const AXIS: f64 = 1e-9;
/// Smallest bore a hollow part keeps open, mm.
const MIN_BORE: f64 = 0.1;
/// Space left between the plates laid out on the bed, mm.
pub const BED_GAP: f64 = 5.0;

/// An indexed triangle mesh, mm.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub vertices: Vec<[f64; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Mesh {
    fn push(&mut self, v: [f64; 3]) -> u32 {
        self.vertices.push(v);
        (self.vertices.len() - 1) as u32
    }

    /// Adds triangle `t`, turned round if its normal points against `outward`.
    fn push_triangle(&mut self, t: [u32; 3], outward: [f64; 3]) {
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
    fn flip_axis(&mut self) {
        for v in &mut self.vertices {
            *v = [v[0], -v[1], -v[2]];
        }
    }

    /// Moves the mesh so its bounding box starts at the origin.
    fn move_to_origin(&mut self) {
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
fn clean(profile: &[(f64, f64)]) -> Vec<(f64, f64)> {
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

fn area2(points: &[(f64, f64)]) -> f64 {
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

type P = (f64, f64);

fn cross(o: P, a: P, b: P) -> f64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

fn same(a: P, b: P) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

fn on_segment(a: P, b: P, p: P) -> bool {
    cross(a, b, p).abs() < 1e-9 && p.0 >= a.0.min(b.0) - 1e-9 && p.0 <= a.0.max(b.0) + 1e-9 && p.1 >= a.1.min(b.1) - 1e-9 && p.1 <= a.1.max(b.1) + 1e-9
}

/// Whether segment `h`–`v` is crossed or touched by segment `a`–`b` anywhere but at its own ends.
fn blocked(h: P, v: P, a: P, b: P) -> bool {
    if same(a, h) || same(a, v) || same(b, h) || same(b, v) {
        return false;
    }
    let (d1, d2, d3, d4) = (cross(a, b, h), cross(a, b, v), cross(h, v, a), cross(h, v, b));
    (d1 * d2 < 0.0 && d3 * d4 < 0.0) || on_segment(h, v, a) || on_segment(h, v, b)
}

fn inside(poly: &[P], p: P) -> bool {
    let mut inside = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

/// Triangles `(i, j, k)` over the points of `rings` (the points of every ring in order) that fill the first ring minus the others:
/// the first ring counter-clockwise, the rest clockwise and inside it, none touching. Each hole is joined to the outline by a
/// bridge and the result is cut into ears; a point of a bridge is used twice, by its own index.
fn triangulate(rings: &[Vec<P>]) -> Result<Vec<[usize; 3]>, String> {
    let fail = || "the outline could not be filled".to_string();
    let mut pool: Vec<P> = Vec::new();
    let mut index: Vec<Vec<usize>> = Vec::new();
    for ring in rings {
        let start = pool.len();
        pool.extend_from_slice(ring);
        index.push((start..pool.len()).collect());
    }
    let mut ring = index[0].clone();
    let mut holes: Vec<Vec<usize>> = index[1..].to_vec();
    holes.sort_by(|a, b| {
        let max = |h: &Vec<usize>| h.iter().map(|&i| pool[i].0).fold(f64::MIN, f64::max);
        max(b).total_cmp(&max(a))
    });
    while !holes.is_empty() {
        let hole = holes.remove(0);
        let hi = (0..hole.len()).max_by(|&a, &b| pool[hole[a]].0.total_cmp(&pool[hole[b]].0)).ok_or_else(fail)?;
        let h = pool[hole[hi]];
        let mut candidates: Vec<usize> = (0..ring.len()).collect();
        candidates.sort_by(|&a, &b| {
            let d = |c: usize| (pool[ring[c]].0 - h.0).powi(2) + (pool[ring[c]].1 - h.1).powi(2);
            d(a).total_cmp(&d(b))
        });
        let edges_of = |r: &[usize]| -> Vec<(P, P)> { (0..r.len()).map(|i| (pool[r[i]], pool[r[(i + 1) % r.len()]])).collect() };
        let mut edges = edges_of(&ring);
        edges.extend(edges_of(&hole));
        for other in &holes {
            edges.extend(edges_of(other));
        }
        let ring_points: Vec<P> = ring.iter().map(|&i| pool[i]).collect();
        let hole_points = |hh: &[usize]| -> Vec<P> { hh.iter().map(|&i| pool[i]).collect() };
        let found = candidates.into_iter().find(|&c| {
            let v = pool[ring[c]];
            let mid = ((h.0 + v.0) / 2.0, (h.1 + v.1) / 2.0);
            !edges.iter().any(|&(a, b)| blocked(h, v, a, b))
                && inside(&ring_points, mid)
                && !inside(&hole_points(&hole), mid)
                && !holes.iter().any(|o| inside(&hole_points(o), mid))
        });
        let c = found.ok_or_else(fail)?;
        let mut next = ring[..=c].to_vec();
        for k in 0..=hole.len() {
            next.push(hole[(hi + k) % hole.len()]);
        }
        next.push(ring[c]);
        next.extend_from_slice(&ring[c + 1..]);
        ring = next;
    }

    let n = ring.len();
    let mut prev: Vec<usize> = (0..n).map(|i| (i + n - 1) % n).collect();
    let mut next: Vec<usize> = (0..n).map(|i| (i + 1) % n).collect();
    let p = |i: usize| pool[ring[i]];
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let (mut alive, mut cur, mut stall, mut lenient) = (n, 0usize, 0usize, false);
    while alive > 3 {
        let (a, b, c) = (prev[cur], cur, next[cur]);
        let turn = cross(p(a), p(b), p(c));
        let convex = turn > 1e-9 || (lenient && turn >= -1e-9);
        let blocked = convex && {
            let mut w = next[c];
            let mut hit = false;
            while w != a {
                let q = p(w);
                let corner = [a, b, c].iter().any(|&k| ring[k] == ring[w] || same(p(k), q));
                if !corner && cross(p(prev[w]), q, p(next[w])) <= 1e-9 {
                    let (d1, d2, d3) = (cross(p(a), p(b), q), cross(p(b), p(c), q), cross(p(c), p(a), q));
                    if d1 >= -1e-9 && d2 >= -1e-9 && d3 >= -1e-9 {
                        hit = true;
                        break;
                    }
                }
                w = next[w];
            }
            hit
        };
        if convex && !blocked {
            out.push([ring[a], ring[b], ring[c]]);
            next[a] = c;
            prev[c] = a;
            alive -= 1;
            cur = a;
            stall = 0;
        } else {
            cur = next[cur];
            stall += 1;
            if stall > alive {
                if lenient {
                    return Err(fail());
                }
                lenient = true;
                stall = 0;
            }
        }
    }
    let (a, b, c) = (prev[cur], cur, next[cur]);
    out.push([ring[a], ring[b], ring[c]]);
    Ok(out)
}

/// A flat part: the loop of its outline and its round holes, mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    /// The outline, each ring a closed polygon without its first point repeated at the end.
    pub outline: Vec<Vec<(f64, f64)>>,
    /// Round holes: centre and radius.
    pub holes: Vec<((f64, f64), f64)>,
}

/// `ring` as a counter-clockwise (`ccw`) or clockwise loop without a repeated end point.
fn oriented(ring: &[P], ccw: bool) -> Vec<P> {
    let mut r = clean(ring);
    if (area2(&r) > 0.0) != ccw {
        r.reverse();
    }
    r
}

/// The solid of `outer` minus `holes` (loops inside it) pushed `thickness` up from the XY plane.
fn extrude(outer: &[P], holes: &[Vec<P>], thickness: f64) -> Result<Mesh, String> {
    let mut rings = vec![oriented(outer, true)];
    rings.extend(holes.iter().map(|h| oriented(h, false)));
    if rings.iter().any(|r| r.len() < 3) {
        return Err("the outline has fewer than three corners".to_string());
    }
    let tris = triangulate(&rings)?;
    let pool: Vec<P> = rings.iter().flatten().copied().collect();
    let n = pool.len() as u32;
    let mut mesh = Mesh::default();
    for &(x, y) in &pool {
        mesh.push([x, y, 0.0]);
    }
    for &(x, y) in &pool {
        mesh.push([x, y, thickness]);
    }
    for t in &tris {
        mesh.push_triangle([t[0] as u32 + n, t[1] as u32 + n, t[2] as u32 + n], [0.0, 0.0, 1.0]);
        mesh.push_triangle([t[0] as u32, t[1] as u32, t[2] as u32], [0.0, 0.0, -1.0]);
    }
    let mut start = 0u32;
    for ring in &rings {
        let m = ring.len() as u32;
        for i in 0..m {
            let (p, q) = (start + i, start + (i + 1) % m);
            let (dx, dy) = (ring[((i + 1) % m) as usize].0 - ring[i as usize].0, ring[((i + 1) % m) as usize].1 - ring[i as usize].1);
            // The right of an edge of a counter-clockwise loop (a clockwise hole's right is the hole): away from the material.
            let outward = [dy, -dx, 0.0];
            mesh.push_triangle([p, q, q + n], outward);
            mesh.push_triangle([p, q + n, p + n], outward);
        }
        start += m;
    }
    Ok(mesh)
}

/// The cross-section through the axis of a piece that is a solid of revolution, in the piece's print frame.
#[derive(Clone, Debug)]
pub struct Section {
    /// The closed loop of `(radius, height)` points of the material.
    pub profile: Vec<(f64, f64)>,
    /// The widest radius: the axis stands this far from the two sides of the piece's bounding box.
    pub radius: f64,
}

/// One part of the export: the file's name ends with `label` (nothing for a lone file) and `mesh` is in the print frame.
#[derive(Clone, Debug)]
pub struct Piece {
    pub label: String,
    pub mesh: Mesh,
    /// The cross-section, for a solid of revolution (a nose cone, a transition, a shoulder); `None` for a plate.
    pub section: Option<Section>,
}

/// The triangles that fill the closed `profile` of a [`Section`], each as three `(radius, height)` points, counter-clockwise.
pub fn section_triangles(profile: &[(f64, f64)]) -> Result<Vec<[(f64, f64); 3]>, String> {
    let ring = oriented(profile, true);
    if ring.len() < 3 {
        return Ok(Vec::new());
    }
    let tris = triangulate(std::slice::from_ref(&ring))?;
    Ok(tris.iter().map(|t| [ring[t[0]], ring[t[1]], ring[t[2]]]).collect())
}

/// Where the pieces sit on the print bed, millimetres: the lower left corner of each piece's bounding box and the size of what they
/// cover together.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub corners: Vec<(f64, f64)>,
    pub extent: (f64, f64),
}

/// Space left between the pieces on the bed, mm.
pub const PIECE_GAP: f64 = 10.0;

/// The pieces laid out on the bed. With a square `bed` of that side they stand in rows from its corner, a row ending where the
/// next piece would pass the bed's far edge; without one they stand in one row, centred on one another.
pub fn layout(pieces: &[Piece], bed: Option<f64>) -> Layout {
    let sizes: Vec<(f64, f64)> = pieces.iter().map(|p| p.mesh.bounds().map_or((0.0, 0.0), |(lo, hi)| (hi[0] - lo[0], hi[1] - lo[1]))).collect();
    let mut corners = Vec::with_capacity(pieces.len());
    let (mut x, mut y, mut row) = (0.0f64, 0.0f64, 0.0f64);
    let mut extent = (0.0f64, 0.0f64);
    match bed {
        Some(side) => {
            for &(w, d) in &sizes {
                if x > 0.0 && x + w > side {
                    x = 0.0;
                    y += row + PIECE_GAP;
                    row = 0.0;
                }
                corners.push((x, y));
                extent = (extent.0.max(x + w), extent.1.max(y + d));
                x += w + PIECE_GAP;
                row = row.max(d);
            }
        }
        None => {
            let deepest = sizes.iter().map(|s| s.1).fold(0.0, f64::max);
            for &(w, d) in &sizes {
                corners.push((x, (deepest - d) / 2.0));
                x += w + PIECE_GAP;
            }
            extent = ((x - PIECE_GAP).max(0.0), deepest);
        }
    }
    Layout { corners, extent }
}

/// The plates laid out in a row on the bed [`BED_GAP`] apart, each `thickness` mm thick, as one piece of separate shells. Each plate
/// keeps its own outline's orientation, moved so it starts at the bed's origin.
pub fn plates(plates: &[Plate], thickness: f64) -> Result<Piece, String> {
    if !thickness.is_finite() || thickness <= 0.0 {
        return Err("the part has no thickness".to_string());
    }
    let mut mesh = Mesh::default();
    let mut cursor = 0.0;
    for plate in plates {
        for outer in plate.outline.iter().filter(|r| r.len() >= 3) {
            let holes: Vec<Vec<P>> = plate
                .holes
                .iter()
                .filter(|&&(c, _)| inside(outer, c))
                .map(|&((cx, cy), r)| {
                    (0..HOLE_SEGMENTS)
                        .map(|i| (cx + r * (TAU * i as f64 / HOLE_SEGMENTS as f64).cos(), cy + r * (TAU * i as f64 / HOLE_SEGMENTS as f64).sin()))
                        .collect()
                })
                .collect();
            let mut shell = extrude(outer, &holes, thickness)?;
            let (lo, hi) = shell.bounds().ok_or("empty outline")?;
            shell.translate([cursor - lo[0], -lo[1], 0.0]);
            cursor += hi[0] - lo[0] + BED_GAP;
            mesh.append(&shell);
        }
    }
    if mesh.triangles.is_empty() {
        return Err("the part has no outline".to_string());
    }
    mesh.move_to_origin();
    Ok(Piece { label: String::new(), mesh, section: None })
}

/// A piecewise linear curve of `(radius, u)` with `u` increasing: the bore of a body seen from one of its ends (`u` the distance in
/// from that end).
struct Curve(Vec<(f64, f64)>);

impl Curve {
    fn last_u(&self) -> f64 {
        self.0.last().map_or(0.0, |p| p.1)
    }

    /// The radius at `u` (the curve's ends beyond it).
    fn eval(&self, u: f64) -> f64 {
        let pts = &self.0;
        if u <= pts[0].1 {
            return pts[0].0;
        }
        for w in pts.windows(2) {
            if u <= w[1].1 {
                let t = if w[1].1 > w[0].1 { (u - w[0].1) / (w[1].1 - w[0].1) } else { 0.0 };
                return w[0].0 + t * (w[1].0 - w[0].0);
            }
        }
        pts[pts.len() - 1].0
    }

    /// The samples strictly between `u0` and `u1`, in order.
    fn between(&self, u0: f64, u1: f64) -> Vec<(f64, f64)> {
        self.0.iter().copied().filter(|p| p.1 > u0 + 1e-9 && p.1 < u1 - 1e-9).collect()
    }
}

/// A shoulder as printed, mm: outer and inner radius (0 for a solid one) and length.
#[derive(Clone, Copy, Debug)]
struct Shoulder {
    ro: f64,
    ri: f64,
    len: f64,
}

/// The loop of a shoulder in the `(radius, u)` plane (`u` runs into the body, the shoulder is at `u < 0`) from its outer wall at the
/// body's end face to the point `(radius, target)` where its bore leaves it; with the eye-bolt hole the base is a plate `tp` thick.
fn shoulder_loop(s: Shoulder, hole: Option<f64>, tp: f64, target: f64) -> (Vec<(f64, f64)>, f64) {
    let mut pts = vec![(s.ro, 0.0), (s.ro, -s.len)];
    match (s.ri > 0.0, hole) {
        (true, None) => pts.push((s.ri, -s.len)),
        (true, Some(h)) => pts.extend([(h, -s.len), (h, -s.len + tp), (s.ri, -s.len + tp)]),
        (false, None) => pts.push((0.0, -s.len)),
        (false, Some(h)) => pts.push((h, -s.len)),
    }
    let r0 = if s.ri > 0.0 { s.ri } else { hole.unwrap_or(0.0) };
    pts.push((r0, target));
    (pts, r0)
}

/// Where the 45° line from `(r0, t)` that opens outwards as it runs into the body meets the bore: `(radius, u)`; `None` where it
/// never does.
fn cone_hit(bore: &Curve, r0: f64, t: f64) -> Option<(f64, f64)> {
    let span = bore.last_u() - t;
    if span <= 0.0 {
        return None;
    }
    let f = |s: f64| bore.eval(t + s) - (r0 + s);
    if f(0.0) <= 0.0 {
        return None;
    }
    let steps = 4000;
    let mut lo = 0.0;
    for i in 1..=steps {
        let s = span * i as f64 / steps as f64;
        if f(s) <= 0.0 {
            let mut hi = s;
            for _ in 0..60 {
                let mid = (lo + hi) / 2.0;
                if f(mid) > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            let u = t + hi;
            return Some((bore.eval(u), u));
        }
        lo = s;
    }
    None
}

/// What the printed body does at one of its ends: the loop from the end's outer corner to the bore (the corner itself is already
/// in the loop) and the `u` at which it meets the bore.
struct End {
    path: Vec<(f64, f64)>,
    u_cut: f64,
}

/// Everything a build of one end needs.
struct EndSpec<'a> {
    shoulder: Option<Shoulder>,
    hole: Option<f64>,
    plate: f64,
    ring: f64,
    joint: Joint,
    bore: &'a Curve,
}

/// The ring that joins a one-piece body to its shoulder: a plate `ring` thick, or a funnel at 45°, from the shoulder's bore out to
/// the body's wall; none where the shoulder's wall already touches the body's.
fn joined_end(e: &EndSpec) -> Result<End, String> {
    let b0 = e.bore.eval(0.0);
    let Some(s) = e.shoulder else { return Ok(End { path: vec![(b0, 0.0)], u_cut: 0.0 }) };
    if s.ro >= b0 - 1e-6 || b0 <= 0.0 {
        let (mut path, _) = shoulder_loop(s, e.hole, e.plate, 0.0);
        path.push((b0, 0.0));
        return Ok(End { path, u_cut: 0.0 });
    }
    let (mut path, r0) = shoulder_loop(s, e.hole, e.plate, e.ring);
    if e.bore.eval(e.ring) <= r0 + 1e-6 {
        return Err("the ring is too thick for the body".to_string());
    }
    let (at, u) = match e.joint {
        Joint::Cone => cone_hit(e.bore, r0, e.ring).unwrap_or((e.bore.eval(e.ring), e.ring)),
        Joint::Flat => (e.bore.eval(e.ring), e.ring),
    };
    path.push((at, u));
    Ok(End { path, u_cut: u })
}

/// The loop of a shoulder printed apart: the tube, and where the body's bore leaves room, a lip that slides into the body's base
/// (the ring of [`joined_end`] cut at the body's bore). `(radius, u)`, the shoulder at `u < 0`.
fn shoulder_piece(e: &EndSpec) -> Result<Vec<(f64, f64)>, String> {
    let s = e.shoulder.ok_or("no shoulder")?;
    let b0 = e.bore.eval(0.0);
    if s.ri >= b0 - 1e-6 || b0 <= 0.0 {
        return Ok(shoulder_loop(s, e.hole, e.plate, 0.0).0);
    }
    let (mut path, r0) = shoulder_loop(s, e.hole, e.plate, e.ring);
    if e.bore.eval(e.ring) <= r0 + 1e-6 {
        return Err("the lip is too thick for the body".to_string());
    }
    let (at, u) = match e.joint {
        Joint::Cone => cone_hit(e.bore, r0, e.ring).unwrap_or((e.bore.eval(e.ring), e.ring)),
        Joint::Flat => (e.bore.eval(e.ring), e.ring),
    };
    path.push((at, u));
    path.extend(e.bore.between(0.0, u).into_iter().rev());
    path.push((b0, 0.0));
    Ok(path)
}

/// Keeps the part of the closed `poly` of `(radius, z)` points inside `lo <= z <= hi` (Sutherland–Hodgman). The material at any z
/// of these profiles is one interval, so the cut is one loop.
fn clip(poly: &[(f64, f64)], lo: f64, hi: f64) -> Vec<(f64, f64)> {
    let pass = |input: Vec<(f64, f64)>, keep: &dyn Fn(f64) -> bool, plane: f64| -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        for i in 0..input.len() {
            let (a, b) = (input[i], input[(i + 1) % input.len()]);
            let at = |a: (f64, f64), b: (f64, f64)| {
                let t = (plane - a.1) / (b.1 - a.1);
                (a.0 + t * (b.0 - a.0), plane)
            };
            match (keep(a.1), keep(b.1)) {
                (true, true) => out.push(b),
                (true, false) => out.push(at(a, b)),
                (false, true) => {
                    out.push(at(a, b));
                    out.push(b);
                }
                (false, false) => {}
            }
        }
        out
    };
    let cut = pass(poly.to_vec(), &|z| z >= lo, lo);
    pass(cut, &|z| z <= hi, hi)
}

/// What a profile is printed as: the loop in the design frame (`z` from the body's fore face, the tip at 0) and whether the print
/// frame turns it over (so the aft end is down).
struct Shape {
    label: &'static str,
    poly: Vec<(f64, f64)>,
    flip: bool,
}

/// The loops a nose cone or transition is printed as, in the design frame.
fn body_shapes(rocket: &Rocket, id: PartId, opts: &PrintOptions) -> Result<Vec<Shape>, String> {
    let part = rocket.part(id).ok_or("no such part")?;
    let nose = match part.kind {
        PartKind::NoseCone { .. } => true,
        PartKind::Transition { .. } => false,
        _ => return Err("only a nose cone or a transition is printed as a body".to_string()),
    };
    let mm = 1000.0;
    let length = part.kind.length() * mm;
    let wall = opts.wall.unwrap_or(part.thickness) * mm;
    if !wall.is_finite() || wall <= 0.0 {
        return Err("the wall needs a thickness".to_string());
    }
    let mut outer: Vec<(f64, f64)> = part.kind.profile().iter().map(|&(z, r)| (r * mm, z * mm)).collect();
    let widest = outer.iter().map(|p| p.0).fold(0.0, f64::max);
    let solid = opts.solid || (nose && widest <= wall);
    let open = nose && !solid && opts.open_tip;

    let bore: Vec<(f64, f64)> = if solid {
        vec![(0.0, outer[0].1), (0.0, length)]
    } else if open {
        let cut = wall + wall / 2.0;
        let i = outer.iter().position(|p| p.0 >= cut).ok_or("the nose is too small for an open tip")?;
        let (a, b) = (outer[i.saturating_sub(1)], outer[i]);
        let t = if b.0 > a.0 { (cut - a.0) / (b.0 - a.0) } else { 0.0 };
        let start = (cut, a.1 + t * (b.1 - a.1));
        outer.splice(..i, [start]);
        outer.iter().map(|&(r, z)| (r - wall, z)).collect()
    } else if nose {
        let i = outer.iter().position(|p| p.0 > wall).ok_or("the nose is too small to be hollow")?;
        let (a, b) = (outer[i - 1], outer[i]);
        let t = (wall - a.0) / (b.0 - a.0);
        let mut bore = vec![(0.0, a.1 + t * (b.1 - a.1))];
        bore.extend(outer[i..].iter().map(|&(r, z)| (r - wall, z)));
        bore
    } else {
        if outer.iter().any(|p| p.0 - wall < MIN_BORE) {
            return Err("the wall leaves no opening: make it thinner or print the part solid".to_string());
        }
        outer.iter().map(|&(r, z)| (r - wall, z)).collect()
    };
    let aft_curve = Curve(bore.iter().rev().map(|&(r, z)| (r, length - z)).collect());
    let fore_curve = Curve(bore.iter().map(|&(r, z)| (r, z - outer[0].1)).collect());

    let ring = opts.ring.map_or(wall, |t| t * mm);
    if !ring.is_finite() || ring <= 0.0 {
        return Err("the ring needs a thickness".to_string());
    }
    let plate = wall;
    let shoulder = |aft: bool| -> Option<Shoulder> {
        let sh = rocket.shoulder(id, aft).filter(|s| s.is_some())?;
        let end_r = if aft { outer[outer.len() - 1].0 } else { outer[0].0 };
        let ro = (rocket.shoulder_diameter(id, aft)? * mm / 2.0).min(end_r);
        let thickness = opts.wall.map_or(sh.thickness * mm, |w| w * mm);
        let ri = if solid || ro - thickness <= 0.05 { 0.0 } else { ro - thickness };
        Some(Shoulder { ro, ri, len: sh.length * mm })
    };
    let (aft_shoulder, fore_shoulder) = (shoulder(true), if nose { None } else { shoulder(false) });
    let hole = match (opts.eyebolt, aft_shoulder) {
        (Some(d), Some(s)) => {
            let h = d * mm / 2.0;
            if !h.is_finite() || h <= 0.0 || h > (if s.ri > 0.0 { s.ri } else { s.ro }) - 0.1 {
                return Err("the eye-bolt hole does not fit the shoulder".to_string());
            }
            if s.ri > 0.0 && s.len <= wall {
                return Err("the shoulder is too short for a base plate".to_string());
            }
            Some(h)
        }
        _ => None,
    };
    let joint = opts.joint;
    fn spec(shoulder: Option<Shoulder>, hole: Option<f64>, (plate, ring, joint): (f64, f64, Joint), bore: &Curve) -> EndSpec<'_> {
        EndSpec { shoulder, hole, plate, ring, joint, bore }
    }
    let dims = (plate, ring, joint);

    let mut shapes = Vec::new();
    let two = opts.pieces == Pieces::Two && (aft_shoulder.is_some() || fore_shoulder.is_some());
    let end_of = |s: Option<Shoulder>, hole, bore: &Curve| -> Result<End, String> {
        if two {
            Ok(End { path: vec![(bore.eval(0.0), 0.0)], u_cut: 0.0 })
        } else {
            joined_end(&spec(s, hole, dims, bore))
        }
    };
    let aft = end_of(aft_shoulder, hole, &aft_curve)?;
    let fore = if nose { None } else { Some(end_of(fore_shoulder, None, &fore_curve)?) };
    let mut body: Vec<(f64, f64)> = outer.clone();
    body.extend(aft.path.iter().map(|&(r, u)| (r, length - u)));
    let (z_hi, z_lo) = (length - aft.u_cut, fore.as_ref().map_or(f64::NEG_INFINITY, |f| outer[0].1 + f.u_cut));
    body.extend(bore.iter().rev().copied().filter(|p| p.1 < z_hi - 1e-9 && p.1 > z_lo + 1e-9));
    if let Some(f) = &fore {
        body.extend(f.path.iter().rev().map(|&(r, u)| (r, outer[0].1 + u)));
    }
    shapes.push(Shape {
        label: if two {
            if nose {
                "nose"
            } else {
                "body"
            }
        } else {
            ""
        },
        poly: body,
        flip: true,
    });
    if two {
        let both = aft_shoulder.is_some() && fore_shoulder.is_some();
        if aft_shoulder.is_some() {
            let poly = shoulder_piece(&spec(aft_shoulder, hole, dims, &aft_curve))?;
            shapes.push(Shape {
                label: if both { "shoulder-aft" } else { "shoulder" },
                poly: poly.iter().map(|&(r, u)| (r, length - u)).collect(),
                flip: true,
            });
        }
        if fore_shoulder.is_some() {
            let poly = shoulder_piece(&spec(fore_shoulder, None, dims, &fore_curve))?;
            shapes.push(Shape {
                label: if both { "shoulder-fore" } else { "shoulder" },
                poly: poly.iter().map(|&(r, u)| (r, outer[0].1 + u)).collect(),
                flip: false,
            });
        }
    }
    Ok(shapes)
}

/// The pieces a nose cone or transition is exported as, each in the print frame. Which pieces, and how each is built, come from
/// `opts` (see [`PrintOptions`]); a part taller than `opts.bed` is split into equal pieces no taller than the bed.
pub fn body_pieces(rocket: &Rocket, id: PartId, opts: &PrintOptions) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    for shape in body_shapes(rocket, id, opts)? {
        let (lo, hi) = shape.poly.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, p| (m.0.min(p.1), m.1.max(p.1)));
        let bed = opts.bed.map(|b| b * 1000.0).filter(|b| *b > 0.0);
        let count = bed.map_or(1, |b| ((hi - lo) / b - 1e-9).ceil().max(1.0) as usize);
        if bed.is_some_and(|b| b < 1.0) {
            return Err("the print bed is too low".to_string());
        }
        for k in 0..count {
            let poly = if count == 1 {
                shape.poly.clone()
            } else {
                clip(&shape.poly, lo + (hi - lo) * k as f64 / count as f64, lo + (hi - lo) * (k + 1) as f64 / count as f64)
            };
            let mut mesh = lathe(&poly);
            if mesh.triangles.is_empty() {
                return Err("the part has no solid to print".to_string());
            }
            if shape.flip {
                mesh.flip_axis();
            }
            mesh.move_to_origin();
            // The same turn and shift, for the loop the mesh was turned from.
            let height = |z: f64| if shape.flip { -z } else { z };
            let low = poly.iter().map(|p| height(p.1)).fold(f64::INFINITY, f64::min);
            let section = Section { profile: poly.iter().map(|&(r, z)| (r, height(z) - low)).collect(), radius: poly.iter().map(|p| p.0).fold(0.0, f64::max) };
            let label = match (shape.label.is_empty(), count) {
                (true, 1) => String::new(),
                (true, _) => format!("{}", k + 1),
                (false, 1) => shape.label.to_string(),
                (false, _) => format!("{}-{}", shape.label, k + 1),
            };
            out.push(Piece { label, mesh, section: Some(section) });
        }
    }
    Ok(out)
}

/// A binary STL of `meshes` (one shell each), millimetres.
pub fn stl(meshes: &[&Mesh], name: &str) -> Vec<u8> {
    let count: usize = meshes.iter().map(|m| m.triangles.len()).sum();
    let mut header = format!("Bowshock {name} (mm)").into_bytes();
    header.truncate(80);
    header.resize(80, b' ');
    let mut out = Vec::with_capacity(84 + 50 * count);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(count as u32).to_le_bytes());
    for m in meshes {
        for t in &m.triangles {
            let v = t.map(|i| m.vertices[i as usize]);
            let c = cross3(sub(v[1], v[0]), sub(v[2], v[0]));
            let l = dot3(c, c).sqrt();
            let n = if l > 0.0 { [c[0] / l, c[1] / l, c[2] / l] } else { [0.0, 0.0, 1.0] };
            for x in n.iter().chain(v.iter().flatten()) {
                out.extend_from_slice(&(*x as f32).to_le_bytes());
            }
            out.extend_from_slice(&0u16.to_le_bytes());
        }
    }
    out
}

/// A 3MF package of `meshes`, millimetres: one object per mesh, every one on the build plate.
pub fn threemf(meshes: &[&Mesh], name: &str) -> Vec<u8> {
    let title = name.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let mut objects = String::new();
    let mut items = String::new();
    for (n, m) in meshes.iter().enumerate() {
        let id = n + 1;
        let _ = writeln!(objects, r#"  <object id="{id}" name="{title}" type="model">"#);
        let _ = writeln!(objects, "   <mesh>\n    <vertices>");
        for v in &m.vertices {
            let _ = writeln!(objects, r#"     <vertex x="{:.4}" y="{:.4}" z="{:.4}"/>"#, v[0], v[1], v[2]);
        }
        let _ = writeln!(objects, "    </vertices>\n    <triangles>");
        for t in &m.triangles {
            let _ = writeln!(objects, r#"     <triangle v1="{}" v2="{}" v3="{}"/>"#, t[0], t[1], t[2]);
        }
        let _ = writeln!(objects, "    </triangles>\n   </mesh>\n  </object>");
        let _ = writeln!(items, r#"  <item objectid="{id}"/>"#);
    }
    let model = format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n",
            " <metadata name=\"Title\">{title}</metadata>\n",
            " <metadata name=\"Application\">Bowshock</metadata>\n",
            " <resources>\n{objects} </resources>\n",
            " <build>\n{items} </build>\n",
            "</model>\n"
        ),
        title = title,
        objects = objects,
        items = items
    );
    const TYPES: &str = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
        "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>",
        "<Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/>",
        "</Types>"
    );
    const RELS: &str = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        "<Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>",
        "</Relationships>"
    );
    super::zip::store(&[("[Content_Types].xml", TYPES.as_bytes()), ("_rels/.rels", RELS.as_bytes()), ("3D/3dmodel.model", model.as_bytes())])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Rocket {
        Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).expect("the example loads")
    }

    /// The example's nose cone with a shoulder `len` long, `dia` across (mm) and `wall` thick, and its id.
    fn nose_with_shoulder(len: f64, dia: f64, wall: f64) -> (Rocket, PartId) {
        use bowshock_model::Dim;
        let mut r = example();
        let id = r.parts()[0].id;
        assert!(r.set_dim(id, Dim::ShoulderLength, len / 1000.0).is_some());
        assert!(r.set_dim(id, Dim::ShoulderDiameter, dia / 1000.0).is_some());
        assert!(r.set_dim(id, Dim::ShoulderThickness, wall / 1000.0).is_some());
        (r, id)
    }

    fn extent(m: &Mesh) -> [f64; 3] {
        let (lo, hi) = m.bounds().expect("not empty");
        assert!(lo.iter().all(|v| v.abs() < 1e-9), "the piece starts at the origin: {lo:?}");
        hi
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} vs {b}");
    }

    fn all_sound(pieces: &[Piece]) {
        for p in pieces {
            assert!(p.mesh.is_watertight(), "{} is not watertight", p.label);
            assert!(p.mesh.volume() > 0.0, "{} is wound inside out", p.label);
        }
    }

    #[test]
    fn a_one_piece_nose_cone_is_one_closed_shell_of_its_exact_size() {
        // A shoulder 1.1 mm inside the nose's bore at the base: the ring has to join it to the nose's wall.
        let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
        for joint in [Joint::Cone, Joint::Flat] {
            let pieces = body_pieces(&r, id, &PrintOptions { joint, ..PrintOptions::default() }).expect("prints");
            assert_eq!(pieces.len(), 1);
            let m = &pieces[0].mesh;
            all_sound(&pieces);
            assert_eq!(m.shells(), 1, "{joint:?}: the ring holds the shoulder to the nose");
            let [x, y, z] = extent(m);
            close(x, 76.2);
            close(y, 76.2);
            close(z, 228.6 + 50.0);
        }
        // Without the ring the shoulder would be a second shell: the ring is what holds it (the two-piece export is that split).
        let apart = body_pieces(&r, id, &PrintOptions { pieces: Pieces::Two, ..PrintOptions::default() }).expect("prints");
        assert_eq!(apart.len(), 2);
    }

    #[test]
    fn the_ring_is_there_as_a_plate_or_a_funnel() {
        let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
        let volume = |o: PrintOptions| body_pieces(&r, id, &o).expect("prints").iter().map(|p| p.mesh.volume()).sum::<f64>();
        let flat = volume(PrintOptions { joint: Joint::Flat, ..PrintOptions::default() });
        let cone = volume(PrintOptions { joint: Joint::Cone, ..PrintOptions::default() });
        // The plate is 2 mm thick between the shoulder's bore (r 33) and the nose's bore (r about 36.1 at the base).
        let thicker = volume(PrintOptions { joint: Joint::Flat, ring: Some(0.004), ..PrintOptions::default() });
        assert!(thicker > flat && cone > flat, "{flat} {cone} {thicker}");
        let band = |t: f64| std::f64::consts::PI * (36.1f64.powi(2) - 33.0f64.powi(2)) * t;
        // A thicker plate adds a ring 2 mm thicker; the nose wall narrows a little over those 2 mm, hence the tolerance.
        assert!((thicker - flat - band(2.0)).abs() < 0.03 * band(2.0), "{} vs {}", thicker - flat, band(2.0));
    }

    #[test]
    fn two_pieces_are_two_shells_and_the_lip_overlaps_the_nose_base_by_its_length() {
        let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
        let opts = PrintOptions { pieces: Pieces::Two, joint: Joint::Flat, ring: Some(0.003), ..PrintOptions::default() };
        let pieces = body_pieces(&r, id, &opts).expect("prints");
        assert_eq!(pieces.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["nose", "shoulder"]);
        all_sound(&pieces);
        assert!(pieces.iter().all(|p| p.mesh.shells() == 1));
        close(extent(&pieces[0].mesh)[2], 228.6);
        // The shoulder is its 50 mm and the 3 mm lip.
        close(extent(&pieces[1].mesh)[2], 53.0);
        // In the design frame the lip reaches 3 mm into the nose, which ends where the shoulder starts.
        let shapes = body_shapes(&r, id, &opts).expect("shapes");
        let z = |s: &Shape| s.poly.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, p| (m.0.min(p.1), m.1.max(p.1)));
        let (nose, shoulder) = (z(&shapes[0]), z(&shapes[1]));
        close(nose.1, 228.6);
        close(shoulder.0, 228.6 - 3.0);
        close(nose.1 - shoulder.0, 3.0);
        close(shoulder.1, 228.6 + 50.0);
        // The lip is the one-piece ring cut at the nose's bore: together they are the one piece.
        let one = body_pieces(&r, id, &PrintOptions { pieces: Pieces::One, ..opts }).expect("prints");
        close(one[0].mesh.volume(), pieces[0].mesh.volume() + pieces[1].mesh.volume());
        let cone = PrintOptions { joint: Joint::Cone, ..opts };
        let (one, two) = (body_pieces(&r, id, &PrintOptions { pieces: Pieces::One, ..cone }).unwrap(), body_pieces(&r, id, &cone).unwrap());
        close(one[0].mesh.volume(), two[0].mesh.volume() + two[1].mesh.volume());
        assert!(two[1].mesh.is_watertight() && two[1].mesh.shells() == 1);
    }

    #[test]
    fn solid_open_tip_wall_and_bed_options() {
        let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
        let print = |o: PrintOptions| body_pieces(&r, id, &o).expect("prints");
        let hollow = print(PrintOptions::default());
        let solid = print(PrintOptions { solid: true, ..PrintOptions::default() });
        all_sound(&solid);
        assert!(solid[0].mesh.volume() > 2.0 * hollow[0].mesh.volume());
        // A solid ogive of base radius R and length L is a solid of revolution; its volume is within a few percent of the cone's
        // pi R^2 L / 3 .. pi R^2 L / 2 (the ogive is fuller than a cone), plus the plug.
        let plug = std::f64::consts::PI * 35.0f64.powi(2) * 50.0;
        let cone = std::f64::consts::PI * 38.1f64.powi(2) * 228.6 / 3.0;
        let v = solid[0].mesh.volume() - plug;
        assert!(v > cone && v < 1.7 * cone, "{v} vs {cone}");
        // Open tip: a hole through the tip; the mesh is still one closed shell.
        let open = print(PrintOptions { open_tip: true, ..PrintOptions::default() });
        all_sound(&open);
        assert_eq!(open[0].mesh.shells(), 1);
        let (open_z, closed_z) = (extent(&open[0].mesh)[2], extent(&hollow[0].mesh)[2]);
        assert!(open_z < closed_z && open_z > closed_z - 15.0, "{open_z} vs {closed_z}");
        // A thicker wall is more material.
        let thick = print(PrintOptions { wall: Some(0.004), ..PrintOptions::default() });
        all_sound(&thick);
        assert!(thick[0].mesh.volume() > 1.5 * hollow[0].mesh.volume());
        // An eye-bolt hole in the shoulder's base: a plate with a hole; the mesh stays closed and gets heavier by the plate.
        let eye = print(PrintOptions { eyebolt: Some(0.008), ..PrintOptions::default() });
        all_sound(&eye);
        assert_eq!(eye[0].mesh.shells(), 1);
        assert!(eye[0].mesh.volume() > hollow[0].mesh.volume());
        assert!(body_pieces(&r, id, &PrintOptions { eyebolt: Some(0.2), ..PrintOptions::default() }).is_err());
        // The bed: a 278.6 mm part on a 100 mm bed is three pieces of 92.9 mm, with the same volume in all.
        let split = print(PrintOptions { bed: Some(0.1), ..PrintOptions::default() });
        assert_eq!(split.len(), 3);
        all_sound(&split);
        for p in &split {
            assert!(extent(&p.mesh)[2] <= 100.0 + 1e-6, "{}", extent(&p.mesh)[2]);
            assert_eq!(p.mesh.shells(), 1);
        }
        close(split.iter().map(|p| p.mesh.volume()).sum::<f64>(), hollow[0].mesh.volume());
        assert_eq!(split.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
    }

    #[test]
    fn a_transition_gets_a_ring_or_lip_at_each_end_that_has_a_shoulder() {
        use bowshock_model::Dim;
        let mut r = Rocket::default();
        let body = r.insert(0, PartKind::BodyTube { length: 0.3, diameter: 0.076 }).unwrap();
        let id = r.insert(1, PartKind::Transition { length: 0.1, fore_diameter: 0.076, aft_diameter: 0.054 }).unwrap();
        let _ = body;
        assert!(r.set_dim(id, Dim::ForeShoulderLength, 0.03).is_some());
        assert!(r.set_dim(id, Dim::ShoulderLength, 0.025).is_some());
        // Both shoulders narrower than the transition's bore at their end, so each needs its ring.
        assert!(r.set_dim(id, Dim::ShoulderDiameter, 0.050).is_some());
        assert!(r.set_dim(id, Dim::ForeShoulderDiameter, 0.070).is_some());
        let one = body_pieces(&r, id, &PrintOptions::default()).expect("prints");
        assert_eq!(one.len(), 1);
        all_sound(&one);
        assert_eq!(one[0].mesh.shells(), 1);
        let two = body_pieces(&r, id, &PrintOptions { pieces: Pieces::Two, ..PrintOptions::default() }).expect("prints");
        assert_eq!(two.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["body", "shoulder-aft", "shoulder-fore"]);
        all_sound(&two);
        assert!(two.iter().all(|p| p.mesh.shells() == 1));
        close(one[0].mesh.volume(), two.iter().map(|p| p.mesh.volume()).sum::<f64>());
    }

    #[test]
    fn a_plate_with_holes_is_a_closed_shell_of_its_thickness() {
        let disc: Vec<(f64, f64)> = (0..96).map(|i| (38.0 + 38.0 * (TAU * i as f64 / 96.0).cos(), 38.0 + 38.0 * (TAU * i as f64 / 96.0).sin())).collect();
        let plate = Plate { outline: vec![disc], holes: vec![((38.0, 38.0), 15.0), ((38.0, 60.0), 3.0), ((20.0, 20.0), 2.0), ((58.0, 20.0), 2.0)] };
        let piece = plates(&[plate.clone(), plate], 3.18).expect("fills");
        assert!(piece.mesh.is_watertight());
        assert_eq!(piece.mesh.shells(), 2);
        let [x, y, z] = extent(&piece.mesh);
        close(z, 3.18);
        close(y, 76.0);
        close(x, 76.0 * 2.0 + BED_GAP);
        // Area of the disc less its holes (a 64-gon hole is a hair under a circle), times the thickness.
        let area = |r: f64| std::f64::consts::PI * r * r;
        let expect = (area(38.0) - area(15.0) - area(3.0) - 2.0 * area(2.0)) * 3.18 * 2.0;
        assert!((piece.mesh.volume() - expect).abs() < 0.01 * expect, "{} vs {expect}", piece.mesh.volume());
        // A fin: an outline with a notch, not convex.
        let fin = Plate { outline: vec![vec![(0.0, 0.0), (120.0, 0.0), (80.0, 50.0), (60.0, 20.0), (50.0, 76.0)]], holes: vec![] };
        let piece = plates(&[fin], 3.2).expect("fills");
        assert!(piece.mesh.is_watertight());
        close(extent(&piece.mesh)[2], 3.2);
    }

    #[test]
    fn pieces_sit_on_the_bed_in_rows_or_in_one_row() {
        let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
        let pieces = body_pieces(&r, id, &PrintOptions { pieces: Pieces::Two, ..PrintOptions::default() }).unwrap();
        // Without a bed: one row, 10 mm apart, centred on each other.
        let row = layout(&pieces, None);
        let (nose, shoulder) = (extent(&pieces[0].mesh), extent(&pieces[1].mesh));
        assert_eq!(row.corners[0], (0.0, 0.0));
        close(row.corners[1].0, nose[0] + PIECE_GAP);
        close(row.corners[1].1, (nose[1] - shoulder[1]) / 2.0);
        close(row.extent.0, nose[0] + PIECE_GAP + shoulder[0]);
        // A bed too narrow for both in a row puts the second one under the first.
        let rows = layout(&pieces, Some(100.0));
        assert_eq!(rows.corners[1].0, 0.0);
        close(rows.corners[1].1, nose[1] + PIECE_GAP);
        // The bed is wide enough: they share a row.
        assert_eq!(layout(&pieces, Some(400.0)).corners[1].1, 0.0);
    }

    #[test]
    fn a_section_is_filled_by_triangles_of_its_own_area() {
        let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
        let piece = &body_pieces(&r, id, &PrintOptions::default()).unwrap()[0];
        let section = piece.section.as_ref().expect("a body has a section");
        close(section.radius, 38.1);
        let tris = section_triangles(&section.profile).expect("fills");
        let area: f64 = tris.iter().map(|t| ((t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[2].0 - t[0].0) * (t[1].1 - t[0].1)) / 2.0).sum();
        assert!(tris.iter().all(|t| ((t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[2].0 - t[0].0) * (t[1].1 - t[0].1)) >= -1e-9));
        // Pappus: the volume is the area times the way its centroid goes round. Check the area against the profile's own.
        let loop_area = area2(&section.profile).abs() / 2.0;
        assert!((area - loop_area).abs() < 1e-6 * loop_area, "{area} vs {loop_area}");
        // The section stands at the piece's height: it starts on the bed and ends at the piece's top.
        let top = section.profile.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        close(top, extent(&piece.mesh)[2]);
    }

    #[test]
    fn the_3mf_and_the_stl_carry_every_shell() {
        let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
        let pieces = body_pieces(&r, id, &PrintOptions::default()).expect("prints");
        let meshes: Vec<&Mesh> = pieces.iter().map(|p| &p.mesh).collect();
        let bytes = stl(&meshes, "Nose");
        assert_eq!(bytes.len(), 84 + 50 * pieces[0].mesh.triangles.len());
        let files = super::super::zip::read_stored(&threemf(&meshes, "Nose & co")).expect("a valid zip");
        assert_eq!(files.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"]);
        let model = String::from_utf8(files[2].1.clone()).expect("XML");
        assert!(model.contains(r#"unit="millimeter""#) && model.contains("Nose &amp; co"));
        assert_eq!(model.matches("<triangle ").count(), pieces[0].mesh.triangles.len());
        assert_eq!(model.matches("<vertex ").count(), pieces[0].mesh.vertices.len());
    }
}
