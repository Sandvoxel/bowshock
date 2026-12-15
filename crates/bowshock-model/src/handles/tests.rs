use super::limits::MIN_LEN;
use super::Dim;
use crate::bulkhead::Bulkhead;
use crate::geometry::{Anchor, NoseShape, PartKind, RadialKind};
use crate::internal::InternalKind;
use crate::{PartId, Rocket};

fn rocket() -> (Rocket, PartId, PartId, PartId) {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::Haack(1.0 / 3.0), length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let tail = r.insert(2, PartKind::BodyTube { length: 0.3, diameter: 0.1 }).unwrap();
    (r, nose, tube, tail)
}

#[test]
fn diameter_follows_neighbours_that_matched() {
    let (mut r, nose, tube, tail) = rocket();
    let e = r.set_dim(tube, Dim::Diameter, 0.12).unwrap();
    assert_eq!(e.limited, None);
    assert_eq!(r.dim(nose, Dim::Diameter), Some(0.12));
    assert_eq!(r.dim(tail, Dim::Diameter), Some(0.12));
}

#[test]
fn fin_stiffness_uses_clt_layup_and_material_override() {
    use crate::{TipToTipCloth, TipToTipLayup, TipToTipWeave};
    let (mut r, _, fins, _, _) = finned();
    let g = |r: &Rocket| r.radial(fins).unwrap().flutter_shear_modulus();
    let plywood = crate::MaterialId::BIRCH_PLYWOOD.shear_modulus();
    assert_eq!(g(&r), plywood);
    let glass = TipToTipLayup::new(TipToTipCloth::Fiberglass, 1, TipToTipWeave::ZeroNinety);
    let carbon45 = TipToTipLayup::new(TipToTipCloth::Carbon, 1, TipToTipWeave::PlusMinus45);
    assert!(r.set_fin_tip_to_tip(fins, Some(glass)));
    let (t_glass, g_glass) = r.radial(fins).unwrap().flutter_thickness_and_shear(0.003);
    assert!((t_glass - (0.003 + 2.0 * 0.00018)).abs() < 1e-12);
    let r3 = (0.003 / t_glass).powi(3);
    assert!((g_glass - (plywood * r3 + 4.0e9 * (1.0 - r3))).abs() < 1.0);
    assert!(g_glass > plywood);
    assert!(r.set_fin_tip_to_tip(fins, Some(carbon45)));
    let (t_carbon, g_carbon) = r.radial(fins).unwrap().flutter_thickness_and_shear(0.003);
    assert!((t_carbon - (0.003 + 2.0 * 0.00020)).abs() < 1e-12);
    assert!(g_carbon > g_glass && g_glass > plywood, "carbon ±45° ({g_carbon}) > glass 0/90° ({g_glass}) > bare ({plywood})");
    // Plies clamp to 1..=6.
    assert!(r.set_fin_tip_to_tip(fins, Some(TipToTipLayup { cloth: TipToTipCloth::Carbon, plies: 99, weave: TipToTipWeave::PlusMinus45 })));
    assert_eq!(r.radial(fins).unwrap().tip_to_tip.unwrap().plies, 6);
    assert!(r.set_fin_shear_modulus(fins, Some(4.14e9)));
    assert!(!r.set_fin_shear_modulus(fins, Some(0.0)));
    assert!(r.set_fin_shear_modulus(fins, None) && r.set_fin_tip_to_tip(fins, None));
    assert_eq!(g(&r), plywood);
    // Only fins have a stiffness.
    let tube = r.parts()[1].id;
    assert!(!r.set_fin_tip_to_tip(tube, Some(glass)));
}

/// Fins at Bottom +0 and a ring at Top +0.02 on the tail tube.
fn finned() -> (Rocket, PartId, PartId, PartId, PartId) {
    let (mut r, nose, _, tail) = rocket();
    let fin = RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.07, sweep: 0.06, thickness: 0.003 };
    let fins = r.attach_radial(tail, 0.3 - 0.12, 0.0, 3, fin).unwrap();
    let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
    let ring = r.attach_internal(tail, 0.02, ring).unwrap();
    (r, tail, fins, ring, nose)
}

