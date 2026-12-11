//! The CFD drag source and its stored table.

use super::simulate_support::{fly, state_for};
use super::App;
use bowshock_app_core::flight::Spec;
use bowshock_simulate::simulate::{Edit, Message};

#[cfg(feature = "cfd")]
/// A CFD table of the example rocket's whole stack with the given geometry hash.
fn cfd_table(geometry: u64) -> bowshock_model::CfdTable {
    use bowshock_model::{CfdGrid, CfdPoint, CfdQuality, CfdTable};
    let p = |mach: f64| CfdPoint {
        mach,
        cd: 0.5,
        friction: 0.1,
        pressure: 0.1,
        base: 0.1,
        fins: 0.1,
        other: 0.1,
        interference: 0.0,
        quality: CfdQuality::Converged,
        restart: None,
    };
    CfdTable {
        key: geometry ^ 7,
        geometry,
        stage: 1,
        solved_at: 0,
        solve_seconds: 1.0,
        bands: false,
        backend: "test".into(),
        fallback: None,
        altitude: 0.0,
        notes: Vec::new(),
        points: vec![p(0.3), p(1.0), p(2.0)],
        grid: CfdGrid::Coarse,
        lift: None,
        boattail: false,
        power_on: None,
    }
}

#[cfg(feature = "cfd")]
fn current_geometry(app: &App) -> u64 {
    let rocket = app.ctx().doc.rocket();
    let v = bowshock_sim::from_model::vehicle(rocket, app.ctx().physics.motors(), bowshock_sim::from_model::Phase::Full).unwrap();
    bowshock_app_core::cfd_plan::plan(rocket, &v, app.ctx().units).unwrap().geometry
}

#[cfg(feature = "cfd")]
/// The jet the motor of the example's whole stack gives now (what a table's power-on part must have been solved with to be flown).
fn current_jet(app: &App) -> bowshock_model::CfdJet {
    let rocket = app.ctx().doc.rocket();
    let v = bowshock_sim::from_model::vehicle(rocket, app.ctx().physics.motors(), bowshock_sim::from_model::Phase::Full).unwrap();
    bowshock_app_core::cfd_plan::plan(rocket, &v, app.ctx().units).unwrap().jet().expect("the example has a motor")
}

#[cfg(feature = "cfd")]
#[test]
fn the_cfd_drag_source_attaches_a_matching_table_and_says_why_it_cannot() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let _ = state.update(Message::Edit(Edit::Drag(bowshock_model::DragSource::CfdTable)), app.ctx_mut());
    let spec = state.selected_flight().spec.clone();

    let (input, _) = bowshock_app_core::flight::prepare(app.ctx(), &spec).unwrap();
    assert!(input.drag_tables.iter().all(Option::is_none));
    assert!(bowshock_app_core::flight::drag_note(app.ctx(), &spec).unwrap().contains("No CFD table"));

    let geometry = current_geometry(&app);
    assert!(app.ctx_mut().doc.store_cfd_table(cfd_table(geometry ^ 1)));
    let (input, _) = bowshock_app_core::flight::prepare(app.ctx(), &spec).unwrap();
    assert!(input.drag_tables.iter().all(Option::is_none), "another geometry is not used");
    assert!(bowshock_app_core::flight::drag_note(app.ctx(), &spec).unwrap().contains("stale"));

    assert!(app.ctx_mut().doc.store_cfd_table(cfd_table(geometry)));
    let (input, _) = bowshock_app_core::flight::prepare(app.ctx(), &spec).unwrap();
    assert_eq!(input.drag_tables[0].as_ref().map(|t| t.points.len()), Some(3));
    // the solved jet is opt-in (DESIGN3D item 58): by default the flight keeps the exit-area correction and says nothing about a jet
    assert!(!app.ctx().physics.solved_jet, "off by default");
    assert_eq!(bowshock_app_core::flight::drag_note(app.ctx(), &spec), None);
    app.ctx_mut().physics.solved_jet = true;
    assert!(
        bowshock_app_core::flight::drag_note(app.ctx(), &spec).unwrap().contains("no solved jet"),
        "asked for, a table without a power-on part says the exit area is taken out"
    );

    // a power-on part solved for the motor it flies is used (and the note goes); one for another motor is not
    let power = |jet| bowshock_model::CfdPowerOn {
        jet,
        solved_at: 0,
        solve_seconds: 1.0,
        points: vec![bowshock_model::CfdPowerPoint { mach: 0.5, friction: 1.0, pressure: 1.0, base: 1.5, quality: bowshock_model::CfdQuality::Converged }],
        notes: Vec::new(),
    };
    let jet = current_jet(&app);
    let other = bowshock_model::CfdJet { exit_diameter: 1.1 * jet.exit_diameter, ..jet };
    assert!(app.ctx_mut().doc.store_cfd_table(bowshock_model::CfdTable { power_on: Some(Box::new(power(other))), ..cfd_table(geometry) }));
    let (input, _) = bowshock_app_core::flight::prepare(app.ctx(), &spec).unwrap();
    assert!(input.drag_tables[0].as_ref().unwrap().power_on.is_empty(), "another motor's jet is not used");
    assert!(app.ctx_mut().doc.store_cfd_table(bowshock_model::CfdTable { power_on: Some(Box::new(power(jet))), ..cfd_table(geometry) }));
    let (input, _) = bowshock_app_core::flight::prepare(app.ctx(), &spec).unwrap();
    assert_eq!(input.drag_tables[0].as_ref().map(|t| t.power_on.len()), Some(1));
    assert_eq!(bowshock_app_core::flight::drag_note(app.ctx(), &spec), None);
    // not asked for, the same table's power-on part is not flown
    app.ctx_mut().physics.solved_jet = false;
    let (input, _) = bowshock_app_core::flight::prepare(app.ctx(), &spec).unwrap();
    assert!(input.drag_tables[0].as_ref().unwrap().power_on.is_empty(), "the solved jet is opt-in");

    let extended = Spec { drag: bowshock_model::DragSource::Extended, ..spec };
    assert!(bowshock_app_core::flight::prepare(app.ctx(), &extended).unwrap().0.drag_tables.is_empty());
}

#[cfg(feature = "cfd")]
#[test]
fn changing_the_drag_source_or_the_stored_table_makes_a_result_stale() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    fly(&mut state, app.ctx(), id);
    assert!(!state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
    let _ = state.update(Message::Edit(Edit::Drag(bowshock_model::DragSource::CfdTable)), app.ctx_mut());
    assert!(state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
    let _ = state.update(Message::Edit(Edit::Drag(bowshock_model::DragSource::Extended)), app.ctx_mut());
    assert!(!state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));

    // Storing a table is not a document revision, but a flight on the CFD table goes stale (an Extended one does not).
    let geometry = current_geometry(&app);
    assert!(app.ctx_mut().doc.store_cfd_table(cfd_table(geometry)));
    assert!(!state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
    let _ = state.update(Message::Edit(Edit::Drag(bowshock_model::DragSource::CfdTable)), app.ctx_mut());
    fly(&mut state, app.ctx(), id);
    assert!(!state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
    assert!(app.ctx_mut().doc.store_cfd_table(cfd_table(geometry ^ 3)));
    assert!(state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
}
