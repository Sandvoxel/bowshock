use std::f64::consts::PI;

use super::pieces::{NUT_THICKNESS, THREAD_PAST};
use super::*;
use crate::geometry::{NoseShape, PartKind};
use crate::handles::Dim;
use crate::internal::InternalKind;
use crate::material::{MaterialId, MaterialKind};
use crate::rocket::Rocket;
use crate::PartId;

const D: f64 = 0.0762;
const WALL: f64 = 0.0016;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1e-9)
}

/// A nose cone over a 0.6 m tube; returns the tube.
fn tube_rocket() -> (Rocket, PartId) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: D, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: D }).unwrap();
    (r, tube)
}

/// A coupler `length` long with its fore end `offset` behind the fore face of `tube`.
fn coupler_at(r: &mut Rocket, tube: PartId, offset: f64, length: f64) -> PartId {
    let id = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: WALL, length, bay: None }).unwrap();
    r.move_internal(id, tube, offset).unwrap();
    id
}

fn pieces_of(r: &Rocket, id: PartId) -> Vec<PieceKind> {
    r.bulkhead_pieces(id).iter().map(|p| p.kind).collect()
}

#[test]
fn a_disc_around_a_motor_tube_is_a_ring_and_a_solid_elsewhere() {
    let (mut r, tube) = tube_rocket();
    let mount = r
        .attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let ring = r.attach_internal(tube, 0.4, Bulkhead::new(0.006).into()).unwrap();
    let solid = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).into()).unwrap();
    let size = r.resolved(ring).unwrap();
    assert!(r.is_ring(ring) && close(size.inner_diameter, 0.054) && size.inner_auto);
    assert!(close(size.outer_diameter, r.inner_diameter_at(tube, 0.4).unwrap()) && size.outer_auto);
    assert_eq!(r.internal_label(ring).as_deref(), Some("Centering ring"));
    let size = r.resolved(solid).unwrap();
    assert!(!r.is_ring(solid) && size.inner_diameter == 0.0);
    assert_eq!(r.internal_label(solid).as_deref(), Some("Bulkhead"));
    // The ring weighs the annulus, the solid disc the full disc.
    let rho = MaterialId::BIRCH_PLYWOOD.density_as(MaterialKind::Bulk, MaterialId::BIRCH_PLYWOOD);
    let bore = r.inner_diameter_at(tube, 0.1).unwrap();
    assert!(close(r.component_mass(solid).unwrap().mass, rho * PI / 4.0 * bore * bore * 0.006));
    assert!(close(r.component_mass(ring).unwrap().mass, rho * PI / 4.0 * (bore * bore - 0.054 * 0.054) * 0.006));
    // A ring away from the tube's span is solid again.
    let off = r.attach_internal(tube, 0.05, Bulkhead::new(0.006).into()).unwrap();
    assert!(!r.is_ring(off));
    let _ = mount;
}

#[test]
fn the_hole_can_be_forced() {
    let (mut r, tube) = tube_rocket();
    r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 }).unwrap();
    let id = r.attach_internal(tube, 0.4, Bulkhead::new(0.006).with_hole(Hole::Solid).into()).unwrap();
    assert!(!r.is_ring(id) && r.resolved(id).unwrap().inner_diameter == 0.0, "a solid disc stays solid around a tube");
    let custom = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).with_hole(Hole::Custom(0.02)).into()).unwrap();
    let size = r.resolved(custom).unwrap();
    assert!(r.is_ring(custom) && close(size.inner_diameter, 0.02) && !size.inner_auto);
    assert_eq!(r.internal_kind_label(custom), Some("Centering ring"));
}

