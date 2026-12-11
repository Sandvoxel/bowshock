use bowshock_model::{DeployEvent, Deployment, InternalKind, MaterialId, MotorRef, NoseShape, PartKind, RadialKind, Rocket};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{sim_input, Phase};
use bowshock_sim::{BranchKind, EventKind, FlightResult, Launch};
use glam::DVec3;

use super::math::quat;
use super::{landed_at, pose, rig, timeline, trajectory, BodyPose, Pose, Rig, Src, TIE};
use crate::simulate::replay::sample_at;

/// The dual-deploy rocket of `write_the_dual_deploy_fixture`: nose | main bay + av bay (coupled) | booster, the main in the
/// main bay at 152 m, the drogue in the booster at apogee, cords in both bays (`tethered`) or only the booster's.
pub(in crate::simulate) fn dual(tethered: bool) -> Rocket {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let main_bay = r.insert(1, PartKind::BodyTube { length: 0.40, diameter: 0.0762 }).unwrap();
    let av_bay = r.insert(2, PartKind::BodyTube { length: 0.25, diameter: 0.0762 }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.65, diameter: 0.0762 }).unwrap();
    r.set_name(main_bay, Some("Main bay".to_string()));
    r.set_name(av_bay, Some("Av bay".to_string()));
    r.set_name(booster, Some("Booster".to_string()));
    let fins = RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.0762, sweep: 0.060, thickness: 0.00318 };
    r.attach_radial(booster, 0.65 - 0.120, 0.0, 3, fins).unwrap();
    let mount = r
        .attach_internal(booster, 0.30, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.340, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let chute = |d: f64, event: DeployEvent| InternalKind::Parachute {
        diameter: d,
        cd: 0.8,
        line_count: 6,
        line_length: d,
        line_material: MaterialId::BRAIDED_NYLON_2MM,
        packed_length: 0.15,
        packed_diameter: None,
        deploy: Deployment { event, delay: 0.0 },
    };
    let main = r.attach_internal(main_bay, 0.04, chute(0.9144, DeployEvent::Altitude(152.4))).unwrap();
    let drogue = r.attach_internal(booster, 0.04, chute(0.3, DeployEvent::Apogee)).unwrap();
    r.set_name(main, Some("Main".to_string()));
    r.set_name(drogue, Some("Drogue".to_string()));
    if tethered {
        r.attach_internal(main_bay, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    }
    r.attach_internal(booster, 0.22, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    let coupler = r.attach_internal(av_bay, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    r.move_internal(coupler, av_bay, -0.1).unwrap();
    let id = r.active_config_id();
    r.set_motor(id, mount, Some(MotorRef::new("H128W", "AeroTech"))).unwrap();
    r.set_motor_shipped(id, mount, Some(10.0)).unwrap();
    r.set_motor_delay(id, mount, 8.0).unwrap();
    r
}

/// `rocket` flown with the bundled motors in calm air.
pub(in crate::simulate) fn fly(rocket: &Rocket) -> FlightResult {
    let input = sim_input(rocket, &MotorDb::bundled(), Phase::Full, Launch::default()).expect("the rocket flies");
    bowshock_sim::simulate(&input)
}

/// Time of the main track's deployment of `name`.
pub(in crate::simulate) fn deploy_time(result: &FlightResult, name: &str) -> f64 {
    result.trajectory.events.iter().find(|e| e.kind == EventKind::Deploy(name.to_string())).map(|e| e.t).expect("it deploys")
}

/// Where `station` of `body` is.
fn at(body: &BodyPose, station: f64, scale: f64) -> DVec3 {
    DVec3::from_array(body.position) + (quat(body.attitude) * DVec3::X) * (body.pivot - station) * scale
}

/// The airframe stations `body` runs between: its first section's fore end and its last section's aft end.
fn ends(rig: &Rig, body: &BodyPose) -> (f64, f64) {
    let first = rig.sections.iter().find(|s| s.parts.0 as u32 == body.parts.0).expect("its first section");
    let last = rig.sections.iter().find(|s| s.parts.1 as u32 == body.parts.1).expect("its last section");
    (first.fore, last.aft)
}

/// The body ending at joint `j` (fore of it) and the one starting there (aft of it).
fn either_side<'p>(rig: &Rig, pose: &'p Pose, j: usize) -> (&'p BodyPose, &'p BodyPose) {
    let fore = pose.bodies.iter().find(|b| b.parts.1 == rig.sections[j].parts.1 as u32).expect("a body ends at the joint");
    let aft = pose.bodies.iter().find(|b| b.parts.0 == rig.sections[j + 1].parts.0 as u32).expect("a body starts at the joint");
    (fore, aft)
}

#[test]
fn the_rig_follows_the_plan() {
    let rocket = dual(true);
    let rig = rig(&rocket);
    assert_eq!(rig.sections.len(), 3, "nose | main bay to av bay | booster: {:?}", rig.sections);
    assert_eq!(rig.joints.len(), 2);
    assert!(rig.joints.iter().all(|j| j.tethered && (j.cord - 3.0).abs() < 1e-9), "{:?}", rig.joints);
    assert_eq!(rig.motor_sections, vec![2], "the booster holds the motor mount");
    let names: Vec<&str> = rig.canopies.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Main", "Drogue"]);
    let main = &rig.canopies[0];
    assert_eq!((main.lines, main.section), (6, 1));
    assert!((main.attach - rig.eye(1, 0)).abs() < 1e-9 && (main.attach - rig.joints[0].station).abs() < 1e-9, "the main comes out of the nose joint");
}

#[test]
fn before_deployment_one_whole_body_follows_the_trajectory() {
    let rocket = dual(true);
    let (rig, result) = (rig(&rocket), fly(&rocket));
    let t = result.summary.time_to_apogee / 2.0;
    let s = sample_at(&result.trajectory.samples, t).unwrap();
    let pose = pose(&rig, &result, t, 2.0);
    assert_eq!(pose.bodies.len(), 1);
    let b = pose.bodies[0];
    assert_eq!(b.parts, (0, rocket.parts().len() as u32 - 1), "the whole rocket");
    assert!((b.pivot - s.cg).abs() < 1e-12);
    assert!((DVec3::from_array(b.position) - DVec3::from_array(s.position)).length() < 1e-9);
    assert!(quat(b.attitude).dot(quat(s.attitude)).abs() > 1.0 - 1e-12);
    assert!(pose.canopies.is_empty() && pose.cords.is_empty() && pose.puffs.is_empty());
}

#[test]
fn the_flame_burns_aft_while_there_is_thrust() {
    let rocket = dual(true);
    let (rig, result) = (rig(&rocket), fly(&rocket));
    let burning = pose(&rig, &result, 0.5, 1.0);
    let flame = burning.flame.expect("the motor burns at 0.5 s");
    let nose = quat(burning.bodies[0].attitude) * DVec3::X;
    assert!((DVec3::from_array(flame.dir) + nose).length() < 1e-9, "the flame points aft");
    assert!(flame.length > 0.0 && flame.length <= rig.length + 1e-9);
    let tail = at(&burning.bodies[0], rig.length, 1.0);
    assert!((DVec3::from_array(flame.nozzle) - tail).length() < 1e-9, "from the aft end");
    assert!(pose(&rig, &result, result.summary.time_to_apogee, 1.0).flame.is_none());
}

#[test]
fn a_tethered_opening_pays_the_cord_out() {
    let rocket = dual(true);
    let (rig, result) = (rig(&rocket), fly(&rocket));
    let scale = 3.0;
    let drogue = deploy_time(&result, "Drogue");
    let fresh = pose(&rig, &result, drogue + 0.1, scale);
    assert!(!fresh.puffs.is_empty(), "an ejection puff");
    let (near, far) = (rig.eye(1, 1), rig.eye(2, 1));
    let (fore, aft) = either_side(&rig, &fresh, 1);
    let start = (at(fore, near, scale) - at(aft, far, scale)).length();
    let later = pose(&rig, &result, drogue + 2.0, scale);
    assert!(later.bodies.len() >= 2 && later.puffs.is_empty());
    let (fore, aft) = either_side(&rig, &later, 1);
    let apart = (at(fore, near, scale) - at(aft, far, scale)).length();
    assert!(start < apart, "the cord pays out: {start} then {apart}");
    assert!(apart <= rig.joints[1].cord * scale + 1e-6, "{apart} m apart on a {} m cord", rig.joints[1].cord * scale);
    assert_eq!(later.cords.len(), 1, "the booster's cord");
}

#[test]
fn under_canopy_the_confluence_is_above_the_bodies() {
    let rocket = dual(true);
    let (rig, result) = (rig(&rocket), fly(&rocket));
    for t in [deploy_time(&result, "Drogue") + 3.0, deploy_time(&result, "Main") + 5.0] {
        let pose = pose(&rig, &result, t, 1.0);
        let top = pose.canopies.iter().max_by(|a, b| a.radius.total_cmp(&b.radius)).expect("a canopy");
        for b in &pose.bodies {
            let (fore, aft) = ends(&rig, b);
            for station in [fore, aft] {
                assert!(top.confluence[2] > at(b, station, 1.0).z, "at {t} s {} is above {b:?}", top.name);
            }
        }
    }
    let late = pose(&rig, &result, deploy_time(&result, "Main") + 5.0, 1.0);
    assert_eq!(late.bodies.len(), 3);
    assert_eq!(late.cords.len(), 2);
    assert_eq!(late.canopies.len(), 2);
}

/// Under a drogue the kinematic layout ties it on the cord a [`TIE`] from the booster: the booster's end hangs above the
/// other side's, and the cord runs through the confluence.
#[test]
fn under_a_drogue_the_two_sides_hang_apart_on_its_cord() {
    let rocket = dual(true);
    let (rig, result) = (rig(&rocket), fly(&rocket));
    let drogue = rig.canopies.iter().position(|c| c.name == "Drogue").unwrap();
    let cord = rig.joints[1].cord;
    assert_eq!(rig.canopies[drogue].section, 2, "the drogue hangs from the booster, aft of the joint");
    assert_eq!(rig.tie(drogue, 1), Some(1.0 - TIE), "tied near the booster's end of the cord");
    let pose = pose(&rig, &result, deploy_time(&result, "Drogue") + 3.0, 1.0);
    let (upper, booster) = either_side(&rig, &pose, 1);
    let (upper, booster) = (at(upper, rig.eye(1, 1), 1.0), at(booster, rig.eye(2, 1), 1.0));
    let confluence = DVec3::from_array(pose.canopies.iter().find(|c| c.name == "Drogue").unwrap().confluence);
    assert!(((confluence - booster).length() - TIE * cord).abs() < 1e-6, "{} m from the booster", (confluence - booster).length());
    assert!(((confluence - upper).length() - (1.0 - TIE) * cord).abs() < 1e-6, "{} m from the av bay", (confluence - upper).length());
    let apart = booster.z - upper.z;
    assert!(apart > 0.35 * cord, "the booster's end hangs only {apart} m above the av bay's on a {cord} m cord");
    let points: Vec<DVec3> = pose.cords[0].points.iter().map(|p| DVec3::from_array(*p)).collect();
    assert!(points.iter().any(|p| p.distance(confluence) < 1e-9), "the cord runs through the drogue's confluence");
}

#[test]
fn inflation_runs_from_nothing_to_full() {
    let rocket = dual(true);
    let (rig, result) = (rig(&rocket), fly(&rocket));
    let main = deploy_time(&result, "Main");
    let inflation = |t: f64| pose(&rig, &result, t, 1.0).canopies.iter().find(|c| c.name == "Main").map(|c| c.inflation);
    assert_eq!(inflation(main - 0.01), None, "not out yet");
    assert!(inflation(main).unwrap() < 1e-6);
    let filling = inflation(main + 0.1).unwrap();
    assert!(filling > 0.0 && filling < 1.0, "{filling}");
    assert!((inflation(main + 4.0).unwrap() - 1.0).abs() < 1e-9);
    let drogue = pose(&rig, &result, main + 4.0, 1.0);
    assert!(drogue.canopies.iter().all(|c| (c.inflation - 1.0).abs() < 1e-9), "the drogue stays full");
}

#[test]
fn after_landing_everything_lies_on_the_ground_deflated() {
    for tethered in [true, false] {
        let rocket = dual(tethered);
        let (rig, result) = (rig(&rocket), fly(&rocket));
        let landing = landed_at(&result, Src::Main).max((0..result.branches.len()).map(|i| landed_at(&result, Src::Branch(i))).fold(0.0, f64::max));
        for scale in [1.0, 4.0] {
            for t in [landing - 0.2, landing + 0.3, landing + 5.0] {
                let pose = pose(&rig, &result, t, scale);
                let mut points: Vec<[f64; 3]> = pose.cords.iter().flat_map(|c| c.points.iter()).copied().collect();
                points.extend(pose.canopies.iter().map(|c| c.confluence));
                for b in &pose.bodies {
                    let (fore, aft) = ends(&rig, b);
                    points.extend([b.position, at(b, fore, scale).to_array(), at(b, aft, scale).to_array()]);
                }
                assert!(points.iter().all(|p| p[2] >= -1e-6), "at {t} s (scale {scale}) something is under the ground: {points:?}");
            }
            let rest = pose(&rig, &result, landing + 5.0, scale);
            assert!(rest.canopies.iter().all(|c| c.inflation == 0.0), "{:?}", rest.canopies);
            for b in &rest.bodies {
                let nose = quat(b.attitude) * DVec3::X;
                assert!(nose.z.abs() < 1e-9, "lying flat: {nose}");
                assert!(b.position[2] > 0.0 && b.position[2] <= rig.length * scale, "on the ground: {b:?}");
            }
        }
    }
}

#[test]
fn an_untethered_body_flies_its_own_branch() {
    let rocket = dual(false);
    let (rig, result) = (rig(&rocket), fly(&rocket));
    let branch = result.branches.iter().position(|b| b.kind == BranchKind::Body).expect("the nose comes down on its own");
    let main = deploy_time(&result, "Main");
    let line = timeline(&rig, &result);
    let step = &line.steps[line.step_at(main + 1.0)];
    assert!(step.groups.iter().any(|g| g.src == Src::Branch(branch)), "{:?} vs {}", step.groups, result.branches[branch].name);
    let t = main + 10.0;
    let pose = pose(&rig, &result, t, 1.0);
    let nose = pose.bodies.iter().find(|b| b.parts.0 == rig.sections[0].parts.0 as u32).unwrap();
    let there = DVec3::from_array(sample_at(&result.branches[branch].trajectory.samples, t).unwrap().position);
    let here = DVec3::from_array(sample_at(&result.trajectory.samples, t).unwrap().position);
    let cg = at(nose, rig.sections[0].cg, 1.0);
    assert!((cg - there).length() < 3.0, "the nose is by its branch: {cg} vs {there}");
    assert!((cg - there).length() < (cg - here).length());
}

/// A two-stage rocket with dual deploy around an av bay in each stage: sustainer (nose, payload bay with drogue, band, tube with main, cord and motor)
/// and booster (band, bay with booster main, tube with motor and fins).
pub(in crate::simulate) fn two_stage_dual() -> Rocket {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let tube = |r: &mut Rocket, i: usize, length: f64, name: &str| {
        let id = r.insert(i, PartKind::BodyTube { length, diameter: 0.0762 }).unwrap();
        r.set_name(id, Some(name.to_string()));
        id
    };
    let band = |r: &mut Rocket, i: usize, name: &str| {
        let id = tube(r, i, 0.025, name);
        let cp = r.attach_internal(id, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.3, bay: None }).unwrap();
        r.move_internal(cp, id, -0.1375).unwrap();
        let altimeter = InternalKind::MassComponent { mass: 0.15, length: 0.02, diameter: Some(0.03), role: bowshock_model::MassRole::Altimeter };
        r.attach_internal(id, 0.0, altimeter).unwrap();
    };
    let chute = |r: &mut Rocket, parent, offset: f64, d: f64, event: DeployEvent, name: &str| {
        let kind = InternalKind::Parachute {
            diameter: d,
            cd: 0.8,
            line_count: 6,
            line_length: d,
            line_material: MaterialId::BRAIDED_NYLON_2MM,
            packed_length: 0.15,
            packed_diameter: None,
            deploy: Deployment { event, delay: 0.0 },
        };
        let id = r.attach_internal(parent, offset, kind).unwrap();
        r.set_name(id, Some(name.to_string()));
    };
    let mount = InternalKind::InnerTube { outer_diameter: 0.032, thickness: 0.0015, length: 0.25, motor_mount: true, overhang: 0.0 };
    let fins = RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.0762, sweep: 0.06, thickness: 0.00318 };
    let payload = tube(&mut r, 1, 0.6, "Payload bay");
    band(&mut r, 2, "Sustainer band");
    let sustainer = tube(&mut r, 3, 0.8, "Sustainer tube");
    band(&mut r, 4, "Booster band");
    let bay = tube(&mut r, 5, 0.4, "Booster bay");
    let booster = tube(&mut r, 6, 0.6, "Booster tube");
    chute(&mut r, payload, 0.4, 0.4, DeployEvent::Apogee, "Drogue");
    chute(&mut r, sustainer, 0.2, 0.9, DeployEvent::Altitude(200.0), "Main");
    r.attach_internal(sustainer, 0.1, InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }).unwrap();
    chute(&mut r, bay, 0.05, 0.7, DeployEvent::Apogee, "Booster main");
    let upper = r.attach_internal(sustainer, 0.55, mount.clone()).unwrap();
    let lower = r.attach_internal(booster, 0.35, mount).unwrap();
    r.attach_radial(sustainer, 0.68, 0.0, 3, fins.clone()).unwrap();
    r.attach_radial(booster, 0.48, 0.0, 3, fins).unwrap();
    let id = r.active_config_id();
    for m in [upper, lower] {
        r.set_motor(id, m, Some(MotorRef::new("H128W", "AeroTech"))).unwrap();
    }
    r
}

