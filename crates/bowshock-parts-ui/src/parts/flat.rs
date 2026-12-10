//! The flat parts of a design (centering rings, bulkheads and their caps, the closures of avionics bays, fins): their bounding boxes for sheet
//! layouts and their outlines for DXF export. Both come in the order the parts appear in the rocket, one entry per piece to cut.

use std::f64::consts::TAU;

use bowshock_model::{hardware_wire, InternalKind, PartId, PieceKind, Rocket};
use bowshock_parts::dxf::Shape;
use bowshock_parts::plan::Flats;
use bowshock_parts::require::closure_discs;

/// Segments of a circle drawn as a polygon.
const SEGMENTS: usize = 96;

/// One flat piece: its bounding box (m) and its outline (mm).
struct Flat {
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

/// The flat discs of bay coupler or bulkhead `id`: for a bay its closure discs (see [`closure_discs`]); for a bulkhead the disc itself
/// (not a cup's) and its cap. Each a disc with the holes the bay's rods and the hardware through it make. Rod holes stand at their circle and angle
/// (0° to the right, counter-clockwise, y up as in the DXF); a U-bolt's two holes and an eyebolt's one lie on the vertical through
/// the bolt's axis (the centre of a solid disc, the middle of a ring's width), as the Print templates draw them.
fn disc_pieces(rocket: &Rocket, id: PartId) -> Vec<Flat> {
    let bay = rocket.bay(id).is_some();
    let solids = if bay { rocket.bay_pieces(id) } else { rocket.bulkhead_pieces(id) };
    let Some(base) = solids.iter().find(|p| p.kind == PieceKind::Disc).filter(|p| p.diameter > 0.0) else { return Vec::new() };
    let wire = hardware_wire(base.diameter);
    // A bulkhead is its own disc; its cap and a bay's discs are sourced under their closure ids.
    // A cup is one piece with its sides: it is made, not cut from sheet (see `NeedKind::Cup`).
    let own = (!bay && rocket.bulkhead_cup(id).is_none()).then_some((id, *base));
    own.into_iter()
        .chain(closure_discs(rocket, id))
        .map(|(part, disc)| {
            let (od, r) = (disc.diameter * 1000.0, disc.diameter * 500.0);
            let mut shape = ring(od, disc.inner * 1000.0);
            // Where a clustered tube passes through, a hole at each tube's centre in place of the one at the middle.
            if disc.holes > 1 && !bay {
                shape.circles = rocket.ring_holes(id).into_iter().map(|(x, y)| ((r + x * 1000.0, r + y * 1000.0), disc.inner * 500.0)).collect();
            }
            let mut hole = |dx: f64, dy: f64, d: f64| shape.circles.push(((r + dx * 1000.0, r + dy * 1000.0), d * 500.0));
            for rod in solids.iter().filter(|p| p.kind == PieceKind::Rod) {
                hole(rod.axis_offset * rod.angle.cos(), rod.axis_offset * rod.angle.sin(), rod.diameter);
            }
            // A bay's disc takes the bolt of its end; a bulkhead's disc takes every bolt through it, its cap the bolt on its face.
            let through = |p: &&bowshock_model::Piece| matches!(p.kind, PieceKind::UBolt | PieceKind::Eyebolt) && (disc.side.is_none() || p.side == disc.side);
            for bolt in solids.iter().filter(through) {
                let half = (bolt.diameter - wire) / 2.0;
                let ys = if bolt.kind == PieceKind::UBolt { [-half, half] } else { [0.0, 0.0] };
                for &y in &ys[..if bolt.kind == PieceKind::UBolt { 2 } else { 1 }] {
                    hole(bolt.axis_offset, y, wire);
                }
            }
            Flat { part, size: (disc.diameter, disc.diameter), shape }
        })
        .collect()
}

fn pieces(rocket: &Rocket) -> Vec<Flat> {
    let mut out = Vec::new();
    for part in rocket.internals() {
        if part.kind.bay().is_some() || matches!(part.kind, InternalKind::Bulkhead(_)) {
            out.extend(disc_pieces(rocket, part.id));
        }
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
            out.push(Flat { part: radial.id, size: (max.0 - min.0, max.1 - min.1), shape: Shape { outline: vec![pts], circles: Vec::new() } });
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
    fn a_ring_on_a_clustered_tube_is_cut_with_a_hole_at_each_tube() {
        use bowshock_model::{Bulkhead, ClusterLayout, MotorCluster, PartKind};
        let mut rocket = Rocket::default();
        let tube = rocket.insert(0, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
        let mount = rocket
            .attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.0185, thickness: 0.001, length: 0.2, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let id = rocket.attach_internal(tube, 0.4, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        assert_eq!(shapes(&rocket, id)[0].circles.len(), 1);
        assert!(rocket.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 3))));
        let shape = &shapes(&rocket, id)[0];
        assert_eq!(shape.circles.len(), 3);
        let r = rocket.resolved(id).unwrap().outer_diameter * 500.0;
        let centroid = shape.circles.iter().fold((0.0, 0.0), |a, c| (a.0 + c.0 .0 / 3.0, a.1 + c.0 .1 / 3.0));
        assert!((centroid.0 - r).abs() < 1e-9 && (centroid.1 - r).abs() < 1e-9 && shape.circles.iter().all(|c| (c.1 - 9.25).abs() < 1e-9));
    }

    #[test]
    fn a_bulkhead_has_no_hole() {
        assert!(ring(76.0, 0.0).circles.is_empty());
    }

    #[test]
    fn a_bays_closures_are_discs_pierced_by_its_rods_and_hardware() {
        use bowshock_model::{Bay, NoseShape, PartKind};
        let mut rocket = Rocket::default();
        rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.076, tip_radius: 0.0 }).unwrap();
        let tube = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.076 }).unwrap();
        let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None };
        let coupler = rocket.attach_internal(tube, 0.1, kind).unwrap();
        assert!(flats(&rocket).is_empty(), "a plain coupler is not flat");
        let size = rocket.resolved(coupler).unwrap();
        assert!(rocket.set_bay(coupler, Bay::default_for(size.inner_diameter)));

        let all = flats(&rocket);
        let ids: Vec<PartId> = closure_discs(&rocket, coupler).into_iter().map(|d| d.0).collect();
        assert_eq!(ids.len(), 4);
        assert_eq!(all.keys().copied().collect::<std::collections::BTreeSet<_>>(), ids.iter().copied().collect());
        // Plug at the bore, cap at the outer diameter, each pierced by two rods and two U-bolt legs.
        assert!((all[&ids[0]][0].0 - size.inner_diameter).abs() < 1e-9 && (all[&ids[1]][0].0 - size.outer_diameter).abs() < 1e-9);
        for id in &ids {
            let shape = &shapes(&rocket, *id)[0];
            assert_eq!(shape.circles.len(), 4, "{:?}", shape.circles);
            let r = shape.circles.iter().map(|c| c.1).fold(0.0, f64::max);
            assert!((r - 3.175).abs() < 1e-9, "the rods are the widest holes: {r}");
        }
    }
}