#[test]
fn a_disc_flush_inside_a_coupler_end_steps_only_on_auto() {
    let (mut r, tube) = tube_rocket();
    let c = coupler_at(&mut r, tube, 0.2, 0.2);
    let bore = r.resolved(c).unwrap();
    let t = 0.006;
    // Flush at the fore end and at the aft end of the coupler; one in the middle of it.
    let fore = r.attach_internal(tube, 0.2, Bulkhead::new(t).into()).unwrap();
    let aft = r.attach_internal(tube, 0.4 - t, Bulkhead::new(t).into()).unwrap();
    let mid = r.attach_internal(tube, 0.3, Bulkhead::new(t).into()).unwrap();
    for (id, outward) in [(fore, Face::Fore), (aft, Face::Aft)] {
        let step = r.bulkhead_step(id).expect("steps at a coupler end");
        assert_eq!((step.outward, close(step.bore, bore.inner_diameter), close(step.outer_diameter, bore.outer_diameter)), (outward, true, true));
        // The body fills the coupler's bore, the cap its outer diameter.
        assert!(close(r.resolved(id).unwrap().outer_diameter, bore.inner_diameter));
        assert_eq!(pieces_of(&r, id), [PieceKind::Disc, PieceKind::Cap]);
        let cap = r.bulkhead_pieces(id)[1];
        assert!(close(cap.diameter, bore.outer_diameter) && close(cap.length(), DEFAULT_CAP));
        assert!(if outward == Face::Fore { close(cap.aft, 0.0) } else { close(cap.fore, t) });
    }
    assert!(r.bulkhead_step(mid).is_none() && pieces_of(&r, mid) == [PieceKind::Disc]);
    // The extent stays the disc's; the outer span takes in the cap.
    let (f, a) = r.bulkhead_span(fore).unwrap();
    assert!(close(f, r.part_station(fore).unwrap() - DEFAULT_CAP) && close(a, r.part_station(fore).unwrap() + t));
    assert!(close(r.part_span(fore).unwrap().1 - r.part_span(fore).unwrap().0, t));
    // Off stops it, On forces it anywhere.
    let set = |r: &mut Rocket, id: PartId, stepped: Stepped| {
        let b = Bulkhead { disc: Disc { stepped, ..r.bulkhead(id).unwrap().disc }, ..*r.bulkhead(id).unwrap() };
        assert!(r.set_internal_kind(id, b.into()));
    };
    set(&mut r, fore, Stepped::Off);
    assert!(r.bulkhead_step(fore).is_none() && pieces_of(&r, fore) == [PieceKind::Disc]);
    assert!(close(r.resolved(fore).unwrap().outer_diameter, r.inner_diameter_at(tube, 0.2).unwrap()), "an unstepped disc fills the tube's bore");
    set(&mut r, mid, Stepped::On);
    let step = r.bulkhead_step(mid).expect("forced on");
    assert_eq!(step.outward, Face::Aft);
    assert_eq!(pieces_of(&r, mid), [PieceKind::Disc, PieceKind::Cap]);
    // Forced on at a coupler end it steps against the coupler.
    set(&mut r, fore, Stepped::On);
    assert!(close(r.bulkhead_step(fore).unwrap().outer_diameter, bore.outer_diameter));
}

#[test]
fn hardware_stands_on_the_chosen_face_beyond_any_cap() {
    let (mut r, tube) = tube_rocket();
    coupler_at(&mut r, tube, 0.2, 0.2);
    let id = r.attach_internal(tube, 0.4 - 0.006, Bulkhead::new(0.006).with_hardware(Hardware::UBolt, Face::Aft).into()).unwrap();
    let pieces = r.bulkhead_pieces(id);
    assert_eq!(pieces.iter().map(|p| p.kind).collect::<Vec<_>>(), [PieceKind::Disc, PieceKind::Cap, PieceKind::UBolt]);
    let (cap, bolt) = (pieces[1], pieces[2]);
    assert!(close(bolt.fore, cap.aft) && bolt.axis_offset == 0.0 && bolt.side == Some(Face::Aft), "on axis, past the cap");
    // On the other face it stands against the disc, fore of it.
    let b = r.bulkhead(id).unwrap().with_hardware(Hardware::Eyebolt, Face::Fore);
    assert!(r.set_internal_kind(id, b.into()));
    let pieces = r.bulkhead_pieces(id);
    assert_eq!(pieces[2].kind, PieceKind::Eyebolt);
    assert!(close(pieces[2].aft, 0.0) && pieces[2].fore < 0.0);
    let rho = 7850.0;
    assert!(pieces[2].mass > rho * PI / 4.0 * 0.003_f64.powi(2) * 0.01, "an eyebolt weighs a few grams of steel");
    // The mass of the part includes it.
    let total: f64 = r.bulkhead_pieces(id).iter().map(|p| p.mass).sum();
    assert!(close(r.component_mass(id).unwrap().mass, total));
}

