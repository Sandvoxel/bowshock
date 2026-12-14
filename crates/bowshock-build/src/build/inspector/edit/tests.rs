use super::*;
use bowshock_model::Anchor;
use bowshock_model::Bulkhead;
use bowshock_model::{Deployment, FinPlanform, MaterialId, NoseShape, PartKind, RadialKind};

/// Nose, one 600 mm tube with a 3-fin set at its aft end, a motor mount, a ring, a parachute and a ballast weight.
fn rocket() -> (Rocket, PartId, PartId, [PartId; 4]) {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
    let fins =
        r.attach_radial(tube, 0.48, 0.0, 3, RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.0762, sweep: 0.06, thickness: 0.00318 }).unwrap();
    let mount = r
        .attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.042, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let ring = r.attach_internal(tube, 0.3, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
    let chute = r
        .attach_internal(
            tube,
            0.05,
            InternalKind::Parachute {
                diameter: 0.9,
                cd: 0.8,
                line_count: 6,
                line_length: 0.9,
                line_material: MaterialId::BRAIDED_NYLON_2MM,
                packed_length: 0.2,
                packed_diameter: None,
                deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 },
            },
        )
        .unwrap();
    let ballast = r.attach_internal(tube, 0.02, InternalKind::MassComponent { mass: 0.1, length: 0.04, diameter: None, role: MassRole::Ballast }).unwrap();
    (r, tube, fins, [mount, ring, chute, ballast])
}

#[test]
fn dimension_fields_go_through_set_dim_and_report_the_limit() {
    let (mut r, tube, fins, _) = rocket();
    assert_eq!(apply(&mut r, fins, Field::Dim(Dim::RootChord), 0.1), Applied { done: true, limited: None });
    assert_eq!(r.dim(fins, Dim::RootChord), Some(0.1));
    let hit = apply(&mut r, tube, Field::Dim(Dim::Length), 0.0001);
    assert!(hit.done && hit.limited == Some("MINIMUM LENGTH"));
    assert_eq!(apply(&mut r, tube, Field::Dim(Dim::TipChord), 0.01), Applied::default());
    assert_eq!(apply(&mut r, tube, Field::Dim(Dim::Length), f64::NAN), Applied::default());
}

#[test]
fn typing_the_sweep_angle_drives_the_sweep_length() {
    let (mut r, _, fins, _) = rocket();
    // 38.2 degrees over a 76.2 mm span is a 60 mm sweep: the kit's example.
    let span = r.dim(fins, Dim::Span).unwrap();
    assert!(apply(&mut r, fins, Field::SweepAngle, 45f64.to_radians()).done);
    assert!((r.dim(fins, Dim::Sweep).unwrap() - span).abs() < 1e-12);
    assert!((r.dim(fins, Dim::Sweep).unwrap().atan2(span).to_degrees() - 45.0).abs() < 1e-9);
    assert_eq!(apply(&mut r, fins, Field::SweepAngle, 89f64.to_radians()).limited, Some("SWEEP ANGLE LIMIT 85°"));
}

#[test]
fn typing_the_inner_diameter_drives_the_wall() {
    let (mut r, tube, fins, _) = rocket();
    assert!(apply(&mut r, tube, Field::BoreDiameter, 0.0702).done);
    assert!((r.part(tube).unwrap().thickness - 0.003).abs() < 1e-12);
    assert!(!apply(&mut r, fins, Field::BoreDiameter, 0.05).done);
}

#[test]
fn auto_diameters_resolve_until_typed_and_come_back_on_reset() {
    let (mut r, _, _, [_, ring, chute, ballast]) = rocket();
    let bore = 0.0762 - 2.0 * 0.0016;
    assert!(r.resolved(ring).unwrap().outer_auto);
    assert!((r.resolved(ring).unwrap().outer_diameter - bore).abs() < 1e-9);
    assert!(apply(&mut r, ring, Field::AutoDiameter, 0.05).done);
    let res = r.resolved(ring).unwrap();
    assert!(!res.outer_auto && (res.outer_diameter - 0.05).abs() < 1e-12);
    assert!(set_auto_diameter(&mut r, ring, None));
    assert!(r.resolved(ring).unwrap().outer_auto);
    assert!(apply(&mut r, chute, Field::AutoDiameter, 0.05).done && !r.resolved(chute).unwrap().outer_auto);
    assert!(apply(&mut r, ballast, Field::AutoDiameter, 0.03).done);
    let nose = r.ids()[0];
    assert!(!set_auto_diameter(&mut r, nose, Some(0.03)));
    assert!(apply(&mut r, ring, Field::Dim(Dim::InnerDiameter), 0.03).done);
    assert!(reset_inner_diameter(&mut r, ring) && r.resolved(ring).unwrap().inner_auto);
}

