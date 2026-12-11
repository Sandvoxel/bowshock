//! The inspector's update step against a real app: scrubbing, limits, anchors, detach, overrides, renames, motors.

use bowshock_model::{DeployEvent, Dim, EventKind, InternalKind, Rocket, StageTrigger};

use super::build_inspector_fx::Fx;
use crate::app::Selection;
use bowshock_build::build::inspector::edit::{Field, StageOn, Trigger};
use bowshock_build::build::inspector::{part, separation, Message};
use bowshock_model::Anchor;

#[test]
fn a_scrubbed_field_is_one_undo_step_and_commits_the_final_value() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    let before = fx.rocket().dim(fin, Dim::RootChord).unwrap();
    for chord in [0.121, 0.123, 0.126, 0.13] {
        fx.send(Message::Edit(Field::Dim(Dim::RootChord), chord, true));
    }
    fx.send(Message::Edit(Field::Dim(Dim::RootChord), 0.13, false));
    assert_eq!(fx.rocket().dim(fin, Dim::RootChord), Some(0.13));
    fx.undo();
    assert_eq!(fx.rocket().dim(fin, Dim::RootChord), Some(before), "the whole scrub is one step");
    fx.redo();
    assert_eq!(fx.rocket().dim(fin, Dim::RootChord), Some(0.13));
}

#[test]
fn a_limited_value_is_kept_with_its_reason() {
    let mut fx = Fx::new();
    let tube = fx.rocket().parts()[1].id;
    fx.select(tube);
    fx.send(Message::Edit(Field::Dim(Dim::Length), 0.0001, false));
    assert_eq!(fx.rocket().dim(tube, Dim::Length), Some(0.002));
    assert_eq!(fx.state.limit, Some((tube, Dim::Length, "MINIMUM LENGTH")));
    // The next edit of something else forgets it.
    fx.send(Message::Edit(Field::Dim(Dim::Wall), 0.002, false));
    assert_eq!(fx.state.limit, None);
}

#[test]
fn the_offset_is_measured_from_the_chosen_anchor() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    let (parent_length, extent, offset) = {
        let r = fx.rocket();
        let f = r.radial(fin).unwrap();
        (r.part(f.parent).unwrap().kind.length(), f.kind.extent(), f.offset)
    };
    // A fin is offered from the bottom: flush with the end of the tube it reads 0, and 5 mm forward it reads -5.
    assert_eq!(fx.state.anchor(fx.rocket(), fin), Anchor::Bottom);
    fx.send(Message::Edit(Field::Dim(Dim::Position), -0.005, false));
    let moved = fx.rocket().radial(fin).unwrap().offset;
    assert!((moved - (parent_length - extent - 0.005)).abs() < 1e-9 && moved < offset);
    fx.send(Message::Anchor(Anchor::Top));
    fx.send(Message::Edit(Field::Dim(Dim::Position), 0.2, false));
    assert!((fx.rocket().radial(fin).unwrap().offset - 0.2).abs() < 1e-9);
}

#[test]
fn detach_and_split_all_are_single_undo_steps_and_select_the_free_fin() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    fx.send(Message::NextInstance);
    fx.send(Message::Detach);
    let free = fx.app.ctx().selection.part().unwrap();
    assert_ne!(free, fin);
    let r = fx.rocket();
    assert_eq!((r.radial(fin).unwrap().count, r.radial(free).unwrap().count), (2, 1));
    assert!(r.is_free_fin(free));
    fx.undo();
    assert_eq!(fx.rocket().radial(fin).unwrap().count, 3);
    fx.select(fin);
    fx.send(Message::SplitAll);
    assert!(fx.rocket().radials().iter().filter(|r| r.kind.is_fin()).all(|r| r.count == 1));
    fx.undo();
    assert_eq!(fx.rocket().radial(fin).unwrap().count, 3);
}

