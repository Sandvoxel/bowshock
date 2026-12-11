//! Flights: running, comparing, staleness, the document and renaming.

use std::sync::Arc;
use std::time::Duration;

use super::simulate_support::{fly, ids_of, named, state_for};
use super::App;
use bowshock_app_core::flight::MotorChoice;
use bowshock_app_core::flight::{FlightId, Spec};
use bowshock_simulate::simulate::{left, Done, Edit, Message, State};
use bowshock_ui::widgets::ground_track::GroundMessage;
use bowshock_ui::widgets::plot::{PlotMessage, SeriesColor};
use iced::keyboard;

/// Every flight of a run lands: the report has no pending lines and each line an outcome; `until` is set for the toast.
#[test]
fn run_report_fills_as_flights_land() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let ids = state.flight_ids();
    let _ = state.update(Message::RunAll, app.ctx_mut());
    assert_eq!(app.ctx().run.as_ref().map(|r| (r.lines.len(), r.pending)), Some((ids.len(), ids.len())));
    for (n, id) in ids.iter().enumerate() {
        let f = state.flight(*id).unwrap();
        let (ticket, spec) = (f.ticket, f.spec.clone());
        let (input, delay) = bowshock_app_core::flight::prepare(app.ctx(), &spec).expect("the example flies");
        let result = Arc::new(bowshock_sim::simulate(&input));
        let revision = state.stamp(app.ctx(), &spec);
        let done = Done {
            flight: *id,
            ticket,
            spec,
            revision,
            flat_ground: false,
            delay,
            dt: input.dt,
            outcome: Ok((result, Duration::ZERO)),
            input: Arc::new(input),
        };
        let _ = state.update(Message::Done(Box::new(done)), app.ctx_mut());
        let report = app.ctx().run.as_ref().unwrap();
        assert_eq!(report.pending, ids.len() - n - 1);
        assert_eq!(report.until.is_some(), n + 1 == ids.len());
    }
    let report = app.ctx().run.as_ref().unwrap();
    assert!(report.lines.iter().all(|l| matches!(&l.outcome, Some(Ok(s)) if s.apogee > 0.0 && s.flight_time > 0.0)));
}

#[test]
fn the_example_flies_the_kit_flights() {
    let app = App::with_example();
    let ctx = app.ctx();
    let mut state = state_for(&app);
    assert_eq!(state.flights.len(), 4);
    let (nominal, windy, bigger) = (named(&state, "Nominal").id, named(&state, "Windy").id, named(&state, "Bigger motor").id);
    for id in [nominal, windy, bigger] {
        fly(&mut state, ctx, id);
    }

    let run = named(&state, "Nominal").run.as_ref().unwrap();
    let s = &run.result.summary;
    // A 76 mm rocket on an H128W: a few hundred metres, over 100 m/s, landing within a field-sized distance.
    assert!((200.0..2000.0).contains(&s.apogee), "apogee {}", s.apogee);
    assert!(s.max_velocity > 80.0 && s.flight_time > s.time_to_apogee);
    let t = run.times;
    assert!(t.rail_exit < t.burnout && t.burnout < t.apogee && t.apogee < t.landing, "{t:?}");
    assert!(run.took > Duration::ZERO && run.dt == 0.001);

    // More wind, more drift; a bigger motor, a higher apogee.
    let drift = |name: &str| named(&state, name).run.as_ref().unwrap().result.summary.landing.0;
    assert!(drift("Windy") > drift("Nominal"), "{} vs {}", drift("Windy"), drift("Nominal"));
    let apogee = |name: &str| named(&state, name).run.as_ref().unwrap().result.summary.apogee;
    assert!(apogee("Bigger motor") > apogee("Nominal"));

    // The selected flight is on show alone: one track, the plots built for the unit set.
    assert_eq!(state.shown.ids, vec![nominal]);
    assert!(!state.shown.compare && state.shown.group.is_some());
    assert_eq!(state.shown.ground.tracks.len(), 1);
    assert_eq!(state.plot.full().0, 0.0);
}

#[test]
fn with_nothing_compared_the_plots_follow_the_selected_flight_and_an_unrun_one_shows_nothing() {
    let app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, windy, ..] = ids_of(&state);
    fly(&mut state, app.ctx(), nominal);
    fly(&mut state, app.ctx(), windy);
    // The first flight starts ticked and is drawn alone.
    assert_eq!(state.shown.ids, vec![nominal]);
    let colour = |state: &State| state.shown.group.as_ref().unwrap().panels[0].series[0].color;
    assert_eq!(colour(&state), SeriesColor::Series(1));
    // With nothing to compare the plots follow the selected flight, so they never show another flight's than the panels beside
    // them; a flight that has not run shows nothing.
    state.select_only(windy);
    state.rebuild();
    assert_eq!(state.shown.ids, vec![windy]);
    let [_, _, hot, _] = ids_of(&state);
    state.select_only(hot);
    state.rebuild();
    assert!(state.shown.ids.is_empty() && state.shown.group.is_none());
}

