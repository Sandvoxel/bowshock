use super::*;
use crate::geometry::PartKind;
use crate::internal::{DeployEvent, InternalKind};
use crate::Rocket;

fn rocket_with_mount() -> (Rocket, PartId) {
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let mount = r
        .attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.01 })
        .unwrap();
    (r, mount)
}

#[test]
fn a_fitted_motor_is_named_with_the_delay_it_fires_at() {
    assert_eq!(fitted_motor_label("H128W", 14.0), "H128W-14");
    assert_eq!(fitted_motor_label("H128W", 6.5), "H128W-6.5");
    assert_eq!(fitted_motor_label("H128W", f64::INFINITY), "H128W-P");
    let (mut r, mount) = rocket_with_mount();
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    r.set_motor_delay(id, mount, 14.0).unwrap();
    assert_eq!(r.configuration_name(id).as_deref(), Some("H128W-14"));
    assert_eq!(r.active_configuration().display_name(), "H128W-14");
    r.set_motor_delay(id, mount, f64::INFINITY).unwrap();
    assert_eq!(r.configuration_name(id).as_deref(), Some("H128W-P"));
}

#[test]
fn default_rocket_has_one_configuration() {
    let r = Rocket::default();
    assert_eq!(r.configurations().len(), 1);
    assert_eq!(r.active_configuration().display_name(), "No motor");
}

#[test]
fn mounts_report_stations() {
    let (r, mount) = rocket_with_mount();
    let m = r.motor_mounts();
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].id, mount);
    assert!((m[0].fore_station - 0.3).abs() < 1e-12);
    assert!((m[0].aft_station - 0.5).abs() < 1e-12);
    assert!((m[0].motor_aft_station - 0.51).abs() < 1e-12);
    assert!((m[0].inner_diameter - 0.0508).abs() < 1e-12);
}

#[test]
fn a_drilled_delay_is_the_supplied_one_less_what_was_removed_and_round_trips() {
    let (mut r, mount) = rocket_with_mount();
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    r.set_motor_delay(id, mount, 10.0).unwrap();
    let slot = |r: &Rocket| r.active_configuration().slot(mount).unwrap().clone();
    assert_eq!(slot(&r).drilled(), None, "no supplied delay recorded");
    assert!(!serde_json::to_string(&slot(&r)).unwrap().contains("shipped"), "an additive field: absent when unset");
    r.set_motor_shipped(id, mount, Some(14.0)).unwrap();
    assert_eq!((slot(&r).delay, slot(&r).shipped, slot(&r).drilled()), (10.0, Some(14.0), Some(4.0)));
    // Saved and reloaded.
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back.active_configuration().slot(mount), Some(&slot(&r)));
    // Not shorter than the supplied delay, or plugged: nothing was drilled.
    r.set_motor_shipped(id, mount, Some(8.0)).unwrap();
    assert_eq!(slot(&r).drilled(), None);
    r.set_motor_shipped(id, mount, Some(14.0)).unwrap();
    r.set_motor_delay(id, mount, f64::INFINITY).unwrap();
    assert_eq!(slot(&r).drilled(), None);
    // Nonsense is not recorded, and another motor forgets the supplied delay.
    r.set_motor_shipped(id, mount, Some(f64::NAN)).unwrap();
    assert_eq!(slot(&r).shipped, None);
    r.set_motor_shipped(id, mount, Some(14.0)).unwrap();
    r.set_motor(id, mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    assert_eq!(slot(&r).shipped, Some(14.0), "the same motor keeps it");
    r.set_motor(id, mount, Some(MotorRef::new("I284W", "Aerotech"))).unwrap();
    assert_eq!(slot(&r).shipped, None);
}