/// Station measured back from the rocket's aft end: the frame a fore-end drag holds still (the camera follows it).
fn from_aft(r: &Rocket, id: PartId) -> f64 {
    r.length() - r.part_station(id).unwrap()
}

#[test]
fn aft_drag_keeps_bottom_fins_flush() {
    let (mut r, tail, fins, ring, _) = finned();
    let top = r.part_station(tail).unwrap();
    r.set_dim(tail, Dim::Length, 0.45).unwrap();
    assert_eq!(r.part_station(tail), Some(top));
    let (_, aft) = r.part_span(tail).unwrap();
    let (_, fins_aft) = r.part_span(fins).unwrap();
    assert!((aft - fins_aft).abs() < 1e-12, "fins flush with the bottom");
    assert_eq!(r.anchor_of(fins), Some(Anchor::Bottom));
    assert!((r.part_station(ring).unwrap() - (top + 0.02)).abs() < 1e-12, "top-relative ring stays with the top");
}

#[test]
fn a_longer_root_chord_keeps_the_anchored_edge() {
    let (mut r, tail, fins, _, _) = finned();
    let (_, aft) = r.part_span(tail).unwrap();
    assert!((r.part_span(fins).unwrap().1 - aft).abs() < 1e-12, "the fixture's fins start flush");
    let chord = r.dim(fins, Dim::RootChord).unwrap();
    r.set_dim(fins, Dim::RootChord, chord + 0.05).unwrap();
    assert!((r.part_span(fins).unwrap().1 - aft).abs() < 1e-12, "bottom-anchored fins stay flush with the aft end");

    r.set_anchor(fins, Anchor::Top);
    let fore = r.part_span(fins).unwrap().0;
    r.set_dim(fins, Dim::RootChord, chord).unwrap();
    assert!((r.part_span(fins).unwrap().0 - fore).abs() < 1e-12, "top-anchored fins keep their leading edge");
}

#[test]
fn fore_drag_keeps_the_aft_end_and_fins_in_place() {
    let (mut r, tail, fins, ring, nose) = finned();
    let (tail_aft, fins_at, nose_at) = (from_aft(&r, tail) - 0.3, from_aft(&r, fins), from_aft(&r, nose));
    let ring_from_top = r.part_station(ring).unwrap() - r.part_station(tail).unwrap();
    r.set_dim(tail, Dim::ForeLength, 0.45).unwrap();
    assert!((from_aft(&r, tail) - 0.45 - tail_aft).abs() < 1e-12, "aft end stays");
    assert!((from_aft(&r, fins) - fins_at).abs() < 1e-12, "fins stay put");
    assert!((from_aft(&r, nose) - nose_at - 0.15).abs() < 1e-12, "nose moves forward by the change");
    assert!((r.part_station(ring).unwrap() - r.part_station(tail).unwrap() - ring_from_top).abs() < 1e-12, "ring stays with the top");
}

#[test]
fn a_transition_face_follows_but_stops_the_chain() {
    let (mut r, _, tube, tail) = rocket();
    let t = r.insert(2, PartKind::Transition { length: 0.1, fore_diameter: 0.1, aft_diameter: 0.06 }).unwrap();
    // Inserted between two 0.1 tubes the transition matched both; narrowing its aft face takes the tail with it.
    r.set_dim(t, Dim::Diameter, 0.06).unwrap();
    assert_eq!(r.dim(tail, Dim::Diameter), Some(0.06));
    r.set_dim(tube, Dim::Diameter, 0.08).unwrap();
    assert_eq!(r.dim(t, Dim::ForeDiameter), Some(0.08));
    assert_eq!(r.dim(t, Dim::Diameter), Some(0.06));
    assert_eq!(r.dim(tail, Dim::Diameter), Some(0.06));
}