#[test]
fn overrides_start_from_the_computed_value_and_clear() {
    let mut fx = Fx::new();
    let tube = fx.rocket().parts()[1].id;
    fx.select(tube);
    let computed = fx.rocket().component_mass(tube).unwrap().mass;
    fx.send(Message::StartOverride(Field::MassOverride));
    assert_eq!(fx.rocket().part(tube).unwrap().mass_override, Some(computed));
    fx.send(Message::Edit(Field::MassOverride, 0.5, false));
    assert_eq!(fx.rocket().component_mass(tube).unwrap().mass, 0.5);
    fx.send(Message::ClearOverride(Field::MassOverride));
    assert_eq!(fx.rocket().part(tube).unwrap().mass_override, None);
    fx.send(Message::StartOverride(Field::CgOverride));
    let cg = fx.rocket().part(tube).unwrap().cg_override.unwrap();
    assert!(cg > 0.0 && cg < fx.rocket().part(tube).unwrap().kind.length());
}

#[test]
fn a_drag_override_starts_from_the_build_up_is_one_step_and_flies() {
    use bowshock_sim::from_model::{sim_input, Phase};
    let mut fx = Fx::new();
    let tube = fx.rocket().parts()[1].id;
    fx.select(tube);
    // `jet`: whether the exhaust takes drag off the base while the motor burns (`SimInput::jet_base_drag`)
    let apogee = |fx: &Fx, jet: bool| {
        let mut input = sim_input(fx.rocket(), fx.app.ctx().physics.motors(), Phase::Full, bowshock_sim::Launch::default()).unwrap();
        input.jet_base_drag = jet;
        bowshock_sim::simulate(&input).summary.apogee
    };
    let (plain, plain_no_jet) = (apogee(&fx, true), apogee(&fx, false));
    fx.send(Message::StartOverride(Field::CdOverride));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Override drag"));
    let seeded = fx.rocket().part(tube).unwrap().cd_override.unwrap();
    assert!(seeded > 0.0 && seeded < 0.4 && seeded != 0.5, "seeded from the build-up: {seeded}");
    // A constant Cd of Mach 0.3 with the motor off, against the build-up flown through the whole Mach range. Without the exhaust's base credit the two flights are the same
    // within 1 % (measured: 653.22 m the build-up, 652.84 m seeded, 0.06 %).
    assert!((apogee(&fx, false) - plain_no_jet).abs() < 0.01 * plain_no_jet, "the computed value flies as before: {plain_no_jet} -> {}", apogee(&fx, false));
    // An overridden part has no base for the exhaust to take drag off (its seeded flight is 652.84 m with the credit on or off), so against the build-up with the credit
    // (661.07 m) it is lower by 8.23 m, 1.2 % of the apogee: 7.84 m the credit, 0.38 m the constant Cd (base law of changelog entry 20; 0.8 % with the smaller subsonic base before it).
    assert_eq!(apogee(&fx, true), apogee(&fx, false), "an overridden part takes no exhaust credit");
    assert!(
        apogee(&fx, true) < plain && plain - apogee(&fx, true) < 0.02 * plain,
        "the seeded flight is the build-up's less the exhaust's base credit: {plain} -> {}",
        apogee(&fx, true)
    );
    fx.send(Message::Edit(Field::CdOverride, 0.4, false));
    assert!(apogee(&fx, true) < plain);
    fx.send(Message::ClearOverride(Field::CdOverride));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Clear drag override"));
    assert_eq!(fx.rocket().part(tube).unwrap().cd_override, None);
}

#[test]
fn deploy_conditions_and_tilt_lockout_edit_in_single_steps() {
    let mut fx = Fx::new();
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    fx.select(chute);
    fx.send(Message::Trigger(Trigger::SpeedBelow));
    assert_eq!(fx.rocket().active_deployment(chute).unwrap().event, DeployEvent::SpeedBelow(bowshock_build::build::inspector::edit::DEFAULT_DEPLOY_SPEED));
    fx.send(Message::Edit(Field::DeploySpeed, 12.0, false));
    assert_eq!(fx.rocket().active_deployment(chute).unwrap().event, DeployEvent::SpeedBelow(12.0));

    fx.send(Message::TiltLockout(2, true));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set tilt lockout"));
    assert_eq!(
        fx.rocket().active_configuration().event(2, EventKind::Ignition).tilt_lockout,
        Some(bowshock_build::build::inspector::edit::DEFAULT_TILT_LOCKOUT)
    );
    fx.send(Message::TiltLockout(2, false));
    assert_eq!(fx.rocket().active_configuration().event(2, EventKind::Ignition).tilt_lockout, None);
}

