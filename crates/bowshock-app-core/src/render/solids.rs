//! Triangle emitters for the viewport mesh: surfaces of revolution, tubes, discs, boxes, thin segments and extruded fin plates.
//!
//! Every emitter appends [`GpuVertex`]es carrying the part's [`Tag`] (state, system, layer, exploded-view offset, owning airframe
//! part) so the shader can colour by system and the view modes can treat the layers differently. Winding is counter-clockwise
//! seen from the side the normals point to.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::radial::{tilt_dir, tilt_point};
use super::scene::Vertex;

/// Per-vertex data the GPU reads.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct GpuVertex {
    /// World position, metres.
    pub position: [f32; 3],
    /// Unit normal.
    pub normal: [f32; 3],
    /// Where the vertex moves to in the exploded view (added to `position` times the animation).
    pub explode: [f32; 3],
    /// Distance along the axis to the part's fore and aft faces, metres: the shader draws a thin edge line near either.
    pub edge: [f32; 2],
    /// Part state: [`super::scene::NORMAL`], `GHOST`, `HOVERED` or `SELECTED`.
    pub state: f32,
    /// 0 for the airframe's base colour, 1 for the fin colour (radial parts).
    pub material: f32,
    /// System colour slot: 0 structure, 1 aero, 2 propulsion, 3 recovery, 4 avionics.
    pub system: f32,
    /// One of the `LAYER_*` constants.
    pub layer: f32,
    /// Index in the drawn stack (the rocket's airframe parts, fore to aft) of the airframe part the vertex's part belongs to: its
    /// own for an airframe part (shoulders included), the one it stands on or sits in for a radial, internal or pod part, the
    /// mount's for a loaded motor. A drawing of the mesh draws a run of them (the Simulate replay's bodies, each its own sections'
    /// parts with everything mounted in them).
    pub owner: f32,
}

/// Airframe skin: nose, tubes, transitions. Cut away in Cutaway, a faint shell in X-ray.
pub const LAYER_SHELL: f32 = 0.0;
/// Fins, lugs, buttons: outside the airframe and never cut.
pub const LAYER_RADIAL: f32 = 1.0;
/// Internal solids: tubes, rings, recovery gear, avionics, the motor. Cut in Cutaway.
pub const LAYER_INTERNAL: f32 = 2.0;
/// A cut wall (hatched `cut-face`).
pub const LAYER_CAP: f32 = 3.0;
/// A cut solid (flat in its system colour).
pub const LAYER_FILL: f32 = 4.0;
/// Shock cord: internal but never cut (too thin to cap).
pub const LAYER_CORD: f32 = 5.0;
/// An internal part that is part of the airframe's skin, a coupler: drawn exactly like the shell (body colour, cut away in
/// Cutaway, a faint shell in X-ray, ghosted with it) but kept apart from it so an export without internals leaves it out.
pub const LAYER_SKIN: f32 = 6.0;

/// A far distance: no edge line.
pub const NO_EDGE: [f32; 2] = [1.0e3, 1.0e3];

/// What every vertex of one part carries.
#[derive(Debug, Clone, Copy)]
pub struct Tag {
    pub state: f32,
    pub material: f32,
    pub system: f32,
    pub layer: f32,
    pub explode: Vec3,
    /// See [`GpuVertex::owner`].
    pub owner: f32,
}

/// A growing triangle list with the current [`Tag`].
#[derive(Debug, Default)]
pub struct Sink {
    pub vertices: Vec<GpuVertex>,
    pub tag: Option<Tag>,
}

impl Sink {
    fn tag(&self) -> Tag {
        self.tag.unwrap_or(Tag { state: 0.0, material: 0.0, system: 0.0, layer: LAYER_SHELL, explode: Vec3::ZERO, owner: 0.0 })
    }

    fn vertex(&self, p: Vec3, n: Vec3, edge: [f32; 2]) -> GpuVertex {
        let t = self.tag();
        GpuVertex {
            position: p.to_array(),
            normal: n.to_array(),
            explode: t.explode.to_array(),
            edge,
            state: t.state,
            material: t.material,
            system: t.system,
            layer: t.layer,
            owner: t.owner,
        }
    }

