use super::*;
use crate::geometry::{NoseShape, PartKind};
use crate::internal::{InternalKind, MassRole};

fn chute(deploy: Deployment) -> InternalKind {
    InternalKind::Parachute {
        diameter: 0.6,
        cd: 0.8,
        line_count: 6,
        line_length: 0.6,
        line_material: crate::MaterialId::BRAIDED_NYLON_3MM,
        packed_length: 0.1,
        packed_diameter: None,
        deploy,
    }
}

fn cord() -> InternalKind {
    InternalKind::ShockCord { length: 2.0, packed_length: 0.05 }
}

fn at(event: DeployEvent) -> Deployment {
    Deployment { event, delay: 0.0 }
}

/// Nose, upper tube (0.5), mid tube (0.5), booster (0.5): joints nose|upper 0.3, upper|mid 0.8, mid|booster 1.3.
fn stack() -> (Rocket, [PartId; 4]) {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let mid = r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let booster = r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    (r, [nose, upper, mid, booster])
}

/// A switch band (25 mm) at `index` with an av-bay coupler running 0.1375 m into each tube beside it, and a flight computer
/// in it unless `electronics` is `None` (the role of the mass instead).
fn band(r: &mut Rocket, index: usize, electronics: Option<MassRole>) -> PartId {
    let band = r.insert(index, PartKind::BodyTube { length: 0.025, diameter: 0.0762 }).unwrap();
    let cp = r.attach_internal(band, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.3, bay: None }).unwrap();
    r.move_internal(cp, band, -0.1375).unwrap();
    if let Some(role) = electronics {
        r.attach_internal(band, 0.0, InternalKind::MassComponent { mass: 0.2, length: 0.02, diameter: Some(0.03), role }).unwrap();
    }
    band
}

fn mount() -> InternalKind {
    InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 }
}

