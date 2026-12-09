//! The inspector's update step against a real app: scrubbing, limits, anchors, detach, overrides, renames, staging timing.

use bowshock_model::{DeployEvent, Dim, EventKind, InternalKind, InternalPart, PartId, Rocket, StageTrigger};

use crate::app::{App, Message as AppMessage, Selection};
use bowshock_build::build::inspector::edit::{Field, StageOn, Trigger};
use bowshock_build::build::inspector::{part, separation, Message, State};
use bowshock_model::Anchor;

/// An app with the example loaded and an inspector state of its own (the app's is private to it).
struct Fx {
    app: App,
    state: State,
}

impl Fx {
    fn new() -> Fx {
        Fx { app: App::with_example(), state: State::new() }
    }

    fn send(&mut self, message: Message) {
        let _ = self.state.update(message, &mut self.app.build_ctx());
        self.app.sync();
    }

    fn undo(&mut self) {
        let _ = self.app.update(AppMessage::Undo);
    }

    fn redo(&mut self) {
        let _ = self.app.update(AppMessage::Redo);
    }

    fn rocket(&self) -> &Rocket {
        self.app.ctx().doc.rocket()
    }

    fn select(&mut self, id: PartId) {
        self.app.ctx_mut().selection = Selection::Part(id);
    }

    fn fins(&self) -> PartId {
        self.rocket().radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap()
    }

    fn internal(&self, f: impl Fn(&InternalPart) -> bool) -> PartId {
        self.rocket().internals().iter().find(|p| f(p)).map(|p| p.id).unwrap()
    }
}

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

/// The example with a two-copy pod standing on its first body tube, selected.
fn with_pod() -> (Fx, PartId) {
    let mut fx = Fx::new();
    let tube = fx.rocket().parts().iter().find(|p| matches!(p.kind, bowshock_model::PartKind::BodyTube { .. })).map(|p| p.id).unwrap();
    let pod = fx
        .app
        .ctx_mut()
        .doc
        .edit("Add pod", |r| {
            let kind = r.default_pod();
            r.attach_radial(tube, 0.02, 0.0, 2, kind).ok()
        })
        .unwrap();
    fx.app.sync();
    fx.select(pod);
    (fx, pod)
}

#[test]
fn a_pod_set_edits_its_count_gap_and_position_and_has_no_symmetry_actions() {
    let (mut fx, pod) = with_pod();
    assert_eq!(part::first_field(fx.rocket(), pod), Some(Field::Dim(Dim::Gap)));
    fx.send(Message::Count(3));
    assert_eq!(fx.rocket().radial(pod).unwrap().count, 3);
    fx.send(Message::Edit(Field::Dim(Dim::Gap), 0.01, false));
    assert_eq!(fx.rocket().dim(pod, Dim::Gap), Some(0.01));
    fx.send(Message::Edit(Field::Dim(Dim::Angle), 0.5, false));
    assert!((fx.rocket().radial(pod).unwrap().angle - 0.5).abs() < 1e-9);
    // Its copies cannot be detached or split: the bar has nothing to show, and the messages change nothing.
    assert!(bowshock_build::build::inspector::symmetry::bar(&fx.state, fx.app.ctx(), pod).is_none());
    let before = fx.rocket().clone();
    fx.send(Message::Detach);
    fx.send(Message::SplitAll);
    assert_eq!(fx.rocket().radials().len(), before.radials().len());
    // The parts list selects a part of the pod.
    let inside = fx.rocket().radial(pod).and_then(|r| r.kind.pod_body()).map(|b| b.parts()[1].id).unwrap();
    fx.send(Message::SelectPart(inside));
    assert_eq!(fx.app.ctx().selection, Selection::Part(inside));
    // The mass of the set is the total of its parts, every copy.
    assert!(fx.rocket().component_mass(pod).unwrap().mass > 0.0);
}

#[test]
fn the_parts_of_a_pod_label_their_station_order_and_pod() {
    let (mut fx, pod) = with_pod();
    let parts: Vec<PartId> = fx.rocket().radial(pod).and_then(|r| r.kind.pod_body()).map(|b| b.parts().iter().map(|p| p.id).collect()).unwrap();
    assert_eq!(part::order_label(fx.rocket(), parts[0]), "First in the pod");
    let nose_name = fx.rocket().part(parts[0]).unwrap().display_name();
    assert_eq!(part::order_label(fx.rocket(), parts[1]), format!("After {nose_name}"));
    // Core parts keep their own labels.
    let core = fx.rocket().parts()[0].id;
    assert_eq!(part::order_label(fx.rocket(), core), "First (nose)");
    // Every part inside the pod (and the pod) builds a view without panicking, with an anchor and an override.
    for id in fx.rocket().ids() {
        fx.select(id);
        let _ = fx.state.view(fx.app.ctx());
    }
    fx.select(parts[1]);
    fx.send(Message::StartOverride(Field::MassOverride));
    let one = fx.rocket().part(parts[1]).unwrap().mass_override.unwrap();
    let all = fx.rocket().component_mass(parts[1]).unwrap().mass;
    assert!((all - 2.0 * one).abs() < 1e-9 * all.max(1.0), "the override is per copy: {all} vs 2 x {one}");
    // Duplicating a tube of the pod puts the copy in the pod's stack.
    fx.send(Message::Duplicate);
    assert_eq!(fx.rocket().radial(pod).and_then(|r| r.kind.pod_body()).map(|b| b.parts().len()), Some(3));
}

