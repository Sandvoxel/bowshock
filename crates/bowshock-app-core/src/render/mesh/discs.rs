//! The solids at the ends and inside of bays and bulkheads: closure discs, caps, cup sides, rods and wire hardware.

use std::f32::consts::PI;

use bowshock_model::{hardware_wire, Face, PartId, PieceKind, Rocket};
use glam::Vec3;

use super::builder::{Builder, Section};
use super::{END_SET, INNER_SEGMENTS, INSET};
use crate::render::solids::Sink;

/// Facets of the half-round of a U-bolt's loop and of half an eyebolt's eye.
const LOOP_FACETS: usize = 24;
/// Facets around the wire of a U-bolt or an eyebolt.
const WIRE_SIDES: usize = 12;

/// Emits the solids of bay coupler or bulkhead `id` beside the part's own body (see [`Rocket::bay_pieces`], [`Rocket::bulkhead_pieces`]).
/// `z0` is the part's fore face; `outer` and `bore` are the radii a cap and a bay's plug may fill. The caller draws a bulkhead's own disc and sets the tags.
pub(super) fn disc_solids(b: &mut Builder, rocket: &Rocket, id: PartId, z0: f32, (outer, bore): (f32, f32), system: f32, state: f32) {
    let bay = rocket.bay(id).is_some();
    let pieces = if bay { rocket.bay_pieces(id) } else { rocket.bulkhead_pieces(id) };
    let disc = pieces.iter().find(|p| p.kind == PieceKind::Disc);
    let wire = disc.map_or(0.0, |p| hardware_wire(p.diameter) as f32);
    // The shaft or legs sink a wire diameter into the closure; a cup's go through the disc and on into the mount.
    let sink = match disc {
        Some(d) if rocket.cup_intrusion(id) > 0.0 => (d.length() + rocket.cup_intrusion(id)) as f32,
        _ => wire,
    };
    for piece in pieces {
        let (fore, aft) = (z0 + piece.fore as f32, z0 + piece.aft as f32);
        match piece.kind {
            PieceKind::Disc | PieceKind::Cap if piece.kind == PieceKind::Disc && !bay => {}
            PieceKind::Disc | PieceKind::Cap => {
                let limit = if piece.kind == PieceKind::Disc { bore } else { outer };
                let r = (piece.diameter as f32 / 2.0).min(limit);
                let hole = (piece.inner as f32 / 2.0).min(r);
                // The plug's inside face is set off the cap's back face, which lies in the coupler's end plane.
                let (fore, aft) = match (piece.kind, piece.side) {
                    (PieceKind::Disc, Some(Face::Fore)) => (fore + END_SET, aft),
                    (PieceKind::Disc, _) => (fore, aft - END_SET),
                    _ => (fore, aft),
                };
                if piece.holes > 1 && !bay {
                    // A clustered tube through a bulkhead's cap: a hole at each tube's centre.
                    let holes: Vec<(f32, f32)> = rocket.ring_holes(id).into_iter().map(|(x, y)| (x as f32, y as f32)).collect();
                    let hole = (hole - INSET).max(0.0);
                    b.inner.perforated(r, &holes, hole, fore, aft, INNER_SEGMENTS);
                    b.cap_perforated(r, (&holes, hole), (fore, aft), system, state);
                    continue;
                }
                b.inner.tube(r, hole, fore, aft, INNER_SEGMENTS);
                let section = if hole > 0.0 { Section::Tube { outer: r, inner: hole } } else { Section::Cylinder(r) };
                b.cap_section(section, fore, aft, system, state);
            }
            PieceKind::Wall => {
                // Inside the bore it is drawn in and against the mount it fills in to, as a ring's face is (see the disc's own).
                let r = (piece.diameter as f32 / 2.0).min(bore);
                let hole = (piece.inner as f32 / 2.0).min(r);
                let fore = fore + END_SET;
                b.inner.tube(r - INSET, hole + INSET, fore, aft, INNER_SEGMENTS);
                b.cap_section(Section::Tube { outer: r, inner: hole }, fore, aft, system, state);
            }
            PieceKind::Rod => {
                let (s, c) = (piece.angle as f32).sin_cos();
                let at = |z: f32| Vec3::new(c, s, 0.0) * piece.axis_offset as f32 + Vec3::Z * z;
                b.inner.segment(at(fore), at(aft), piece.diameter as f32 / 2.0);
            }
            PieceKind::UBolt | PieceKind::Eyebolt => {
                // The piece spans from the disc's outer face out to the loop's tip; which end is the face tells the way out.
                let out = if piece.side == Some(Face::Fore) { -1.0 } else { 1.0 };
                let face = if out < 0.0 { aft } else { fore };
                hardware(&mut b.inner, piece.kind, (face, out), (wire, (aft - fore).abs(), piece.diameter as f32, sink), piece.axis_offset as f32);
            }
        }
    }
}

/// A U-bolt or eyebolt on the face at `face.0`, reaching out along `face.1` (+1 aft, -1 fore): wire diameter `wire`, `stand` out and
/// `width` wide, legs or shaft `sink` into the closure, its axis `lift` off the part's along +Y (rotated 90° from +X so it stays visible above the motor tube).
fn hardware(s: &mut Sink, kind: PieceKind, (face, out): (f32, f32), (wire, stand, width, sink): (f32, f32, f32, f32), lift: f32) {
    let r = wire / 2.0;
    let half = (width - wire) / 2.0;
    let at = |u: f32, z: f32| if lift.abs() > 1e-6 { Vec3::new(-u, lift, face + out * z) } else { Vec3::new(0.0, u, face + out * z) };
    let sink = -sink;
    match kind {
        PieceKind::UBolt => {
            // One wire: up one leg, over the half-round, down the other.
            let centre = (stand - r - half).max(0.0);
            let mut path = vec![at(-half, sink), at(-half, centre)];
            path.extend((1..LOOP_FACETS).map(|i| {
                let t = PI * (1.0 - i as f32 / LOOP_FACETS as f32);
                at(half * t.cos(), centre + half * t.sin())
            }));
            path.extend([at(half, centre), at(half, sink)]);
            s.wire(&path, r, WIRE_SIDES, false);
        }
        _ => {
            // A shaft, and the eye as a torus on its end.
            let centre = stand / 2.0;
            s.wire(&[at(0.0, sink), at(0.0, centre - half)], r, WIRE_SIDES, false);
            let ring: Vec<Vec3> = (0..2 * LOOP_FACETS)
                .map(|i| {
                    let t = std::f32::consts::TAU * i as f32 / (2 * LOOP_FACETS) as f32;
                    at(half * t.sin(), centre - half * t.cos())
                })
                .collect();
            s.wire(&ring, r, WIRE_SIDES, true);
        }
    }
}
