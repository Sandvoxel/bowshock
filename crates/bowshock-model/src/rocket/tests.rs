use super::*;
use crate::bulkhead::{Bulkhead, Hole};
use crate::geometry::{FinPlanform, FinSection, NoseShape, RadialKind};
use crate::internal::{Deployment, InternalKind, MassRole, PartClass, System};
use crate::material::{Finish, MaterialId};
use crate::Dim;

const SHAPES: [NoseShape; 5] = [NoseShape::Conical, NoseShape::TangentOgive, NoseShape::VonKarman, NoseShape::Elliptical, NoseShape::Parabolic];

fn nose(d: f64) -> PartKind {
    PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: d, tip_radius: 0.0 }
}
fn tube(l: f64, d: f64) -> PartKind {
    PartKind::BodyTube { length: l, diameter: d }
}
fn trans(f: f64, a: f64) -> PartKind {
    PartKind::Transition { length: 0.1, fore_diameter: f, aft_diameter: a }
}

#[test]
fn nose_profiles() {
    for shape in SHAPES {
        let k = PartKind::NoseCone { shape, length: 0.4, diameter: 0.1, tip_radius: 0.0 };
        let p = k.profile();
        assert_eq!(p.len(), 33);
        assert_eq!(p[0], (0.0, 0.0));
        assert_eq!(p[32], (0.4, 0.05));
        for w in p.windows(2) {
            assert!(w[1].1 >= w[0].1 && w[1].0 > w[0].0, "{shape:?}");
        }
    }
}

#[test]
fn names_and_diameters() {
    assert_eq!(nose(0.1).name(), "Nose cone");
    assert_eq!(nose(0.1).fore_diameter(), 0.0);
    assert_eq!(tube(1.0, 0.1).name(), "Body tube");
    assert_eq!(trans(0.1, 0.2).name(), "Transition");
    assert_eq!(trans(0.2, 0.1).name(), "Boattail");
}

fn stack() -> Rocket {
    let mut r = Rocket::default();
    r.insert(0, nose(0.1)).unwrap();
    r.insert(1, tube(1.0, 0.1)).unwrap();
    r
}

#[test]
fn stations_length() {
    let r = stack();
    assert_eq!(r.stations(), vec![0.0, 0.3, 1.3]);
    assert_eq!(r.length(), 1.3);
    assert_eq!(r.reference_diameter(), Some(0.1));
    assert_eq!(Rocket::default().reference_diameter(), None);
    assert_eq!(Rocket::default().stations(), vec![0.0]);
}

#[test]
fn nodes() {
    let e = Rocket::default();
    assert_eq!(e.nodes_for(&tube(1.0, 0.1)), vec![(0, 0.0)]);
    assert_eq!(e.nodes_for(&nose(0.1)), vec![(0, 0.0)]);
    let r = stack();
    assert!(r.nodes_for(&nose(0.1)).is_empty());
    assert_eq!(r.nodes_for(&tube(1.0, 0.1)), vec![(1, 0.3), (2, 1.3)]);
    let mut r2 = Rocket::default();
    r2.insert(0, tube(1.0, 0.1)).unwrap();
    assert_eq!(r2.nodes_for(&nose(0.1)), vec![(0, 0.0)]);
    assert_eq!(r2.nodes_for(&tube(1.0, 0.1)).len(), 2);
}

#[test]
fn insert_errors() {
    let mut r = stack();
    assert_eq!(r.insert(0, nose(0.1)), Err(InsertError::SecondNose));
    assert_eq!(r.insert(0, tube(1.0, 0.1)), Err(InsertError::SecondNose));
    assert_eq!(r.insert(9, tube(1.0, 0.1)), Err(InsertError::IndexOutOfRange));
    let mut r2 = Rocket::default();
    r2.insert(0, tube(1.0, 0.1)).unwrap();
    assert_eq!(r2.insert(1, nose(0.1)), Err(InsertError::NoseNotFirst));
}

#[test]
fn matching() {
    let r = stack();
    assert_eq!(r.matched(2, &tube(2.0, 0.5)), tube(2.0, 0.1));
    let mut r2 = Rocket::default();
    r2.insert(0, tube(1.0, 0.2)).unwrap();
    assert_eq!(r2.matched(0, &nose(0.9)), nose(0.2));
    assert_eq!(r2.matched(0, &tube(2.0, 0.5)), tube(2.0, 0.2));
    // between two parts
    let mut r3 = stack();
    r3.insert(2, tube(1.0, 0.3)).unwrap(); // matches 0.1 from before
    assert_eq!(r3.parts()[2].kind.aft_diameter(), 0.1);
    let r4 = {
        let mut r = stack();
        r.parts[1].kind = tube(1.0, 0.1);
        r.parts.push(Part::new(99, tube(1.0, 0.2)));
        r
    };
    assert_eq!(r4.matched(2, &trans(0.5, 0.7)), trans(0.1, 0.2));
    // appended keeps ratio
    assert_eq!(r.matched(2, &trans(0.2, 0.1)), trans(0.1, 0.05));
    // empty: unchanged
    assert_eq!(Rocket::default().matched(0, &trans(0.2, 0.1)), trans(0.2, 0.1));
}

