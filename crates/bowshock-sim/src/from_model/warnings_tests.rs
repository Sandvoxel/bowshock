use super::*;
use bowshock_model::{InternalKind, NoseShape, PartKind};

fn couplers(length: f64, at: f64) -> Vec<String> {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let id = r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length, bay: None }).unwrap();
    r.move_internal(id, upper, at).unwrap();
    coupler_warnings(&r, &Limits::default()).into_iter().map(|w| w.message).collect()
}

#[test]
fn a_coupler_must_go_one_diameter_into_each_tube_it_joins() {
    // 0.2 m straddling the joint: 100 mm into each Ø100 tube, fine.
    assert!(couplers(0.2, 0.4).is_empty());
    // 0.1 m straddling: 50 mm into each, short on both sides.
    assert_eq!(couplers(0.1, 0.45).len(), 2);
    // 0.2 m with only 40 mm in the upper tube: short there, fine in the lower one.
    let w = couplers(0.2, 0.46);
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].starts_with("Coupler short · 40.0 mm into body tube"), "{w:?}");
}

#[test]
fn a_switch_band_the_coupler_runs_through_is_not_judged() {
    // Upper tube, a 25 mm switch band, lower tube (all Ø100); a 0.325 m coupler centred on the band: 150 mm into each tube.
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let band = r.insert(2, PartKind::BodyTube { length: 0.025, diameter: 0.1 }).unwrap();
    r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let id = r.attach_internal(band, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.325, bay: None }).unwrap();
    r.move_internal(id, band, -0.15).unwrap();
    assert!(
        coupler_warnings(&r, &Limits::default()).is_empty(),
        "{:?}",
        coupler_warnings(&r, &Limits::default()).iter().map(|w| &w.message).collect::<Vec<_>>()
    );
    // Only 50 mm into the upper tube: that side is still short.
    r.move_internal(id, band, -0.05).unwrap();
    let w: Vec<String> = coupler_warnings(&r, &Limits::default()).into_iter().map(|w| w.message).collect();
    assert_eq!(w.len(), 1, "{w:?}");
    assert!(w[0].contains("50.0 mm"), "{w:?}");
}

/// The limits switch a check off and move its threshold: a coupler 50 mm deep in a Ø100 tube is short by default, fine when the
/// minimum depth is half a diameter and not raised at all when the check is off.
#[test]
fn limits_switch_a_check_off_and_move_its_threshold() {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let id = r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
    r.move_internal(id, upper, 0.45).unwrap();
    assert_eq!(coupler_warnings(&r, &Limits::default()).len(), 2);
    let half = Limits { coupler_depth: 0.4, ..Limits::default() };
    assert!(coupler_warnings(&r, &half).is_empty(), "50 mm is 0.5 diameters");
    let tight = Limits { coupler_depth: 1.5, ..Limits::default() };
    let w = coupler_warnings(&r, &tight);
    assert!(w[0].message.contains("1.50 diameters") && w[0].message.contains("min 150.0"), "{w:?}");
    let balance = Balance { mass: 1.0, length: 1.0, reference_diameter: 0.1, cg: 0.5, cp: 0.6, margin_cal: 1.0, cn_alpha: 2.0, motor_mass: 0.0 };
    let db = MotorDb::default();
    let has = |limits: &Limits, text: &str| warnings_with(&r, &db, &balance, limits).iter().any(|w| w.message.contains(text));
    assert!(has(&Limits::default(), "Coupler short") && has(&Limits::default(), "No recovery device"));
    let off = Limits { off: vec![Check::CouplerDepth, Check::NoRecovery], ..Limits::default() };
    assert!(!has(&off, "Coupler short") && !has(&off, "No recovery device"));
    assert!(has(&off, "No motor in the current configuration"), "a check without a switch is always raised");
    assert!(warnings_with(&r, &db, &balance, &off).iter().all(|w| w.check.is_none_or(|c| off.on(c))));
}