#[test]
fn hardware_on_a_ring_stands_off_the_axis_in_the_middle_of_its_width() {
    let (mut r, tube) = tube_rocket();
    r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 }).unwrap();
    let ring = r.attach_internal(tube, 0.4, Bulkhead::new(0.006).with_hardware(Hardware::Eyebolt, Face::Fore).into()).unwrap();
    assert!(r.is_ring(ring));
    let pieces = r.bulkhead_pieces(ring);
    let (disc, bolt) = (pieces[0], pieces[1]);
    assert!(close(disc.inner, 0.054) && bolt.kind == PieceKind::Eyebolt);
    assert!(close(bolt.axis_offset, (disc.diameter + 0.054) / 4.0), "{}", bolt.axis_offset);
    assert!(bolt.axis_offset > 0.054 / 2.0 && bolt.axis_offset < disc.diameter / 2.0, "within the ring's width");
    // On a solid disc it is on the axis.
    let solid = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).with_hardware(Hardware::Eyebolt, Face::Fore).into()).unwrap();
    assert_eq!(r.bulkhead_pieces(solid)[1].axis_offset, 0.0);
    // A bolt off the axis adds m a^2 to the long-axis inertia: the ring is heavier in rotation than its disc and bolt on the axis.
    let on_axis: f64 = pieces.iter().map(|p| p.mass * p.diameter * p.diameter / 8.0).sum();
    assert!(r.component_mass(ring).unwrap().i_rot > on_axis);
}

#[test]
fn a_stepped_ring_keeps_its_hole_through_the_cap() {
    let (mut r, tube) = tube_rocket();
    coupler_at(&mut r, tube, 0.1, 0.2);
    let id = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).with_hole(Hole::Custom(0.03)).into()).unwrap();
    let pieces = r.bulkhead_pieces(id);
    assert_eq!(pieces.iter().map(|p| p.kind).collect::<Vec<_>>(), [PieceKind::Disc, PieceKind::Cap]);
    assert!(pieces.iter().all(|p| close(p.inner, 0.03)));
    assert!(pieces[1].mass > 0.0 && pieces[1].mass < pieces[0].mass * 2.0);
}

