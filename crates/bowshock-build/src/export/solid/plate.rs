//! Flat plates extruded to their thickness.

use super::*;

/// A flat part: the loop of its outline and its round holes, mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    /// The outline, each ring a closed polygon without its first point repeated at the end.
    pub outline: Vec<Vec<(f64, f64)>>,
    /// Round holes: centre and radius.
    pub holes: Vec<((f64, f64), f64)>,
}

/// `ring` as a counter-clockwise (`ccw`) or clockwise loop without a repeated end point.
pub(super) fn oriented(ring: &[P], ccw: bool) -> Vec<P> {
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