#[test]
fn a_pod_count_change_reads_set_pod_count_and_a_fin_count_set_fin_count() {
    let (mut fx, pod) = with_pod();
    fx.send(Message::Count(3));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set pod count"));
    let fin = fx.fins();
    fx.select(fin);
    let count = fx.rocket().radial(fin).unwrap().count;
    fx.send(Message::Count(if count == 4 { 3 } else { 4 }));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set fin count"));
    assert_ne!(fin, pod);
}

#[test]
fn a_motor_mount_in_a_pod_belongs_to_the_stage_the_pod_stands_on() {
    let (mut fx, pod) = with_pod();
    let tube = fx.rocket().radial(pod).and_then(|r| r.kind.pod_body()).map(|b| b.parts()[1].id).unwrap();
    let kind = InternalKind::InnerTube { outer_diameter: 0.03, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 };
    let mount = fx.app.ctx_mut().doc.edit("Add mount", |r| r.attach_internal(tube, 0.02, kind).ok()).unwrap();
    fx.app.sync();
    let found = fx.rocket().motor_mounts().into_iter().find(|m| m.id == mount).unwrap();
    assert_eq!((found.pod, found.copies), (Some(pod), 2));
    assert!(fx.rocket().stages().iter().all(|s| !s.mounts.contains(&mount)), "a pod's mount is not a stage's");
    assert_eq!(fx.state.stage_of_mount(fx.rocket(), mount), fx.rocket().stage_of(mount).unwrap());
    // Without and with a motor the inspector builds.
    fx.select(mount);
    let _ = fx.state.view(fx.app.ctx());
    let config = fx.rocket().active_config_id();
    let motor = bowshock_model::MotorRef::new("H128W", "Aerotech");
    fx.app.ctx_mut().doc.edit("Set motor", |r| r.set_motor(config, mount, Some(motor)).ok());
    fx.app.sync();
    let _ = fx.state.view(fx.app.ctx());
    let ctx = fx.app.ctx();
    let _ = bowshock_build::build::inspector::health::motor(fx.rocket(), mount, ctx.physics.warnings());
}

#[test]
fn a_disclosure_row_stays_closed_until_it_is_opened_and_a_handle_reveals_its_field() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    assert!(!fx.state.disclosed.is_open("fillet"));
    fx.send(Message::Disclose("fillet"));
    assert!(fx.state.disclosed.is_open("fillet"));
    fx.send(Message::Disclose("fillet"));
    assert!(!fx.state.disclosed.is_open("fillet"));
    // Focusing the fillet radius opens its disclosure and the section that holds it.
    fx.send(Message::Focus(Dim::FilletRadius));
    assert!(fx.state.disclosed.is_open("fillet"));
    assert_eq!(fx.state.accordion.open("fin_set", None), Some("geometry"));
}

#[test]
fn the_accordion_keeps_one_open_section_per_part_type() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    fx.send(Message::Section(bowshock_ui::widgets::accordion::Message::Set { key: "fin_set", open: Some("mass") }));
    assert_eq!(fx.state.accordion.open("fin_set", Some("geometry")), Some("mass"));
    assert_eq!(fx.state.accordion.open("body_tube", Some("geometry")), Some("geometry"));
    let _ = fx.state.view(fx.app.ctx());
}

#[test]
fn the_fillet_shape_is_one_undo_step() {
    use bowshock_model::FilletShape;
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    assert_eq!(fx.rocket().radial(fin).unwrap().fillet_shape, FilletShape::Curved);
    fx.send(Message::FilletShape(FilletShape::Straight));
    assert_eq!(fx.rocket().radial(fin).unwrap().fillet_shape, FilletShape::Straight);
    fx.undo();
    assert_eq!(fx.rocket().radial(fin).unwrap().fillet_shape, FilletShape::Curved);
}

#[test]
fn a_fin_tab_is_toggled_reached_to_the_motor_mount_and_edited_with_undo() {
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    assert!(fx.rocket().radial(fin).unwrap().tab.is_none());
    let target = fx.rocket().fin_tab_target(fin).expect("the example's fins stand over its motor mount");
    fx.send(Message::TabOn(true));
    let tab = fx.rocket().radial(fin).unwrap().tab.expect("the toggle adds a tab");
    assert_eq!(tab, target.tab);
    // Typing a height (a field) changes only the height; the button brings it back to the mount.
    fx.send(Message::Edit(Field::TabHeight, 0.004, false));
    assert_eq!(fx.rocket().radial(fin).unwrap().tab.map(|t| (t.height, t.length, t.position)), Some((0.004, tab.length, tab.position)));
    fx.send(Message::TabToMotor);
    assert_eq!(fx.rocket().radial(fin).unwrap().tab, Some(tab));
    fx.undo();
    assert_eq!(fx.rocket().radial(fin).unwrap().tab.map(|t| t.height), Some(0.004));
    fx.send(Message::TabOn(false));
    assert!(fx.rocket().radial(fin).unwrap().tab.is_none());
}