#[test]
fn the_hole_the_cap_and_the_thickness_are_dimensions_and_a_ring_alone_has_a_hole_handle() {
    use crate::handles::HandleView;
    let (mut r, tube) = tube_rocket();
    r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 }).unwrap();
    let ring = r.attach_internal(tube, 0.4, Bulkhead::new(0.006).into()).unwrap();
    let solid = r.attach_internal(tube, 0.1, Bulkhead::new(0.006).into()).unwrap();
    let has_hole_handle = |r: &Rocket, id| r.handle_specs(id).iter().any(|h| h.dim == Dim::InnerDiameter && h.view == HandleView::Inside);
    assert!(has_hole_handle(&r, ring) && !has_hole_handle(&r, solid));
    // The hole follows the tube until set; set, it is Custom; a hole of nothing is solid.
    assert!((r.dim(ring, Dim::InnerDiameter).unwrap() - 0.054).abs() < 1e-12);
    r.set_dim(ring, Dim::InnerDiameter, 0.03).unwrap();
    assert_eq!(r.bulkhead(ring).unwrap().hole, Hole::Custom(0.03));
    r.set_dim(ring, Dim::InnerDiameter, 0.0).unwrap();
    assert_eq!(r.bulkhead(ring).unwrap().hole, Hole::Solid);
    // The cap is a length of a stepped disc only.
    assert_eq!(r.dim(solid, Dim::Cap), Some(DEFAULT_CAP));
    r.set_dim(solid, Dim::Cap, 0.005).unwrap();
    assert_eq!(r.bulkhead(solid).unwrap().disc.cap, 0.005);
    assert_eq!(r.set_dim(solid, Dim::Cap, 1.0).unwrap().limited, Some("MAXIMUM THICKNESS"));
    let mut off = *r.bulkhead(solid).unwrap();
    off.disc.stepped = Stepped::Off;
    assert!(r.set_internal_kind(solid, off.into()));
    assert!(r.dim(solid, Dim::Cap).is_none() && r.set_dim(solid, Dim::Cap, 0.003).is_none());
    // Keys round-trip, and the dimension is a length.
    assert_eq!(crate::expr::dim_from_key(&crate::expr::dim_key(Dim::Cap)), Some(Dim::Cap));
    assert_eq!(crate::dim_kind(Dim::Cap), crate::Kind::Length);
    // Formulas can drive the thickness of one disc from another.
    r.set_formula(solid, Dim::Thickness, crate::Expr::Ref(crate::FieldRef::new(ring, Dim::Thickness))).unwrap();
    r.set_dim(ring, Dim::Thickness, 0.009).unwrap();
    r.apply_formulas();
    assert!(close(r.dim(solid, Dim::Thickness).unwrap(), 0.009));
}

#[test]
fn scaling_scales_every_length_of_a_bulkhead_and_a_document_round_trips_it() {
    use crate::scale::ScaleScope;
    let (mut r, tube) = tube_rocket();
    let disc = Bulkhead { outer_diameter: Some(0.05), ..Bulkhead::new(0.006) }.with_hole(Hole::Custom(0.02)).with_hardware(Hardware::UBolt, Face::Fore);
    let id = r.attach_internal(tube, 0.1, disc.into()).unwrap();
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.bulkhead(id), Some(&disc), "settings survive the file");
    assert_eq!(back, r);
    let before = r.component_mass(id).unwrap().mass;
    r.scale(1.5, &ScaleScope::Whole, false);
    let b = r.bulkhead(id).unwrap();
    assert!(close(b.disc.thickness, 0.009) && close(b.disc.cap, DEFAULT_CAP * 1.5));
    assert!(b.outer_diameter.is_some_and(|d| close(d, 0.075)) && matches!(b.hole, Hole::Custom(d) if close(d, 0.03)));
    assert_eq!((b.disc.hardware, b.face, b.disc.stepped), (Hardware::UBolt, Face::Fore, Stepped::Auto));
    // Everything scales as a length, so the mass goes as the cube (the wire of a bolt too: it is clamped, so only the disc is exact).
    assert!(r.component_mass(id).unwrap().mass > before);
}