#[test]
fn a_joint_separates_at_a_typed_altitude() {
    let (mut r, ..) = rocket();
    let nose = r.parts()[0].id;
    let next = r.parts()[1].id;
    assert!(apply(&mut r, nose, Field::SeparationAltitude, 240.0).done);
    assert_eq!(r.joint_separation(next), Some(DeployEvent::Altitude(240.0)));
    // The last airframe part has no joint aft of it: nothing to set.
    let last = r.parts().last().unwrap().id;
    assert!(!apply(&mut r, last, Field::SeparationAltitude, 240.0).done);
}

#[test]
fn recovery_fields_edit_the_parachute() {
    let (mut r, _, _, [_, _, chute, ballast]) = rocket();
    assert!(apply(&mut r, chute, Field::CanopyDiameter, 1.2).done);
    assert!(apply(&mut r, chute, Field::Cd, 99.0).done);
    assert!(apply(&mut r, chute, Field::LineCount, 8.4).done);
    assert!(apply(&mut r, chute, Field::DeployDelay, 1.5).done);
    let InternalKind::Parachute { diameter, cd, line_count, deploy, .. } = r.internal(chute).unwrap().kind else { unreachable!() };
    assert_eq!((diameter, cd, line_count), (1.2, 3.0, 8));
    // The deployment is stored with the active configuration; the part keeps its own value as the default.
    assert_eq!(deploy, Deployment { event: DeployEvent::Ejection, delay: 0.0 });
    assert_eq!(r.active_deployment(chute), Some(Deployment { event: DeployEvent::Ejection, delay: 1.5 }));
    let other = r.add_configuration("Other");
    assert_eq!(r.deployment(other, chute), Some(Deployment { event: DeployEvent::Ejection, delay: 0.0 }), "other configurations keep the default");
    let active = |r: &Rocket| r.active_deployment(chute).unwrap().event;
    assert!(set_trigger(&mut r, chute, Trigger::Altitude));
    assert_eq!(active(&r), DeployEvent::Altitude(DEFAULT_DEPLOY_ALTITUDE));
    assert!(apply(&mut r, chute, Field::DeployAltitude, 300.0).done);
    // Switching to the same trigger keeps the altitude.
    assert!(set_trigger(&mut r, chute, Trigger::Altitude));
    assert_eq!(active(&r), DeployEvent::Altitude(300.0));
    assert!(set_trigger(&mut r, chute, Trigger::Launch));
    assert_eq!(Trigger::of(active(&r)), Trigger::Launch);
    assert!(set_trigger(&mut r, chute, Trigger::Apogee));
    assert_eq!(Trigger::of(active(&r)), Trigger::Apogee);
    // The parachute's fields do nothing on other parts.
    assert!(!apply(&mut r, ballast, Field::CanopyDiameter, 1.0).done && !set_trigger(&mut r, ballast, Trigger::Apogee));
}

#[test]
fn stage_events_edit_the_active_configuration() {
    let (mut r, _, _, _) = rocket();
    let first = r.active_config_id();
    let second = r.add_configuration("Other");
    assert!(apply(&mut r, 0, Field::StageDelay(1, EventKind::Separation), 0.75).done);
    assert!(set_stage_on(&mut r, 1, EventKind::Separation, StageOn::Altitude));
    assert!(apply(&mut r, 0, Field::StageAltitude(1, EventKind::Separation), 250.0).done);
    let e = r.configuration(first).unwrap().event(1, EventKind::Separation);
    assert_eq!((e.trigger, e.delay), (StageTrigger::Altitude(250.0), 0.75));
    assert_eq!(r.configuration(second).unwrap().event(1, EventKind::Separation), StageEvent::default_of(1, EventKind::Separation));
    // Same choice again keeps the altitude; a separation cannot wait for a separation, an ignition can.
    assert!(set_stage_on(&mut r, 1, EventKind::Separation, StageOn::Altitude));
    assert_eq!(r.active_configuration().event(1, EventKind::Separation).trigger, StageTrigger::Altitude(250.0));
    assert!(!set_stage_on(&mut r, 1, EventKind::Separation, StageOn::Separation));
    assert!(set_stage_on(&mut r, 2, EventKind::Ignition, StageOn::Launch));
    assert_eq!(r.active_configuration().event(2, EventKind::Ignition).trigger, StageTrigger::TimeFromLaunch);
    assert!(apply(&mut r, 0, Field::StageDelay(2, EventKind::Ignition), -3.0).done);
    assert_eq!(r.active_configuration().event(2, EventKind::Ignition).delay, 0.0, "a negative delay is 0");
}

