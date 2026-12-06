//! Geometry rebuilt every frame and drawn after the environment and the mesh: the Simulate replay's shock cords, shroud lines and
//! canopy fabric. Plain triangles in viewport world coordinates with a normal and a colour per vertex, lit by the body's light
//! with soft wrap lighting and drawn double-sided (`dynamic.wgsl`). Front faces wind counter-clockwise seen from the side their
//! normals point to, like the mesh's.

use std::f32::consts::TAU;

use glam::{Mat4, Vec3};
use iced::Color;

/// Squared length below which a direction counts as none (coincident points of a packed rope).
const DEGENERATE: f32 = 1.0e-12;

/// One vertex of [`DynamicGeometry`], as the GPU reads it.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DynVertex {
    /// Viewport world position, metres as drawn.
    pub position: [f32; 3],
    /// Unit normal on the front side (the shader flips it for back faces; a zero normal is lit as facing the eye).
    pub normal: [f32; 3],
    /// Straight-alpha colour packed for the target like the theme's colours (see [`packed`]); alpha below 1 lets what is behind
    /// show through.
    pub color: [f32; 4],
}

/// Triangles for one frame, in viewport world coordinates (`Scene::dynamic`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DynamicGeometry {
    pub vertices: Vec<DynVertex>,
    /// Triangle list into `vertices`, three per triangle.
    pub indices: Vec<u32>,
}

/// `color` (straight sRGB with alpha, like the theme's colours) packed for the target the way the rest of the UI's colours are:
/// linear for an sRGB target, as written otherwise.
pub fn packed(color: Color) -> [f32; 4] {
    iced::advanced::graphics::color::pack(color).components()
}

impl DynamicGeometry {
    /// Whether there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// The index the next pushed vertex gets.
    fn base(&self) -> u32 {
        u32::try_from(self.vertices.len()).expect("dynamic geometry fits u32 indices")
    }

    /// Appends a triangle mesh (a canopy's cloth): `positions` and `normals` (one per vertex) placed by `transform`, triangles
    /// `indices` into them (three per triangle, counter-clockwise seen from the normals' side), all in `color`. Normals follow
    /// the transform's inverse transpose and are renormalised; a mirroring transform reverses the winding so front faces stay
    /// front.
    pub fn push_mesh(&mut self, positions: &[[f32; 3]], normals: &[[f32; 3]], indices: &[u32], transform: Mat4, color: Color) {
        debug_assert_eq!(positions.len(), normals.len(), "one normal per position");
        let base = self.base();
        let color = packed(color);
        let determinant = transform.determinant();
        let normal_matrix = if determinant != 0.0 { transform.inverse().transpose() } else { transform };
        self.vertices.extend(positions.iter().zip(normals).map(|(&p, &n)| DynVertex {
            position: transform.transform_point3(Vec3::from(p)).to_array(),
            normal: normal_matrix.transform_vector3(Vec3::from(n)).normalize_or_zero().to_array(),
            color,
        }));
        if determinant < 0.0 {
            self.indices.extend(indices.as_chunks::<3>().0.iter().flat_map(|t| [base + t[0], base + t[2], base + t[1]]));
        } else {
            self.indices.extend(indices.iter().map(|&i| base + i));
        }
    }

    /// Appends a round tube of `radius` with `sides` (at least 3) facets along the polyline `points` (at least two; fewer draws
    /// nothing): a ring of smooth outward normals at every point, its frame carried along the line without twisting. The ends
    /// are open. Coincident points (a packed cord) are allowed: they reuse the last good direction.
    pub fn push_tube(&mut self, points: &[Vec3], radius: f32, sides: usize, color: Color) {
        if points.len() < 2 {
            return;
        }
        let sides = sides.max(3);
        let base = self.base();
        let color = packed(color);
        let mut tangent = first_direction(points);
        let mut normal = tangent.any_orthonormal_vector();
        let last = points.len() - 1;
        for (i, &p) in points.iter().enumerate() {
            tangent = (points[(i + 1).min(last)] - points[i.saturating_sub(1)]).try_normalize().unwrap_or(tangent);
            // Parallel transport: the previous ring's normal with its component along the new tangent removed.
            normal = (normal - tangent * normal.dot(tangent)).try_normalize().unwrap_or_else(|| tangent.any_orthonormal_vector());
            let binormal = tangent.cross(normal);
            self.vertices.extend((0..sides).map(|k| {
                let (s, c) = (TAU * k as f32 / sides as f32).sin_cos();
                let out = normal * c + binormal * s;
                DynVertex { position: (p + out * radius).to_array(), normal: out.to_array(), color }
            }));
        }
        let sides = sides as u32;
        for ring in 0..last as u32 {
            let (a0, b0) = (base + ring * sides, base + (ring + 1) * sides);
            for k in 0..sides {
                let k1 = (k + 1) % sides;
                // Around the ring k -> k + 1 turns right-handed about the tangent, so (a, a', b') winds counter-clockwise seen
                // from outside.
                self.indices.extend([a0 + k, a0 + k1, b0 + k1, a0 + k, b0 + k1, b0 + k]);
            }
        }
    }