#[test]
fn a_solid_disc_closes_the_ejection_chamber_and_a_ring_does_not() {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: D, tip_radius: 0.0 }).unwrap();
    let upper = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: D }).unwrap();
    let main = r.insert(2, PartKind::BodyTube { length: 0.4, diameter: D }).unwrap();
    let charge = r
        .attach_internal(upper, 0.5, InternalKind::EjectionCharge { setup: crate::ejection::ChargeSetup { joint: Some(main), ..Default::default() } })
        .unwrap();
    let start = r.charge(charge).unwrap().compartment.free_length;
    let ring = r.attach_internal(upper, 0.1, Bulkhead::new(0.01).with_hole(Hole::Custom(0.03)).into()).unwrap();
    assert_eq!(r.charge(charge).unwrap().compartment.free_length, start, "a hole leaves the gas a way through");
    let solid = r.attach_internal(upper, 0.1, Bulkhead::new(0.01).with_hole(Hole::Solid).into()).unwrap();
    assert!(r.charge(charge).unwrap().compartment.free_length < start, "a solid disc ends the chamber");
    // The disc a tube passes through (auto hole) is a ring; the same disc where nothing passes is solid.
    r.remove_internal(ring);
    r.remove_internal(solid);
    r.attach_internal(upper, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 }).unwrap();
    r.attach_internal(upper, 0.35, Bulkhead::new(0.01).into()).unwrap();
    assert_eq!(r.charge(charge).unwrap().compartment.free_length, start, "a ring around a tube is open");
    r.attach_internal(upper, 0.1, Bulkhead::new(0.01).into()).unwrap();
    assert!(r.charge(charge).unwrap().compartment.free_length < start, "an auto disc where no tube passes is solid");
}

/// A 54 mm motor mount 0.3 long with its fore end at `at` behind the fore face of `tube`.
fn mount_at(r: &mut Rocket, tube: PartId, at: f64) -> PartId {
    r.attach_internal(tube, at, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 }).unwrap()
}

#[test]
fn a_disc_with_its_aft_face_on_a_mounts_fore_end_is_a_cup_of_the_two_diameters() {
    let (mut r, tube) = tube_rocket();
    mount_at(&mut r, tube, 0.3);
    let t = 0.006;
    let cup = r.attach_internal(tube, 0.3 - t, Bulkhead::new(t).into()).unwrap();
    let bore = r.inner_diameter_at(tube, 0.3).unwrap();
    let shape = r.bulkhead_cup(cup).expect("on the mount's fore end");
    assert!(close(shape.depth, 0.054) && close(shape.mount_diameter, 0.054) && close(shape.reach, 0.3), "one mount diameter deep by default");
    // A solid top the width of the bore, and sides from the bore in to the mount's outer diameter.
    let size = r.resolved(cup).unwrap();
    assert!(size.inner_diameter == 0.0 && close(size.outer_diameter, bore) && !r.is_ring(cup));
    assert_eq!(r.internal_label(cup).as_deref(), Some("Cup"));
    let pieces = r.bulkhead_pieces(cup);
    assert_eq!(pieces.iter().map(|p| p.kind).collect::<Vec<_>>(), [PieceKind::Disc, PieceKind::Wall]);
    let (top, wall) = (pieces[0], pieces[1]);
    assert!(top.inner == 0.0 && close(top.diameter, bore) && close(top.length(), t));
    assert!(close(wall.diameter, bore) && close(wall.inner, 0.054) && close(wall.fore, t) && close(wall.length(), 0.054));
    // One piece: the part weighs the top and the sides; the extent and the closing span are the top's.
    let rho = MaterialId::BIRCH_PLYWOOD.density_as(MaterialKind::Bulk, MaterialId::BIRCH_PLYWOOD);
    let want = rho * PI / 4.0 * (bore * bore * t + (bore * bore - 0.054 * 0.054) * 0.054);
    assert!(close(r.component_mass(cup).unwrap().mass, want), "{} vs {want}", r.component_mass(cup).unwrap().mass);
    assert!(close(r.part_span(cup).unwrap().1 - r.part_span(cup).unwrap().0, t));
    let (f, a) = r.bulkhead_span(cup).unwrap();
    assert!(close(a - f, t));
    // The mass is that of a plain disc plus the sides: the cup is heavier.
    let mut plain = *r.bulkhead(cup).unwrap();
    plain.cup = Cup::Off;
    assert!(r.set_internal_kind(cup, plain.into()));
    assert!(r.bulkhead_cup(cup).is_none() && pieces_of(&r, cup) == [PieceKind::Disc]);
    assert!(close(r.component_mass(cup).unwrap().mass, rho * PI / 4.0 * bore * bore * t));
    assert_eq!(r.internal_label(cup).as_deref(), Some("Bulkhead"));
}