    /// One triangle, wound counter-clockwise as seen from the side its vertex normals point to.
    pub fn tri(&mut self, p: [Vec3; 3], n: [Vec3; 3]) {
        let flip = (p[1] - p[0]).cross(p[2] - p[0]).dot(n[0] + n[1] + n[2]) < 0.0;
        let order = if flip { [0, 2, 1] } else { [0, 1, 2] };
        for i in order {
            let v = self.vertex(p[i], n[i], NO_EDGE);
            self.vertices.push(v);
        }
    }

    /// A planar polygon with one normal, as a fan (convex polygons only).
    pub fn fan(&mut self, points: &[Vec3], normal: Vec3) {
        for i in 1..points.len().saturating_sub(1) {
            self.tri([points[0], points[i], points[i + 1]], [normal; 3]);
        }
    }

    /// A planar polygon facing away from `inside`, as a fan.
    pub fn face(&mut self, points: &[Vec3], inside: Vec3) {
        let normal = (points[1] - points[0]).cross(points[2] - points[0]).normalize_or_zero();
        let normal = if normal.dot(points[0] - inside) < 0.0 { -normal } else { normal };
        self.fan(points, normal);
    }

    /// Takes triangles another emitter wrote as [`Vertex`]es (the radial parts' own).
    pub fn adopt(&mut self, source: &[Vertex]) {
        for v in source {
            let g = self.vertex(Vec3::from(v.position), Vec3::from(v.normal), NO_EDGE);
            self.vertices.push(GpuVertex { state: v.state, material: v.material, ..g });
        }
    }

    /// Revolves a fore-to-aft profile of `(z, r)` points about Z with `sides` facets. Normals follow the profile's slope, so a
    /// smooth profile shades smoothly. Vertices carry their distance to `faces` (the part's fore and aft stations) for the edge
    /// lines between stacked parts.
    pub fn revolve(&mut self, profile: &[(f32, f32)], sides: usize, faces: Option<(f32, f32)>) {
        if profile.len() < 2 {
            return;
        }
        let normals: Vec<(f32, f32)> = (0..profile.len())
            .map(|i| {
                let (a, b) = (profile[i.saturating_sub(1)], profile[(i + 1).min(profile.len() - 1)]);
                let (tz, tr) = (b.0 - a.0, b.1 - a.1);
                let len = tz.hypot(tr).max(f32::MIN_POSITIVE);
                (-tr / len, tz / len)
            })
            .collect();
        let at = |s: &Sink, i: usize, sin: f32, cos: f32| {
            let (z, r) = profile[i];
            let (nz, nr) = normals[i];
            let edge = faces.map_or(NO_EDGE, |(f, a)| [z - f, a - z]);
            s.vertex(Vec3::new(r * cos, r * sin, z), Vec3::new(nr * cos, nr * sin, nz), edge)
        };
        for k in 0..sides {
            let (s0, c0) = (TAU * k as f32 / sides as f32).sin_cos();
            let (s1, c1) = (TAU * (k + 1) as f32 / sides as f32).sin_cos();
            for i in 0..profile.len() - 1 {
                let (p00, p10, p01, p11) = (at(self, i, s0, c0), at(self, i, s1, c1), at(self, i + 1, s0, c0), at(self, i + 1, s1, c1));
                // A zero radius collapses an edge of the quad into a point: skip the degenerate triangle.
                if profile[i].1 > 0.0 {
                    self.vertices.extend([p00, p10, p11]);
                }
                if profile[i + 1].1 > 0.0 {
                    self.vertices.extend([p00, p11, p01]);
                }
            }
        }
    }

    /// A flat annulus (a disc when `r_in` is 0) at `z`, facing +Z (`front`) or -Z.
    pub fn annulus(&mut self, r_in: f32, r_out: f32, z: f32, front: bool, sides: usize, faces: Option<(f32, f32)>) {
        let n = Vec3::new(0.0, 0.0, if front { 1.0 } else { -1.0 });
        let edge = faces.map_or(NO_EDGE, |(f, a)| [z - f, a - z]);
        for k in 0..sides {
            let (s0, c0) = (TAU * k as f32 / sides as f32).sin_cos();
            let (s1, c1) = (TAU * (k + 1) as f32 / sides as f32).sin_cos();
            let pt = |r: f32, s: f32, c: f32| Vec3::new(r * c, r * s, z);
            let (a, b, c, d) = (pt(r_in, s0, c0), pt(r_out, s0, c0), pt(r_out, s1, c1), pt(r_in, s1, c1));
            let tris: Vec<[Vec3; 3]> = if r_in > 0.0 { vec![[a, b, c], [a, c, d]] } else { vec![[b, c, a]] };
            for t in tris {
                let flip = (t[1] - t[0]).cross(t[2] - t[0]).z * n.z < 0.0;
                let ord = if flip { [0, 2, 1] } else { [0, 1, 2] };
                for i in ord {
                    let v = self.vertex(t[i], n, edge);
                    self.vertices.push(v);
                }
            }
        }
    }