#[test]
fn ticking_overlays_flights_in_stable_colours_and_refuses_a_fifth() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let ids: Vec<FlightId> = state.flights.iter().map(|f| f.id).collect();
    for id in &ids[..3] {
        fly(&mut state, app.ctx(), *id);
    }
    let _ = state.update(Message::AddFlight, app.ctx_mut());
    let fifth = state.primary();
    let _ = state.update(Message::Click(ids[0]), app.ctx_mut());

    // Nominal, the first flight, starts ticked; tick Windy and Bigger motor (the fourth default): colours follow the tick order
    // and stay.
    assert_eq!(state.ticked(), 1);
    for id in [ids[1], ids[3]] {
        let _ = state.update(Message::Tick(id), app.ctx_mut());
    }
    let slot = |state: &State, id| state.flight(id).unwrap().slot;
    assert_eq!((slot(&state, ids[0]), slot(&state, ids[1]), slot(&state, ids[3])), (Some(1), Some(2), Some(3)));
    assert!(state.shown.compare);
    // Bigger motor has not run, so only two flights are on show.
    assert_eq!(state.shown.ids, vec![ids[0], ids[1]]);

    // Unticking the first does not repaint the others; the freed colour is the next one handed out.
    let _ = state.update(Message::Tick(ids[0]), app.ctx_mut());
    assert_eq!((slot(&state, ids[1]), slot(&state, ids[3])), (Some(2), Some(3)));
    let _ = state.update(Message::Tick(ids[2]), app.ctx_mut());
    assert_eq!(slot(&state, ids[2]), Some(1));

    // A fifth tick is refused while four are on.
    let _ = state.update(Message::Tick(ids[0]), app.ctx_mut());
    assert_eq!(state.ticked(), 4);
    let _ = state.update(Message::Tick(fifth), app.ctx_mut());
    assert_eq!(slot(&state, fifth), None);
    assert!(app.ctx().notice.is_some());
}

#[test]
fn a_result_goes_stale_when_conditions_or_the_rocket_change() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    fly(&mut state, app.ctx(), id);
    let revision = state.revision(app.ctx());
    assert!(!state.flight(id).unwrap().is_stale(revision));

    let _ = state.update(Message::Edit(Edit::Wind(5.0)), app.ctx_mut());
    assert!(state.flight(id).unwrap().is_stale(state.revision(app.ctx())));
    let _ = state.update(Message::Edit(Edit::Wind(2.2)), app.ctx_mut());
    assert!(!state.flight(id).unwrap().is_stale(state.revision(app.ctx())), "back to the conditions it flew");
    assert_eq!(state.revision(app.ctx()), revision, "editing a flight is not a change to the rocket");

    app.ctx_mut().doc.edit("Rename", |r| r.designer = "someone".to_string());
    assert!(state.flight(id).unwrap().is_stale(state.revision(app.ctx())));
}

#[test]
fn a_superseded_result_is_ignored_and_a_failed_flight_says_why() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    let _ = state.launch(id, app.ctx());
    let old = state.flight(id).unwrap().ticket;
    let _ = state.launch(id, app.ctx());
    let spec = state.flight(id).unwrap().spec.clone();
    let (input, delay) = bowshock_app_core::flight::prepare(app.ctx(), &spec).unwrap();
    let late = Done {
        flight: id,
        ticket: old,
        spec,
        revision: 0,
        flat_ground: false,
        delay,
        dt: input.dt,
        outcome: Ok((Arc::new(bowshock_sim::simulate(&input)), Duration::ZERO)),
        input: Arc::new(input),
    };
    state.finished(late);
    assert!(state.flight(id).unwrap().run.is_none() && state.flight(id).unwrap().running);

    // A rocket without a motor mount cannot fly the bigger motor: the flight reports it instead of running.
    app.ctx_mut().doc.new_document();
    let bigger = named(&state, "Bigger motor").id;
    assert_eq!(named(&state, "Bigger motor").spec.motor, MotorChoice::Motor(bowshock_model::MotorRef::new("I284W", "AeroTech")));
    let _ = state.launch(bigger, app.ctx());
    assert!(named(&state, "Bigger motor").error.is_some() && !named(&state, "Bigger motor").running);
}