#[test]
fn each_stage_comes_apart_on_its_own_trajectories() {
    let rocket = two_stage_dual();
    let (rig, result) = (rig(&rocket), fly(&rocket));
    let names: Vec<(&str, usize)> = rig.sections.iter().map(|s| (s.name.as_str(), s.stage)).collect();
    assert_eq!(names, [("Nose cone to Payload bay", 1), ("Sustainer band", 1), ("Sustainer tube", 1), ("Booster band", 0), ("Booster bay to Booster tube", 0)]);
    let stages: Vec<Option<usize>> = rig.joints.iter().map(|j| j.stage).collect();
    assert_eq!(stages, [None, None, Some(0), None], "the stage separation between the sustainer tube and the booster band");
    let tied: Vec<bool> = rig.joints.iter().map(|j| j.tethered).collect();
    assert_eq!(tied, [false, true, false, false], "only the main's joint has a cord");
    assert_eq!(rig.motor_sections, vec![4, 2]);

    let branch = |name: &str| result.branches.iter().position(|b| b.name == name).unwrap_or_else(|| panic!("no branch {name}"));
    let (booster, band, nose) = (branch("Booster"), branch("Booster band"), branch("Nose cone to Payload bay + Drogue"));
    let line = timeline(&rig, &result);
    let end = line.steps.last().unwrap();
    let srcs: Vec<(usize, usize, Src)> = end.groups.iter().map(|g| (g.first, g.last, g.src)).collect();
    assert_eq!(srcs, [(0, 0, Src::Branch(nose)), (1, 2, Src::Main), (3, 3, Src::Branch(band)), (4, 4, Src::Branch(booster))]);
    // Right after the stage separation the booster flies its branch whole, the sustainer the main track.
    let sep = result.trajectory.events.iter().find(|e| e.kind == EventKind::Separation).map(|e| e.t).unwrap();
    let after = &line.steps[line.step_at(sep + 0.01)];
    assert_eq!(after.groups.iter().map(|g| (g.first, g.last, g.src)).collect::<Vec<_>>(), [(0, 2, Src::Main), (3, 4, Src::Branch(booster))]);
    assert_eq!(rig.main_section(after), 2, "the sustainer's motor section leads once the booster is gone");

    // While they fly, every body is by its own trajectory and nearer it than any other piece's in the air: just after the
    // booster splits (sustainer whole, booster band, booster) and after the drogue lets the nose go.
    let booster_main = result.branches[booster].trajectory.events.iter().find(|e| e.kind == EventKind::Deploy("Booster main".to_string())).unwrap().t;
    for (t, count) in [(booster_main + 3.0, 3), (deploy_time(&result, "Drogue") + 5.0, 4)] {
        let pose = pose(&rig, &result, t, 1.0);
        assert_eq!(pose.bodies.len(), count, "at {t} s: {:?}", pose.bodies);
        for b in &pose.bodies {
            let src = b.branch.map_or(Src::Main, Src::Branch);
            let (fore, aft) = ends(&rig, b);
            let mid = (fore + aft) / 2.0;
            let here = at(b, mid, 1.0);
            let near = |src: Src| sample_at(trajectory(&result, src), t).map_or(f64::INFINITY, |s| (DVec3::from_array(s.position) - here).length());
            let own = near(src);
            assert!(own < 5.0, "at {t} s {b:?} is {own} m off its trajectory");
            let flying = |s: &Src| landed_at(&result, *s) > t && trajectory(&result, *s).first().is_some_and(|f| f.t <= t);
            for other in [Src::Main, Src::Branch(booster), Src::Branch(band), Src::Branch(nose)].into_iter().filter(|o| *o != src).filter(flying) {
                assert!(own < near(other), "at {t} s {b:?} is nearer {other:?} than its own trajectory");
            }
        }
        assert!(pose.cords.is_empty(), "the main's joint has not opened yet");
    }
    let late = super::pose(&rig, &result, deploy_time(&result, "Main") + 5.0, 1.0);
    assert_eq!(late.cords.len(), 1);
    assert_eq!(late.cords[0].branch, None, "on the main track");
    let (fore, aft) = either_side(&rig, &late, 1);
    assert_eq!((fore.branch, aft.branch), (None, None));
    assert!((at(fore, rig.eye(1, 1), 1.0) - at(aft, rig.eye(2, 1), 1.0)).length() <= rig.joints[1].cord + 1e-6);
}