    /// A tube from `z0` to `z1`: outer wall, inner wall (when `r_in` is more than 0) and both end faces, or a solid cylinder.
    pub fn tube(&mut self, r_out: f32, r_in: f32, z0: f32, z1: f32, sides: usize) {
        self.revolve(&[(z0, r_out), (z1, r_out)], sides, None);
        if r_in > 0.0 {
            self.revolve(&[(z1, r_in), (z0, r_in)], sides, None);
        }
        self.annulus(r_in, r_out, z0, false, sides, None);
        self.annulus(r_in, r_out, z1, true, sides, None);
    }

    /// An axis-aligned box centred on the axis: half-width `hw` along X, half-height `hh` along Y, from `z0` to `z1`.
    pub fn cuboid(&mut self, hw: f32, hh: f32, z0: f32, z1: f32) {
        let c = |x: f32, y: f32, z: f32| Vec3::new(x * hw, y * hh, z);
        let centre = Vec3::new(0.0, 0.0, (z0 + z1) / 2.0);
        for (a, b, cc, d) in [
            (c(-1.0, -1.0, z0), c(1.0, -1.0, z0), c(1.0, 1.0, z0), c(-1.0, 1.0, z0)),
            (c(-1.0, -1.0, z1), c(1.0, -1.0, z1), c(1.0, 1.0, z1), c(-1.0, 1.0, z1)),
            (c(-1.0, -1.0, z0), c(1.0, -1.0, z0), c(1.0, -1.0, z1), c(-1.0, -1.0, z1)),
            (c(-1.0, 1.0, z0), c(1.0, 1.0, z0), c(1.0, 1.0, z1), c(-1.0, 1.0, z1)),
            (c(-1.0, -1.0, z0), c(-1.0, 1.0, z0), c(-1.0, 1.0, z1), c(-1.0, -1.0, z1)),
            (c(1.0, -1.0, z0), c(1.0, 1.0, z0), c(1.0, 1.0, z1), c(1.0, -1.0, z1)),
        ] {
            self.face(&[a, b, cc, d], centre);
        }
    }

    /// A disc of radius `r_out` from `z0` to `z1` with a round hole of radius `radius` at each of `centres` (`(x, y)` across the axis), their walls
    /// and both faces. The faces are triangulated across the holes ([`bridged`]); the holes must not overlap.
    pub fn perforated(&mut self, r_out: f32, centres: &[(f32, f32)], radius: f32, z0: f32, z1: f32, sides: usize) {
        self.revolve(&[(z0, r_out), (z1, r_out)], sides, None);
        let hole_sides = (sides / 2).max(12);
        let ring =
            |r: f32, n: usize, c: (f32, f32)| -> Vec<Vec2> { (0..n).map(|k| Vec2::new(c.0, c.1) + r * Vec2::from_angle(TAU * k as f32 / n as f32)).collect() };
        for &c in centres {
            let from = self.vertices.len();
            self.revolve(&[(z1, radius), (z0, radius)], hole_sides, None);
            for v in &mut self.vertices[from..] {
                v.position[0] += c.0;
                v.position[1] += c.1;
            }
        }
        let holes: Vec<Vec<Vec2>> = centres.iter().map(|&c| ring(radius, hole_sides, c)).collect();
        let poly = bridged(&ring(r_out, sides, (0.0, 0.0)), &holes);
        for t in triangulate(&poly) {
            for (z, nz) in [(z0, -1.0), (z1, 1.0)] {
                let p = t.map(|i| Vec3::new(poly[i].x, poly[i].y, z));
                self.tri(p, [Vec3::new(0.0, 0.0, nz); 3]);
            }
        }
    }