#[test]
fn ids_unique_stable() {
    let mut r = Rocket::default();
    let a = r.insert(0, tube(1.0, 0.1)).unwrap();
    let b = r.insert(1, tube(1.0, 0.1)).unwrap();
    assert_ne!(a, b);
    assert_eq!(r.remove(a).unwrap().id, a);
    assert!(r.remove(a).is_none());
    let c = r.insert(0, tube(1.0, 0.1)).unwrap();
    assert!(c != a && c != b);
    assert_eq!(r.parts()[1].id, b);
}

#[test]
fn lookup_and_set_kind() {
    let mut r = stack();
    let tube_id = r.parts()[1].id;
    assert_eq!(r.index_of(tube_id), Some(1));
    assert_eq!(r.part(tube_id).unwrap().kind, tube(1.0, 0.1));
    assert!(r.index_of(77).is_none() && r.part(77).is_none());
    assert!(r.set_kind(tube_id, tube(2.0, 0.2)));
    assert_eq!(r.length(), 2.3);
    // Another kind of part is refused, as is an unknown id.
    assert!(!r.set_kind(tube_id, nose(0.1)));
    assert!(!r.set_kind(77, tube(1.0, 0.1)));
    assert_eq!(r.part(tube_id).unwrap().kind, tube(2.0, 0.2));
}

#[test]
fn move_a_part_keeping_its_id() {
    let mut r = stack();
    let a = r.insert(2, trans(0.1, 0.05)).unwrap();
    let removed = r.remove(a).unwrap();
    assert_eq!(r.parts().len(), 2);
    // Dropping it between nose and tube re-matches its fore diameter to the nose's aft diameter.
    r.insert_with_id(1, a, trans(0.2, 0.08)).unwrap();
    assert_eq!(r.index_of(a), Some(1));
    assert_eq!(r.part(a).unwrap().kind, trans(0.1, 0.1));
    assert_eq!(r.insert_with_id(2, a, tube(1.0, 0.1)), Err(InsertError::DuplicateId));
    // Restoring puts the part back exactly, ids stay unique for later inserts.
    r.remove(a).unwrap();
    r.restore(2, removed.clone()).unwrap();
    assert_eq!(r.parts()[2], removed);
    let fresh = r.insert(3, tube(1.0, 0.1)).unwrap();
    assert!(fresh > a);
    // The ordering rules still hold when restoring.
    let mut nosed = stack();
    assert_eq!(nosed.restore(0, Part::new(50, tube(1.0, 0.1))), Err(InsertError::SecondNose));
}

#[test]
fn kind_setters() {
    assert_eq!(tube(1.0, 0.1).with_length(2.0), tube(2.0, 0.1));
    assert_eq!(tube(1.0, 0.1).with_aft_diameter(0.2), tube(1.0, 0.2));
    assert_eq!(tube(1.0, 0.1).with_fore_diameter(0.2), tube(1.0, 0.2));
    assert_eq!(trans(0.1, 0.2).with_fore_diameter(0.3), trans(0.3, 0.2));
    assert_eq!(trans(0.1, 0.2).with_aft_diameter(0.3), trans(0.1, 0.3));
    assert_eq!(nose(0.1).with_fore_diameter(0.5), nose(0.1));
    assert_eq!(nose(0.1).with_aft_diameter(0.5), nose(0.5));
    assert_eq!(nose(0.1).with_length(0.4).length(), 0.4);
}

fn fins() -> RadialKind {
    RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.07, sweep: 0.06, thickness: 0.003 }
}

fn lug() -> RadialKind {
    RadialKind::LaunchLug { length: 0.05, diameter: 0.01 }
}