/// Nose (0.3) | main bay (0.5: main at its fore end, cord) | switch band av bay | drogue bay (0.6: drogue at its fore end,
/// cord, motor mount): the classic dual deploy around an avionics bay.
fn av_bay_stack(electronics: Option<MassRole>) -> (Rocket, [PartId; 4], [PartId; 2]) {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let main_bay = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
    let av = band(&mut r, 2, electronics);
    let drogue_bay = r.insert(3, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
    let main = r.attach_internal(main_bay, 0.05, chute(at(DeployEvent::Altitude(200.0)))).unwrap();
    r.attach_internal(main_bay, 0.3, cord()).unwrap();
    let drogue = r.attach_internal(drogue_bay, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    r.attach_internal(drogue_bay, 0.2, cord()).unwrap();
    r.attach_internal(drogue_bay, 0.4, mount()).unwrap();
    (r, [nose, main_bay, av, drogue_bay], [main, drogue])
}

#[test]
fn an_avionics_bay_separates_on_both_sides() {
    let (mut r, [nose, main_bay, av, drogue_bay], [main, drogue]) = av_bay_stack(Some(MassRole::Altimeter));
    // The coupler runs through both joints of the band, but the band is pinned there, not glued.
    let joints = r.recovery_joints();
    assert!(joints.iter().all(|j| !j.coupled && j.eligible()), "{joints:?}");
    let plan = r.recovery_plan();
    // The main is at the fore end of its bay, yet comes out at the av bay; the drogue at the av bay too. The nose stays on.
    assert_eq!(plan.device(main).unwrap().opens.unwrap().between, (main_bay, av));
    assert_eq!(plan.device(drogue).unwrap().opens.unwrap().between, (av, drogue_bay));
    assert!(!plan.device(main).unwrap().opens_chosen);
    let parts: Vec<Vec<PartId>> = plan.sections.iter().map(|s| s.parts.clone()).collect();
    assert_eq!(parts, vec![vec![nose, main_bay], vec![av], vec![drogue_bay]]);
    assert!(plan.sections.iter().all(|s| s.stage == 1));
    // Each bay's cord ties the joint its canopy came out of.
    assert!(plan.joints.iter().all(|j| j.tethered && j.cords.len() == 1));
    assert!(r.recovery_issues().is_empty(), "{:?}", r.recovery_issues());
    assert_eq!(plan.last_state().bodies.len(), 1);
    // The user's choice still wins: the main out of the nose joint.
    assert!(r.set_device_joint(main, JointChoice::Joint(main_bay)));
    assert_eq!(r.recovery_plan().device(main).unwrap().opens.unwrap().between, (nose, main_bay));
    assert!(r.set_device_joint(main, JointChoice::Joint(av)), "choosing the default joint clears the choice");
    assert!(!r.set_device_joint(main, JointChoice::Joint(av)));
    assert_eq!(r.device_joint_choice(main), JointChoice::Auto);
}

/// The coupler of `band` (the first one mounted in it).
fn coupler_of(r: &Rocket, band: PartId) -> PartId {
    r.internals().iter().find(|p| p.parent == band && matches!(p.kind, InternalKind::Coupler { .. })).unwrap().id
}

#[test]
fn an_avionics_bay_comes_down_with_its_coupler() {
    let (r, [_, _, av, _], [_, _]) = av_bay_stack(Some(MassRole::Altimeter));
    let plan = r.recovery_plan();
    let coupler = coupler_of(&r, av);
    let bay = &plan.sections[1];
    assert!(bay.contents.contains(&coupler));
    // Its airframe is the 25 mm band at 0.8; its coupler reaches 0.1375 m into each tube, and the bay as a piece spans both
    // shoulders.
    assert!((bay.fore_station - 0.8).abs() < 1e-9 && (bay.aft_station - 0.825).abs() < 1e-9 && (bay.length - 0.025).abs() < 1e-9);
    assert!((bay.extent_fore - 0.6625).abs() < 1e-9 && (bay.extent_aft - 0.9625).abs() < 1e-9, "{} to {}", bay.extent_fore, bay.extent_aft);
    // The tubes either side hold nothing that reaches past their ends.
    for s in [&plan.sections[0], &plan.sections[2]] {
        assert!((s.extent_fore - s.fore_station).abs() < 1e-9 && (s.extent_aft - s.aft_station).abs() < 1e-9, "{}", s.name);
    }
    // The masses still add up to the rocket's.
    let total: f64 = plan.sections.iter().map(|s| s.mass.mass).sum();
    assert!((total - r.dry_mass().mass).abs() < 1e-9);
}

#[test]
fn a_coupler_without_electronics_stays_glued() {
    for electronics in [None, Some(MassRole::Payload), Some(MassRole::Generic)] {
        let (r, [nose, main_bay, ..], [main, drogue]) = av_bay_stack(electronics);
        assert!(r.recovery_joints()[1].coupled && r.recovery_joints()[2].coupled);
        let plan = r.recovery_plan();
        assert_eq!(plan.device(main).unwrap().opens.unwrap().between, (nose, main_bay), "{electronics:?}");
        // The drogue's tube is glued to the band and has nothing behind it.
        assert_eq!(plan.device(drogue).unwrap().opens, None);
        assert!(r.recovery_issues().contains(&RecoveryIssue::NoJoint { device: drogue }));
    }
    // A battery or a tracker is flight electronics as much as the flight computer.
    for role in [MassRole::Battery, MassRole::Tracker] {
        let (r, [_, main_bay, av, _], [main, _]) = av_bay_stack(Some(role));
        assert_eq!(r.recovery_plan().device(main).unwrap().opens.unwrap().between, (main_bay, av));
    }
}

#[test]
fn legacy_named_avionics_bay_coupler_separates_without_electronics() {
    let (mut r, [_, main_bay, av, drogue_bay], [main, drogue]) = av_bay_stack(None);
    let coupler = coupler_of(&r, av);
    assert!(r.set_name(coupler, Some("Avionics bay".to_string())));
    let joints = r.recovery_joints();
    assert!(!joints[1].coupled && !joints[2].coupled, "{joints:?}");
    let plan = r.recovery_plan();
    assert_eq!(plan.device(main).unwrap().opens.unwrap().between, (main_bay, av));
    assert_eq!(plan.device(drogue).unwrap().opens.unwrap().between, (av, drogue_bay));
}

/// Sustainer: nose | fore (drogue, cord) | av band | aft (main, cord, motor). Booster: av band (coupler reaching up into the
/// sustainer) | extension (main, cord, glued plain coupler) | aft (motor).
fn two_stage() -> (Rocket, [PartId; 7], [PartId; 3]) {
    let mut r = Rocket::default();
    let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let fore = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
    let band1 = band(&mut r, 2, Some(MassRole::Altimeter));
    let aft = r.insert(3, PartKind::BodyTube { length: 0.8, diameter: 0.0762 }).unwrap();
    let band2 = band(&mut r, 4, Some(MassRole::Altimeter));
    let ext = r.insert(5, PartKind::BodyTube { length: 0.4, diameter: 0.0762 }).unwrap();
    let aft2 = r.insert(6, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
    let drogue = r.attach_internal(fore, 0.4, chute(at(DeployEvent::Apogee))).unwrap();
    r.attach_internal(fore, 0.5, cord()).unwrap();
    let main = r.attach_internal(aft, 0.2, chute(at(DeployEvent::Altitude(300.0)))).unwrap();
    r.attach_internal(aft, 0.1, cord()).unwrap();
    r.attach_internal(aft, 0.6, mount()).unwrap();
    let booster_main = r.attach_internal(ext, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    r.attach_internal(ext, 0.2, cord()).unwrap();
    let glued = r.attach_internal(ext, 0.3, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
    r.move_internal(glued, ext, 0.3).unwrap();
    r.attach_internal(aft2, 0.4, mount()).unwrap();
    (r, [nose, fore, band1, aft, band2, ext, aft2], [drogue, main, booster_main])
}

/// A booster whose chute sits at the fore end of its tube with nothing closing it comes out where the sustainer's motor was once
/// the stages part; a solid bulkhead ahead of it shuts that way, a centering ring does not.
#[test]
fn a_booster_chute_comes_out_of_the_open_front_left_by_staging() {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.24, diameter: 0.0574, tip_radius: 0.0 }).unwrap();
    let sus = r.insert(1, PartKind::BodyTube { length: 0.86, diameter: 0.0574 }).unwrap();
    let boost = r.insert(2, PartKind::BodyTube { length: 0.635, diameter: 0.0574 }).unwrap();
    r.attach_internal(sus, 0.15, chute(at(DeployEvent::Ejection))).unwrap();
    r.attach_internal(sus, 0.28, cord()).unwrap();
    r.attach_internal(sus, 0.48, mount()).unwrap();
    let interstage = r.attach_internal(boost, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.146, bay: None }).unwrap();
    r.move_internal(interstage, boost, -0.05).unwrap();
    let booster_chute = r.attach_internal(boost, 0.05, chute(at(DeployEvent::Ejection))).unwrap();
    r.attach_internal(boost, 0.127, cord()).unwrap();
    r.attach_internal(boost, 0.254, mount()).unwrap();
    assert_eq!(r.stages()[0].separation.unwrap().joint_between, (sus, boost));

    let plan = r.recovery_plan();
    assert_eq!(plan.device(booster_chute).unwrap().opens.map(|j| j.between), Some((sus, boost)));
    assert!(r.recovery_issues().is_empty(), "{:?}", r.recovery_issues());
    assert!(plan.joints.iter().all(|j| !j.joint.stage_separation), "staging opens it: no recovery cut, no cord ties the stages");
    assert!(plan.states.iter().all(|s| s.bodies.len() >= 2), "the stages never come down tied together");

    // A ring keeps the way open; a solid bulkhead between the chute and the open end closes it.
    let ring = r.attach_internal(boost, 0.02, disc(Some(0.03))).unwrap();
    assert_eq!(r.recovery_plan().device(booster_chute).unwrap().opens.map(|j| j.between), Some((sus, boost)));
    r.remove_internal(ring);
    r.attach_internal(boost, 0.02, disc(None)).unwrap();
    assert!(r.recovery_plan().device(booster_chute).unwrap().opens.is_none());
    assert_eq!(r.recovery_issues(), vec![RecoveryIssue::NoJoint { device: booster_chute }]);
}

/// A 6 mm disc: a centering ring with a hole of `hole` metres, else solid.
fn disc(hole: Option<f64>) -> InternalKind {
    let h = hole.map_or(crate::bulkhead::Hole::Solid, crate::bulkhead::Hole::Custom);
    InternalKind::Bulkhead(crate::bulkhead::Bulkhead::new(0.006).with_hole(h))
}

#[test]
fn every_stage_has_its_own_plan() {
    let (mut r, [nose, fore, band1, aft, band2, ext, aft2], [drogue, main, booster_main]) = two_stage();
    assert_eq!(r.stages()[0].separation.unwrap().joint_between, (aft, band2));
    let joints = r.recovery_joints();
    let sep = joints.iter().find(|j| j.between == (aft, band2)).unwrap();
    assert!(sep.stage_separation && !sep.eligible(), "the stage separation is no recovery joint");
    assert!(joints.iter().find(|j| j.between == (ext, aft2)).unwrap().coupled, "a plain coupler stays glued");

    let plan = r.recovery_plan();
    let sections: Vec<(usize, Vec<PartId>)> = plan.sections.iter().map(|s| (s.stage, s.parts.clone())).collect();
    assert_eq!(sections, vec![(2, vec![nose, fore]), (2, vec![band1]), (2, vec![aft]), (1, vec![band2]), (1, vec![ext, aft2])]);
    let opens = |d: PartId| plan.device(d).unwrap().opens.unwrap().between;
    assert_eq!((opens(drogue), opens(main), opens(booster_main)), ((fore, band1), (band1, aft), (band2, ext)));
    // Each cord ties the joint at the av-bay end of its own tube.
    let cords: Vec<usize> = plan.joints.iter().map(|j| j.cords.len()).collect();
    assert_eq!(cords, vec![1, 1, 1]);
    for (j, tube) in plan.joints.iter().zip([fore, aft, ext]) {
        assert_eq!(r.internal(j.cords[0]).unwrap().parent, tube);
        assert!(j.tethered);
        assert_eq!(j.aft_section, j.fore_section + 1);
        assert_eq!(plan.sections[j.fore_section].stage, plan.sections[j.aft_section].stage);
    }
    assert_eq!((plan.joints[2].fore_section, plan.joints[2].aft_section), (3, 4), "the booster's joint skips the stage cut");
    // The booster's av-bay coupler reaches up into the sustainer's aft tube and leaves with the booster.
    assert!((plan.sections[3].extent_fore - (plan.sections[3].fore_station - 0.1375)).abs() < 1e-9);
    assert!((plan.sections[2].extent_aft - plan.sections[2].aft_station).abs() < 1e-9, "the sustainer's aft tube is empty there");
    assert!(r.recovery_issues().is_empty(), "{:?}", r.recovery_issues());
    // One body per stage before anything deploys, and after everything.
    assert_eq!(plan.states[0].bodies.len(), 2);
    assert_eq!(plan.last_state().bodies.iter().map(|b| b.sections.clone()).collect::<Vec<_>>(), vec![vec![0, 1, 2], vec![3, 4]]);
    let total: f64 = plan.sections.iter().map(|s| s.mass.mass).sum();
    assert!((total - r.dry_mass().mass).abs() < 1e-9);
    // Nothing can be put on the stage separation.
    assert!(!r.set_joint_separation(band2, Some(DeployEvent::Apogee)));
    assert!(!r.set_device_joint(main, JointChoice::Joint(band2)));

    // A booster with no canopy of its own comes down whole, tumbling: no issue. The sustainer's av bay cut loose from both
    // bays comes down on its own.
    r.remove_internal(booster_main);
    assert!(r.recovery_issues().is_empty(), "{:?}", r.recovery_issues());
    assert!(r.set_joint_tethered(band1, Some(false)) && r.set_joint_tethered(aft, Some(false)));
    assert_eq!(r.recovery_issues(), vec![RecoveryIssue::FreeFall { part: band1 }]);
}

#[test]
fn single_deploy_separates_the_nose_at_apogee() {
    let (mut r, [nose, upper, ..]) = stack();
    let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    r.attach_internal(upper, 0.2, cord()).unwrap();
    let plan = r.recovery_plan();
    assert_eq!(plan.sections.len(), 2);
    assert_eq!(plan.sections[0].parts, vec![nose]);
    let d = plan.device(c).unwrap();
    assert_eq!(d.opens.unwrap().between.0, nose, "the fore end of the tube");
    assert!(!d.opens_chosen && d.hangs_from == 1);
    assert!(plan.joints[0].tethered && plan.joints[0].cords.len() == 1);
    assert_eq!(plan.states.len(), 2);
    assert!(plan.sections.iter().all(|s| s.extent_fore == s.fore_station && s.extent_aft == s.aft_station), "nothing sticks out");
    assert!(plan.sections.iter().all(|s| s.contents.iter().all(|&id| r.internal(id).is_some_and(|p| s.parts.contains(&p.parent)))));
    assert_eq!(plan.states[0].bodies.len(), 1);
    let after = &plan.states[1];
    assert_eq!(after.bodies.len(), 1, "tethered: one body");
    assert_eq!(after.bodies[0].devices, vec![c]);
    assert!(r.recovery_issues().is_empty());
    assert!(plan.sections[0].profile_area > 0.0 && plan.sections[1].length > 1.0);
    let total: f64 = plan.sections.iter().map(|s| s.mass.mass).sum();
    assert!((total - r.dry_mass().mass).abs() < 1e-9);
}

#[test]
fn a_section_tumbles_on_its_profile_and_its_fins() {
    let (mut r, [nose, upper, ..]) = stack();
    r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    // Three fins on the upper tube: planform (root + tip) / 2 x span each.
    r.attach_radial(upper, 0.3, 0.0, 3, crate::RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.08, sweep: 0.06, thickness: 0.003 }).unwrap();
    let plan = r.recovery_plan();
    let (nose_s, tube) = (&plan.sections[0], &plan.sections[1]);
    assert_eq!(nose_s.parts, vec![nose]);
    assert_eq!(nose_s.fin_area, 0.0);
    let fin = 3.0 * 0.5 * (0.12 + 0.05) * 0.08;
    assert!((tube.fin_area - fin).abs() < 1e-12, "{} vs {fin}", tube.fin_area);
    // The tube's profile is its diameter times its length (three tubes of 0.5 m and 76.2 mm here).
    let profile = 0.0762 * 1.5;
    assert!((tube.profile_area - profile).abs() < 1e-9, "{}", tube.profile_area);
    assert!((tube.tumble_cda() - (0.56 * profile + 1.42 * fin)).abs() < 1e-9);
    assert!(nose_s.tumble_cda() > 0.0 && nose_s.tumble_cda() < tube.tumble_cda());
    assert!((tube.frontal_area() - std::f64::consts::FRAC_PI_4 * 0.0762 * 0.0762).abs() < 1e-12);
}

#[test]
fn untethered_pieces_part_and_the_loose_one_is_flagged() {
    let (mut r, [nose, upper, ..]) = stack();
    let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    let plan = r.recovery_plan();
    assert!(!plan.joints[0].tethered);
    assert_eq!(plan.last_state().bodies.len(), 2);
    assert_eq!(r.recovery_issues(), vec![RecoveryIssue::FreeFall { part: nose }]);
    assert!(r.set_joint_tethered(upper, Some(true)));
    assert!(r.recovery_issues().is_empty());
    assert_eq!(r.recovery_plan().last_state().bodies.len(), 1);
    assert!(r.set_joint_tethered(upper, None));
    assert!(!r.set_joint_tethered(upper, None));
    assert!(r.recovery_plan().device(c).is_some());
}

#[test]
fn dual_deploy_runs_through_the_events_in_order() {
    let (mut r, [nose, upper, mid, booster]) = stack();
    // Drogue in the mid tube's aft end (opens upper|mid? no: nearest end is the aft joint mid|booster).
    let drogue = r.attach_internal(mid, 0.4, chute(at(DeployEvent::Apogee))).unwrap();
    let main = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Altitude(200.0)))).unwrap();
    r.attach_internal(mid, 0.05, cord()).unwrap();
    r.attach_internal(booster, 0.2, cord()).unwrap();
    r.attach_internal(upper, 0.3, cord()).unwrap();
    let plan = r.recovery_plan();
    assert_eq!(plan.device(drogue).unwrap().opens.unwrap().between, (mid, booster));
    assert_eq!(plan.device(main).unwrap().opens.unwrap().between, (nose, upper));
    assert_eq!(plan.sections.len(), 3);
    assert_eq!(plan.states.len(), 3);
    let apogee = &plan.states[1];
    assert_eq!(apogee.trigger, Some(at(DeployEvent::Apogee)));
    assert_eq!(apogee.deployed, vec![drogue]);
    // The cords: the nose joint is tied by the upper tube's cord; mid|booster by the mid and booster cords.
    assert!(plan.joints.iter().all(|j| j.tethered));
    assert_eq!(plan.states[1].bodies.len(), 1, "everything tethered at apogee");
    let last = plan.last_state();
    assert_eq!(last.bodies.len(), 1);
    assert_eq!(last.bodies[0].devices, vec![drogue, main], "one body, two canopies");

    // Untether the nose: it falls on its own main... the main hangs from the upper section, so the nose is loose.
    assert!(r.set_joint_tethered(upper, Some(false)));
    let plan = r.recovery_plan();
    let last = plan.last_state();
    assert_eq!(last.bodies.len(), 2);
    assert_eq!(last.bodies[0].sections, vec![0]);
    assert!(last.bodies[0].devices.is_empty());
    assert_eq!(last.bodies[1].devices, vec![drogue, main]);
    // Hang the main from the nose instead: the nose has its own main.
    assert!(r.set_device_hangs_from(main, Some(nose)));
    assert!(!r.set_device_hangs_from(main, Some(nose)));
    let plan = r.recovery_plan();
    assert_eq!(plan.last_state().bodies[0].devices, vec![main]);
    assert_eq!(plan.last_state().bodies[1].devices, vec![drogue]);
    assert!(plan.device(main).unwrap().hang_chosen);
    assert!(r.set_device_hangs_from(main, None));
}