#[test]
fn auto_diameters_follow_until_typed_and_reset_from_the_inactive_auto_badge() {
    let mut fx = Fx::new();
    let ring = fx.internal(|p| matches!(p.kind, InternalKind::Bulkhead(_)));
    fx.select(ring);
    assert!(fx.rocket().resolved(ring).unwrap().outer_auto);
    fx.send(Message::Edit(Field::AutoDiameter, 0.05, false));
    assert!(!fx.rocket().resolved(ring).unwrap().outer_auto);
    fx.send(Message::ResetAuto(Field::AutoDiameter));
    assert!(fx.rocket().resolved(ring).unwrap().outer_auto);
    // The reset is one undoable edit.
    fx.undo();
    assert!(!fx.rocket().resolved(ring).unwrap().outer_auto);
}

#[test]
fn notes_and_renames_go_through_the_document() {
    let mut fx = Fx::new();
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    fx.select(chute);
    fx.send(Message::Note("Pack with the nomex".into()));
    assert_eq!(fx.rocket().note(chute), "Pack with the nomex");
    fx.send(Message::StartRename);
    fx.send(Message::RenameInput("Main chute".into()));
    fx.send(Message::RenameCommit);
    assert_eq!(fx.rocket().internal(chute).unwrap().name.as_deref(), Some("Main chute"));
    // Naming it as its kind returns it to the kind's name.
    fx.send(Message::StartRename);
    fx.send(Message::RenameInput("Parachute".into()));
    fx.send(Message::RenameCommit);
    assert_eq!(fx.rocket().internal(chute).unwrap().name, None);
    // Nothing selected: the rocket is renamed in the top bar, not here.
    fx.app.ctx_mut().selection = Selection::None;
    fx.send(Message::StartRename);
    assert!(fx.state.renaming.is_none());
}

#[test]
fn renaming_a_part_is_one_undo_step_and_survives_a_save() {
    let mut fx = Fx::new();
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    fx.select(chute);
    fx.send(Message::StartRename);
    fx.send(Message::RenameInput("Main chute".into()));
    fx.send(Message::RenameCommit);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Rename part"));
    let back = Rocket::from_bytes(&fx.rocket().to_bytes()).unwrap();
    assert_eq!(back.internal(chute).unwrap().display_name(), "Main chute");
    // Empty resets to the kind's name.
    fx.send(Message::StartRename);
    fx.send(Message::RenameInput("  ".into()));
    fx.send(Message::RenameCommit);
    assert_eq!(fx.rocket().internal(chute).unwrap().name, None);
    fx.undo();
    assert_eq!(fx.rocket().internal(chute).unwrap().name.as_deref(), Some("Main chute"));
    fx.undo();
    assert_eq!(fx.rocket().internal(chute).unwrap().name, None);
    // Escape abandons an open rename.
    fx.send(Message::StartRename);
    fx.send(Message::RenameInput("Nope".into()));
    fx.send(Message::RenameCancel);
    fx.send(Message::RenameCommit);
    assert_eq!(fx.rocket().internal(chute).unwrap().name, None);
}

