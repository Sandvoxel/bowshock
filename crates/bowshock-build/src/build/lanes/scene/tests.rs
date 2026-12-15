use super::*;
use bowshock_model::{Bulkhead, InternalKind, NoseShape, PartId, PartKind, Rocket, System};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::Phase;
use bowshock_ui::units::UnitSystem;

#[test]
fn the_joint_the_chute_opens_says_when_and_by_what() {
    let scene = build(&bowshock_app_core::examples::load("hpr_l1_cert"), false, Phase::Full);
    assert_eq!(scene.joints.len(), 1);
    let joint = &scene.joints[0];
    assert!((joint.station - 0.2286).abs() < 1e-9 && joint.tethered);
    assert_eq!((joint.when.as_str(), joint.by.as_deref()), ("ejection", Some("Parachute")));
    // A rocket with no recovery has none.
    assert!(build(&Rocket::default(), false, Phase::Full).joints.is_empty());
}

fn build(rocket: &Rocket, compare: bool, phase: Phase) -> Scene {
    let db = MotorDb::bundled();
    let stages = rocket.stages();
    Scene::build(&Inputs { rocket, stages: &stages, phase, motors: &db, units: UnitSystem::MM_G_S, compare })
}

#[test]
fn every_part_gets_a_bar_in_its_system_lane() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let scene = build(&rocket, false, Phase::Full);
    let parts = rocket.parts().len() + rocket.radials().len() + rocket.internals().len();
    assert!(scene.bars.iter().filter(|b| matches!(b.key, BarKey::Part(_))).count() == parts);
    for bar in &scene.bars {
        assert!(scene.lanes.iter().any(|l| l.system == bar.system && bar.sub < l.subs));
    }
    // The lanes come in the fixed order.
    let order: Vec<System> = scene.lanes.iter().map(|l| l.system).collect();
    let mut sorted = order.clone();
    sorted.sort();
    assert_eq!(order, sorted);
    assert!(scene.mass.iter().sum::<f32>() > 0.0);
}

#[test]
fn a_detached_group_lists_the_letters_of_its_remaining_copies() {
    let mut rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap();
    assert_eq!(remaining_copies(rocket.radial(fins).unwrap()), "");
    rocket.detach_radial(fins, 1).unwrap();
    assert_eq!(remaining_copies(rocket.radial(fins).unwrap()), " (A, C)");
    let scene = build(&rocket, false, Phase::Full);
    assert!(scene.part_bar(fins).unwrap().name.ends_with("×2 (A, C)"));
}

#[test]
fn the_motor_sits_under_its_mount_in_a_second_sub_row() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let scene = build(&rocket, false, Phase::Full);
    let motor = scene.bars.iter().find(|b| matches!(b.key, BarKey::Motor { .. })).expect("the example has a motor");
    let mount = scene.part_bar(motor.part()).unwrap();
    assert_eq!(mount.sub, 0);
    assert_eq!(motor.sub, 1);
    assert!(scene.lanes.iter().any(|l| l.system == System::Propulsion && l.subs >= 2));
    // The motor ends at the mount's motor aft station.
    let m = rocket.motor_mounts().into_iter().find(|m| m.id == motor.part()).unwrap();
    assert!((motor.end - m.motor_aft_station).abs() < 1e-9);
}

#[test]
fn empty_lanes_are_hidden_and_short_parts_open_no_row() {
    let mut rocket = Rocket::default();
    let nose = rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let tube = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let _ = nose;
    let ring = |r: &mut Rocket, at: f64| r.attach_internal(tube, at, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    let a = ring(&mut rocket, 0.1);
    let b = ring(&mut rocket, 0.3);
    let scene = build(&rocket, false, Phase::Full);
    assert_eq!(scene.lanes, vec![Lane { system: System::Structure, subs: 1 }]);
    assert_eq!(scene.part_bar(a).unwrap().sub, 0);
    assert_eq!(scene.part_bar(b).unwrap().sub, 0);
    assert!(scene.part_bar(a).unwrap().thin && !scene.part_bar(a).unwrap().warn);
}

#[test]
fn two_discs_at_one_station_are_flagged() {
    let mut rocket = Rocket::default();
    rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let tube = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let kind = InternalKind::Bulkhead(Bulkhead::new(0.006));
    let a = rocket.attach_internal(tube, 0.1, kind.clone()).unwrap();
    let b = rocket.attach_internal(tube, 0.102, kind.clone()).unwrap();
    let c = rocket.attach_internal(tube, 0.3, kind).unwrap();
    let scene = build(&rocket, false, Phase::Full);
    assert!(scene.part_bar(a).unwrap().warn && scene.part_bar(b).unwrap().warn);
    assert!(!scene.part_bar(c).unwrap().warn);
}

#[test]
fn overlapping_regular_bars_open_sub_rows_and_touching_ones_do_not() {
    let rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let scene = build(&rocket, false, Phase::Full);
    // Within one lane and sub-row, regular bars never overlap.
    for a in scene.bars.iter().filter(|b| !b.thin) {
        for b in scene.bars.iter().filter(|b| !b.thin && b.key != a.key && b.system == a.system && b.sub == a.sub) {
            assert!(a.end <= b.start + 1e-6 || b.end <= a.start + 1e-6, "{} overlaps {}", a.name, b.name);
        }
    }
}

#[test]
fn comparing_adds_the_other_configurations_motors_as_dashed_bars() {
    let mut rocket = bowshock_app_core::examples::load("hpr_l1_cert");
    let first = rocket.active_config_id();
    let second = rocket.duplicate_configuration(first).unwrap();
    let mount = rocket.motor_mounts()[0].id;
    rocket.set_motor(second, mount, Some(bowshock_model::MotorRef::new("I284W", "Aerotech"))).unwrap();
    let alone = build(&rocket, false, Phase::Full);
    let all = build(&rocket, true, Phase::Full);
    let motors = |s: &Scene| s.bars.iter().filter(|b| matches!(b.key, BarKey::Motor { .. })).count();
    assert_eq!((motors(&alone), motors(&all)), (1, rocket.configurations().len()));
    let alt = all.bars.iter().find(|b| b.alt).unwrap();
    assert!(alt.dashed && alt.sub >= 1);
}

#[test]
fn the_phase_fades_what_has_dropped_away() {
    let mut rocket = Rocket::default();
    rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let sustainer = rocket.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.1 }).unwrap();
    let booster = rocket.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let mount = |r: &mut Rocket, tube: PartId| {
        r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.25, motor_mount: true, overhang: 0.0 })
            .unwrap()
    };
    mount(&mut rocket, sustainer);
    mount(&mut rocket, booster);
    let stages = rocket.stages();
    assert_eq!(stages.len(), 2, "two mounts in line are two stages");
    let full = build(&rocket, false, Phase::Full);
    let upper = build(&rocket, false, Phase::UpperFrom(2));
    assert!(full.bars.iter().all(|b| !b.dropped) && full.dropped_from.is_none());
    assert_eq!(full.seps.len(), 1);
    assert_eq!((full.seps[0].upper.as_str(), full.seps[0].lower.as_str()), ("Stage 2", "Stage 1"));
    let b = upper.part_bar(booster).unwrap();
    assert!(b.dropped && !upper.part_bar(sustainer).unwrap().dropped);
    assert!((upper.dropped_from.unwrap() - 0.8).abs() < 1e-9);
}