#[test]
fn coupled_joints_hold_closed_unless_chosen() {
    let (mut r, [nose, upper, ..]) = stack();
    let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    // A coupler through the nose joint (shoulder-style coupler in the upper tube's fore end).
    let cp = r.attach_internal(upper, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
    r.move_internal(cp, upper, -0.05).unwrap();
    assert!(r.recovery_joints()[0].coupled);
    let plan = r.recovery_plan();
    // The fore joint is coupled: the default goes to the aft end.
    assert_eq!(plan.device(c).unwrap().opens.unwrap().between.0, upper);
    // The user can still choose it.
    assert!(r.set_device_joint(c, JointChoice::Joint(upper)));
    assert_eq!(r.recovery_plan().device(c).unwrap().opens.unwrap().between, (nose, upper));
    assert!(r.recovery_plan().device(c).unwrap().opens_chosen);
}

#[test]
fn both_ends_coupled_opens_nothing_and_is_an_issue() {
    let (mut r, [_, upper, mid, _]) = stack();
    let c = r.attach_internal(upper, 0.2, chute(at(DeployEvent::Apogee))).unwrap();
    for (tube, off) in [(upper, -0.05), (mid, -0.05)] {
        let cp = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
        r.move_internal(cp, tube, off).unwrap();
    }
    assert_eq!(r.recovery_plan().device(c).unwrap().opens, None);
    assert_eq!(r.recovery_issues(), vec![RecoveryIssue::NoJoint { device: c }]);
    // "None" is a choice, not an error.
    assert!(r.set_device_joint(c, JointChoice::Closed));
    assert!(r.recovery_issues().is_empty());
    assert_eq!(r.device_joint_choice(c), JointChoice::Closed);
    assert!(r.set_device_joint(c, JointChoice::Auto));
    assert_eq!(r.device_joint_choice(c), JointChoice::Auto);
}

#[test]
fn a_separation_with_no_canopy_is_a_drogueless_apogee() {
    let (mut r, [nose, upper, mid, booster]) = stack();
    let main = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Altitude(150.0)))).unwrap();
    r.attach_internal(mid, 0.1, cord()).unwrap();
    r.attach_internal(upper, 0.3, cord()).unwrap();
    assert!(r.set_joint_separation(mid, Some(DeployEvent::Apogee)), "the upper|mid joint separates at apogee");
    assert!(!r.set_joint_separation(mid, Some(DeployEvent::Apogee)));
    assert!(!r.set_joint_separation(nose, Some(DeployEvent::Apogee)), "no joint fore of the nose");
    let plan = r.recovery_plan();
    assert_eq!(plan.sections.len(), 3);
    assert_eq!(plan.states.len(), 3);
    assert_eq!(plan.states[1].trigger, Some(at(DeployEvent::Apogee)));
    assert!(plan.states[1].deployed.is_empty());
    assert_eq!(plan.states[1].opened.len(), 1);
    let sep = plan.joint_by_aft(mid).unwrap();
    assert_eq!(sep.separation, Some(DeployEvent::Apogee));
    assert!(sep.opened_by.is_empty());
    assert_eq!(plan.states[2].deployed, vec![main]);
    let _ = booster;
    // Upper|mid has a cord (mid's, nearest the nose-side joint? mid has joints upper|mid only): tethered.
    assert!(sep.tethered);
    assert_eq!(plan.states[1].bodies.len(), 1, "drogueless and tied: one tumbling body");
    assert_eq!(r.joint_separation(mid), Some(DeployEvent::Apogee));
    assert!(r.set_joint_separation(mid, None));
    assert_eq!(r.recovery_plan().sections.len(), 2);
}

