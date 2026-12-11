use super::*;
use bowshock_model::{InternalKind, MassRole, NoseShape, PartId, PartKind, RadialKind, Rocket, System};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::Phase;
use bowshock_ui::units::UnitSystem;

/// A 0.2 m nose and a 0.8 m tube carrying a pod set of two standard pods at 0.2 m of the tube, with three fins on the pod's
/// tube and a ballast in it. Returns the rocket, the pod set, the pod's tube, its fins and the ballast.
fn with_pods() -> (Rocket, PartId, PartId, PartId, PartId) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let core = r.insert(1, PartKind::BodyTube { length: 0.8, diameter: 0.1 }).unwrap();
    let kind = r.default_pod();
    let pod = r.attach_radial(core, 0.2, 0.0, 2, kind).unwrap();
    let tube = r.pods().next().and_then(|p| p.kind.pod_body()).unwrap().parts().last().unwrap().id;
    let fins = r.attach_radial(tube, 0.1, 0.0, 3, RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.04, sweep: 0.03, thickness: 0.003 }).unwrap();
    let ballast = r.attach_internal(tube, 0.05, InternalKind::MassComponent { mass: 0.1, length: 0.05, diameter: None, role: MassRole::Ballast }).unwrap();
    (r, pod, tube, fins, ballast)
}

fn build(rocket: &Rocket) -> Scene {
    let db = MotorDb::bundled();
    let stages = rocket.stages();
    Scene::build(&Inputs { rocket, stages: &stages, phase: Phase::Full, motors: &db, units: UnitSystem::MM_G_S, compare: false })
}

#[test]
fn an_assembly_instance_is_one_group_spanning_its_members_bars() {
    let (mut rocket, _, tube, ..) = with_pods();
    assert!(build(&rocket).groups.is_empty());
    let instance = rocket.group(&[tube], "Booster").expect("groups");
    let scene = build(&rocket);
    assert_eq!(scene.groups.len(), 1);
    let group = &scene.groups[0];
    assert_eq!((group.instance, group.name.as_str(), group.copies, group.label().as_str()), (instance, "Booster", 1, "Booster"));
    assert_eq!(group.members, rocket.members(instance));
    let spans: Vec<(f64, f64)> = group.members.iter().filter_map(|&id| scene.part_bar(id)).map(|b| (b.start, b.end)).collect();
    assert!(!spans.is_empty());
    assert!((group.start - spans.iter().map(|s| s.0).fold(f64::INFINITY, f64::min)).abs() < 1e-9);
    assert!((group.end - spans.iter().map(|s| s.1).fold(f64::NEG_INFINITY, f64::max)).abs() < 1e-9);
}

#[test]
fn a_pod_set_is_a_structure_bar_labelled_with_its_count_and_selects_the_pod() {
    let (rocket, pod, ..) = with_pods();
    let scene = build(&rocket);
    let bar = scene.part_bar(pod).expect("the pod has a bar");
    assert_eq!((bar.system, bar.name.as_str(), bar.count, bar.class), (System::Structure, "Pod ×2", 2, Some(PartClass::Radial)));
    assert_eq!(bar.part(), pod);
    // It spans the pod's stations, and is on no pod itself.
    let (fore, aft) = rocket.part_span(pod).unwrap();
    assert!((bar.start - fore).abs() < 1e-9 && (bar.end - aft).abs() < 1e-9 && (fore - 0.4).abs() < 1e-9);
    assert!(bar.pod.is_none() && bar.edit.movable && !bar.edit.resize_aft);
    assert!(scene.lanes.iter().any(|l| l.system == System::Structure));
}