#[test]
fn a_cup_follows_its_tubes_and_stops_being_one_where_the_mount_is_not() {
    let (mut r, tube) = tube_rocket();
    let mount = mount_at(&mut r, tube, 0.3);
    let t = 0.006;
    let id = r.attach_internal(tube, 0.3 - t, Bulkhead::new(t).into()).unwrap();
    // Both radii track the tubes: a wider mount fills more of the gap, a longer disc moves the mount's face out of flush.
    let InternalKind::InnerTube { thickness, length, overhang, .. } = r.internal(mount).unwrap().kind else { unreachable!() };
    assert!(r.set_internal_kind(mount, InternalKind::InnerTube { outer_diameter: 0.04, thickness, length, motor_mount: true, overhang }));
    let wall = r.bulkhead_pieces(id)[1];
    assert!(close(wall.inner, 0.04) && close(wall.length(), 0.04), "the default depth is one mount diameter");
    r.set_dim(id, Dim::Diameter, 0.05).unwrap();
    assert!(close(r.bulkhead_pieces(id)[1].diameter, 0.05));
    // A disc that is not on the fore end is plain: further fore, further aft, and a mount that is not a motor mount.
    r.set_dim(id, Dim::Position, 0.1).unwrap();
    assert!(r.bulkhead_cup(id).is_none() && r.resolved(id).unwrap().inner_diameter == 0.0);
    r.set_dim(id, Dim::Position, 0.3 - t).unwrap();
    assert!(r.bulkhead_cup(id).is_some());
    r.set_dim(id, Dim::Thickness, 0.01).unwrap();
    assert!(r.bulkhead_cup(id).is_none(), "its aft face moved off the mount");
    r.set_dim(id, Dim::Position, 0.29).unwrap();
    assert!(r.bulkhead_cup(id).is_some());
    assert!(r.set_internal_kind(mount, InternalKind::InnerTube { outer_diameter: 0.04, thickness, length, motor_mount: false, overhang }));
    assert!(r.bulkhead_cup(id).is_none(), "only a motor mount is cupped");
    // The depth is a dimension limited to the mount's length; setting it makes it custom, and the reset is auto.
    assert!(r.set_internal_kind(mount, InternalKind::InnerTube { outer_diameter: 0.04, thickness, length, motor_mount: true, overhang }));
    assert!(close(r.dim(id, Dim::CupDepth).unwrap(), 0.04));
    r.set_dim(id, Dim::CupDepth, 0.1).unwrap();
    assert_eq!(r.bulkhead(id).unwrap().cup, Cup::Depth(0.1));
    assert!(close(r.bulkhead_pieces(id)[1].length(), 0.1));
    assert_eq!(r.set_dim(id, Dim::CupDepth, 5.0).unwrap().limited, Some("MOUNT LENGTH"));
    assert!(close(r.dim(id, Dim::CupDepth).unwrap(), 0.3));
    assert_eq!(crate::expr::dim_from_key(&crate::expr::dim_key(Dim::CupDepth)), Some(Dim::CupDepth));
    // Off removes the dimension with the cup, and the setting survives the file and a scale.
    r.set_dim(id, Dim::CupDepth, 0.05).unwrap();
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.bulkhead(id).unwrap().cup, Cup::Depth(0.05));
    r.scale(2.0, &crate::scale::ScaleScope::Whole, false);
    assert_eq!(r.bulkhead(id).unwrap().cup, Cup::Depth(0.1));
}