#[test]
fn recovery_and_motor_controls_edit_the_active_configuration_and_the_part() {
    let mut fx = Fx::new();
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    fx.select(chute);
    fx.send(Message::Trigger(Trigger::Altitude));
    fx.send(Message::Edit(Field::DeployAltitude, 120.0, false));
    assert_eq!(fx.rocket().active_deployment(chute).unwrap().event, DeployEvent::Altitude(120.0));
    // The configuration holds it; the part keeps its own value as the default for every other configuration.
    let InternalKind::Parachute { deploy, .. } = fx.rocket().internal(chute).unwrap().kind else { unreachable!() };
    assert_ne!(deploy.event, DeployEvent::Altitude(120.0));
    let active = fx.rocket().active_config_id();
    assert_eq!(fx.rocket().active_configuration().deployment(chute).map(|d| d.event), Some(DeployEvent::Altitude(120.0)));
    let other = fx.app.ctx_mut().doc.edit("Add configuration", |r| r.add_configuration("Other"));
    assert_eq!(fx.rocket().deployment(other, chute).unwrap().event, deploy.event);
    assert_ne!(other, active);
    let mount = fx.internal(|p| p.kind.is_motor_mount());
    fx.select(mount);
    fx.send(Message::Edit(Field::EjectionDelay, 10.0, false));
    let slot_delay = |fx: &Fx| fx.rocket().active_configuration().slot(mount).unwrap().delay;
    assert_eq!(slot_delay(&fx), 10.0);
    fx.send(Message::Plug(true));
    assert!(slot_delay(&fx).is_infinite());
    fx.send(Message::Plug(false));
    assert_eq!(slot_delay(&fx), 0.0);
}

#[test]
fn the_delay_tip_is_the_flights_burnout_to_apogee_and_use_sets_the_nearest_listed_delay() {
    let mut fx = Fx::new();
    let mount = fx.internal(|p| p.kind.is_motor_mount());
    fx.select(mount);
    let motors = fx.app.ctx().physics.motors();
    let flight = bowshock_app_core::health::fly(fx.rocket(), motors).expect("the example flies");
    // The Simulate screen's number: the summary of the same default flight.
    let input = bowshock_sim::from_model::sim_input(fx.rocket(), motors, bowshock_sim::from_model::Phase::Full, bowshock_sim::Launch::default()).unwrap();
    let sim = bowshock_sim::simulate(&input).summary;
    assert_eq!(flight.optimum_delay, Some(sim.optimum_delay));
    assert!(sim.optimum_delay > 1.0, "{}", sim.optimum_delay);
    let designation = fx.rocket().active_configuration().slot(mount).unwrap().motor.as_ref().unwrap().designation.clone();
    let delays = motors.find(&designation).unwrap().delays.clone();
    assert!(!delays.is_empty());
    let nearest = delays.iter().copied().min_by(|a, b| (a - sim.optimum_delay).abs().total_cmp(&(b - sim.optimum_delay).abs())).unwrap();
    let tip = bowshock_app_core::health::delay_tip(sim.optimum_delay, 0.0, Some(&delays), &Default::default());
    assert_eq!(tip.nearest, Some(nearest));
    fx.send(Message::Edit(Field::EjectionDelay, 0.0, false));
    fx.send(Message::UseDelay(nearest));
    let slot_delay = |fx: &Fx| fx.rocket().active_configuration().slot(mount).unwrap().delay;
    assert_eq!(slot_delay(&fx), nearest);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set ejection delay"));
    fx.undo();
    assert_ne!(slot_delay(&fx), nearest, "one undo step");
}

#[test]
fn the_example_h128w_carries_thrustcurves_delays_and_the_tip_offers_8_s() {
    let fx = Fx::new();
    let motors = fx.app.ctx().physics.motors();
    let delays = &motors.find("H128W").unwrap().delays;
    assert!(delays.contains(&8.0), "{delays:?}");
    let optimum = bowshock_app_core::health::fly(fx.rocket(), motors).unwrap().optimum_delay.unwrap();
    assert_eq!(bowshock_app_core::health::delay_tip(optimum, 14.0, Some(delays), &Default::default()).nearest, Some(8.0), "optimum {optimum}");
}