#[test]
fn the_parts_of_a_pod_sit_in_their_own_lanes_at_their_stations_grouped_as_the_pod() {
    let (rocket, pod, tube, fins, ballast) = with_pods();
    let scene = build(&rocket);
    let body = rocket.pods().next().and_then(|p| p.kind.pod_body()).unwrap();
    // Every part of the pod has a bar in its system's lane, bracketed `Pod ×2`.
    for id in body.ids() {
        let bar = scene.part_bar(id).unwrap_or_else(|| panic!("no bar for {id}"));
        let mark = bar.pod.as_ref().expect("a member of the pod");
        assert_eq!((mark.id, mark.label.as_str(), mark.count), (pod, "Pod ×2", 2));
        assert_eq!(bar.system, rocket.kind_of(id).unwrap().system());
        let (fore, aft) = rocket.part_span(id).unwrap();
        assert!((bar.start - fore).abs() < 1e-9 && (bar.end - aft).abs() < 1e-9, "{}", bar.name);
        assert!(scene.lanes.iter().any(|l| l.system == bar.system && bar.sub < l.subs));
    }
    // The fins are in Aero with their own count, the ballast in Avionics, the tube in Structure.
    let fin_bar = scene.part_bar(fins).unwrap();
    assert_eq!((fin_bar.system, fin_bar.name.as_str(), fin_bar.count, fin_bar.fin), (System::Aero, "Fins ×3", 3, true));
    assert_eq!(scene.part_bar(ballast).unwrap().system, System::Avionics);
    let tube_bar = scene.part_bar(tube).unwrap();
    assert_eq!(tube_bar.system, System::Structure);
    // The pod tube is where the model puts it: behind the pod's nose, which starts at the pod's station.
    assert!((tube_bar.start - (0.4 + body.parts()[0].kind.length())).abs() < 1e-9);
    // A bar is only grouped with its own pod: the core has no marks, and each id has exactly one bar.
    assert!(scene.bars.iter().filter(|b| b.pod.is_none()).all(|b| rocket.pod_of(b.part()).is_none()));
    let n = rocket.ids().len();
    assert_eq!(scene.bars.iter().filter(|b| matches!(b.key, BarKey::Part(_)) && !b.shoulder).count(), n);
    // Hovering names the pod.
    assert!(describe(fin_bar, &rocket).what.ends_with("in Pod ×2"));
    // The pod's mass is on the mass shading.
    assert!(scene.mass.iter().sum::<f32>() > 0.0);
}

#[test]
fn a_single_pod_is_just_called_pod_and_a_second_set_is_grouped_apart() {
    let (mut rocket, pod, ..) = with_pods();
    assert!(rocket.set_radial(pod, rocket.radial(pod).unwrap().kind.clone(), 1));
    let core = rocket.parts().last().unwrap().id;
    let other_kind = rocket.default_pod();
    let other = rocket.attach_radial(core, 0.5, 1.0, 3, other_kind).unwrap();
    let scene = build(&rocket);
    assert_eq!(scene.part_bar(pod).unwrap().name, "Pod");
    assert!(scene.part_bar(pod).unwrap().count == 1);
    assert_eq!(scene.part_bar(other).unwrap().name, "Pod ×3");
    let first_nose = rocket.pods().find(|p| p.id == pod).and_then(|p| p.kind.pod_body()).unwrap().parts()[0].id;
    let second_nose = rocket.pods().find(|p| p.id == other).and_then(|p| p.kind.pod_body()).unwrap().parts()[0].id;
    assert_eq!(scene.part_bar(first_nose).unwrap().pod.as_ref().map(|m| m.id), Some(pod));
    assert_eq!(scene.part_bar(second_nose).unwrap().pod.as_ref().map(|m| (m.id, m.label.as_str())), Some((other, "Pod ×3")));
}

/// An inner tube that is a motor mount, `length` long, 0.05 m down the tube `parent`.
fn mount(r: &mut Rocket, parent: PartId, length: f64) -> PartId {
    r.attach_internal(parent, 0.05, InternalKind::InnerTube { outer_diameter: 0.03, thickness: 0.002, length, motor_mount: true, overhang: 0.0 }).unwrap()
}

fn pod_tube(r: &Rocket, pod: PartId) -> PartId {
    r.pods().find(|p| p.id == pod).and_then(|p| p.kind.pod_body()).unwrap().parts().last().unwrap().id
}