/// A study or result started before a document was reloaded (flights rebuilt, same flight ids) never matches a run of the new one.
#[test]
fn launch_tickets_stay_unique_across_a_reload() {
    let app = App::with_example();
    let mut before = state_for(&app);
    let id = before.primary();
    let _ = before.launch(id, app.ctx());
    let old = before.flight(id).unwrap().ticket;
    let mut after = state_for(&app);
    assert_eq!(after.primary(), id);
    let _ = after.launch(id, app.ctx());
    let new = after.flight(id).unwrap().ticket;
    assert!(old > 0 && new > 0 && old != new, "{old} {new}");
}

#[test]
fn adding_and_removing_flights() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let _ = state.update(Message::Edit(Edit::Wind(4.0)), app.ctx_mut());
    let _ = state.update(Message::AddFlight, app.ctx_mut());
    assert_eq!(state.flights.len(), 5);
    assert_eq!(state.selected_flight().spec.wind_speed, 4.0, "a new flight starts from the selected one's conditions");
    let _ = state.update(Message::RemoveFlight, app.ctx_mut());
    assert_eq!(state.flights.len(), 4);
    assert_eq!(state.primary(), state.flights[0].id);
    for _ in 0..3 {
        let _ = state.update(Message::RemoveFlight, app.ctx_mut());
    }
    let _ = state.update(Message::RemoveFlight, app.ctx_mut());
    assert_eq!(state.flights.len(), 1, "the last flight stays");
}

#[test]
fn per_configuration_makes_a_flight_for_each_and_ticks_them() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    // One configuration: nothing to compare.
    let _ = state.update(Message::PerConfiguration, app.ctx_mut());
    assert_eq!(state.flights.len(), 4);

    app.ctx_mut().doc.edit("Duplicate", |r| {
        let id = r.active_config_id();
        r.duplicate_configuration(id);
    });
    let _ = state.update(Message::PerConfiguration, app.ctx_mut());
    assert_eq!(state.flights.len(), 6);
    assert_eq!(state.ticked(), 2);
    assert_eq!(state.selected_flight().spec.motor, MotorChoice::Config(app.ctx().doc.rocket().configurations()[0].id));
}

#[test]
fn clicking_a_number_moves_the_crosshair() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let _ = state.update(Message::Seek(4.2), app.ctx_mut());
    assert_eq!(state.plot.hover_x(), Some(4.2));
    let _ = state.update(Message::Ground(GroundMessage::Hover(None)), app.ctx_mut());
    assert_eq!(state.plot.hover_x(), None);
}

/// A single click on a flight's name selects its row, and a double click still renames it: the name's double-click area used to
/// take every press, so only a click beside the name selected the flight.
#[test]
fn a_click_on_a_flights_name_selects_it_and_a_double_click_renames_it() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let windy = named(&state, "Windy").id;
    // What clicking Windy's name `n` times in a row publishes.
    let clicks = |n: usize| -> Vec<Message> {
        let mut ui = iced_test::simulator(left::view(&state, app.ctx()));
        for _ in 0..n {
            ui.click("Windy").expect("Windy's name is in the list");
        }
        ui.into_messages().collect()
    };
    let (once, twice) = (clicks(1), clicks(2));
    assert!(matches!(once.as_slice(), [Message::Click(id)] if *id == windy), "{once:?}");
    assert!(twice.iter().any(|m| matches!(m, Message::StartRename(id) if *id == windy)), "{twice:?}");
    for message in once {
        let _ = state.update(message, app.ctx_mut());
    }
    assert_eq!(state.primary(), windy);
}

#[test]
fn enter_zooms_to_the_band_from_anywhere_and_otherwise_does_nothing() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    fly(&mut state, app.ctx(), id);
    let enter = keyboard::Key::Named(keyboard::key::Named::Enter);
    assert!(state.on_key(&enter, keyboard::Modifiers::empty(), app.ctx()).is_none(), "no band, nothing to zoom to");

    let _ = state.update(Message::Plot(PlotMessage::Band(Some((1.0, 5.0)))), app.ctx_mut());
    let message = state.on_key(&enter, keyboard::Modifiers::empty(), app.ctx()).expect("a band is showing");
    let _ = state.update(message, app.ctx_mut());
    assert_eq!(state.plot.window(), (1.0, 5.0));
    assert!(state.on_key(&enter, keyboard::Modifiers::empty(), app.ctx()).is_none(), "the band cleared when it zoomed");
}