#[test]
fn limits_stop_with_a_reason() {
    let (mut r, _, tube, _) = rocket();
    let e = r.set_dim(tube, Dim::Length, -1.0).unwrap();
    assert_eq!((e.applied, e.limited), (MIN_LEN, Some("MINIMUM LENGTH")));
    r.set_thickness(tube, 0.004);
    let e = r.set_dim(tube, Dim::Diameter, 0.004).unwrap();
    assert_eq!((e.applied, e.limited), (0.008, Some("WALL FILLS THE TUBE")));
    let e = r.set_dim(tube, Dim::Wall, 1.0).unwrap();
    assert_eq!(e.limited, Some("WALL = RADIUS"));
    assert!(r.set_dim(tube, Dim::Span, 0.1).is_none());
}

#[test]
fn fins_and_internals_edit_through_set_dim() {
    let (mut r, _, tube, _) = rocket();
    let fin = r.attach_radial(tube, 0.3, 0.0, 3, RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.08, sweep: 0.04, thickness: 0.003 }).unwrap();
    r.set_dim(fin, Dim::Span, 0.1).unwrap();
    assert_eq!(r.dim(fin, Dim::Span), Some(0.1));
    let e = r.set_dim(fin, Dim::Position, 5.0).unwrap();
    assert_eq!(e.limited, Some("AT TUBE AFT"));
    assert!((r.dim(fin, Dim::Position).unwrap() - (0.5 - 0.025)).abs() < 1e-9);
    let e = r.set_dim(fin, Dim::Cant, 1.0).unwrap();
    assert_eq!(e.limited, Some("CANT LIMIT 15°"));
    assert!((r.dim(fin, Dim::Cant).unwrap() - 15.0_f64.to_radians()).abs() < 1e-12);
    let e = r.set_dim(fin, Dim::Cant, -1.0).unwrap();
    assert_eq!(e.limited, Some("CANT LIMIT 15°"));
    assert!((r.dim(fin, Dim::Cant).unwrap() + 15.0_f64.to_radians()).abs() < 1e-12);
    // A few degrees of cant is a plain edit, in either direction.
    assert_eq!(r.set_dim(fin, Dim::Cant, 3.0_f64.to_radians()).unwrap().limited, None);
    let ring = r.attach_internal(tube, 0.1, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    r.set_dim(ring, Dim::InnerDiameter, 0.03).unwrap();
    assert!((r.dim(ring, Dim::InnerDiameter).unwrap() - 0.03).abs() < 1e-12);
    let e = r.set_dim(ring, Dim::Position, 9.0).unwrap();
    assert_eq!(e.limited, Some("AT TUBE AFT"));
}

#[test]
fn freeform_vertices_move_and_root_stays_on_the_surface() {
    let (mut r, _, tube, _) = rocket();
    let fin = r
        .attach_radial(tube, 0.2, 0.0, 1, RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.02, 0.05), (0.08, 0.05), (0.1, 0.0)], thickness: 0.003 })
        .unwrap();
    assert!(r.set_vertex(fin, 1, 0.03, 0.07));
    assert_eq!(r.vertex(fin, 1), Some((0.03, 0.07)));
    assert!(r.set_vertex(fin, 0, 0.0, 0.3));
    assert_eq!(r.vertex(fin, 0), Some((0.0, 0.0)));
    assert!(r.add_vertex(fin, 1, 0.05, 0.09));
    assert!(r.remove_vertex(fin, 2));
    assert!(r.remove_vertex(fin, 1));
    assert!(!r.remove_vertex(fin, 1));
}

#[test]
fn every_listed_handle_has_a_value() {
    let (mut r, nose, tube, _) = rocket();
    let fin = r.attach_radial(tube, 0.3, 0.0, 3, RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.08, sweep: 0.04, thickness: 0.003 }).unwrap();
    let mount = r
        .attach_internal(tube, 0.0, InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 })
        .unwrap();
    for id in [nose, tube, fin, mount] {
        for h in r.handle_specs(id) {
            assert!(r.dim(id, h.dim).is_some(), "{id} {:?}", h.dim);
        }
    }
}