#[test]
fn radial_names_angles_and_outline() {
    assert_eq!(fins().name(), "Fin set");
    assert_eq!(lug().name(), "Launch lug");
    assert_eq!(RadialKind::RailButton { height: 0.008, diameter: 0.011 }.name(), "Rail button");
    assert_eq!(fins().extent(), 0.12);
    assert_eq!(fins().fin_outline(), Some([(0.0, 0.0), (0.06, 0.07), (0.11, 0.07), (0.12, 0.0)]));
    assert_eq!(lug().fin_outline(), None);
    let r = RadialPart::new(1, fins(), 0, 0.0, 0.0, 4);
    let a = r.angles();
    assert_eq!(a.len(), 4);
    for (i, v) in a.iter().enumerate() {
        assert!((v - i as f64 * std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    }
    // Copies wrap past a full turn.
    let r = RadialPart { angle: 5.0, count: 3, ..r };
    assert!(r.angles().iter().all(|a| (0.0..std::f64::consts::TAU).contains(a)));
}

#[test]
fn attach_clamps_and_validates() {
    let mut r = stack();
    let tube_id = r.parts()[1].id;
    // A fin may trail past the aft end, with a quarter of its 0.12 root chord still on the tube (length 1.0)...
    let id = r.attach_radial(tube_id, 0.95, 0.5, 3, fins()).unwrap();
    assert_eq!(r.radial(id).unwrap().offset, 0.95);
    let far = r.attach_radial(tube_id, 5.0, 0.5, 3, fins()).unwrap();
    assert_eq!(r.radial(far).unwrap().offset, 1.0 - 0.03);
    // ...but a lug lies wholly on it.
    let lug_id = r.attach_radial(tube_id, 5.0, 0.5, 1, lug()).unwrap();
    assert_eq!(r.radial(lug_id).unwrap().offset, 1.0 - 0.05);
    assert_eq!(r.attach_radial(tube_id, -1.0, 0.0, 1, lug()).map(|id| r.radial(id).unwrap().offset), Ok(0.0));
    assert_eq!(r.attach_radial(99, 0.0, 0.0, 1, lug()), Err(RadialError::NoSuchParent));
    assert_eq!(r.attach_radial(tube_id, 0.0, 0.0, 0, lug()), Err(RadialError::BadCount));
    assert_eq!(r.attach_radial(tube_id, 0.0, 0.0, 17, lug()), Err(RadialError::BadCount));
    // A radial id is not an axial part.
    assert_eq!(r.attach_radial(id, 0.0, 0.0, 1, lug()), Err(RadialError::NoSuchParent));
    // Ids come from the same sequence as axial ids.
    let fresh = r.insert(2, tube(1.0, 0.1)).unwrap();
    assert!(r.parts().iter().all(|p| p.id != id) && fresh > id);
}

#[test]
fn surface_radius_interpolates() {
    let mut r = stack();
    let t = r.insert(2, trans(0.1, 0.04)).unwrap();
    assert!((r.surface_radius(t, 0.0).unwrap() - 0.05).abs() < 1e-12);
    assert!((r.surface_radius(t, 0.05).unwrap() - 0.035).abs() < 1e-12);
    assert!((r.surface_radius(t, 0.1).unwrap() - 0.02).abs() < 1e-12);
    assert!((r.surface_radius(t, 5.0).unwrap() - 0.02).abs() < 1e-12);
    let n = r.parts()[0].id;
    assert_eq!(r.surface_radius(n, 0.0), Some(0.0));
    assert!((r.surface_radius(n, 0.3).unwrap() - 0.05).abs() < 1e-12);
    assert_eq!(r.surface_radius(99, 0.0), None);
    // A radial on the slope stands on the smaller radius.
    let f = r.attach_radial(t, 0.0, 0.0, 1, RadialKind::LaunchLug { length: 0.1, diameter: 0.01 }).unwrap();
    let radial = r.radial(f).unwrap().clone();
    assert!((r.radial_base_radius(&radial).unwrap() - 0.02).abs() < 1e-12);
    assert_eq!(r.radial_station(&radial), Some(1.3));
}

#[test]
fn radials_follow_their_parent() {
    let mut r = stack();
    let tube_id = r.parts()[1].id;
    let f = r.attach_radial(tube_id, 0.5, 0.0, 3, fins()).unwrap();
    // Shortening the parent limits the offset.
    assert!(r.set_kind(tube_id, tube(0.4, 0.1)));
    assert!((r.radial(f).unwrap().offset - 0.37).abs() < 1e-12);
    // Moving the parent (take, remove, reinsert elsewhere) carries them with their relative offset.
    let carried = r.take_radials(tube_id);
    assert_eq!(carried.len(), 1);
    assert!(r.radials().is_empty());
    let part = r.remove(tube_id).unwrap();
    r.insert_with_id(1, part.id, part.kind).unwrap();
    r.restore_radials(carried);
    assert_eq!(r.radial(f).unwrap().parent, tube_id);
    // Removing the parent removes its radials.
    r.remove(tube_id).unwrap();
    assert!(r.radial(f).is_none());
}

#[test]
fn edit_move_and_remove_radials() {
    let mut r = stack();
    let tube_id = r.parts()[1].id;
    let f = r.attach_radial(tube_id, 0.0, 0.0, 3, fins()).unwrap();
    let other = r.insert(2, tube(0.1, 0.1)).unwrap();
    // Moving onto a shorter part limits the offset; the angle wraps.
    r.move_radial(f, other, 0.5, -0.5).unwrap();
    let moved = r.radial(f).unwrap();
    assert_eq!(moved.parent, other);
    assert!((moved.offset - 0.07).abs() < 1e-12);
    assert!((moved.angle - (std::f64::consts::TAU - 0.5)).abs() < 1e-12);
    assert_eq!(r.move_radial(f, 99, 0.0, 0.0), Err(RadialError::NoSuchParent));
    assert_eq!(r.move_radial(77, other, 0.0, 0.0), Err(RadialError::NoSuchRadial));
    // set_radial keeps the part kind and refuses bad counts.
    let bigger = RadialKind::FinSet { root_chord: 0.2, tip_chord: 0.05, span: 0.07, sweep: 0.06, thickness: 0.003 };
    assert!(r.set_radial(f, bigger.clone(), 4));
    assert_eq!((r.radial(f).unwrap().kind.clone(), r.radial(f).unwrap().count), (bigger, 4));
    // A longer root chord limits the offset: 0.05 of it must stay on the 0.1 long tube.
    assert!((r.radial(f).unwrap().offset - 0.05).abs() < 1e-12);
    assert!(!r.set_radial(f, lug(), 4));
    assert!(!r.set_radial(f, fins(), 0));
    assert!(!r.set_radial(77, fins(), 3));
    // Remove and restore.
    let taken = r.remove_radial(f).unwrap();
    assert!(r.radial(f).is_none() && r.remove_radial(f).is_none());
    r.restore_radial(taken.clone()).unwrap();
    assert_eq!(r.radial(f), Some(&taken));
    assert_eq!(r.restore_radial(taken), Err(RadialError::NoSuchRadial));
}

#[test]
fn fins_may_sweep_forward_but_not_past_the_parents_fore_face() {
    let mut r = stack();
    let tube_id = r.parts()[1].id;
    let fin = |sweep| RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.07, sweep, thickness: 0.003 };
    let sweep_of = |r: &Rocket, id| match r.radial(id).unwrap().kind {
        RadialKind::FinSet { sweep, .. } => sweep,
        _ => unreachable!(),
    };
    // 0.2 along the tube, the tip may lead the root by up to 0.2.
    let id = r.attach_radial(tube_id, 0.2, 0.0, 3, fin(-0.05)).unwrap();
    assert_eq!(sweep_of(&r, id), -0.05);
    assert!(r.set_radial(id, fin(-0.5), 3));
    assert_eq!(sweep_of(&r, id), -0.2);
    // The outline puts the tip's leading edge ahead of the root's.
    let outline = fin(-0.05).fin_outline().unwrap();
    assert_eq!((outline[1], outline[2]), ((-0.05, 0.07), (0.0, 0.07)));
    // Moving it fore tightens the limit; moving it aft leaves the sweep alone.
    r.move_radial(id, tube_id, 0.1, 0.0).unwrap();
    assert_eq!(sweep_of(&r, id), -0.1);
    r.move_radial(id, tube_id, 0.6, 0.0).unwrap();
    assert_eq!(sweep_of(&r, id), -0.1);
    // Putting it back keeps the limit, and a sweep past it on the way in is limited too.
    let taken = r.remove_radial(id).unwrap();
    r.restore_radial(RadialPart { kind: fin(-3.0), ..taken }).unwrap();
    assert_eq!(sweep_of(&r, id), -0.6);
    // Lugs have no sweep to limit.
    assert_eq!(lug().limited_at(0.0), lug());
}

#[test]
fn parametric_nose_shapes() {
    let profile = |shape| PartKind::NoseCone { shape, length: 0.4, diameter: 0.1, tip_radius: 0.0 }.profile();
    // A power series with n = 1 is the cone; n = 0.5 is fuller than the cone but monotonic; Haack C = 0 is the Von Karman.
    for (a, b) in profile(NoseShape::PowerSeries(1.0)).iter().zip(profile(NoseShape::Conical)) {
        assert!((a.1 - b.1).abs() < 1e-12);
    }
    let half = profile(NoseShape::PowerSeries(0.5));
    assert!(half.windows(2).all(|w| w[1].1 >= w[0].1));
    assert!(half[16].1 > profile(NoseShape::Conical)[16].1);
    for (a, b) in profile(NoseShape::Haack(0.0)).iter().zip(profile(NoseShape::VonKarman)) {
        assert!((a.1 - b.1).abs() < 1e-12);
    }
    for shape in NoseShape::LIST {
        let p = profile(shape);
        assert_eq!((p[0], p[32]), ((0.0, 0.0), (0.4, 0.05)), "{shape:?}");
        assert!(p.windows(2).all(|w| w[1].1 >= w[0].1 - 1e-12), "{shape:?}");
    }
    assert_eq!(NoseShape::Haack(0.25).parameter(), Some(0.25));
    assert_eq!(NoseShape::Conical.parameter(), None);
    // radius_at agrees with the sampled profile at its vertices.
    let k = PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.4, diameter: 0.1, tip_radius: 0.0 };
    let p = k.profile();
    assert!((k.radius_at(p[10].0) - p[10].1).abs() < 1e-12);
    assert!((k.radius_at(9.0) - 0.05).abs() < 1e-12);
}