    /// Appends a flat strip `width` wide along the polyline `points` (at least two; fewer draws nothing), turned at every point
    /// to face `eye` (the camera's eye; a point far along the view when orthographic), its normals towards the eye. The
    /// cheaper rope: two vertices per point.
    pub fn push_ribbon(&mut self, points: &[Vec3], width: f32, eye: Vec3, color: Color) {
        if points.len() < 2 {
            return;
        }
        let base = self.base();
        let color = packed(color);
        let half = width / 2.0;
        let mut tangent = first_direction(points);
        let mut side = tangent.any_orthonormal_vector();
        let last = points.len() - 1;
        for (i, &p) in points.iter().enumerate() {
            tangent = (points[(i + 1).min(last)] - points[i.saturating_sub(1)]).try_normalize().unwrap_or(tangent);
            // Seen end-on there is no facing side: keep the last one, squared to the tangent.
            side = tangent
                .cross(eye - p)
                .try_normalize()
                .or_else(|| (side - tangent * side.dot(tangent)).try_normalize())
                .unwrap_or_else(|| tangent.any_orthonormal_vector());
            let normal = side.cross(tangent).to_array();
            self.vertices.push(DynVertex { position: (p - side * half).to_array(), normal, color });
            self.vertices.push(DynVertex { position: (p + side * half).to_array(), normal, color });
        }
        for i in 0..last as u32 {
            let (l0, r0, l1, r1) = (base + 2 * i, base + 2 * i + 1, base + 2 * i + 2, base + 2 * i + 3);
            self.indices.extend([l0, r0, r1, l0, r1, l1]);
        }
    }
}

