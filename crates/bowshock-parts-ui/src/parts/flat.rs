//! The flat parts of a design (centering rings, bulkheads, fins): their bounding boxes for sheet layouts and their outlines for DXF
//! export. Both come in the order the parts appear in the rocket, one entry per piece to cut.

use std::f64::consts::TAU;

use bowshock_model::{InternalKind, PartId, Rocket};
use bowshock_parts::dxf::Shape;
use bowshock_parts::plan::Flats;

/// Segments of a circle drawn as a polygon.
const SEGMENTS: usize = 96;

/// One flat piece: its bounding box (m) and its outline (mm).
struct Piece {
    part: PartId,
    size: (f64, f64),
    shape: Shape,
}

/// A disc of `od` mm with a round hole of `id` mm (none when `id` is 0), in its own frame.
fn ring(od: f64, id: f64) -> Shape {
    let r = od / 2.0;
    let outline = (0..SEGMENTS)
        .map(|i| {
            let a = TAU * i as f64 / SEGMENTS as f64;
            (r + r * a.cos(), r + r * a.sin())
        })
        .collect();
    Shape { outline: vec![outline], circles: if id > 0.0 { vec![((r, r), id / 2.0)] } else { Vec::new() } }
}

fn pieces(rocket: &Rocket) -> Vec<Piece> {
    let mut out = Vec::new();
    for part in rocket.internals() {
        if !matches!(part.kind, InternalKind::CenteringRing { .. } | InternalKind::Bulkhead { .. }) {
            continue;
        }
        let Some(res) = rocket.resolved(part.id) else { continue };
        if res.outer_diameter <= 0.0 {
            continue;
        }
        let (od, id) = (res.outer_diameter * 1000.0, res.inner_diameter.max(0.0) * 1000.0);
        out.push(Piece { part: part.id, size: (res.outer_diameter, res.outer_diameter), shape: ring(od, id) });
    }
    for radial in rocket.radials().iter().filter(|r| r.kind.is_fin()) {
        for i in 0..usize::from(radial.count.max(1)) {
            let Some(outline) = radial.effective(i).kind.planform() else { continue };
            let min = outline.iter().fold((f64::INFINITY, f64::INFINITY), |m, p| (m.0.min(p.0), m.1.min(p.1)));
            let max = outline.iter().fold((f64::NEG_INFINITY, f64::NEG_INFINITY), |m, p| (m.0.max(p.0), m.1.max(p.1)));
            if !(max.0 > min.0 && max.1 > min.1) {
                continue;
            }
            let pts = outline.iter().map(|p| ((p.0 - min.0) * 1000.0, (p.1 - min.1) * 1000.0)).collect();
            out.push(Piece { part: radial.id, size: (max.0 - min.0, max.1 - min.1), shape: Shape { outline: vec![pts], circles: Vec::new() } });
        }
    }
    out
}

/// The bounding box (w, h, m) of every piece of every flat part: one per ring or bulkhead, one per fin.
pub fn flats(rocket: &Rocket) -> Flats {
    let mut out = Flats::new();
    for p in pieces(rocket) {
        out.entry(p.part).or_default().push(p.size);
    }
    out
}

/// The outline of every piece of part `id` (mm), in the order of its boxes in [`flats`].
pub fn shapes(rocket: &Rocket, id: PartId) -> Vec<Shape> {
    pieces(rocket).into_iter().filter(|p| p.part == id).map(|p| p.shape).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_is_a_closed_disc_with_one_hole() {
        let s = ring(76.0, 54.0);
        assert_eq!(s.outline.len(), 1);
        assert_eq!(s.circles, vec![((38.0, 38.0), 27.0)]);
        let (x0, y0, x1, y1) = s.bounds().expect("bounds");
        assert!((x1 - x0 - 76.0).abs() < 1.0 && (y1 - y0 - 76.0).abs() < 1.0);
    }

    #[test]
    fn a_bulkhead_has_no_hole() {
        assert!(ring(76.0, 0.0).circles.is_empty());
    }
}