#[test]
fn new_parts_have_defaults() {
    let r = stack();
    let tube = &r.parts()[1];
    assert_eq!((tube.material, tube.finish, tube.thickness), (MaterialId::CARDBOARD, Finish::RegularPaint, 0.0016));
    assert_eq!((tube.name.as_deref(), tube.mass_override, tube.cg_override), (None, None, None));
    assert_eq!(tube.display_name(), "Body tube");
    assert_eq!(tube.inner_diameter_at(0.5), 0.1 - 0.0032);
    let f = RadialPart::new(1, fins(), 0, 0.0, 0.0, 3);
    assert_eq!((f.material, f.cross_section, f.cant), (MaterialId::BIRCH_PLYWOOD, FinSection::Square, 0.0));
    assert_eq!(RadialPart::new(1, lug(), 0, 0.0, 0.0, 1).material, MaterialId::CARDBOARD);
}

#[test]
fn internal_parts_follow_their_parent() {
    let mut r = stack();
    let tube_id = r.parts()[1].id;
    let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
    let a = r.attach_internal(tube_id, 0.5, ring.clone()).unwrap();
    // Limited to lie within the parent (length 1.0): a 6 mm ring starts at most 0.994.
    let b = r.attach_internal(tube_id, 5.0, ring.clone()).unwrap();
    assert!((r.internal(b).unwrap().offset - 0.994).abs() < 1e-12);
    assert_eq!(r.attach_internal(99, 0.0, ring.clone()), Err(InternalError::NoSuchParent));
    // A radial id is not an axial part, and ids come from the one sequence.
    let fin = r.attach_radial(tube_id, 0.0, 0.0, 3, fins()).unwrap();
    assert_eq!(r.attach_internal(fin, 0.0, ring.clone()), Err(InternalError::NoSuchParent));
    assert!(r.ids().len() == 5 && fin > b && b > a);
    // Shortening the parent limits the offsets.
    assert!(r.set_kind(tube_id, tube(0.4, 0.1)));
    assert!((r.internal(a).unwrap().offset - 0.394).abs() < 1e-12);
    // Carry them with the parent while it is moved.
    let carried = r.take_internals(tube_id);
    assert_eq!(carried.len(), 2);
    assert!(r.internals().is_empty());
    let part = r.remove(tube_id).unwrap();
    r.restore(1, part).unwrap();
    r.restore_internals(carried);
    assert_eq!(r.internals_of(tube_id).count(), 2);
    // Move to another tube; the offset is limited there.
    let other = r.insert(2, tube(0.1, 0.1)).unwrap();
    r.move_internal(a, other, 0.5).unwrap();
    assert_eq!((r.internal(a).unwrap().parent, r.internal(a).unwrap().offset), (other, 0.1 - 0.006));
    assert_eq!(r.move_internal(a, 99, 0.0), Err(InternalError::NoSuchParent));
    assert_eq!(r.move_internal(77, other, 0.0), Err(InternalError::NoSuchInternal));
    // set_internal_kind keeps the kind of part.
    assert!(r.set_internal_kind(a, InternalKind::Bulkhead(Bulkhead::new(0.003).with_outer(0.05).with_hole(Hole::Custom(0.02)))));
    assert!(!r.set_internal_kind(a, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.003, bay: None }));
    // Remove and restore.
    let taken = r.remove_internal(a).unwrap();
    assert!(r.internal(a).is_none() && r.remove_internal(a).is_none());
    r.restore_internal(taken.clone()).unwrap();
    assert_eq!(r.internal(a), Some(&taken));
    assert_eq!(r.restore_internal(taken), Err(InternalError::NoSuchInternal));
    // Removing the parent removes what is in it.
    r.remove(other).unwrap();
    assert!(r.internal(a).is_none());
}