/// The direction of the first segment of `points` that has a length, or `+Z` when they all coincide.
fn first_direction(points: &[Vec3]) -> Vec3 {
    points.windows(2).map(|w| w[1] - w[0]).find(|d| d.length_squared() > DEGENERATE).map_or(Vec3::Z, Vec3::normalize)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every triangle's winding agrees with its vertices' normals (counter-clockwise seen from the normal side), and every
    /// normal is unit length.
    fn assert_wound_with_normals(g: &DynamicGeometry) {
        assert_eq!(g.indices.len() % 3, 0);
        assert!(g.indices.iter().all(|&i| (i as usize) < g.vertices.len()), "indices in range");
        for v in &g.vertices {
            assert!((Vec3::from(v.normal).length() - 1.0).abs() < 1e-5, "unit normal {:?}", v.normal);
        }
        for t in g.indices.as_chunks::<3>().0 {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(g.vertices[i as usize].position));
            let face = (b - a).cross(c - a);
            let normal: Vec3 = t.iter().map(|&i| Vec3::from(g.vertices[i as usize].normal)).sum();
            assert!(face.dot(normal) > 0.0, "triangle {t:?} wound against its normals");
        }
    }

    /// A tube has a ring of `sides` vertices per point, two triangles per facet per segment, every vertex exactly `radius` from
    /// its point and its normal pointing straight out from it, round bends.
    #[test]
    fn a_tube_has_rings_at_its_radius() {
        let points = [Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.5, 2.0), Vec3::new(2.0, 0.0, 2.0), Vec3::new(2.5, -1.0, 1.0)];
        let mut g = DynamicGeometry::default();
        g.push_tube(&points, 0.05, 6, Color::WHITE);
        assert_eq!(g.vertices.len(), points.len() * 6);
        assert_eq!(g.indices.len(), (points.len() - 1) * 6 * 6);
        for (i, ring) in g.vertices.chunks(6).enumerate() {
            for v in ring {
                let out = Vec3::from(v.position) - points[i];
                assert!((out.length() - 0.05).abs() < 1e-6, "radius {}", out.length());
                assert!(out.normalize().dot(Vec3::from(v.normal)) > 1.0 - 1e-5, "normal points out");
            }
        }
        assert_wound_with_normals(&g);
    }

    /// Fewer than three sides still makes a closed triangle-section tube; a single point draws nothing, and coincident points
    /// (a packed rope, wholly or in part) give unit normals and no NaN.
    #[test]
    fn a_tube_degenerates_gracefully() {
        let mut g = DynamicGeometry::default();
        g.push_tube(&[Vec3::ZERO], 0.1, 4, Color::WHITE);
        assert!(g.is_empty());
        g.push_tube(&[Vec3::ONE, Vec3::ONE, Vec3::ONE], 0.1, 1, Color::WHITE);
        assert_eq!(g.vertices.len(), 9);
        assert_eq!(g.indices.len(), 2 * 3 * 6);
        g.push_tube(&[Vec3::ZERO, Vec3::Z, Vec3::Z, Vec3::new(1.0, 0.0, 2.0)], 0.1, 5, Color::WHITE);
        assert!(g.vertices.iter().all(|v| v.position.iter().chain(&v.normal).all(|x| x.is_finite())));
        assert!(g.vertices.iter().all(|v| (Vec3::from(v.normal).length() - 1.0).abs() < 1e-5));
    }

    /// A ribbon is two vertices per point, two triangles per segment, `width` across, facing the eye.
    #[test]
    fn a_ribbon_faces_the_eye() {
        let points = [Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), Vec3::new(2.0, 1.0, 0.0)];
        let eye = Vec3::new(1.0, 0.0, 10.0);
        let mut g = DynamicGeometry::default();
        g.push_ribbon(&points, 0.02, eye, Color::BLACK);
        assert_eq!(g.vertices.len(), 6);
        assert_eq!(g.indices.len(), 12);
        for (i, pair) in g.vertices.chunks(2).enumerate() {
            let (l, r) = (Vec3::from(pair[0].position), Vec3::from(pair[1].position));
            assert!((l.distance(r) - 0.02).abs() < 1e-6);
            assert!(((l + r) / 2.0).distance(points[i]) < 1e-6);
            assert!(Vec3::from(pair[0].normal).dot(eye - points[i]) > 0.0, "faces the eye");
        }
        assert_wound_with_normals(&g);
    }

    /// A mesh is appended after what is there (indices offset), placed and coloured; a mirroring transform reverses each
    /// triangle so the winding still agrees with the transformed normals.
    #[test]
    fn a_mesh_is_appended_and_placed() {
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let normals = [[0.0, 0.0, 1.0]; 3];
        let mut g = DynamicGeometry::default();
        g.push_tube(&[Vec3::ZERO, Vec3::X], 0.1, 3, Color::WHITE);
        let before = g.vertices.len() as u32;
        let place = Mat4::from_translation(Vec3::new(0.0, 0.0, 5.0)) * Mat4::from_scale(Vec3::splat(2.0));
        g.push_mesh(&positions, &normals, &[0, 1, 2], place, Color::from_rgba(1.0, 0.0, 0.0, 0.5));
        assert_eq!(&g.indices[g.indices.len() - 3..], &[before, before + 1, before + 2]);
        assert_eq!(g.vertices[before as usize + 1].position, [2.0, 0.0, 5.0]);
        assert_eq!(g.vertices[before as usize].color[3], 0.5);
        assert_wound_with_normals(&g);

        let mut mirrored = DynamicGeometry::default();
        mirrored.push_mesh(&positions, &normals, &[0, 1, 2], Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0)), Color::WHITE);
        assert_eq!(mirrored.indices, [0, 2, 1]);
        assert_wound_with_normals(&mirrored);
    }
}