    /// A thin 6-sided cylinder between two points.
    pub fn segment(&mut self, a: Vec3, b: Vec3, radius: f32) {
        let axis = (b - a).normalize_or_zero();
        if axis == Vec3::ZERO {
            return;
        }
        let helper = if axis.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
        let e1 = axis.cross(helper).normalize();
        let e2 = axis.cross(e1);
        const SIDES: usize = 6;
        let ring = |i: usize| {
            let (s, c) = (TAU * i as f32 / SIDES as f32).sin_cos();
            e1 * c + e2 * s
        };
        for i in 0..SIDES {
            let (r0, r1) = (ring(i), ring(i + 1));
            let (a0, a1, b0, b1) = (a + r0 * radius, a + r1 * radius, b + r0 * radius, b + r1 * radius);
            self.tri([a0, a1, b1], [r0, r1, r1]);
            self.tri([a0, b1, b0], [r0, r1, r0]);
        }
    }

    /// A round wire of `radius` swept along `path` (points along a curve), `sides` round, with smooth normals: a torus or a bent rod
    /// shades as one surface instead of a chain of facets. The cross-section is carried along the path without twisting. An open
    /// path gets flat caps at both ends; a `closed` one joins its last point back to its first.
    pub fn wire(&mut self, path: &[Vec3], radius: f32, sides: usize, closed: bool) {
        let n = path.len();
        if n < 2 || sides < 3 {
            return;
        }
        let at = |i: usize| if closed { path[i % n] } else { path[i.min(n - 1)] };
        let tangent = |i: usize| {
            let (prev, next) = if closed { (path[(i + n - 1) % n], path[(i + 1) % n]) } else { (path[i.saturating_sub(1)], path[(i + 1).min(n - 1)]) };
            (next - prev).normalize_or_zero()
        };
        // One frame per point, each the last one's normal projected off the new tangent (parallel transport).
        let first = tangent(0);
        let helper = if first.z.abs() < 0.9 { Vec3::Z } else { Vec3::X };
        let mut normal = first.cross(helper).normalize_or_zero();
        let mut frames: Vec<(Vec3, Vec3)> = Vec::with_capacity(n);
        for i in 0..n {
            let t = tangent(i);
            normal = (normal - t * normal.dot(t)).normalize_or_zero();
            frames.push((normal, t.cross(normal)));
        }
        let ring = |i: usize, k: usize| {
            let (u, v) = frames[i % n];
            let (s, c) = (TAU * k as f32 / sides as f32).sin_cos();
            u * c + v * s
        };
        let rings = if closed { n } else { n - 1 };
        for i in 0..rings {
            let (a, b) = (at(i), at(i + 1));
            for k in 0..sides {
                let (a0, a1, b0, b1) = (ring(i, k), ring(i, k + 1), ring(i + 1, k), ring(i + 1, k + 1));
                self.tri([a + a0 * radius, a + a1 * radius, b + b1 * radius], [a0, a1, b1]);
                self.tri([a + a0 * radius, b + b1 * radius, b + b0 * radius], [a0, b1, b0]);
            }
        }
        if !closed {
            for (i, out) in [(0, -tangent(0)), (n - 1, tangent(n - 1))] {
                let points: Vec<Vec3> = (0..sides).map(|k| path[i] + ring(i, k) * radius).collect();
                self.fan(&points, out);
            }
        }
    }

    /// A fin plate: the polygon `outline` of `(z, height)` points (root edge at height 0) standing on a surface of radius `base`
    /// at `angle` (0 is +Y, increasing towards +X), `thickness` thick, its root sunk slightly into the parent, canted by `cant`
    /// radians about its span line through the root's leading edge (see [`tilt_point`]). Any simple polygon, convex or not.
    pub fn plate(&mut self, outline: &[(f32, f32)], z0: f32, base: f32, angle: f32, cant: f32, thickness: f32) {
        const SINK: f32 = 0.0005;
        if outline.len() < 3 {
            return;
        }
        let (s, c) = angle.sin_cos();
        let (u, t) = (Vec3::new(s, c, 0.0), Vec3::new(c, -s, 0.0));
        let t = tilt_dir(t, angle, cant);
        let half = t * (thickness / 2.0);
        let point = |&(z, h): &(f32, f32)| tilt_point(u * (base + h - if h <= 0.0 { SINK } else { 0.0 }) + Vec3::Z * (z0 + z), z0, angle, cant);
        let pts: Vec<Vec3> = outline.iter().map(point).collect();
        let flat: Vec<Vec2> = outline.iter().map(|&(z, h)| Vec2::new(z, h)).collect();
        for tri in triangulate(&flat) {
            let (a, b, cc) = (pts[tri[0]], pts[tri[1]], pts[tri[2]]);
            self.tri([a + half, b + half, cc + half], [t; 3]);
            self.tri([a - half, b - half, cc - half], [-t; 3]);
        }
        let centre = pts.iter().sum::<Vec3>() / pts.len() as f32;
        for i in 0..pts.len() {
            let j = (i + 1) % pts.len();
            if (pts[j] - pts[i]).length_squared() < 1e-12 {
                continue;
            }
            self.face(&[pts[i] + half, pts[j] + half, pts[j] - half, pts[i] - half], centre);
        }
    }