#[test]
fn the_aft_end_of_the_last_tube_opens_and_closes_with_undo_and_a_nose_stays_closed() {
    let mut fx = Fx::new();
    let (nose, tube) = (fx.rocket().parts()[0].id, fx.rocket().parts().last().unwrap().id);
    fx.select(tube);
    assert!(!fx.rocket().part(tube).unwrap().open_aft);
    fx.send(Message::OpenAft(true));
    assert!(fx.rocket().part(tube).unwrap().open_aft);
    assert!(fx.rocket().part(tube).unwrap().aft_bore_radius().is_some());
    fx.undo();
    assert!(!fx.rocket().part(tube).unwrap().open_aft);
    fx.select(nose);
    fx.send(Message::OpenAft(true));
    assert!(!fx.rocket().part(nose).unwrap().open_aft, "a nose cone has no open end");
    // the row is drawn for a tube
    fx.select(tube);
    let _ = fx.state.view(fx.app.ctx());
}

/// The two-stage fixture with an interstage tube between the stages: three airframe joints, two of them eligible. Returns
/// the interstage and the booster tube (the parts just aft of the two joints).
fn staged_with_interstage(fx: &mut Fx) -> (PartId, PartId) {
    let mut r = separation::two_stage();
    let inter = r.insert(2, bowshock_model::PartKind::BodyTube { length: 0.2, diameter: 0.0762 }).unwrap();
    let booster = r.parts()[3].id;
    fx.app.ctx_mut().doc.replace(r, None);
    fx.app.ctx_mut().selection = Selection::Separation(1);
    fx.app.sync();
    (inter, booster)
}

#[test]
fn the_separation_select_chooses_the_joint_as_one_undo_step() {
    let mut fx = Fx::new();
    let (inter, booster) = staged_with_interstage(&mut fx);
    assert!(separation::view(fx.app.ctx(), 1).is_some());
    assert_eq!(fx.rocket().separation_choice(1), None);
    let joints: Vec<PartId> = fx.rocket().separation_joints(1).iter().map(|j| j.between.1).collect();
    assert_eq!(joints, vec![inter, booster]);
    fx.send(Message::SeparationJoint(1, Some(booster)));
    assert_eq!(fx.rocket().separation_choice(1), Some(booster));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Move separation"));
    assert!(separation::view(fx.app.ctx(), 1).is_some());
    fx.undo();
    assert_eq!(fx.rocket().separation_choice(1), None);
    fx.redo();
    assert_eq!(fx.rocket().separation_choice(1), Some(booster));
    fx.send(Message::SeparationJoint(1, None));
    assert_eq!(fx.rocket().separation_choice(1), None);
}

#[test]
fn dragging_the_separation_over_two_joints_commits_one_step_and_escape_puts_it_back() {
    use bowshock_build::viewport;
    let mut fx = Fx::new();
    let (inter, booster) = staged_with_interstage(&mut fx);
    let before = fx.rocket().clone();
    let view = |fx: &mut Fx, message| {
        let _ = fx.app.update(AppMessage::Viewport(message));
    };
    view(&mut fx, viewport::Message::SeparationTo(1, Some(booster)));
    view(&mut fx, viewport::Message::SeparationTo(1, Some(inter)));
    view(&mut fx, viewport::Message::SeparationTo(1, Some(booster)));
    assert!(fx.app.ctx().doc.dragging());
    view(&mut fx, viewport::Message::SeparationEnd(true));
    assert_eq!(fx.rocket().separation_choice(1), Some(booster));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Move separation"));
    fx.undo();
    assert_eq!(*fx.rocket(), before, "one undo step undoes the whole drag");
    // Escape: the rocket goes back and no step is recorded.
    view(&mut fx, viewport::Message::SeparationTo(1, Some(booster)));
    view(&mut fx, viewport::Message::SeparationEnd(false));
    assert_eq!(*fx.rocket(), before);
    assert!(!fx.app.ctx().doc.dragging());
}