/// A Ø100 rocket: nose, upper tube, a 25 mm switch band with a bay coupler through it (its fore end open or closed), lower tube; a
/// charge in the upper tube firing the joint at the band. Returns the rocket, the bay and the charge.
fn bay_with_a_charge(fore_open: bool) -> (Rocket, PartId, PartId) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let band = r.insert(2, PartKind::BodyTube { length: 0.025, diameter: 0.1 }).unwrap();
    r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let mut bay = model::Bay::default_for(0.096);
    bay.fore.closed = !fore_open;
    let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.325, bay: Some(Box::new(bay)) };
    let id = r.attach_internal(band, 0.0, kind).unwrap();
    r.move_internal(id, band, -0.15).unwrap();
    let setup = model::ChargeSetup { joint: Some(band), ..Default::default() };
    let charge = r.attach_internal(upper, 0.3, InternalKind::EjectionCharge { setup }).unwrap();
    (r, id, charge)
}

#[test]
fn an_open_bay_end_facing_an_ejection_charge_is_a_warning() {
    let balance = Balance { mass: 1.0, length: 1.0, reference_diameter: 0.1, cg: 0.5, cp: 0.6, margin_cal: 1.0, cn_alpha: 2.0, motor_mass: 0.0 };
    let db = MotorDb::default();
    let open = |r: &Rocket, limits: &Limits| -> Vec<Warning> {
        warnings_with(r, &db, &balance, limits).into_iter().filter(|w| w.check == Some(Check::BayOpenEnd)).collect()
    };
    let (r, bay, charge) = bay_with_a_charge(true);
    let found = open(&r, &Limits::default());
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].level, found[0].part), (Level::Warn, Some(bay)));
    let (bay_name, charge_name) = (r.internal(bay).unwrap().display_name(), r.internal(charge).unwrap().display_name());
    assert_eq!(found[0].message, format!("{bay_name} has an open fore end facing {charge_name}: ejection gas would go into the bay"));
    // The check can be switched off; a closed end is fine.
    assert!(open(&r, &Limits { off: vec![Check::BayOpenEnd], ..Limits::default() }).is_empty());
    assert!(open(&bay_with_a_charge(false).0, &Limits::default()).is_empty());
}

/// A Ø100 rocket (nose 0.3 m, a 0.6 m tube, so the tube's aft end is at 0.9 m) with a Ø32 mount, 0.1 m long, flush with the aft end and
/// an H128W in it: the 194 mm motor sticks about 94 mm out of the front of the tube, tip at about 0.706 m. Returns the rocket, the mount
/// and the tube.
fn mount_with_motor(db: &MotorDb) -> (Rocket, PartId, PartId) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.1 }).unwrap();
    let mount = r
        .attach_internal(tube, 0.5, InternalKind::InnerTube { outer_diameter: 0.032, thickness: 0.001, length: 0.1, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let config = r.active_config_id();
    r.set_motor(config, mount, Some(super::super::motor_ref(db.find("H128W").unwrap()))).unwrap();
    (r, mount, tube)
}

fn clashes(r: &Rocket, db: &MotorDb) -> Vec<Warning> {
    motor_clash_warnings(r, db)
}

#[test]
fn a_motor_sticking_into_a_bulkhead_is_an_error_naming_both_parts() {
    let db = MotorDb::bundled();
    let (mut r, mount, tube) = mount_with_motor(&db);
    // Nothing but empty tube ahead of the mount, up to the nose: no clash.
    assert!(clashes(&r, &db).is_empty(), "{:?}", clashes(&r, &db));
    // A solid 6.35 mm bulkhead at station 0.72 m: the tip (0.706 m) is about 20 mm past its aft face.
    let disc = r.attach_internal(tube, 0.42, InternalKind::Bulkhead(model::Bulkhead::default().with_hole(model::Hole::Solid))).unwrap();
    let found = clashes(&r, &db);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!((found[0].level, found[0].part, found[0].check), (Level::Err, Some(mount), Some(Check::MotorClash)));
    assert!(found[0].message.starts_with("Motor mount: H128W reaches ") && found[0].message.ends_with(" into the bulkhead"), "{found:?}");
    // A ring whose hole clears the motor lets it through.
    r.set_internal_kind(disc, InternalKind::Bulkhead(model::Bulkhead::default().with_hole(model::Hole::Custom(0.04)))).then_some(()).unwrap();
    assert!(clashes(&r, &db).is_empty(), "{:?}", clashes(&r, &db));
    // A ring whose hole is narrower than the motor does not.
    r.set_internal_kind(disc, InternalKind::Bulkhead(model::Bulkhead::default().with_hole(model::Hole::Custom(0.02)))).then_some(()).unwrap();
    assert_eq!(clashes(&r, &db).len(), 1);
}

#[test]
fn soft_recovery_gear_is_not_solid_but_mass_is() {
    let db = MotorDb::bundled();
    let (mut r, _, tube) = mount_with_motor(&db);
    let cord = InternalKind::ShockCord { length: 2.0, packed_length: 0.15 };
    r.attach_internal(tube, 0.4, cord).unwrap();
    assert!(clashes(&r, &db).is_empty());
    let ballast = InternalKind::MassComponent { mass: 0.2, length: 0.05, diameter: None, role: model::MassRole::Ballast };
    r.attach_internal(tube, 0.4, ballast).unwrap();
    let found = clashes(&r, &db);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.ends_with(" into the ballast"), "{found:?}");
}