    /// A fin's fillet: a bead along each side of the root, from `z0` for `length`, one each side of a plate `thickness` thick,
    /// on a tube of radius `base` at `angle` and canted like the plate (see [`plate`](Self::plate)). `curved` makes the section a
    /// concave quarter circle of `radius`, otherwise a straight 45 degree chamfer with legs of `radius`.
    ///
    /// The foot follows the tube's curved surface (each section point's radial height is measured from the tube at its own
    /// sideways offset) and sinks slightly into it, and the section shrinks to nothing over a short run at each end so the bead
    /// runs out into the plate's leading and trailing root edges instead of ending in a flat cut.
    pub fn fillet(&mut self, z0: f32, length: f32, base: f32, angle: f32, cant: f32, thickness: f32, radius: f32, curved: bool) {
        const SINK: f32 = 0.0005;
        const ARC: usize = 12;
        const RUN: usize = 7;
        if radius <= 0.0 || length <= 0.0 || base <= 0.0 {
            return;
        }
        let (s, c) = angle.sin_cos();
        let (u, t) = (Vec3::new(s, c, 0.0), Vec3::new(c, -s, 0.0));
        let half = thickness / 2.0;
        // Unit section from the plate's face (phi = pi) round to the tube (phi = 3 pi / 2) about the centre (1, 1): (lat, h, nx, ny).
        let unit: Vec<(f32, f32, f32, f32)> = if curved {
            (0..=ARC)
                .map(|k| {
                    let phi = std::f32::consts::PI + k as f32 / ARC as f32 * std::f32::consts::FRAC_PI_2;
                    (1.0 + phi.cos(), 1.0 + phi.sin(), -phi.cos(), -phi.sin())
                })
                .collect()
        } else {
            let n = std::f32::consts::FRAC_1_SQRT_2;
            vec![(0.0, 1.0, n, n), (1.0, 0.0, n, n)]
        };
        // How big the section is at each station along the root: it ramps up over `run` at either end (a quarter-circle ease).
        let run = (radius * 2.5).min(length / 2.0);
        let mut stations: Vec<(f32, f32)> = Vec::new();
        for k in 0..=RUN {
            let q = k as f32 / RUN as f32;
            stations.push((run * q, (q * std::f32::consts::FRAC_PI_2).sin()));
        }
        for k in (0..=RUN).rev() {
            let q = k as f32 / RUN as f32;
            stations.push((length - run * q, (q * std::f32::consts::FRAC_PI_2).sin()));
        }
        stations.dedup_by(|b, a| (a.0 - b.0).abs() < 1e-7);
        for side in [1.0f32, -1.0] {
            // A section point: sideways offset from the plate's centre plane, height above the tube at that offset, and the
            // tube's slope there (the angle its surface leans away from the plate's tangent).
            let at = |z: f32, scale: f32, &(lat, h, nx, ny): &(f32, f32, f32, f32)| {
                let x = (half + radius * scale * lat).min(base * 0.95);
                let rise = (base * base - x * x).sqrt();
                let alpha = (x / base).asin();
                let height = radius * scale * h - if h <= 0.0 { SINK } else { 0.0 };
                let pos = u * (rise + height) + t * (side * x) + Vec3::Z * z;
                // Surface frame: outward normal and the tangent running away from the plate.
                let out = u * alpha.cos() + t * (side * alpha.sin());
                let away = t * (side * alpha.cos()) - u * alpha.sin();
                // The section's normal points to the circle's centre: sideways = away from the plate's face.
                let n = tilt_dir(away * nx + out * ny, angle, cant);
                (tilt_point(pos, z0, angle, cant), n)
            };
            for w in stations.windows(2) {
                let ((za, sa), (zb, sb)) = (w[0], w[1]);
                for k in 0..unit.len() - 1 {
                    let (p00, n00) = at(z0 + za, sa, &unit[k]);
                    let (p01, n01) = at(z0 + za, sa, &unit[k + 1]);
                    let (p10, n10) = at(z0 + zb, sb, &unit[k]);
                    let (p11, n11) = at(z0 + zb, sb, &unit[k + 1]);
                    // A section shrunk to nothing makes a degenerate triangle: skip it.
                    if (sa > 0.0 || sb > 0.0) && (p00 - p10).length_squared() + (p01 - p11).length_squared() > 0.0 {
                        let flat = |a: Vec3, b: Vec3, c: Vec3, fallback: Vec3| {
                            let n = (b - a).cross(c - a).normalize_or_zero();
                            if n.dot(fallback) < 0.0 {
                                -n
                            } else {
                                n
                            }
                        };
                        if curved {
                            self.tri([p00, p10, p11], [n00, n10, n11]);
                            self.tri([p00, p11, p01], [n00, n11, n01]);
                        } else {
                            let m = n00 + n01 + n10 + n11;
                            let n = flat(p00, p10, p11, m);
                            self.tri([p00, p10, p11], [n; 3]);
                            self.tri([p00, p11, p01], [n; 3]);
                        }
                    }
                }
            }
        }
    }
}

