use crate::expr::{Expr, FieldRef, Op};
use crate::geometry::PartKind;
use crate::internal::{DeployEvent, Deployment, InternalKind};
use crate::{Dim, MotorRef, PartId, Rocket};

/// Two body tubes, the first with a motor mount (H128W-8 in the first configuration, I284W-14 drilled from 18 in a second) and a
/// parachute with its own deployment in the second.
fn fixture() -> (Rocket, PartId, PartId, PartId, PartId) {
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let other = r.insert(1, PartKind::BodyTube { length: 0.3, diameter: 0.0762 }).unwrap();
    let kind = InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.01 };
    let mount = r.attach_internal(tube, 0.3, kind).unwrap();
    r.set_name(mount, Some("Sustainer".to_string()));
    let first = r.active_config_id();
    let second = r.add_configuration("Big");
    r.set_motor(first, mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    r.set_motor_delay(first, mount, 8.0).unwrap();
    r.set_motor(second, mount, Some(MotorRef::new("I284W", "Aerotech"))).unwrap();
    r.set_motor_delay(second, mount, 14.0).unwrap();
    r.set_motor_shipped(second, mount, Some(18.0)).unwrap();
    (r, tube, other, mount, second)
}

/// Lands the copy of `tube` after the last part, the way a drop on the aft node does.
fn land_copy(r: &mut Rocket, tube: PartId) -> (PartId, PartId) {
    let (part, radials, internals) = r.copy_axial(tube).unwrap();
    let (copy, mount) = (part.id, internals.first().map(|i| i.id));
    let at = r.parts().len();
    r.restore(at, part).unwrap();
    r.restore_radials(radials);
    r.restore_internals(internals);
    (copy, mount.unwrap())
}

#[test]
fn a_copied_motor_mount_stays_a_mount_with_the_same_motor_in_every_configuration() {
    let (mut r, tube, _, mount, second) = fixture();
    let first = r.active_config_id();
    let (copy, new_mount) = land_copy(&mut r, tube);
    assert_ne!(new_mount, mount);
    let kept = r.internal(new_mount).unwrap();
    assert!(kept.kind.is_motor_mount() && kept.parent == copy);
    assert_eq!((kept.name.as_deref(), kept.kind.clone()), (Some("Sustainer"), r.internal(mount).unwrap().kind.clone()));
    for (config, designation, delay, shipped) in [(first, "H128W", 8.0, None), (second, "I284W", 14.0, Some(18.0))] {
        let c = r.configuration(config).unwrap();
        let (old, new) = (c.slot(mount).unwrap(), c.slot(new_mount).unwrap());
        assert_eq!(new.motor.as_ref().map(|m| m.designation.as_str()), Some(designation));
        assert_eq!((new.delay, new.shipped), (delay, shipped));
        assert_eq!((&old.motor, old.delay, old.shipped), (&new.motor, new.delay, new.shipped), "the original keeps its slot");
    }
    // Nothing is left waiting once the copy is in.
    assert!(r.copies.is_empty());
}

#[test]
fn formulas_inside_the_copied_group_follow_the_copies_and_ones_reaching_outside_keep_their_target() {
    let (mut r, tube, other, mount, _) = fixture();
    let length = |part| Expr::Ref(FieldRef { part, dim: Dim::Length });
    // The mount's length is a fraction of its own tube's; the tube's length follows the other tube's.
    r.set_formula(mount, Dim::Length, Expr::Bin(Box::new(length(tube)), Op::Mul, Box::new(Expr::Num(0.4)))).unwrap();
    r.set_formula(tube, Dim::Length, Expr::Bin(Box::new(length(other)), Op::Mul, Box::new(Expr::Num(1.5)))).unwrap();
    let (copy, new_mount) = land_copy(&mut r, tube);
    let inside = r.formula(new_mount, Dim::Length).expect("the mount's formula is copied");
    assert_eq!(inside.expr.refs().iter().map(|f| f.part).collect::<Vec<_>>(), [copy]);
    let outside = r.formula(copy, Dim::Length).expect("the tube's formula is copied");
    assert_eq!(outside.expr.refs().iter().map(|f| f.part).collect::<Vec<_>>(), [other]);
    // The originals' formulas are untouched.
    assert_eq!(r.formula(mount, Dim::Length).unwrap().expr.refs().iter().map(|f| f.part).collect::<Vec<_>>(), [tube]);
    assert!((r.dim(copy, Dim::Length).unwrap() - 0.45).abs() < 1e-9);
    assert!((r.dim(new_mount, Dim::Length).unwrap() - 0.18).abs() < 1e-9);
}

#[test]
fn a_copied_parachute_keeps_its_deployment_in_each_configuration_and_its_note() {
    let (mut r, tube, _, _, second) = fixture();
    let kind = InternalKind::Parachute {
        diameter: 0.5,
        cd: 0.8,
        line_count: 6,
        line_length: 0.5,
        line_material: crate::material::MaterialId::KEVLAR_LINE,
        packed_length: 0.1,
        packed_diameter: None,
        deploy: Deployment::default(),
    };
    let chute = r.attach_internal(tube, 0.05, kind).unwrap();
    let late = Deployment { event: DeployEvent::Apogee, delay: 2.5 };
    r.set_deployment(second, chute, late).unwrap();
    r.set_note(chute, "packed with wadding");
    let part = r.copy_internal(chute).unwrap();
    let copy = part.id;
    r.restore_internal(part).unwrap();
    assert_eq!(r.configuration(second).unwrap().deployment(copy), Some(late));
    assert_eq!(r.note(copy), "packed with wadding");
    assert_eq!(r.internal(copy).unwrap().kind, r.internal(chute).unwrap().kind);
}