#[test]
fn mass_component_role_changes_the_stock_unless_the_user_chose_one() {
    let (mut r, _, _, [_, _, _, ballast]) = rocket();
    assert_eq!(r.internal(ballast).unwrap().material, MaterialId::LEAD);
    assert!(set_role(&mut r, ballast, MassRole::Altimeter));
    assert_eq!(r.internal(ballast).unwrap().material, MaterialId::ALUMINUM);
    r.set_material(ballast, MaterialId::BRASS);
    assert!(set_role(&mut r, ballast, MassRole::Ballast));
    assert_eq!(r.internal(ballast).unwrap().material, MaterialId::BRASS);
    assert!(apply(&mut r, ballast, Field::MassValue, 0.25).done);
    assert_eq!(r.component_mass(ballast).unwrap().mass, 0.25);
}

#[test]
fn overrides_set_and_clear() {
    let (mut r, tube, ..) = rocket();
    let computed = r.component_mass(tube).unwrap().mass;
    assert!(apply(&mut r, tube, Field::MassOverride, 0.2).done);
    assert_eq!(r.component_mass(tube).unwrap().mass, 0.2);
    assert!(r.set_mass_override(tube, None));
    assert_eq!(r.component_mass(tube).unwrap().mass, computed);
    assert!(apply(&mut r, tube, Field::CgOverride, 0.1).done);
    assert!(r.part(tube).unwrap().cg_override == Some(0.1));
}

#[test]
fn anchors_convert_both_ways() {
    // A 120 mm fin flush with the aft end of a 393.4 mm tube sits at 273.4: offset 0 from the bottom.
    let (offset, extent, length) = (0.2734, 0.12, 0.3934);
    assert!(Anchor::Bottom.shown(offset, extent, length).abs() < 1e-12);
    assert_eq!(Anchor::Top.shown(offset, extent, length), offset);
    for anchor in Anchor::ALL {
        let shown = anchor.shown(offset, extent, length);
        assert!((anchor.offset(shown, extent, length) - offset).abs() < 1e-12);
    }
    // Centred: 136.7 from the fore face puts the middle of the fin at the middle of the tube.
    assert!(Anchor::Middle.shown((length - extent) / 2.0, extent, length).abs() < 1e-12);
    // Positive is aft (the .ork convention): moving the part aft raises every anchor's value.
    assert!(Anchor::Bottom.shown(offset + 0.01, extent, length) > 0.0);
    assert_eq!(Anchor::Bottom.label("Booster"), "Bottom of Booster");
}

#[test]
fn count_planform_and_shape_changes() {
    let (mut r, tube, fins, _) = rocket();
    assert!(set_count(&mut r, fins, 4) && r.radial(fins).unwrap().count == 4);
    assert!(!set_count(&mut r, fins, 0));
    assert!(set_planform(&mut r, fins, FinPlanform::Elliptical));
    assert_eq!(r.radial(fins).unwrap().kind.fin_planform(), Some(FinPlanform::Elliptical));
    assert!(matches!(r.radial(fins).unwrap().kind, RadialKind::EllipticalFin { .. }));
    let nose = r.parts()[0].id;
    assert!(set_nose_shape(&mut r, nose, NoseShape::Haack(1.0 / 3.0)));
    assert_eq!(r.dim(nose, Dim::Shape), Some(1.0 / 3.0));
    assert!(!set_nose_shape(&mut r, tube, NoseShape::Conical));
}