#[test]
fn flights_are_written_to_the_document_and_follow_undo() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let (nominal, windy) = (named(&state, "Nominal").id, named(&state, "Windy").id);
    fly(&mut state, app.ctx(), nominal);
    assert!(!app.ctx().doc.is_dirty());

    // An edit is a document edit: dirty, stored, one undo step; the other flights' results stay current.
    let _ = state.update(Message::Click(windy), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Wind(9.0)), app.ctx_mut());
    let stored = |app: &App| app.ctx().doc.rocket().flights().iter().find(|f| f.id == windy).unwrap().conditions.wind_speed;
    assert_eq!(stored(&app), 9.0);
    assert!(app.ctx().doc.is_dirty() && app.ctx().doc.can_undo());
    assert!(!state.flight(nominal).unwrap().is_stale(state.revision(app.ctx())), "another flight's result is not stale");

    // Scrubbing one field is one step.
    let _ = state.update(Message::Edit(Edit::Wind(9.5)), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Wind(10.0)), app.ctx_mut());
    app.ctx_mut().doc.seal();
    assert_eq!(app.ctx_mut().doc.undo().as_deref(), Some("Edit flight"));
    state.sync(app.ctx(), false);
    assert_eq!(state.flight(windy).unwrap().spec.wind_speed, 7.0, "undo brings the stored flight back, and the screen follows");
    assert_eq!(stored(&app), 7.0);
    assert!(app.ctx_mut().doc.redo().is_some());
    state.sync(app.ctx(), false);
    assert_eq!(state.flight(windy).unwrap().spec.wind_speed, 10.0);

    // Adding and removing are steps too.
    let _ = state.update(Message::AddFlight, app.ctx_mut());
    assert_eq!(app.ctx().doc.rocket().flights().len(), 5);
    assert!(app.ctx_mut().doc.undo().is_some());
    state.sync(app.ctx(), false);
    assert_eq!(state.flights.len(), 4);
    assert!(state.flight(state.primary()).is_some(), "a selection that went away moves to a flight that exists");
}

#[test]
fn flights_are_saved_with_the_file_and_loaded_back_without_results() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let hot = named(&state, "Hot day").id;
    fly(&mut state, app.ctx(), hot);
    let _ = state.update(Message::Click(hot), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Temperature(300.0)), app.ctx_mut());
    let _ = state.update(Message::AddFlight, app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Turbulence(bowshock_sim::Turbulence::High)), app.ctx_mut());

    let path = std::env::temp_dir().join(format!("bowshock_flights_{}.bowshock", std::process::id()));
    app.ctx_mut().doc.save_as(&path, &bowshock_model::SaveInfo::anonymous()).expect("saves");
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(bowshock_model::MAGIC));
    let saved = bowshock_model::Rocket::from_bytes(&bytes).unwrap();
    assert!(saved.flights().iter().any(|f| f.name == "Hot day"));

    let mut fresh = App::new();
    fresh.ctx_mut().doc.load(&path, |_| {}).expect("loads");
    let _ = std::fs::remove_file(&path);
    let mut loaded = State::new();
    loaded.sync(fresh.ctx(), true);
    let names: Vec<&str> = loaded.flights.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Nominal", "Windy", "Hot day", "Bigger motor", "Flight 5"]);
    let spec = &named(&loaded, "Hot day").spec;
    assert_eq!(spec.temperature, 300.0);
    assert_eq!(named(&loaded, "Bigger motor").spec.motor, MotorChoice::Motor(bowshock_model::MotorRef::new("I284W", "AeroTech")));
    assert_eq!(named(&loaded, "Flight 5").spec.turbulence, bowshock_sim::Turbulence::High);
    assert!(loaded.flights.iter().all(|f| f.run.is_none()), "results are not saved: run again");
    assert_eq!(loaded.primary(), loaded.flights[0].id);
}

#[test]
fn a_new_document_starts_with_one_nominal_flight() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    assert_eq!(state.flights.len(), 4);
    app.ctx_mut().doc.new_document();
    state.sync(app.ctx(), true);
    assert_eq!(state.flights.len(), 1);
    assert_eq!(state.selected_flight().name, "Nominal");
    assert_eq!(state.selected_flight().spec, Spec::default());
}

#[test]
fn renaming_a_flight_goes_through_the_document_and_escape_cancels() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = named(&state, "Hot day").id;
    let _ = state.update(Message::StartRename(id), app.ctx_mut());
    let _ = state.update(Message::RenameInput("Cold day".into()), app.ctx_mut());
    let _ = state.update(Message::CancelRename, app.ctx_mut());
    assert_eq!(state.flight(id).unwrap().name, "Hot day");
    assert!(state.renaming.is_none());
    let _ = state.update(Message::StartRename(id), app.ctx_mut());
    let _ = state.update(Message::RenameInput("Cold day".into()), app.ctx_mut());
    let _ = state.update(Message::CommitRename, app.ctx_mut());
    assert_eq!(state.flight(id).unwrap().name, "Cold day");
    assert!(app.ctx().doc.rocket().flights().iter().any(|f| f.name == "Cold day"));
    assert_eq!(app.ctx_mut().doc.undo().as_deref(), Some("Rename flight"));
    state.sync(app.ctx(), false);
    assert_eq!(state.flight(id).unwrap().name, "Hot day");
}