#[test]
fn events_sort_by_kind_then_by_delay_and_ties_keep_part_order() {
    let (mut r, [_, upper, mid, booster]) = stack();
    let a = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Altitude(100.0)))).unwrap();
    let b = r.attach_internal(mid, 0.05, chute(at(DeployEvent::Altitude(300.0)))).unwrap();
    let c = r.attach_internal(booster, 0.05, chute(at(DeployEvent::Ejection))).unwrap();
    let d = r.attach_internal(booster, 0.3, chute(Deployment { event: DeployEvent::Ejection, delay: 0.0 })).unwrap();
    let plan = r.recovery_plan();
    let order: Vec<Vec<PartId>> = plan.states.iter().skip(1).map(|s| s.deployed.clone()).collect();
    assert_eq!(order, vec![vec![c, d], vec![b], vec![a]]);
}

#[test]
fn choices_save_load_and_old_documents_are_unchanged() {
    let (mut r, [_, upper, mid, _]) = stack();
    let plain = r.clone();
    assert!(!crate::format::cbor_text(&plain).contains("hangs_from"));
    assert_eq!(Rocket::from_bytes(&plain.to_bytes()).unwrap().to_bytes(), plain.to_bytes());
    let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    assert!(r.set_device_joint(c, JointChoice::Joint(mid)));
    assert!(r.set_device_hangs_from(c, Some(mid)));
    assert!(r.set_joint_tethered(mid, Some(true)));
    assert!(r.set_joint_separation(upper, Some(DeployEvent::Ejection)));
    let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
    assert_eq!(back, r);
    assert_eq!(back.recovery_plan(), r.recovery_plan());
    assert_eq!(back.device_joint_choice(c), JointChoice::Joint(mid));
}