#[test]
fn any_part_lookup_and_properties() {
    let mut r = stack();
    let tube_id = r.parts()[1].id;
    let fin = r.attach_radial(tube_id, 0.5, 0.0, 3, fins()).unwrap();
    let ring = r.attach_internal(tube_id, 0.2, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid))).unwrap();
    let chute = r
        .attach_internal(
            tube_id,
            0.3,
            InternalKind::Parachute {
                diameter: 0.4,
                cd: 0.8,
                line_count: 4,
                line_length: 0.4,
                line_material: MaterialId::BRAIDED_NYLON_2MM,
                packed_length: 0.1,
                packed_diameter: None,
                deploy: Deployment::default(),
            },
        )
        .unwrap();
    assert!(matches!(r.kind_of(tube_id), Some(PartRef::Axial(_))));
    assert!(matches!(r.kind_of(fin), Some(PartRef::Radial(_))));
    assert!(matches!(r.kind_of(ring), Some(PartRef::Internal(_))));
    assert!(r.kind_of(99).is_none());
    let (axial, radial, internal) = (r.kind_of(tube_id).unwrap(), r.kind_of(fin).unwrap(), r.kind_of(ring).unwrap());
    assert_eq!((axial.system(), radial.system(), internal.system()), (System::Structure, System::Aero, System::Structure));
    assert_eq!((axial.class(), radial.class(), internal.class()), (PartClass::Axial, PartClass::Radial, PartClass::Internal));
    assert_eq!((axial.parent(), radial.parent(), internal.parent()), (None, Some(tube_id), Some(tube_id)));
    assert_eq!((radial.kind_name(), internal.kind_name()), ("Fin set", "Bulkhead"));
    assert_eq!(r.parent_of(fin), Some(tube_id));
    assert_eq!(r.ids(), vec![r.parts()[0].id, tube_id, fin, ring, chute]);
    // Stations: tube starts at 0.3.
    assert_eq!(r.part_station(tube_id), Some(0.3));
    assert!((r.part_station(fin).unwrap() - 0.8).abs() < 1e-12);
    let span = r.part_span(ring).unwrap();
    assert!((span.0 - 0.5).abs() < 1e-12 && (span.1 - 0.506).abs() < 1e-12);
    assert_eq!(r.part_span(chute).map(|s| (s.0 * 1e6).round()), Some(600_000.0));
    assert!(r.part_station(99).is_none());

    // Setters work on every class, and reject what does not apply.
    for id in [tube_id, fin, ring] {
        assert!(r.set_name(id, Some("Renamed".to_string())));
        assert_eq!(r.kind_of(id).unwrap().name(), "Renamed");
        assert!(r.set_name(id, None));
    }
    assert_eq!(r.kind_of(fin).unwrap().name(), "Fin set");
    assert!(!r.set_name(99, None));
    assert!(r.set_material(tube_id, MaterialId::CARBON_FIBER) && r.set_material(fin, MaterialId::FIBERGLASS) && r.set_material(ring, MaterialId::BALSA));
    // The wrong sort of stock is refused: a fabric tube, a bulk canopy, a line fin.
    assert!(!r.set_material(tube_id, MaterialId::MYLAR) && !r.set_material(chute, MaterialId::ALUMINUM) && !r.set_material(fin, MaterialId::KEVLAR_LINE));
    assert!(r.set_material(chute, MaterialId::MYLAR));
    assert!(r.set_finish(tube_id, Finish::Polished) && r.set_finish(fin, Finish::Rough) && !r.set_finish(ring, Finish::Rough));
    assert_eq!(r.part(tube_id).unwrap().finish.roughness(), 0.5e-6);
    assert!(r.set_thickness(tube_id, 0.003) && !r.set_thickness(fin, 0.003));
    assert_eq!(r.part(tube_id).unwrap().thickness, 0.003);
    r.set_thickness(tube_id, -1.0);
    assert_eq!(r.part(tube_id).unwrap().thickness, 0.0);
    assert!(r.set_cant(fin, 0.05) && !r.set_cant(tube_id, 0.05));
    assert!(r.set_fin_section(fin, FinSection::Rounded) && !r.set_fin_section(ring, FinSection::Rounded));
    assert_eq!((r.radial(fin).unwrap().cant, r.radial(fin).unwrap().cross_section), (0.05, FinSection::Rounded));
    // Mass overrides cannot go negative.
    r.set_mass_override(ring, Some(-1.0));
    assert_eq!(r.internal(ring).unwrap().mass_override, Some(0.0));
}