/// One polygon (counter-clockwise) that traces `outer` and each of `holes` (clockwise) joined to it by a pair of coincident edges, so that
/// [`triangulate`] fills the outer shape less the holes. Each hole is joined at its rightmost vertex to the nearest vertex of the shape so far
/// that it sees (no edge of the shape or of any hole between them). Holes must lie inside `outer` and not overlap.
fn bridged(outer: &[Vec2], holes: &[Vec<Vec2>]) -> Vec<Vec2> {
    let area = |p: &[Vec2]| (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>();
    let mut poly: Vec<Vec2> = outer.to_vec();
    if area(&poly) < 0.0 {
        poly.reverse();
    }
    let mut holes: Vec<Vec<Vec2>> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| {
            let mut h = h.clone();
            if area(&h) > 0.0 {
                h.reverse();
            }
            h
        })
        .collect();
    let right = |h: &Vec<Vec2>| h.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
    holes.sort_by(|a, b| right(b).total_cmp(&right(a)));
    // Whether segment `a`-`b` properly crosses the closed loop `edges` (a shared end point is not a crossing).
    let crosses = |a: Vec2, b: Vec2, edges: &[Vec2]| {
        (0..edges.len()).any(|i| {
            let (c, d) = (edges[i], edges[(i + 1) % edges.len()]);
            if [c, d].iter().any(|&p| p.distance_squared(a) < 1e-14 || p.distance_squared(b) < 1e-14) {
                return false;
            }
            let (o1, o2, o3, o4) = ((b - a).perp_dot(c - a), (b - a).perp_dot(d - a), (d - c).perp_dot(a - c), (d - c).perp_dot(b - c));
            o1 * o2 < 0.0 && o3 * o4 < 0.0
        })
    };
    for k in 0..holes.len() {
        let hole = &holes[k];
        let m = (0..hole.len()).max_by(|&i, &j| hole[i].x.total_cmp(&hole[j].x)).unwrap_or(0);
        let mut order: Vec<usize> = (0..poly.len()).collect();
        order.sort_by(|&i, &j| poly[i].distance_squared(hole[m]).total_cmp(&poly[j].distance_squared(hole[m])));
        let seen = |v: usize| {
            !crosses(hole[m], poly[v], &poly) && !crosses(hole[m], poly[v], hole) && holes[k + 1..].iter().all(|other| !crosses(hole[m], poly[v], other))
        };
        // A hole that sees no vertex (overlapping input) is left out rather than corrupting the shape.
        let Some(v) = order.into_iter().find(|&v| seen(v)) else { continue };
        let mut joined: Vec<Vec2> = poly[..=v].to_vec();
        joined.extend((0..=hole.len()).map(|i| hole[(m + i) % hole.len()]));
        joined.extend_from_slice(&poly[v..]);
        poly = joined;
    }
    poly
}