#[test]
fn a_motor_running_into_another_mounts_tube_is_flagged_and_one_through_a_wide_tube_is_not() {
    let db = MotorDb::bundled();
    let (mut r, _, tube) = mount_with_motor(&db);
    // A Ø20 tube from 0.7 m to 0.8 m: narrower than the motor, so its wall is in the motor's way.
    let narrow = InternalKind::InnerTube { outer_diameter: 0.02, thickness: 0.001, length: 0.1, motor_mount: true, overhang: 0.0 };
    let other = r.attach_internal(tube, 0.4, narrow).unwrap();
    let found = clashes(&r, &db);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.ends_with(" into the motor mount"), "{found:?}");
    // The same tube wide enough to take the motor does not stop it.
    let wide = InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.001, length: 0.1, motor_mount: true, overhang: 0.0 };
    assert!(r.set_internal_kind(other, wide));
    assert!(clashes(&r, &db).is_empty(), "{:?}", clashes(&r, &db));
}

#[test]
fn a_motor_reaching_into_the_nose_is_flagged_and_the_check_can_be_switched_off() {
    let db = MotorDb::bundled();
    let (mut r, mount, tube) = mount_with_motor(&db);
    // A 0.1 m nose and the mount at the top of the tube: the motor's tip (about 6 mm from the tip of the nose) is in the cone, narrower than it.
    let nose = r.parts()[0].id;
    r.set_dim(nose, model::Dim::Length, 0.1).unwrap();
    r.move_internal(mount, tube, 0.0).unwrap();
    let found = clashes(&r, &db);
    assert!(found.iter().any(|w| w.message.ends_with(" into the nose cone") && w.level == Level::Err), "{found:?}");
    let balance = Balance { mass: 1.0, length: 1.0, reference_diameter: 0.1, cg: 0.5, cp: 0.6, margin_cal: 1.0, cn_alpha: 2.0, motor_mass: 0.0 };
    let has = |limits: &Limits| warnings_with(&r, &db, &balance, limits).iter().any(|w| w.check == Some(Check::MotorClash));
    assert!(has(&Limits::default()));
    assert!(!has(&Limits { off: vec![Check::MotorClash], ..Limits::default() }));
}

#[test]
fn a_coupler_inside_a_nose_shoulder_is_not_judged_for_depth() {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let id = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: Some(0.09), thickness: 0.0016, length: 0.08, bay: None }).unwrap();
    r.move_internal(id, tube, -0.05).unwrap();
    assert_eq!(coupler_warnings(&r, &Limits::default()).len(), 2, "short on both sides without a shoulder");
    r.set_dim(nose, model::Dim::ShoulderLength, 0.04).unwrap();
    assert!(coupler_warnings(&r, &Limits::default()).is_empty());
}
