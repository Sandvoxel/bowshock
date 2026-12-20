use super::App;
use bowshock_app_core::checks::Checks;
use bowshock_simulate::simulate::results::run_with;
use bowshock_simulate::simulate::results::{bodies_table, branch_sections};

#[test]
fn a_dropped_stage_gets_a_section_after_the_recovery_and_a_single_stage_flight_none() {
    let app = App::with_example();
    assert!(branch_sections(&run_with(0), app.ctx(), false, None, 500.0).is_empty());
    assert_eq!(branch_sections(&run_with(1), app.ctx(), false, None, 500.0).len(), 1);
    // One section per separation, after the recovery.
    assert_eq!(branch_sections(&run_with(2), app.ctx(), true, None, 500.0).len(), 2);
}

#[test]
fn the_recovery_table_has_a_row_and_a_detail_line_per_body_and_flags_hard_landings() {
    use bowshock_sim::{Branch, BranchKind, BranchSummary, FlightResult, Summary};
    let app = App::with_example();
    let mut run = run_with(0);
    let nose = Branch {
        kind: BranchKind::Body,
        name: "Nose cone".into(),
        summary: BranchSummary {
            ground_hit_velocity: 13.8,
            landing_mass: 0.07,
            flight_time: 51.0,
            landing: (16.0, 249.0),
            descent_rate: 13.8,
            ..BranchSummary::default()
        },
        ..Branch::default()
    };
    let summary = Summary {
        body: "Booster + Drogue".into(),
        canopies: vec!["Drogue".into()],
        descent_rates: vec![("Drogue".into(), 5.0)],
        ground_hit_velocity: 5.0,
        landing_mass: 0.7,
        ..Summary::default()
    };
    run.result = std::sync::Arc::new(FlightResult { summary, branches: vec![nose], ..FlightResult::default() });
    // A caption, then three elements (name, ground-hit row, and detail) for each of the two bodies.
    assert_eq!(bodies_table(&run, app.ctx(), false, None).len(), 1 + 2 * 3);
    // Slow with a canopy lands softly; fast lands hard, and heavy lands hard when LandingEnergy is enabled.
    let mut checks = Checks::default();
    assert!(!checks.lands_hard(5.0, 0.7) && checks.lands_hard(13.8, 0.07) && !checks.lands_hard(6.0, 6.0));
    checks.set_on(bowshock_app_core::checks::Id::LandingEnergy, true);
    assert!(checks.lands_hard(6.0, 6.0) && checks.lands_hard(6.2, 0.1) && !checks.lands_hard(6.0, 5.0));
}