#[test]
fn an_internal_part_fits_where_the_bore_is_wide_and_long_enough() {
    let mut r = stack();
    // `insert` would match the diameter to the neighbour; `restore` keeps the narrow tube as it is.
    r.restore(2, Part::new(50, tube(0.5, 0.05))).unwrap();
    let (narrow, wide) = (50, r.parts()[1].id);
    let mount = InternalKind::InnerTube { outer_diameter: 0.07, thickness: 0.001, length: 0.2, motor_mount: true, overhang: 0.0 };
    // The wide tube (Ø0.1) takes a Ø0.07 mount anywhere; the Ø0.05 one does not.
    assert!(r.internal_fits(&mount, wide, 0.3));
    assert!(!r.internal_fits(&mount, narrow, 0.1));
    // Too long for the parent (a mass; an inner tube may stick out instead); unknown parent; a part with an automatic diameter
    // follows the bore, so it fits.
    let long = InternalKind::MassComponent { mass: 0.1, length: 2.0, diameter: None, role: MassRole::Ballast };
    assert!(!r.internal_fits(&long, wide, 0.0) && !r.internal_fits(&mount, 99, 0.0));
    let long_tube = InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.001, length: 2.0, motor_mount: false, overhang: 0.0 };
    assert!(r.internal_fits(&long_tube, wide, 0.0));
    // A coupler longer than the tube still goes in: it sticks out aft to join the next section.
    let coupler = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 5.0, bay: None };
    assert!(r.internal_fits(&coupler, wide, 0.0));
    // A coupler straddles the nearer end of its tube, half in and half out.
    let short = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None };
    let length = r.part(wide).unwrap().kind.length();
    assert_eq!(r.new_internal_offset(wide, 0.01, &short), Some(-0.05));
    assert_eq!(r.new_internal_offset(wide, length, &short), Some(length - 0.05));
    // Centred on the tube, a longer coupler stretches both ends (a switch band with the coupler through it).
    let id = r.attach_internal(wide, 0.0, short.clone()).unwrap();
    r.move_internal(id, wide, (length - 0.1) / 2.0).unwrap();
    assert!(r.coupler_centred(wide, r.internal(id).unwrap().offset, &short));
    let long = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: length + 0.2, bay: None };
    assert!(r.set_internal_kind(id, long.clone()));
    assert!((r.internal(id).unwrap().offset + 0.1).abs() < 1e-9, "{}", r.internal(id).unwrap().offset);
    assert_eq!(r.coupler_snaps(wide, &short), vec![-0.05, (length - 0.1) / 2.0, length - 0.05]);
    r.remove_internal(id);
    // Moved, it slides past either end as long as a tenth of it stays inside.
    assert!((r.internal_offset(wide, length, &short).unwrap() - (length - 0.01)).abs() < 1e-12);
    assert!((r.internal_offset(wide, -1.0, &short).unwrap() + 0.09).abs() < 1e-12);
    assert_eq!(r.internal_offset(wide, 0.05, &short), Some(0.05));
    assert!(r.internal_fits(&InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid)), narrow, 0.0));
    // The nose cone's bore narrows to nothing at the tip: a Ø0.07 tube does not fit there.
    let nose_id = r.parts()[0].id;
    assert!(!r.internal_fits(&mount, nose_id, 0.0));
}