#[test]
fn drilling_the_example_motor_records_the_supplied_delay_and_is_one_undoable_step() {
    let mut fx = Fx::new();
    let mount = fx.internal(|p| p.kind.is_motor_mount());
    fx.select(mount);
    let slot = |fx: &Fx| fx.rocket().active_configuration().slot(mount).unwrap().clone();
    let motors = fx.app.ctx().physics.motors();
    let motor = bowshock_sim::from_model::find_motor(motors, slot(&fx).motor.as_ref().unwrap()).unwrap();
    // The H128W is an AeroTech RMS reload: its tool makes the cuts it lists (4, 6, 8, 10 s), 10 s as supplied.
    assert_eq!(motor.shipped_delay(), Some(10.0));
    // The example's motor is supplied with 10 s and drilled to 8 s.
    assert_eq!((slot(&fx).delay, slot(&fx).shipped, slot(&fx).drilled()), (8.0, Some(10.0), Some(2.0)));
    // The flyer's motor is the 14 s one: record that, then drill 4 s off it.
    fx.send(Message::Edit(Field::ShippedDelay, 14.0, false));
    assert_eq!(slot(&fx).shipped, Some(14.0));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Edit supplied delay"));
    fx.send(Message::Drill(14.0, 10.0));
    let drilled = slot(&fx);
    assert_eq!((drilled.delay, drilled.shipped, drilled.drilled()), (10.0, Some(14.0), Some(4.0)));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Drill ejection delay"));
    // Typing the delay directly is the same as the drill when it is a step: 14 - 6 = 8.
    fx.send(Message::Edit(Field::EjectionDelay, 8.0, false));
    assert_eq!(slot(&fx).drilled(), Some(6.0));
    // The saved document keeps both.
    let back = Rocket::from_bytes(&fx.rocket().to_bytes()).unwrap();
    assert_eq!(back.active_configuration().slot(mount).map(|s| (s.delay, s.shipped)), Some((8.0, Some(14.0))));
    fx.undo();
    assert_eq!(slot(&fx).delay, 10.0, "typing is one step");
    fx.undo();
    assert_eq!(slot(&fx).delay, 8.0, "drilling is one step: delay and supplied delay together");
    assert_eq!(slot(&fx).shipped, Some(14.0));
    // Reset goes back to the database's delay without moving the firing delay.
    fx.send(Message::ResetAuto(Field::ShippedDelay));
    assert_eq!((slot(&fx).delay, slot(&fx).shipped), (8.0, None));
    fx.undo();
    assert_eq!(slot(&fx).shipped, Some(14.0));
}

#[test]
fn apply_drills_to_the_cut_nearest_the_flights_optimum() {
    let mut fx = Fx::new();
    let mount = fx.internal(|p| p.kind.is_motor_mount());
    fx.select(mount);
    let motors = fx.app.ctx().physics.motors();
    let optimum = bowshock_app_core::health::fly(fx.rocket(), motors).unwrap().optimum_delay.unwrap();
    let motor = bowshock_sim::from_model::find_motor(motors, fx.rocket().active_configuration().slot(mount).unwrap().motor.as_ref().unwrap()).unwrap();
    let tool = bowshock_build::build::inspector::drill::Tool::of(motor, Some(14.0)).unwrap();
    let suggestion = tool.suggest(optimum);
    assert!(tool.off(suggestion.fires).is_some(), "the suggestion is a stop of the tool");
    // Never more than half a second late unless the tool cannot go shorter.
    assert!(suggestion.early >= -bowshock_app_core::checks::DELAY_OK - 1e-9 || suggestion.fires == tool.shortest(), "{suggestion:?}");
    fx.send(Message::Drill(14.0, suggestion.fires));
    let slot = fx.rocket().active_configuration().slot(mount).unwrap().clone();
    assert_eq!((slot.delay, slot.drilled()), (suggestion.fires, Some(14.0 - suggestion.fires).filter(|d| *d > 0.0)));
}