#[test]
fn inline_check_popover_toggles_edits_and_closes_on_escape_flight_or_mode_switch() {
    use super::Message;
    use bowshock_app_core::checks::Id;
    use bowshock_app_core::Mode;
    use bowshock_simulate::simulate::{CheckSite, CheckTarget, Message as Sim, OpenCheck};
    use iced::keyboard;

    let mut app = App::with_example();
    let _ = app.update(Message::Mode(Mode::Simulate));
    let summary_rail = OpenCheck::new(CheckSite::Summary, CheckTarget::Check(Id::RailExit));
    let summary_landing = OpenCheck::new(CheckSite::Summary, CheckTarget::Check(Id::LandingSpeed));
    let body_landing = OpenCheck::new(CheckSite::Body(1), CheckTarget::Check(Id::LandingSpeed));
    let branch_landing = OpenCheck::new(CheckSite::Branch(0), CheckTarget::Check(Id::LandingSpeed));

    // Open, edit threshold, reset, toggle closed.
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(summary_rail))));
    assert_eq!(app.simulate.open_check, Some(summary_rail));
    let _ = app.update(Message::Simulate(Sim::SetCheckValue(Id::RailExit, 20.0)));
    assert!((app.ctx().settings.checks.value(Id::RailExit) - 20.0).abs() < 1e-9);
    let _ = app.update(Message::Simulate(Sim::ResetCheck(Id::RailExit)));
    assert!(app.ctx().settings.checks.is_default(Id::RailExit));
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(summary_rail))));
    assert_eq!(app.simulate.open_check, None);

    // Distinct sites for the same check stay distinct anchors and switch rather than colliding.
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(summary_landing))));
    assert_eq!(app.simulate.open_check, Some(summary_landing));
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(body_landing))));
    assert_eq!(app.simulate.open_check, Some(body_landing));
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(branch_landing))));
    assert_eq!(app.simulate.open_check, Some(branch_landing));
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(branch_landing))));
    assert_eq!(app.simulate.open_check, None);

    // Escape closes the popover.
    let field = OpenCheck::new(CheckSite::Summary, CheckTarget::FieldRadius);
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(field))));
    assert_eq!(app.simulate.open_check, Some(field));
    let esc = app.simulate.on_key(&keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::empty(), app.ctx());
    assert!(matches!(esc, Some(Sim::ToggleCheckPopover(None))));
    if let Some(m) = esc {
        let _ = app.update(Message::Simulate(m));
    }
    assert_eq!(app.simulate.open_check, None);

    // Switching flights or modes closes the popover.
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(summary_rail))));
    let _ = app.update(Message::Simulate(Sim::AddFlight));
    assert_eq!(app.simulate.open_check, None);

    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(summary_rail))));
    let _ = app.update(Message::Mode(Mode::Build));
    assert_eq!(app.simulate.open_check, None);

    // Disabling the open check closes its popover.
    let _ = app.update(Message::Mode(Mode::Simulate));
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(summary_rail))));
    let _ = app.update(Message::Simulate(Sim::SetCheckOn(Id::RailExit, false)));
    assert!(!app.ctx().settings.checks.on(Id::RailExit));
    assert_eq!(app.simulate.open_check, None);
}

#[test]
fn inline_check_popover_edits_and_resets_per_rocket_overrides_without_touching_global_settings() {
    use super::Message;
    use bowshock_app_core::checks::Id;
    use bowshock_app_core::Mode;
    use bowshock_simulate::simulate::{CheckSite, CheckTarget, Message as Sim, OpenCheck};

    let mut app = App::with_example();
    let _ = app.update(Message::Mode(Mode::Simulate));
    // Set a per-rocket override on RailExit while leaving global settings at default (15 m/s).
    app.ctx.set_check_threshold(Id::RailExit, Some(18.0));
    assert!(Id::RailExit.overridden(app.ctx().doc.rocket()));
    assert!((app.ctx().effective_checks().value(Id::RailExit) - 18.0).abs() < 1e-9);
    assert!(app.ctx().settings.checks.is_default(Id::RailExit));

    let anchor = OpenCheck::new(CheckSite::Summary, CheckTarget::Check(Id::RailExit));
    let _ = app.update(Message::Simulate(Sim::ToggleCheckPopover(Some(anchor))));

    // Editing value updates the rocket override, not global settings.
    let _ = app.update(Message::Simulate(Sim::SetCheckValue(Id::RailExit, 22.0)));
    assert!((app.ctx().effective_checks().value(Id::RailExit) - 22.0).abs() < 1e-9);
    assert_eq!(Id::RailExit.threshold_override(app.ctx().doc.rocket()), Some(22.0));
    assert!(app.ctx().settings.checks.is_default(Id::RailExit));

    // Disabling updates the rocket override stance and closes the popover, leaving global settings on.
    let _ = app.update(Message::Simulate(Sim::SetCheckOn(Id::RailExit, false)));
    assert!(!app.ctx().effective_checks().on(Id::RailExit));
    assert!(app.ctx().settings.checks.on(Id::RailExit));
    assert_eq!(app.simulate.open_check, None);

    // Resetting clears the rocket override so effective checks follow global settings again.
    let _ = app.update(Message::Simulate(Sim::ResetCheck(Id::RailExit)));
    assert!(!Id::RailExit.overridden(app.ctx().doc.rocket()));
    assert!(app.ctx().effective_checks().on(Id::RailExit));
    assert!(app.ctx().effective_checks().is_default(Id::RailExit));
}