#[test]
fn duplicates_carry_values_and_a_motor_mount_keeps_its_motor() {
    let (mut r, tube, fins, [mount, _, chute, _]) = rocket();
    r.set_name(tube, Some("Recovery bay".into()));
    r.set_material(tube, MaterialId::FIBERGLASS);
    let copy = duplicate(&mut r, tube).unwrap();
    assert_eq!(r.index_of(copy), Some(r.index_of(tube).unwrap() + 1));
    let (a, b) = (r.part(tube).unwrap(), r.part(copy).unwrap());
    assert_eq!((a.kind.clone(), a.name.clone(), a.material, a.thickness), (b.kind.clone(), b.name.clone(), b.material, b.thickness));
    let fin_copy = duplicate(&mut r, fins).unwrap();
    assert_eq!((r.radial(fin_copy).unwrap().count, r.radial(fin_copy).unwrap().kind.clone()), (3, r.radial(fins).unwrap().kind.clone()));
    let config = r.active_config_id();
    r.set_motor(config, mount, Some(bowshock_model::MotorRef::new("H128W", "Aerotech"))).unwrap();
    r.set_motor_delay(config, mount, 8.0).unwrap();
    let mount_copy = duplicate(&mut r, mount).unwrap();
    assert!(r.internal(mount_copy).unwrap().kind.is_motor_mount() && r.internal(mount).unwrap().kind.is_motor_mount());
    let slots = r.configuration(config).unwrap();
    assert_eq!(slots.slot(mount_copy).map(|s| (s.motor.clone(), s.delay)), slots.slot(mount).map(|s| (s.motor.clone(), s.delay)));
    assert!(duplicate(&mut r, chute).is_some());
    assert_eq!(duplicate(&mut r, 9999), None);
    let nose = r.parts()[0].id;
    assert_eq!(duplicate(&mut r, nose), None);
}

#[test]
fn field_keys_are_stable_and_height_is_one_field() {
    assert_eq!(Field::Dim(Dim::Span).key(), Field::Dim(Dim::Height).key());
    assert_eq!(focus_key(Dim::Span), "insp:Height");
    assert_eq!(Field::AutoDiameter.key(), focus_key(Dim::Diameter));
    assert_ne!(Field::Dim(Dim::Wall).key(), Field::Dim(Dim::Thickness).key());
    assert_eq!(Field::Dim(Dim::RootChord).undo_label(), "Edit root chord");
}

#[test]
fn a_layout_makes_a_cluster_and_its_fields_edit_it_within_limits() {
    let (mut r, _, _, [mount, ring, ..]) = rocket();
    assert_eq!(r.cluster(mount), None);
    // a layout starts a cluster of its own default count, touching; the same layout again changes nothing
    assert!(set_cluster_layout(&mut r, mount, Some(ClusterLayout::Ring)));
    assert_eq!(r.cluster(mount), Some(MotorCluster::new(ClusterLayout::Ring, 3)));
    assert!(!set_cluster_layout(&mut r, mount, Some(ClusterLayout::Ring)));
    // the count is whole and between two and the most; the pitch at least touching; the turn as typed
    assert!(apply(&mut r, mount, Field::ClusterCount, 5.4).done);
    assert!(apply(&mut r, mount, Field::ClusterSpacing, 0.2).done);
    assert!(apply(&mut r, mount, Field::ClusterRotation, 0.5).done);
    assert_eq!(r.cluster(mount), Some(MotorCluster { layout: ClusterLayout::Ring, count: 5, spacing: 1.0, rotation: 0.5 }));
    apply(&mut r, mount, Field::ClusterCount, 1.0);
    assert_eq!(r.cluster(mount).map(|c| c.count), Some(2), "a cluster is at least two: a lone tube is the Single layout");
    apply(&mut r, mount, Field::ClusterCount, 99.0);
    assert_eq!(r.cluster(mount).map(|c| c.count), Some(bowshock_model::MAX_CLUSTER));
    // changing the layout keeps the numbers; Single takes the cluster away
    assert!(set_cluster_layout(&mut r, mount, Some(ClusterLayout::Star)));
    assert_eq!(r.cluster(mount).map(|c| (c.layout, c.count)), Some((ClusterLayout::Star, bowshock_model::MAX_CLUSTER)));
    assert!(set_cluster_layout(&mut r, mount, None));
    assert_eq!(r.cluster(mount), None);
    // a lone tube has no cluster fields, and a ring is no tube
    assert!(!apply(&mut r, mount, Field::ClusterCount, 3.0).done);
    assert!(!set_cluster_layout(&mut r, ring, Some(ClusterLayout::Row)));
    // a copy of a clustered tube is clustered
    set_cluster_layout(&mut r, mount, Some(ClusterLayout::Row));
    let copy = duplicate(&mut r, mount).unwrap();
    assert_eq!(r.cluster(copy), r.cluster(mount));
    assert_eq!(Field::ClusterSpacing.undo_label(), "Edit cluster spacing");
}