#[test]
fn choices_for_removed_parts_go_and_stale_ones_are_ignored() {
    let (mut r, [_, upper, mid, _]) = stack();
    let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    assert!(r.set_device_joint(c, JointChoice::Joint(mid)));
    assert!(r.set_joint_separation(upper, Some(DeployEvent::Apogee)));
    let kept = r.clone();
    r.remove(mid);
    assert_eq!(r.device_joint_choice(c), JointChoice::Auto, "ignored: the joint is gone");
    assert!(!r.recovery.opens.contains_key(&c) || r.recovery.opens[&c] != Some(mid));
    r.remove_internal(c);
    assert!(r.recovery.opens.is_empty() && r.recovery.hangs_from.is_empty());
    assert!(r.recovery.separations.contains_key(&upper));
    assert!(!kept.recovery.is_empty());
    // Not a device, not a joint.
    let (mut r, [nose, upper, ..]) = stack();
    assert!(!r.set_device_joint(upper, JointChoice::Closed));
    let c = r.attach_internal(upper, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    assert!(!r.set_device_joint(c, JointChoice::Joint(nose)), "nothing fore of the nose");
    assert!(!r.set_device_joint(c, JointChoice::Joint(999)));
    assert!(!r.set_device_hangs_from(c, Some(999)));
}

#[test]
fn a_device_in_the_nose_opens_the_nose_joint_and_a_buried_one_is_flagged() {
    let (mut r, [nose, upper, mid, booster]) = stack();
    let c = r.attach_internal(nose, 0.05, chute(at(DeployEvent::Apogee))).unwrap();
    assert_eq!(r.recovery_plan().device(c).unwrap().opens.unwrap().between, (nose, upper));
    // The booster joint, with the nose in the same section: the chute can come out of the aft end.
    assert!(r.set_device_joint(c, JointChoice::Joint(booster)));
    assert!(r.recovery_issues().iter().all(|i| !matches!(i, RecoveryIssue::NotAtJoint { .. })));
    // Cut the airframe either side of the upper tube and put a chute in it that opens the booster joint: it is buried.
    let d = r.attach_internal(upper, 0.1, chute(at(DeployEvent::Apogee))).unwrap();
    assert!(r.set_device_joint(d, JointChoice::Joint(booster)));
    assert!(r.set_joint_separation(upper, Some(DeployEvent::Apogee)));
    assert!(r.set_joint_separation(mid, Some(DeployEvent::Apogee)));
    assert!(r.recovery_issues().iter().any(|i| matches!(i, RecoveryIssue::NotAtJoint { device, .. } if *device == d)));
}

#[test]
fn a_motor_mount_reaching_out_of_its_tube_still_comes_down_with_it() {
    let (mut r, [_, _, av, drogue_bay], _) = av_bay_stack(Some(MassRole::Altimeter));
    let mount_id = r.internals_of(drogue_bay).find(|p| p.kind.is_motor_mount()).unwrap().id;
    let tube = r.part_span(drogue_bay).unwrap();
    // Run up 0.1 m out of the front of the drogue bay, into the av bay beside it, then 40 mm out of the back instead.
    r.move_internal(mount_id, drogue_bay, -0.1).unwrap();
    let plan = r.recovery_plan();
    let section = plan.section_of(drogue_bay).unwrap();
    assert_ne!(Some(section), plan.section_of(av));
    assert!((plan.sections[section].extent_fore - (tube.0 - 0.1)).abs() < 1e-9);
    r.move_internal(mount_id, drogue_bay, 0.6 - 0.2 + 0.04).unwrap();
    let plan = r.recovery_plan();
    assert!((plan.sections[section].extent_aft - (tube.1 + 0.04)).abs() < 1e-9);
}