#[test]
fn a_motor_mount_may_stick_out_of_either_end_of_its_tube() {
    let mut r = stack();
    let wide = r.parts()[1].id;
    let length = r.part(wide).unwrap().kind.length();
    let mount = InternalKind::InnerTube { outer_diameter: 0.07, thickness: 0.001, length: 0.2, motor_mount: true, overhang: 0.0 };
    let id = r.attach_internal(wide, 0.0, mount.clone()).unwrap();
    // A new mount is put wholly inside; moved, it may stick out aft or fore as long as a tenth of it stays in.
    assert_eq!(r.new_internal_offset(wide, length, &mount), Some(length - 0.2));
    assert_eq!(r.internal_offset_range(wide, &mount), Some((-0.18, length - 0.02)));
    r.move_internal(id, wide, length - 0.2 + 0.04).unwrap();
    let (_, aft) = r.part_span(id).unwrap();
    let tube_aft = r.stations()[2];
    assert!((aft - (tube_aft + 0.04)).abs() < 1e-12);
    r.move_internal(id, wide, length + 1.0).unwrap();
    assert!((r.internal(id).unwrap().offset - (length - 0.02)).abs() < 1e-12);
    r.move_internal(id, wide, -0.05).unwrap();
    assert!((r.part_span(id).unwrap().0 - (r.stations()[1] - 0.05)).abs() < 1e-12);
    r.move_internal(id, wide, -5.0).unwrap();
    assert!((r.internal(id).unwrap().offset + 0.18).abs() < 1e-12);
    // A length set through the dimension keeps the overhang, and the typed position (negative from the fore face) is allowed.
    assert_eq!(r.set_dim(id, Dim::Position, -0.03).map(|e| e.limited), Some(None));
    assert!((r.internal(id).unwrap().offset + 0.03).abs() < 1e-12);
    assert_eq!(r.set_dim(id, Dim::Position, length - 0.2 + 0.04).map(|e| e.limited), Some(None));
    // Lengthened from the fore end (the aft end stays 40 mm out of the back), it runs up out of the front of its tube.
    let aft_now = r.part_span(id).unwrap().1;
    assert!(r.set_dim(id, Dim::ForeLength, 1.5).is_some());
    assert!((r.part_span(id).unwrap().1 - aft_now).abs() < 1e-12 && r.internal(id).unwrap().offset < 0.0);
    // Parts that are not tubes or couplers stay inside.
    let ring = r.attach_internal(wide, 0.1, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    r.move_internal(ring, wide, length + 1.0).unwrap();
    assert!((r.internal(ring).unwrap().offset - (length - 0.006)).abs() < 1e-12);
}

#[test]
fn fin_planforms_convert_and_stay_valid() {
    let mut r = stack();
    let tube_id = r.parts()[1].id;
    let trap = fins();
    let id = r.attach_radial(tube_id, 0.2, 0.0, 3, trap.clone()).unwrap();
    assert_eq!(trap.fin_planform(), Some(FinPlanform::Trapezoidal));
    assert_eq!(lug().fin_planform(), None);
    // The sub-type select swaps the planform in place, keeping root chord, span and thickness.
    let ell = trap.with_planform(FinPlanform::Elliptical);
    assert_eq!(ell, RadialKind::EllipticalFin { root_chord: 0.12, span: 0.07, thickness: 0.003 });
    assert!(r.set_radial(id, ell.clone(), 3));
    let free = ell.with_planform(FinPlanform::Freeform);
    let RadialKind::FreeformFin { points, thickness } = &free else {
        panic!("expected a freeform fin");
    };
    assert_eq!((points.len(), *thickness), (25, 0.003));
    assert!((free.fin_area().unwrap() - ell.fin_area().unwrap()).abs() / ell.fin_area().unwrap() < 0.01);
    assert!(r.set_radial(id, free.clone(), 3));
    let back = free.with_planform(FinPlanform::Trapezoidal);
    assert!(matches!(back, RadialKind::FinSet { root_chord, span, .. } if (root_chord - 0.12).abs() < 1e-12 && (span - 0.07).abs() < 1e-12));
    assert_eq!(ell.with_planform(FinPlanform::Elliptical), ell);
    assert_eq!(lug().with_planform(FinPlanform::Elliptical), lug());
    // A fin never becomes a lug, and a freeform fin needs three points.
    assert!(!r.set_radial(id, lug(), 3));
    assert!(!r.set_radial(id, RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.1, 0.0)], thickness: 0.003 }, 3));
    // Extent, area and centroid of a freeform right triangle (root 0.1, height 0.05).
    let tri = RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.0, 0.05), (0.1, 0.0)], thickness: 0.003 };
    assert!((tri.extent() - 0.1).abs() < 1e-12 && (tri.fin_span().unwrap() - 0.05).abs() < 1e-12);
    assert!((tri.fin_area().unwrap() - 0.0025).abs() < 1e-12);
    let (cz, ch) = tri.fin_centroid().unwrap();
    assert!((cz - 0.1 / 3.0).abs() < 1e-12 && (ch - 0.05 / 3.0).abs() < 1e-12);
    assert!((tri.min_attached() - 0.025).abs() < 1e-12);
    // A forward-swept freeform fin is limited like a trapezoid.
    let swept = RadialKind::FreeformFin { points: vec![(-0.5, 0.05), (0.0, 0.0), (0.1, 0.0)], thickness: 0.003 };
    let RadialKind::FreeformFin { points, .. } = swept.limited_at(0.2) else { unreachable!() };
    assert_eq!(points[0].0, -0.2);
}