#[test]
fn a_pod_mounts_motor_is_one_bar_in_the_propulsion_lane_labelled_with_its_copies_and_grouped_with_the_pod() {
    let (mut rocket, pod, tube, ..) = with_pods();
    let in_pod = mount(&mut rocket, tube, 0.4);
    let config = rocket.active_config_id();
    rocket.set_motor(config, in_pod, Some(bowshock_model::MotorRef::new("H128W", "Aerotech"))).unwrap();
    // The core has a mount and a motor of its own, so the scene mixes both kinds.
    let core = rocket.parts().last().unwrap().id;
    let core_mount = mount(&mut rocket, core, 0.7);
    rocket.set_motor(config, core_mount, Some(bowshock_model::MotorRef::new("I284W", "Aerotech"))).unwrap();

    let mounts = rocket.motor_mounts();
    assert_eq!(mounts.len(), 2);
    let m = mounts.iter().find(|m| m.id == in_pod).unwrap();
    assert_eq!((m.pod, m.copies), (Some(pod), 2));

    let scene = build(&rocket);
    // One bar for the pod's mount, however many copies; one for the core's.
    let motors: Vec<&Bar> = scene.bars.iter().filter(|b| matches!(b.key, BarKey::Motor { .. })).collect();
    assert_eq!(motors.len(), 2);
    let bar = motors.iter().find(|b| b.part() == in_pod).expect("the pod's motor has a bar");
    let motor = MotorDb::bundled().find("H128W").unwrap().length;
    assert_eq!((bar.system, bar.name.as_str(), bar.count), (System::Propulsion, "H128W-0 ×2", 2));
    // At the mount's own station (its aft end is the motor's), inside the pod's bracket, under the pod's inner tube.
    assert!((bar.end - m.motor_aft_station).abs() < 1e-9 && (bar.start - (m.motor_aft_station - motor)).abs() < 1e-9);
    assert_eq!(bar.container, Some((m.fore_station, m.aft_station)));
    let mark = bar.pod.as_ref().expect("grouped with its pod");
    assert_eq!((mark.id, mark.label.as_str(), mark.count), (pod, "Pod ×2", 2));
    assert!(scene.part_bar(in_pod).unwrap().sub < bar.sub, "the motor sits in a row under its mount");
    assert!((scene.part_bar(in_pod).unwrap().start - m.fore_station).abs() < 1e-9);
    // The core's motor is a plain bar.
    let plain = motors.iter().find(|b| b.part() == core_mount).unwrap();
    assert_eq!((plain.name.as_str(), plain.count, plain.pod.is_none()), ("I284W-0", 1, true));
    // Hovering names the motor and its pod.
    assert!(describe(bar, &rocket).what.ends_with("in Pod ×2"));
    // The pod's mount is not a stage: the core's one mount is the only one the stage lists.
    let stages = rocket.stages();
    assert_eq!(stages.len(), 1);
    assert_eq!(stages[0].mounts, vec![core_mount]);
    assert_eq!(rocket.stage_of(in_pod), Some(stages[0].index));
}

#[test]
fn a_pods_motor_drops_away_with_the_stage_the_pod_stands_on() {
    let mut rocket = Rocket::default();
    rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    let sustainer = rocket.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.1 }).unwrap();
    let booster = rocket.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
    let (s_mount, b_mount) = (mount(&mut rocket, sustainer, 0.25), mount(&mut rocket, booster, 0.25));
    assert_eq!(rocket.stages().len(), 2, "two mounts in line are two stages");
    // A strap-on on each stage, each with a motor of its own.
    let kind = rocket.default_pod();
    let on_booster = rocket.attach_radial(booster, 0.02, 0.0, 2, kind.clone()).unwrap();
    let on_sustainer = rocket.attach_radial(sustainer, 0.02, 0.0, 3, kind).unwrap();
    let config = rocket.active_config_id();
    let strap = |r: &mut Rocket, pod: PartId| {
        let m = mount(r, pod_tube(r, pod), 0.2);
        r.set_motor(config, m, Some(bowshock_model::MotorRef::new("I284W", "Aerotech"))).unwrap();
        m
    };
    let (booster_strap, sustainer_strap) = (strap(&mut rocket, on_booster), strap(&mut rocket, on_sustainer));

    // Only the two core mounts are stages; each strap-on's mount belongs to the stage of the part its pod stands on.
    let stages = rocket.stages();
    assert_eq!(stages.iter().map(|s| s.mounts.clone()).collect::<Vec<_>>(), vec![vec![b_mount], vec![s_mount]]);
    assert_eq!((rocket.stage_of(booster_strap), rocket.stage_of(sustainer_strap)), (Some(1), Some(2)));

    let build_phase = |phase| {
        let db = MotorDb::bundled();
        Scene::build(&Inputs { rocket: &rocket, stages: &stages, phase, motors: &db, units: UnitSystem::MM_G_S, compare: false })
    };
    let full = build_phase(Phase::Full);
    assert!(full.bars.iter().all(|b| !b.dropped));
    let upper = build_phase(Phase::UpperFrom(2));
    let bar = |scene: &Scene, mount: PartId| scene.bars.iter().find(|b| b.key.part() == mount && matches!(b.key, BarKey::Motor { .. })).unwrap().dropped;
    assert!(bar(&upper, booster_strap), "the booster's strap-on is gone with the booster");
    assert!(!bar(&upper, sustainer_strap), "the sustainer's strap-on flies on");
    // So is everything else in each pod, and the pod set itself.
    for (pod, gone) in [(on_booster, true), (on_sustainer, false)] {
        assert_eq!(upper.part_bar(pod).unwrap().dropped, gone);
        for id in rocket.pods().find(|p| p.id == pod).and_then(|p| p.kind.pod_body()).unwrap().ids() {
            assert_eq!(upper.part_bar(id).unwrap().dropped, gone, "part {id}");
        }
    }
}