#[test]
fn the_recovery_rows_edit_the_plan_one_undo_step_each() {
    use bowshock_model::{DeployEvent, JointChoice};
    let mut fx = Fx::new();
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    let nose = fx.rocket().parts()[0].id;
    let tube = fx.rocket().parts()[1].id;
    fx.select(chute);
    // The example: the chute opens the nose joint, tied by its cord.
    let plan = fx.rocket().recovery_plan();
    assert_eq!(plan.device(chute).unwrap().opens.unwrap().between, (nose, tube));
    assert!(plan.joints[0].tethered);
    assert!(fx.rocket().recovery_issues().is_empty());

    fx.send(Message::DeviceJoint(JointChoice::Closed));
    assert_eq!(fx.rocket().device_joint_choice(chute), JointChoice::Closed);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set opened joint"));
    fx.undo();
    assert_eq!(fx.rocket().device_joint_choice(chute), JointChoice::Auto);

    fx.send(Message::DeviceHangsFrom(Some(nose)));
    assert!(fx.rocket().recovery_plan().device(chute).unwrap().hang_chosen);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set hangs from"));
    fx.undo();
    assert!(!fx.rocket().recovery_plan().device(chute).unwrap().hang_chosen);

    // Tether and the joint's separation are the rocket's, whatever is selected.
    fx.send(Message::JointTether(tube, Some(false)));
    assert!(!fx.rocket().recovery_plan().joints[0].tethered);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set tether"));
    assert_eq!(fx.rocket().recovery_issues().len(), 1, "the loose nose is flagged");
    fx.undo();
    fx.send(Message::JointSeparation(tube, Some(DeployEvent::Apogee)));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set joint separation"));
    fx.undo();
    assert_eq!(fx.rocket().joint_separation(tube), None);
}

/// The rows' parameters for part `id` of the fixture's rocket, with `flight` (if any).
fn params<'a>(fx: &'a Fx, id: PartId, flight: Option<std::rc::Rc<bowshock_app_core::health::Flight>>) -> part::Params<'a> {
    let form = bowshock_build::build::inspector::form::Form { ctx: fx.app.ctx(), limit: None, first: None };
    part::Params { form, state: &fx.state, rocket: fx.rocket(), id, flight, link: None, copy: 0 }
}

/// Adds a charge by the parachute hint's button and returns it, the example's chute opening the nose joint.
fn add_charge(fx: &mut Fx) -> PartId {
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    fx.send(Message::AddCharge(chute));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Add ejection charge"));
    let Selection::Part(id) = fx.app.ctx().selection else { panic!("the new charge is selected") };
    id
}

#[test]
fn the_parachute_hint_shows_only_while_no_charge_fires_its_joint_and_adding_one_changes_no_recovery() {
    let mut fx = Fx::new();
    let chute = fx.internal(|p| matches!(p.kind, InternalKind::Parachute { .. }));
    let tube = fx.rocket().parts()[1].id;
    let joints = |r: &Rocket| (r.recovery_issues(), format!("{:?}", r.recovery_plan().devices), format!("{:?}", r.recovery_plan().joints));
    let before = joints(fx.rocket());
    assert_eq!(bowshock_build::build::inspector::ejection::hint(&params(&fx, chute, None), chute, tube).len(), 1);
    // The old per-joint rows are gone: the rows of a parachute are the recovery rows and nothing about pins.
    let charge = add_charge(&mut fx);
    assert!(fx.rocket().charge_setup(charge).is_some());
    assert_eq!(fx.rocket().charges_at(tube), vec![charge], "it fires the joint the chute opens");
    assert!(bowshock_build::build::inspector::ejection::hint(&params(&fx, chute, None), chute, tube).is_empty());
    // A charge is planning only: the recovery plan and its issues are the same with it.
    assert_eq!(joints(fx.rocket()), before);
    fx.undo();
    assert!(fx.rocket().charge_parts().is_empty());
    assert_eq!(bowshock_build::build::inspector::ejection::hint(&params(&fx, chute, None), chute, tube).len(), 1);
}