#[test]
fn a_fixed_delay_motor_has_no_drilling_tool() {
    let fx = Fx::new();
    let motors = fx.app.ctx().physics.motors();
    // The catalogue's AeroTech single-use motors without ThrustCurve's adjustable flag come in fixed delays.
    let fixed = motors.motors.iter().find(|m| !m.delay_adjustable() && m.delays.len() > 1).expect("a fixed-delay motor");
    assert!(bowshock_build::build::inspector::drill::Tool::of(fixed, None).is_none());
    let adjustable = motors.motors.iter().filter(|m| m.delay_adjustable()).count();
    assert!(adjustable > 100, "the catalogue's adjustable flags came through: {adjustable}");
    assert!(motors.find("J1265T").unwrap().delay_adjustable());
}

#[test]
fn a_selected_separation_edits_the_configuration_timing() {
    let mut fx = Fx::new();
    fx.app.ctx_mut().doc.replace(separation::two_stage(), None);
    fx.app.sync();
    fx.app.ctx_mut().selection = Selection::Separation(1);
    fx.app.sync();
    assert_eq!(fx.app.ctx().selection, Selection::Separation(1));
    assert!(separation::view(fx.app.ctx(), 1).is_some() && separation::view(fx.app.ctx(), 2).is_none());
    let sep = |fx: &Fx| fx.rocket().active_configuration().event(1, EventKind::Separation);
    let ign = |fx: &Fx| fx.rocket().active_configuration().event(2, EventKind::Ignition);
    fx.send(Message::Edit(Field::StageDelay(1, EventKind::Separation), 1.0, false));
    fx.send(Message::StageOn(2, EventKind::Ignition, StageOn::Burnout));
    fx.send(Message::Edit(Field::StageDelay(2, EventKind::Ignition), 2.5, true));
    assert_eq!((sep(&fx).trigger, sep(&fx).delay), (StageTrigger::Burnout, 1.0));
    assert_eq!((ign(&fx).trigger, ign(&fx).delay), (StageTrigger::Burnout, 2.5));
    // One scrub, one undo step: back to the ignition `StageOn` made (the fixture's 1.5 s delay is kept by the switch).
    fx.undo();
    assert_eq!((ign(&fx).trigger, ign(&fx).delay), (StageTrigger::Burnout, 1.5));
    // Every trigger kind can be chosen for both events and every inspector view builds with it.
    for on in [StageOn::Launch, StageOn::Altitude, StageOn::Burnout] {
        fx.send(Message::StageOn(1, EventKind::Separation, on));
        fx.send(Message::StageOn(2, EventKind::Ignition, on));
        assert_eq!(StageOn::of(sep(&fx).trigger), on);
        assert_eq!(StageOn::of(ign(&fx).trigger), on);
        let _ = separation::view(fx.app.ctx(), 1);
        let _ = fx.state.view(fx.app.ctx());
    }
    fx.send(Message::Edit(Field::StageAltitude(1, EventKind::Separation), 80.0, false));
    assert_eq!(sep(&fx).trigger, StageTrigger::Altitude(80.0));
}

#[test]
fn every_part_has_a_first_field_and_every_view_builds() {
    let mut fx = Fx::new();
    let ids = fx.rocket().ids();
    for id in ids {
        assert!(part::first_field(fx.rocket(), id).is_some(), "part {id} has no first field");
        fx.select(id);
        // Building the element exercises every section builder (a panic here is a bug in a field).
        let _ = fx.state.view(fx.app.ctx());
    }
    assert_eq!(part::first_field(fx.rocket(), fx.rocket().parts()[0].id), Some(Field::Dim(Dim::Length)));
    assert_eq!(part::first_field(fx.rocket(), 9999), None);
    fx.app.ctx_mut().selection = Selection::None;
    let _ = fx.state.view(fx.app.ctx());
}

#[test]
fn edits_are_ignored_while_a_drag_has_the_rocket_open() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    fx.app.ctx_mut().doc.begin_drag("Drag");
    fx.send(Message::Edit(Field::Dim(Dim::RootChord), 0.2, false));
    assert_ne!(fx.rocket().dim(fin, Dim::RootChord), Some(0.2));
    fx.app.ctx_mut().doc.end_drag(false);
}