#[test]
fn add_duplicate_rename_select_remove() {
    let (mut r, mount) = rocket_with_mount();
    let first = r.active_config_id();
    r.set_motor(first, mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    r.set_motor_delay(first, mount, 8.0).unwrap();
    assert_eq!(r.active_configuration().display_name(), "H128W-8");

    let copy = r.duplicate_configuration(first).unwrap();
    assert_ne!(copy, first);
    assert_eq!(r.configuration(copy).unwrap().motors, r.configuration(first).unwrap().motors);
    assert!(r.rename_configuration(copy, "Light"));
    assert_eq!(r.configuration(copy).unwrap().display_name(), "Light");
    let again = r.duplicate_configuration(copy).unwrap();
    assert_eq!(r.configuration(again).unwrap().name, "Light copy");

    let fresh = r.add_configuration("");
    assert!(r.configuration(fresh).unwrap().motors.is_empty());
    assert!(r.select_configuration(copy));
    assert_eq!(r.active_config_id(), copy);
    assert!(!r.select_configuration(999));

    // Removing the active configuration activates a neighbour; the last one stays.
    r.remove_configuration(copy).unwrap();
    assert_ne!(r.active_config_id(), copy);
    assert!(r.configuration(r.active_config_id()).is_some());
    while r.configurations().len() > 1 {
        let id = r.configurations()[0].id;
        r.remove_configuration(id).unwrap();
    }
    let last = r.configurations()[0].id;
    assert_eq!(r.remove_configuration(last), Err(ConfigError::LastConfiguration));
    assert_eq!(r.remove_configuration(999), Err(ConfigError::NoSuchConfig));
}

#[test]
fn slots_only_for_motor_mounts_and_plug() {
    let (mut r, mount) = rocket_with_mount();
    let id = r.active_config_id();
    assert_eq!(r.set_motor(id, 12345, None), Err(ConfigError::NotAMotorMount));
    assert_eq!(r.set_motor(77, mount, None), Err(ConfigError::NoSuchConfig));
    r.set_motor_delay(id, mount, f64::INFINITY).unwrap();
    assert!(r.active_configuration().slot(mount).unwrap().is_plugged());
    r.set_stage_event(id, StageEvent { stage: 2, kind: EventKind::Ignition, trigger: StageTrigger::Separation, delay: 0.5, tilt_lockout: None }).unwrap();
    let sep = |delay| StageEvent { stage: 1, kind: EventKind::Separation, trigger: StageTrigger::Burnout, delay, tilt_lockout: None };
    r.set_stage_event(id, sep(0.25)).unwrap();
    r.set_stage_event(id, sep(0.5)).unwrap();
    assert_eq!(r.active_configuration().events.len(), 2, "one entry per stage and kind");
    assert_eq!(r.active_configuration().event(1, EventKind::Separation).delay, 0.5);
    assert_eq!(r.active_configuration().event(2, EventKind::Ignition).delay, 0.5);
    // Defaults: separate at burnout; the first stage lights at launch, upper stages on separation.
    assert_eq!(r.active_configuration().event(2, EventKind::Separation), StageEvent::default_of(2, EventKind::Separation));
    assert_eq!(StageEvent::default_of(1, EventKind::Ignition).trigger, StageTrigger::TimeFromLaunch);
    assert_eq!(StageEvent::default_of(3, EventKind::Ignition).trigger, StageTrigger::Separation);
    // A separation cannot wait for a separation; bad numbers become 0.
    let bad = StageEvent { trigger: StageTrigger::Separation, ..sep(0.0) };
    assert_eq!(r.set_stage_event(id, bad), Err(ConfigError::InvalidTrigger));
    r.set_stage_event(id, StageEvent { trigger: StageTrigger::Altitude(-5.0), ..sep(f64::NAN) }).unwrap();
    let e = r.active_configuration().event(1, EventKind::Separation);
    assert_eq!((e.trigger, e.delay), (StageTrigger::Altitude(0.0), 0.0));
    assert_eq!(r.set_stage_event(77, sep(0.0)), Err(ConfigError::NoSuchConfig));
}

#[test]
fn recovery_timing_and_ballast_are_per_configuration_and_copied_by_duplicate() {
    let (mut r, _) = rocket_with_mount();
    let tube = r.parts()[0].id;
    let chute = r
        .attach_internal(
            tube,
            0.1,
            InternalKind::Parachute {
                diameter: 0.5,
                cd: 0.8,
                line_count: 6,
                line_length: 0.5,
                line_material: crate::material::MaterialId::KEVLAR_LINE,
                packed_length: 0.1,
                packed_diameter: None,
                deploy: Deployment { event: DeployEvent::Apogee, delay: 0.0 },
            },
        )
        .unwrap();
    let first = r.active_config_id();
    let second = r.add_configuration("Windy");
    // The part's own deployment is the default of every configuration.
    assert_eq!(r.deployment(second, chute), Some(Deployment { event: DeployEvent::Apogee, delay: 0.0 }));
    r.set_deployment(second, chute, Deployment { event: DeployEvent::Altitude(120.0), delay: 1.0 }).unwrap();
    assert_eq!(r.deployment(first, chute).unwrap().event, DeployEvent::Apogee);
    assert_eq!(r.deployment(second, chute).unwrap().event, DeployEvent::Altitude(120.0));
    assert_eq!(r.set_deployment(second, 4242, Deployment::default()), Err(ConfigError::NotARecoveryDevice));

    r.set_ballast(second, Some(Ballast { mass: 0.05, station: 99.0 })).unwrap();
    assert!(r.configuration(second).unwrap().ballast.unwrap().station <= r.length(), "kept within the rocket");
    assert!(r.configuration(first).unwrap().ballast.is_none());
    let copy = r.duplicate_configuration(second).unwrap();
    assert_eq!(r.configuration(copy).unwrap().recovery, r.configuration(second).unwrap().recovery);
    assert_eq!(r.configuration(copy).unwrap().ballast, r.configuration(second).unwrap().ballast);
    r.set_ballast(second, Some(Ballast { mass: 0.0, station: 0.1 })).unwrap();
    assert!(r.configuration(second).unwrap().ballast.is_none(), "no mass, no ballast");

    // Removing the part drops the overrides.
    r.remove_internal(chute).unwrap();
    assert!(r.configuration(copy).unwrap().recovery.is_empty());
    assert_eq!(r.deployment(copy, chute), None);
}

#[test]
fn removing_a_mount_drops_its_motors() {
    let (mut r, mount) = rocket_with_mount();
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    // Carrying the mount with its parent keeps the motor...
    let parent = r.internal(mount).unwrap().parent;
    let carried = r.take_internals(parent);
    assert_eq!(r.configuration(id).unwrap().motors.len(), 1);
    r.restore_internals(carried);
    assert_eq!(r.motor_mounts().len(), 1);
    // ...removing it drops it, and so does turning it into a plain tube.
    let kind = r.internal(mount).unwrap().kind.clone();
    let InternalKind::InnerTube { outer_diameter, thickness, length, overhang, .. } = kind else { unreachable!() };
    assert!(r.set_internal_kind(mount, InternalKind::InnerTube { outer_diameter, thickness, length, motor_mount: false, overhang }));
    assert!(r.configuration(id).unwrap().motors.is_empty());
    r.set_internal_kind(mount, InternalKind::InnerTube { outer_diameter, thickness, length, motor_mount: true, overhang });
    r.set_motor(id, mount, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
    r.remove_internal(mount).unwrap();
    assert!(r.configuration(id).unwrap().motors.is_empty());
}