#[test]
fn the_charge_rows_edit_the_setup_one_undo_step_each_and_scrubs_merge() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_model::{JointFit, PinKind, PSI};
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let auto = fx.rocket().charge(id).expect("a compartment");
    assert!((auto.sized_pressure / PSI - 15.0).abs() < 1e-9);
    assert!(!auto.stored);

    fx.send(Message::Charge(id, ChargeEdit::Pins(2), false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Edit shear pins"));
    assert_eq!(fx.rocket().charge_setup(id).unwrap().pins, 2);
    fx.send(Message::Charge(id, ChargeEdit::Pin(PinKind::Nylon440), false));
    assert!((fx.rocket().charge(id).unwrap().required - (2.0 * PinKind::Nylon440.upper() + JointFit::Normal.friction())).abs() < 1e-9);

    // A scrubbed charge is one step.
    for charge in [0.002, 0.003, 0.004] {
        fx.send(Message::Charge(id, ChargeEdit::Charge(Some(charge)), true));
    }
    fx.send(Message::Charge(id, ChargeEdit::Charge(Some(0.004)), false));
    assert_eq!(fx.rocket().charge_setup(id).unwrap().charge, Some(0.004));
    fx.undo();
    assert_eq!(fx.rocket().charge_setup(id).unwrap().charge, None);
    assert_eq!(fx.rocket().charge_setup(id).unwrap().pins, 2, "only the charge went");

    // Right-click back to automatic.
    fx.send(Message::Charge(id, ChargeEdit::Charge(Some(0.005)), false));
    fx.send(Message::Charge(id, ChargeEdit::Charge(None), false));
    assert_eq!(fx.rocket().charge_setup(id).unwrap().charge, None);

    // A custom pin takes its strength.
    fx.send(Message::Charge(id, ChargeEdit::Pin(PinKind::Custom(100.0)), false));
    fx.send(Message::Charge(id, ChargeEdit::PinStrength(120.0), true));
    assert_eq!(fx.rocket().charge_setup(id).unwrap().pin, PinKind::Custom(120.0));

    // The rows build.
    assert!(bowshock_build::build::inspector::ejection::rows(&params(&fx, id, None), id).len() > 8);
}

#[test]
fn a_backup_charge_is_sized_from_its_primary_and_the_joint_is_chosen_by_the_part_aft_of_it() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_model::{backup_mass, ChargeRole, ChargeSetup};
    let mut fx = Fx::new();
    let primary = add_charge(&mut fx);
    let tube = fx.rocket().parts()[1].id;
    fx.app.ctx_mut().doc.edit("second tube", |r| r.insert(2, bowshock_model::PartKind::BodyTube { length: 0.3, diameter: 0.0762 }).unwrap());
    let sized = fx.rocket().charge(primary).unwrap().sized;
    // Alone, a backup is sized by the backup rule from the calculator's charge.
    fx.send(Message::Charge(primary, ChargeEdit::Role(ChargeRole::Backup), false));
    let alone = fx.rocket().charge(primary).unwrap();
    assert!((alone.recommended - backup_mass(sized)).abs() < 1e-12 && !alone.stored);
    fx.send(Message::Charge(primary, ChargeEdit::Role(ChargeRole::Primary), false));
    // With a primary on the joint, a backup is sized from the primary's charge as entered.
    fx.send(Message::Charge(primary, ChargeEdit::Charge(Some(0.004)), false));
    let backup = fx
        .app
        .ctx_mut()
        .doc
        .edit("backup", |r| {
            r.attach_internal(tube, 0.3, bowshock_model::InternalKind::EjectionCharge { setup: ChargeSetup { role: ChargeRole::Backup, ..Default::default() } })
        })
        .unwrap();
    assert_eq!(fx.rocket().charges_at(tube).len(), 2);
    assert!((fx.rocket().charge(backup).unwrap().recommended - backup_mass(0.004)).abs() < 1e-12);
    // The rows say the pins follow the primary: no pin rows, so fewer rows than for the primary.
    let (follow, own) = (
        bowshock_build::build::inspector::ejection::rows(&params(&fx, backup, None), backup).len(),
        bowshock_build::build::inspector::ejection::rows(&params(&fx, primary, None), primary).len(),
    );
    assert!(follow < own);

    // The joint: the ends of the tube are offered, the choice is stored by the part aft of the joint and undone as a step.
    let options = fx.rocket().charge_joint_options(primary);
    assert!(!options.is_empty() && options.iter().all(|j| j.between.0 == tube || j.between.1 == tube));
    let other = options.iter().find(|j| j.between.1 != tube).copied().expect("the tube's other end is a joint");
    fx.send(Message::Charge(primary, ChargeEdit::Joint(Some(other.between.1)), false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set charge joint"));
    assert_eq!(fx.rocket().charge_joint(primary).unwrap().between, other.between);
    fx.undo();
    assert_eq!(fx.rocket().charge_setup(primary).unwrap().joint, None);
}

#[test]
fn the_vent_rows_store_holes_on_a_tube_one_undo_step_each() {
    use bowshock_build::build::inspector::ejection::VentEdit;
    use bowshock_model::{Vent, VENT_MIN_COUNT};
    let mut fx = Fx::new();
    let tube = fx.rocket().parts()[1].id;
    fx.select(tube);
    assert!(fx.rocket().can_vent(tube) && fx.rocket().vent(tube).is_none());
    fx.send(Message::Vent(tube, VentEdit::On(true), false));
    assert_eq!(fx.rocket().vent(tube), Some(Vent::default()));
    assert_eq!(fx.rocket().vent(tube).unwrap().count, VENT_MIN_COUNT);
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set vent holes"));
    fx.send(Message::Vent(tube, VentEdit::Count(5), false));
    for d in [0.003, 0.004, 0.005] {
        fx.send(Message::Vent(tube, VentEdit::Diameter(Some(d)), true));
    }
    fx.send(Message::Vent(tube, VentEdit::Diameter(Some(0.005)), false));
    assert_eq!(fx.rocket().vent(tube), Some(Vent { count: 5, diameter: Some(0.005) }));
    fx.undo();
    assert_eq!(fx.rocket().vent(tube), Some(Vent { count: 5, diameter: None }), "the scrub is one step");
    fx.send(Message::Vent(tube, VentEdit::On(false), false));
    assert!(fx.rocket().vent(tube).is_none());
    // The rows build either way, and a part that cannot be vented has none.
    assert!(!bowshock_build::build::inspector::ejection::vent_rows(&params(&fx, tube, None), tube).is_empty());
    let nose = fx.rocket().parts()[0].id;
    assert!(bowshock_build::build::inspector::ejection::vent_rows(&params(&fx, nose, None), nose).is_empty());
}

#[test]
fn the_charge_inspector_edits_the_bays_vent_and_the_flight_load_follows() {
    use bowshock_build::build::inspector::ejection::VentEdit;
    use bowshock_model::Vent;
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let tube = fx.rocket().charge(id).unwrap().compartment.part;
    // Sealed: the trapped air adds to the load.
    let sealed = bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).expect("flies");
    let before = sealed.joints.iter().find(|j| j.aft == tube).expect("the joint opens").load;
    assert!(!fx.rocket().charge(id).unwrap().vented);
    // The suggestion from the charge's own row is the tube's stored vent, one undo step.
    let count = fx.rocket().vent_report(tube).unwrap().count;
    fx.send(Message::Vent(tube, VentEdit::Suggested(count), false));
    assert_eq!(fx.rocket().vent(tube), Some(Vent { count, diameter: None }));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Apply suggested vent holes"));
    assert!(fx.rocket().charge(id).unwrap().vented);
    let vented = bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).expect("flies");
    let after = vented.joints.iter().find(|j| j.aft == tube).unwrap().load;
    assert!(before.trapped_air > 0.0 && after.trapped_air < before.trapped_air, "{} -> {}", before.trapped_air, after.trapped_air);
    // More holes bleed more: the bay's over-pressure falls with the count.
    let bay_peak = |fx: &Fx| {
        bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).unwrap().joints.iter().find(|j| j.aft == tube).unwrap().bay.unwrap().peak
    };
    let few = bay_peak(&fx);
    fx.send(Message::Vent(tube, VentEdit::Count(12), false));
    assert!(bay_peak(&fx) <= few);
    assert!(after.peak <= before.peak);
    // The rows build with and without the holes.
    assert!(!bowshock_build::build::inspector::ejection::rows(&params(&fx, id, Some(std::rc::Rc::new(vented))), id).is_empty());
    fx.undo();
    fx.undo();
    assert!(fx.rocket().vent(tube).is_none());
}