/// An avionics bay is its switch band with the coupler mounted in it: it draws just the band (with the coupler), reaches
/// as far as the coupler's shoulders, and its cords are tied at their bulkheads; the tubes either side end at the joints.
#[test]
fn an_avionics_bay_reaches_and_is_tied_at_its_coupler_shoulders() {
    let rocket = two_stage_dual();
    let rig = rig(&rocket);
    let band = &rig.sections[1];
    assert_eq!(band.name, "Sustainer band");
    assert_eq!(band.parts, (2, 2), "the band alone (nose, payload bay, band, ...), its coupler drawn with it");
    assert!(
        band.extent.0 < band.fore - 0.1 && band.extent.1 > band.aft + 0.1,
        "the shoulders reach out of the band: {:?} vs {}..{}",
        band.extent,
        band.fore,
        band.aft
    );
    assert_eq!((rig.eye(1, 0), rig.eye(1, 1)), band.extent, "the cords tie at the coupler's bulkheads");
    let tube = &rig.sections[2];
    assert_eq!(tube.extent, (tube.fore, tube.aft), "nothing reaches out of the sustainer tube");
    assert_eq!(rig.eye(2, 1), rig.joints[1].station);
    let parts: Vec<(usize, usize)> = rig.sections.iter().map(|s| s.parts).collect();
    assert!(parts.windows(2).all(|w| w[1].0 == w[0].1 + 1) && parts[0].0 == 0 && parts[parts.len() - 1].1 + 1 == rocket.parts().len(), "{parts:?}");
}