#[test]
fn the_hardware_of_a_cup_is_on_the_axis_of_its_fore_face_and_reaches_into_the_mount() {
    let (mut r, tube) = tube_rocket();
    let mount = mount_at(&mut r, tube, 0.3);
    let t = 0.006;
    // The face the hardware was set on does not matter: it is on the fore face.
    let id = r.attach_internal(tube, 0.3 - t, Bulkhead::new(t).with_hardware(Hardware::Eyebolt, Face::Aft).into()).unwrap();
    let pieces = r.bulkhead_pieces(id);
    assert_eq!(pieces.iter().map(|p| p.kind).collect::<Vec<_>>(), [PieceKind::Disc, PieceKind::Wall, PieceKind::Eyebolt]);
    let bolt = pieces[2];
    assert!(bolt.side == Some(Face::Fore) && close(bolt.aft, 0.0) && bolt.fore < 0.0 && bolt.axis_offset == 0.0);
    let want: f64 = pieces.iter().map(|p| p.mass).sum();
    assert!(close(r.component_mass(id).unwrap().mass, want));
    // The shaft and its nut stand aft of the disc: the mount has that much less room for a motor.
    let wire = hardware_wire(pieces[0].diameter);
    assert!(close(r.cup_intrusion(id), (NUT_THICKNESS + THREAD_PAST) * wire) && r.cup_intrusion(id) > 0.0);
    let blocked = r.motor_mounts().into_iter().find(|m| m.id == mount).unwrap();
    assert!(close(blocked.blocked, r.cup_intrusion(id)) && close(blocked.room(), 0.3 - r.cup_intrusion(id)));
    // A U-bolt is on the axis too; no hardware takes nothing; a plain disc takes nothing.
    let b = r.bulkhead(id).unwrap().with_hardware(Hardware::UBolt, Face::Fore);
    assert!(r.set_internal_kind(id, b.into()));
    assert!(r.bulkhead_pieces(id)[2].axis_offset == 0.0 && r.cup_intrusion(id) > 0.0);
    let b = r.bulkhead(id).unwrap().with_hardware(Hardware::None, Face::Fore);
    assert!(r.set_internal_kind(id, b.into()));
    assert_eq!((r.cup_intrusion(id), r.mount_blocked(mount)), (0.0, 0.0));
    let b = r.bulkhead(id).unwrap().with_hardware(Hardware::Eyebolt, Face::Fore).with_cup(Cup::Off);
    assert!(r.set_internal_kind(id, b.into()));
    assert_eq!((r.cup_intrusion(id), r.mount_blocked(mount)), (0.0, 0.0));
}

#[test]
fn a_stepped_discs_cap_and_hardware_are_sourced_under_ids_of_their_own() {
    use crate::sourcing::{bay_closure_id, bay_fitting_id, BayFitting, Choice};
    let (mut r, tube) = tube_rocket();
    coupler_at(&mut r, tube, 0.2, 0.2);
    let disc = Bulkhead::new(0.006).with_hole(Hole::Solid).with_hardware(Hardware::Eyebolt, Face::Aft);
    let id = r.attach_internal(tube, 0.2, disc.into()).unwrap();
    let (cap, bolt) = (bay_closure_id(id, Face::Fore, true), bay_fitting_id(id, BayFitting::Hardware(Face::Aft)));
    assert_eq!(r.bay_closure(cap).map(|p| p.kind), Some(PieceKind::Cap));
    assert_eq!(r.bay_fitting(bolt).len(), 1);
    // The face with no cap or the other face has nothing to source.
    assert!(r.bay_closure(bay_closure_id(id, Face::Aft, true)).is_none());
    assert!(r.bay_fitting(bay_fitting_id(id, BayFitting::Hardware(Face::Fore))).is_empty());
    let choice = Choice::default();
    assert!(r.set_sourcing(cap, Some(choice.clone())) && r.set_sourcing(bolt, Some(choice)));
    // They go with the part.
    r.remove_internal(id);
    assert!(r.sourcing().is_empty(), "{:?}", r.sourcing());
}