#[test]
fn the_flight_asks_the_pins_of_each_joint_that_opens_and_the_charge_rows_say_so() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_model::PIN_SAFETY;
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let tube = fx.rocket().parts()[1].id;
    let flight = std::rc::Rc::new(bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).expect("the example flies"));
    let report = flight.joints.iter().find(|j| j.aft == tube).expect("the nose joint opens in the flight");
    assert!(report.open_at > 1.0, "it opens at the top, not on the pad: {}", report.open_at);
    assert!(report.load.peak >= 0.0 && report.load.peak.is_finite() && report.load.drag.is_finite());
    // The pins the flight asks for hold it with the safety, and the setup that has them is judged to hold.
    let e = fx.rocket().charge(id).unwrap();
    let check = e.pin_check(report.load.peak);
    assert!(check.friction_enough || check.recommended >= 2);
    assert_eq!(check.holds, e.holds >= PIN_SAFETY * report.load.peak);
    fx.send(Message::Charge(id, ChargeEdit::Pins(check.recommended), false));
    let held = fx.rocket().charge(id).unwrap();
    assert!(held.pin_check(report.load.peak).holds, "{} N holds {} N with the safety", held.holds, report.load.peak);
    // The rows show the flight's load once there is a flight.
    let with = bowshock_build::build::inspector::ejection::rows(&params(&fx, id, Some(flight)), id).len();
    let without = bowshock_build::build::inspector::ejection::rows(&params(&fx, id, None), id).len();
    assert!(with > without);
}