#[test]
fn an_open_aft_end_belongs_to_tubes_and_transitions_and_gives_the_rim_radius() {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.1, diameter: 0.06, tip_radius: 0.0 }).unwrap();
    let skirt = r.insert(1, PartKind::Transition { length: 0.05, fore_diameter: 0.06, aft_diameter: 0.09 }).unwrap();
    assert!(!r.set_open_aft(nose, true), "a nose cone has no open end");
    assert!(!r.set_open_aft(9999, true));
    assert!(r.set_open_aft(skirt, true));
    r.set_thickness(skirt, 0.002);
    let part = r.part(skirt).unwrap();
    assert!((part.aft_bore_radius().unwrap() - 0.043).abs() < 1e-12, "the outer radius less the wall");
    r.set_thickness(skirt, 0.05);
    assert_eq!(r.part(skirt).unwrap().aft_bore_radius(), None, "a wall that fills the part leaves no hollow");
    assert!(r.set_open_aft(skirt, false));
    r.set_thickness(skirt, 0.002);
    assert_eq!(r.part(skirt).unwrap().aft_bore_radius(), None, "closed again");
}

#[test]
fn an_open_aft_end_survives_the_file_and_older_files_load_closed() {
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { length: 0.3, diameter: 0.05 }).unwrap();
    let closed = r.to_bytes();
    assert!(r.set_open_aft(tube, true));
    let open = r.to_bytes();
    assert_ne!(open, closed);
    assert!(Rocket::from_bytes(&open).unwrap().part(tube).unwrap().open_aft);
    assert!(!Rocket::from_bytes(&closed).unwrap().part(tube).unwrap().open_aft, "the field is skipped when closed and defaults to closed");
}

#[test]
fn splitting_a_tube_leaves_the_open_end_with_the_aft_piece() {
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { length: 0.4, diameter: 0.05 }).unwrap();
    assert!(r.set_open_aft(tube, true));
    let (fore, aft) = r.split_tube(tube, 0.2).unwrap();
    assert!(!r.part(fore).unwrap().open_aft);
    assert!(r.part(aft).unwrap().open_aft);
}