/// Ear-clipping triangulation of a simple polygon (either winding): triples of indices.
pub fn triangulate(poly: &[Vec2]) -> Vec<[usize; 3]> {
    let n = poly.len();
    let area: f32 = (0..n).map(|i| poly[i].perp_dot(poly[(i + 1) % n])).sum::<f32>() / 2.0;
    let mut idx: Vec<usize> = if area >= 0.0 { (0..n).collect() } else { (0..n).rev().collect() };
    let mut out = Vec::with_capacity(n.saturating_sub(2));
    let inside = |p: Vec2, a: Vec2, b: Vec2, c: Vec2| {
        let (d1, d2, d3) = ((b - a).perp_dot(p - a), (c - b).perp_dot(p - b), (a - c).perp_dot(p - c));
        d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
    };
    let mut guard = 0;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (pa, pb, pc) = (poly[a], poly[b], poly[c]);
            if (pb - pa).perp_dot(pc - pb) <= 1e-12 {
                return false;
            }
            idx.iter().all(|&o| o == a || o == b || o == c || poly[o] == pa || poly[o] == pb || poly[o] == pc || !inside(poly[o], pa, pb, pc))
        });
        match ear {
            Some(i) => {
                let (a, b, c) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
                out.push([a, b, c]);
                idx.remove(i);
            }
            // Degenerate input (collinear runs): drop the flattest corner so the loop always ends.
            None => {
                idx.remove(0);
            }
        }
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polygon_area(poly: &[Vec2], tris: &[[usize; 3]]) -> f32 {
        tris.iter().map(|t| (poly[t[1]] - poly[t[0]]).perp_dot(poly[t[2]] - poly[t[0]]).abs() / 2.0).sum()
    }

    #[test]
    fn triangulation_covers_convex_and_concave_polygons() {
        let square = [Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(1.0, 1.0), Vec2::new(0.0, 1.0)];
        assert!((polygon_area(&square, &triangulate(&square)) - 1.0).abs() < 1e-6);
        // An L shape (concave), area 3, in clockwise order too.
        let l = [Vec2::new(0.0, 0.0), Vec2::new(2.0, 0.0), Vec2::new(2.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, 2.0), Vec2::new(0.0, 2.0)];
        assert!((polygon_area(&l, &triangulate(&l)) - 3.0).abs() < 1e-6);
        let reversed: Vec<Vec2> = l.iter().rev().copied().collect();
        assert!((polygon_area(&reversed, &triangulate(&reversed)) - 3.0).abs() < 1e-6);
    }

    #[test]
    fn a_perforated_disc_is_filled_everywhere_but_its_holes() {
        let mut s = Sink::default();
        let centres = [(0.0, 0.02), (0.017, -0.01), (-0.017, -0.01)];
        s.perforated(0.05, &centres, 0.009, 0.0, 0.006, 32);
        // the front face's area is the disc's less the holes' (as polygons)
        let face: f32 = s
            .vertices
            .chunks(3)
            .filter(|t| t.iter().all(|v| v.position[2] == 0.006 && v.normal[2] == 1.0))
            .map(|t| {
                let [a, b, c] = [0, 1, 2].map(|i| Vec2::new(t[i].position[0], t[i].position[1]));
                (b - a).perp_dot(c - a).abs() / 2.0
            })
            .sum();
        let polygon = |r: f32, n: f32| n / 2.0 * r * r * (TAU / n).sin();
        let want = polygon(0.05, 32.0) - 3.0 * polygon(0.009, 16.0);
        assert!((face - want).abs() < want * 1e-3, "{face} vs {want}");
        assert!(s.vertices.len() % 3 == 0);
    }

    #[test]
    fn solids_emit_whole_triangles_facing_outward() {
        let mut s = Sink::default();
        s.tube(0.04, 0.035, 0.0, 0.2, 16);
        s.cuboid(0.02, 0.01, 0.0, 0.05);
        s.plate(&[(0.0, 0.0), (0.03, 0.06), (0.08, 0.06), (0.1, 0.0)], 0.0, 0.04, 0.5, 0.2, 0.003);
        assert!(!s.vertices.is_empty() && s.vertices.len() % 3 == 0);
        for tri in s.vertices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(tri[i].position));
            let n = Vec3::from(tri[0].normal) + Vec3::from(tri[1].normal) + Vec3::from(tri[2].normal);
            assert!((b - a).cross(c - a).dot(n) >= -1e-9);
        }
    }
}