#[test]
fn the_fit_sets_the_friction_hold_and_the_leak_and_the_hold_is_typed_over_per_joint() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_model::{JointFit, FRICTION_LOOSE, FRICTION_NORMAL};
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let normal = fx.rocket().charge(id).unwrap();
    assert_eq!((normal.fit, normal.friction), (JointFit::Normal, FRICTION_NORMAL));
    fx.send(Message::Charge(id, ChargeEdit::Fit(JointFit::Loose), false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Set joint fit"));
    let loose = fx.rocket().charge(id).unwrap();
    assert_eq!(loose.friction, FRICTION_LOOSE);
    assert!(loose.leak_area > normal.leak_area && loose.friction < normal.friction);
    // A typed friction hold wins over the fit's and goes back with the badge.
    fx.send(Message::Charge(id, ChargeEdit::Friction(Some(90.0)), false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Edit friction hold"));
    assert!((fx.rocket().charge(id).unwrap().friction - 90.0).abs() < 1e-9);
    fx.send(Message::Charge(id, ChargeEdit::Friction(None), false));
    assert_eq!(fx.rocket().charge(id).unwrap().friction, FRICTION_LOOSE);
    // The fit changes the bay's over-pressure in the flight: a looser fit bleeds more.
    let tube = fx.rocket().charge(id).unwrap().compartment.part;
    let peak = |fx: &Fx| {
        bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).unwrap().joints.iter().find(|j| j.aft == tube).unwrap().bay.unwrap().peak
    };
    let slack = peak(&fx);
    fx.send(Message::Charge(id, ChargeEdit::Fit(JointFit::Tight), false));
    assert!(peak(&fx) > slack, "a tight fit leaks less than a loose one");
}

#[test]
fn a_low_flight_gets_the_friction_fit_recommendation_and_a_high_load_still_gets_pins() {
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let tube = fx.rocket().parts()[1].id;
    let system = fx.app.ctx().units;
    let flight = bowshock_app_core::health::fly(fx.rocket(), fx.app.ctx().physics.motors()).expect("the example flies");
    let report = flight.joints.iter().find(|j| j.aft == tube).expect("the nose joint opens in the flight");
    let e = fx.rocket().charge(id).unwrap();
    let check = e.pin_check(report.load.peak);
    assert!(check.friction_enough && check.recommended == 0, "{} N of load against {} N of friction", report.load.peak, check.friction);
    let (_, chip, note) = bowshock_build::build::inspector::ejection::pins_needed(&e, &check, system);
    assert_eq!(chip, "none");
    assert!(note.starts_with("Friction fit is enough (no shear pins)"), "{note}");
    // A load the friction cannot hold with the safety: pins, at least two.
    let high = e.pin_check(e.friction);
    assert!(!high.friction_enough && high.recommended >= 2);
    let (_, chip, note) = bowshock_build::build::inspector::ejection::pins_needed(&e, &high, system);
    assert!(chip.contains("too few") && note.contains("× 2-56"), "{chip} / {note}");
}

#[test]
fn the_test_log_adds_edits_and_deletes_shots() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let grams = fx.rocket().charge(id).unwrap().charge;
    fx.send(Message::Charge(id, ChargeEdit::AddTest, false));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Add test shot"));
    let shot = fx.rocket().charge_setup(id).unwrap().tests[0].clone();
    assert!((shot.charge - grams).abs() < 1e-12 && !shot.passed && shot.date.len() == 10);
    fx.send(Message::Charge(id, ChargeEdit::TestPassed(0, true), false));
    for note in ["l", "le", "left"] {
        fx.send(Message::Charge(id, ChargeEdit::TestNote(0, note.to_string()), false));
    }
    fx.undo();
    assert!(fx.rocket().charge_setup(id).unwrap().tests[0].passed && fx.rocket().charge_setup(id).unwrap().tests[0].note.is_empty(), "the typing is one step");
    fx.send(Message::Charge(id, ChargeEdit::DeleteTest(0), false));
    assert!(fx.rocket().charge_setup(id).unwrap().tests.is_empty());
    fx.undo();
    // The inspector keeps one line for the tests, whatever the log holds: the log itself is in the Ground tests window.
    let with = bowshock_build::build::inspector::ejection::rows(&params(&fx, id, None), id).len();
    for _ in 0..3 {
        fx.send(Message::Charge(id, ChargeEdit::AddTest, false));
    }
    assert_eq!(bowshock_build::build::inspector::ejection::rows(&params(&fx, id, None), id).len(), with, "the rows do not grow with the log");
}

#[test]
fn the_ground_tests_window_logs_a_shot_on_its_charge_and_undoes_it() {
    use bowshock_build::build::inspector::ejection::ChargeEdit;
    use bowshock_build::build::inspector::ground_tests::{self, Message as Window};
    let mut fx = Fx::new();
    let id = add_charge(&mut fx);
    let setup = fx.rocket().charge_setup(id).unwrap().clone();
    assert_eq!(ground_tests::summary(&setup, fx.app.ctx().units), "Ground tests: none logged");
    // The inspector's Open… and the menu's entry send the same message.
    let _ = fx.app.update(AppMessage::GroundTests(Window::Show));
    assert!(fx.app.ground_tests().is_open());
    // A step of the ladder logs a shot at its charge, on this charge only.
    let step = fx.rocket().charge(id).unwrap().ladder()[0];
    let _ = fx.app.update(AppMessage::GroundTests(Window::Edit(id, ChargeEdit::AddTestAt(step), false)));
    let _ = fx.app.update(AppMessage::GroundTests(Window::Edit(id, ChargeEdit::TestPassed(0, true), false)));
    let tests = &fx.rocket().charge_setup(id).unwrap().tests;
    assert_eq!(tests.len(), 1);
    assert!((tests[0].charge - step).abs() < 1e-12 && tests[0].passed);
    let line = ground_tests::summary(fx.rocket().charge_setup(id).unwrap(), fx.app.ctx().units);
    assert!(line.starts_with("Ground tests: 1 · last pass "), "{line}");
    // Other edits stay out while it is open; Undo works and Escape closes it.
    let _ = fx.app.update(AppMessage::Mode(crate::app::Mode::Simulate));
    assert_eq!(fx.app.ctx().mode, crate::app::Mode::Build, "the window takes the screen");
    fx.undo();
    assert!(!fx.rocket().charge_setup(id).unwrap().tests[0].passed);
    fx.undo();
    assert!(fx.rocket().charge_setup(id).unwrap().tests.is_empty());
    let _ = fx.app.update(AppMessage::Cancel);
    assert!(!fx.app.ground_tests().is_open());
}

#[test]
fn a_motor_mount_can_be_typed_out_of_the_back_and_up_out_of_the_front_of_its_tube() {
    let mut fx = Fx::new();
    let mount = fx.internal(|p| p.kind.is_motor_mount());
    fx.select(mount);
    let parent = fx.rocket().internal(mount).unwrap().parent;
    let (fore, aft) = fx.rocket().part_span(parent).unwrap();
    assert_eq!(fx.state.anchor(fx.rocket(), mount), Anchor::Bottom);
    let (was, was_aft) = (fx.rocket().dry_mass(), fx.rocket().part_span(mount).unwrap().1);
    // Offset +40 mm from the bottom: the mount's aft end is 40 mm behind the tube's.
    fx.send(Message::Edit(Field::Dim(Dim::Position), 0.04, false));
    assert_eq!(fx.state.limit, None);
    assert!((fx.rocket().part_span(mount).unwrap().1 - (aft + 0.04)).abs() < 1e-9);
    assert!(fx.rocket().dry_mass().cg > was.cg, "the mass moved aft with the mount");
    // A longer mount, set from the fore end, runs up through the top of the tube (its aft end stays put).
    let length = fx.rocket().dim(mount, Dim::Length).unwrap();
    fx.send(Message::Edit(Field::Dim(Dim::ForeLength), aft - fore + 0.1, false));
    assert_eq!(fx.state.limit, None);
    let (mount_fore, mount_aft) = fx.rocket().part_span(mount).unwrap();
    assert!((mount_aft - (aft + 0.04)).abs() < 1e-9 && (mount_fore - (fore - 0.06)).abs() < 1e-9 && mount_aft - mount_fore > length);
    fx.undo();
    assert!((fx.rocket().dim(mount, Dim::Length).unwrap() - length).abs() < 1e-12);
    fx.undo();
    assert!((fx.rocket().part_span(mount).unwrap().1 - was_aft).abs() < 1e-9);
}

/// The finish select offers `Custom…` (starting from the part's own roughness) and, once chosen, the part's `Custom (60 µm)`; the roughness
/// field edits it, and every step is undoable.
#[test]
fn a_custom_finish_is_chosen_edited_and_undone() {
    use bowshock_model::Finish;
    let mut fx = Fx::new();
    let fin = fx.fins();
    fx.select(fin);
    let finish_of = |fx: &Fx| fx.rocket().radial(fin).unwrap().finish;
    let preset = finish_of(&fx);
    assert!(!matches!(preset, Finish::Custom(_)));

    let options = part::finish_options(Some(preset));
    let labels: Vec<&str> = options.iter().map(|(_, l)| l.as_str()).collect();
    assert_eq!(options.len(), 6);
    assert_eq!(labels[5], "Custom…");
    assert_eq!(options[5].0.roughness(), preset.roughness(), "Custom… starts from the part's own roughness");

    // Choose it, then type 60 µm.
    fx.send(Message::Finish(options[5].0));
    assert!(matches!(finish_of(&fx), Finish::Custom(_)));
    fx.send(Message::Edit(Field::Roughness, 60e-6, false));
    assert_eq!(finish_of(&fx), Finish::Custom(60_000));
    assert_eq!(part::finish_options(Some(finish_of(&fx)))[5].1, "Custom (60 µm)");
    assert_eq!(fx.rocket().requires(), bowshock_model::FormatVersion { major: 1, minor: 1 }, "a document that uses it needs a 1.1 reader");

    // Scrubbing is one step; the undo labels say what changed.
    for um in [61e-6, 63e-6, 66e-6] {
        fx.send(Message::Edit(Field::Roughness, um, true));
    }
    fx.send(Message::Edit(Field::Roughness, 66e-6, false));
    assert_eq!(finish_of(&fx), Finish::Custom(66_000));
    assert_eq!(fx.app.ctx().doc.undo_label(), Some("Edit roughness"));
    fx.undo();
    assert_eq!(finish_of(&fx), Finish::Custom(60_000), "the scrub is one step");
    fx.undo();
    assert!(matches!(finish_of(&fx), Finish::Custom(_)));
    fx.undo();
    assert_eq!(finish_of(&fx), preset, "back to the preset");
    assert_eq!(fx.rocket().requires(), bowshock_model::FORMAT_BASE, "and a 1.0 reader opens it again");
    fx.redo();
    assert!(matches!(finish_of(&fx), Finish::Custom(_)));
}