#[test]
fn a_ring_on_a_clustered_tube_has_a_hole_for_each_tube() {
    use crate::cluster::{ClusterLayout, MotorCluster};
    let (mut r, tube) = tube_rocket();
    let mount = r
        .attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.0185, thickness: 0.001, length: 0.2, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let ring = r.attach_internal(tube, 0.4, Bulkhead::new(0.006).into()).unwrap();
    let solid = r.attach_internal(tube, 0.45, Bulkhead::new(0.006).with_hole(Hole::Solid).into()).unwrap();
    let lone = r.bulkhead_pieces(ring)[0];
    assert_eq!((r.ring_holes(ring), lone.holes), (vec![(0.0, 0.0)], 1));
    assert!(r.ring_holes(solid).is_empty() && r.ring_cluster(ring).is_none());

    assert!(r.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 3))));
    let three = r.bulkhead_pieces(ring)[0];
    let holes = r.ring_holes(ring);
    assert_eq!((holes.len(), three.holes), (3, 3));
    assert!(close(three.inner, 0.0185), "each hole is a tube's diameter");
    // mass: the disc less three holes instead of one
    let od = lone.diameter;
    assert!(close(three.mass / lone.mass, (od * od - 3.0 * 0.0185 * 0.0185) / (od * od - 0.0185 * 0.0185)));
    // the centres are the cluster's, so the mean square matches and the disc's CG stays on the axis
    let c = r.cluster(mount).unwrap();
    assert!(close(three.hole_r2, c.mean_radius_squared(0.0185)) && holes.iter().map(|h| h.0).sum::<f64>().abs() < 1e-12);
    let props = r.component_mass(ring).unwrap();
    assert!(close(props.mass, three.mass));
    // spin inertia: the full disc less each hole's plug, moved off the axis by the parallel-axis theorem
    let (ro, ri) = (od / 2.0, 0.0185 / 2.0);
    let k = three.mass / (ro * ro - 3.0 * ri * ri);
    assert!(close(props.i_rot, k * ro.powi(4) / 2.0 - 3.0 * k * ri * ri * (ri * ri / 2.0 + three.hole_r2)));
    // a disc that fits inside the tube (an engine block) belongs to one tube and is not drilled
    let block = r.attach_internal(tube, 0.35, Bulkhead { outer_diameter: Some(0.0165), ..Bulkhead::new(0.005) }.with_hole(Hole::Custom(0.01)).into()).unwrap();
    assert_eq!(r.ring_holes(block), vec![(0.0, 0.0)]);
    // a solid disc stays solid
    assert!(r.ring_holes(solid).is_empty() && r.bulkhead_pieces(solid)[0].holes == 0);
    // the cluster unmade, the ring is single-holed again
    r.set_cluster(mount, None);
    assert_eq!(r.ring_holes(ring).len(), 1);
}

/// A motor may stick out of the top of its tube into the clear airframe ahead: up to a bulkhead it cannot pass, or the nose.
#[test]
fn a_mount_has_the_clear_airframe_ahead_of_it_as_room() {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.8, diameter: 0.1 }).unwrap();
    let mount = r
        .attach_internal(tube, 0.5, InternalKind::InnerTube { outer_diameter: 0.056, thickness: 0.001, length: 0.3, motor_mount: true, overhang: 0.0 })
        .unwrap();
    // Nothing ahead but the nose: the whole tube ahead of the mount (500 mm) is room.
    assert!((r.mount_ahead(mount) - 0.5).abs() < 1e-9, "{}", r.mount_ahead(mount));
    assert!((r.motor_mounts()[0].room() - 0.8).abs() < 1e-9);
    // A centering ring the motor passes through does not stop it; a solid bulkhead 200 mm ahead does.
    r.attach_internal(tube, 0.45, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Custom(0.056)))).unwrap();
    assert!((r.mount_ahead(mount) - 0.5).abs() < 1e-9);
    r.attach_internal(tube, 0.294, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid))).unwrap();
    assert!((r.mount_ahead(mount) - 0.2).abs() < 1e-9, "{}", r.mount_ahead(mount));
}
