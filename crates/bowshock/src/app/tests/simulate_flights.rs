//! Flights: running, comparing, staleness, the document and renaming.

use std::sync::Arc;
use std::time::Duration;

use super::simulate_support::{click_flight, fly, ids_of, named, state_for};
use super::App;
use bowshock_app_core::flight::MotorChoice;
use bowshock_app_core::flight::{FlightId, Spec};
use bowshock_simulate::simulate::{forecast, left, Done, Edit, Message, State};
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
            vehicle_revision: state.revision(app.ctx()),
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
fn an_outdated_result_is_flown_again_and_an_unrun_flight_is_left_alone() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let (flown, unrun) = (state.primary(), ids_of(&state)[1]);
    fly(&mut state, app.ctx(), flown);
    app.ctx_mut().doc.edit("Rename", |r| r.designer = "someone".to_string());

    let _ = state.refresh(app.ctx());
    assert!(state.flight(flown).unwrap().running, "the outdated result is flown again");
    assert!(!state.flight(unrun).unwrap().running && state.flight(unrun).unwrap().run.is_none(), "a flight never run stays unrun");
}

#[test]
fn a_completion_after_removal_and_undo_releases_the_run_without_updating_the_restored_flight() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    let _ = state.update(Message::Run, app.ctx_mut());
    let ticket = state.flight(id).unwrap().ticket;
    let spec = state.flight(id).unwrap().spec.clone();
    let (input, delay) = bowshock_app_core::flight::prepare(app.ctx(), &spec).unwrap();
    let _ = state.update(Message::RemoveFlight, app.ctx_mut());
    assert!(state.flight(id).is_none());
    assert!(app.ctx_mut().doc.undo().is_some());
    state.sync(app.ctx(), false);
    assert!(app.ctx().run_pending());
    let late = Done {
        flight: id,
        ticket,
        spec,
        revision: 0,
        vehicle_revision: 0,
        flat_ground: false,
        delay,
        dt: input.dt,
        outcome: Err("the old worker did not finish".to_string()),
        input: Arc::new(input),
    };
    let _ = state.update(Message::Done(Box::new(late)), app.ctx_mut());
    let report = app.ctx().run.as_ref().unwrap();
    assert_eq!(report.pending, 0);
    assert!(matches!(&report.lines[0].outcome, Some(Err(reason)) if reason == "The flight was removed"));
    let restored = state.flight(id).unwrap();
    assert!(!restored.running && restored.run.is_none() && restored.error.is_none());

    // A rocket without that configuration cannot fly the bigger motor: the flight reports it instead of running.
    let bigger_cfg = app.ctx().doc.rocket().configurations()[1].id;
    app.ctx_mut().doc.new_document();
    let bigger = named(&state, "Bigger motor").id;
    assert_eq!(named(&state, "Bigger motor").spec.motor, MotorChoice::Config(bigger_cfg));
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
    let config = app.ctx().doc.rocket().active_config_id();
    assert_eq!(state.selected_flight().spec.motor, MotorChoice::Config(config));
    let _ = state.update(Message::BindConfiguration(MotorChoice::Active), app.ctx_mut());
    let source = state.selected_flight().spec.clone();
    let added = state.primary();
    let _ = state.update(Message::DuplicateFlight, app.ctx_mut());
    assert_eq!(state.selected_flight().spec, source, "duplicate keeps the original binding and conditions");
    assert_eq!(state.ticked(), 1, "adding and duplicating do not consume overlay slots");
    let _ = state.update(Message::RemoveFlight, app.ctx_mut());
    state.select_only(added);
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
fn per_configuration_schedules_all_five_and_preserves_the_comparison() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [_, windy, ..] = ids_of(&state);
    let _ = state.update(Message::Tick(windy), app.ctx_mut());
    state.select_only(windy);
    let slots = |state: &State| state.comparison_flights().iter().map(|f| (f.id, f.slot)).collect::<Vec<_>>();
    let original = slots(&state);

    app.ctx_mut().doc.edit("Duplicate configurations", |r| {
        let id = r.active_config_id();
        for _ in 0..3 {
            r.duplicate_configuration(id).unwrap();
        }
    });
    let _ = state.update(Message::PerConfiguration, app.ctx_mut());
    let report = app.ctx().run.as_ref().unwrap();
    let actual: Vec<_> = report.lines.iter().map(|line| state.flight(line.id).unwrap().spec.motor.clone()).collect();
    let expected: Vec<_> = app.ctx().doc.rocket().configurations().iter().map(|c| MotorChoice::Config(c.id)).collect();
    assert_eq!(actual, expected);
    assert_eq!(report.pending, 5, "all five valid configurations were scheduled");
    assert_eq!(slots(&state), original);
    assert_eq!(state.primary(), windy);
}

#[test]
fn a_failed_ticked_flight_is_counted_even_without_a_plotted_result() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, windy, hot, bigger] = ids_of(&state);
    fly(&mut state, app.ctx(), nominal);
    let _ = state.update(Message::Edit(Edit::Wind(5.0)), app.ctx_mut());
    state.select_only(windy);
    let missing = MotorChoice::Motor(bowshock_model::MotorRef::new("missing motor", "missing manufacturer"));
    let _ = state.update(Message::BindConfiguration(missing), app.ctx_mut());
    for id in [windy, hot, bigger] {
        let _ = state.update(Message::Tick(id), app.ctx_mut());
    }
    let _ = state.launch(windy, app.ctx());
    let _ = state.launch(hot, app.ctx());
    assert_eq!(state.shown.ids, [nominal], "failed, running and unrun flights have no curve yet");
    let status = state.comparison_status(app.ctx());
    for expected in ["4 ticked", "1 failed", "1 running", "1 not run", "1 previous"] {
        assert!(status.contains(expected), "{status} omitted {expected}");
    }
}

#[test]
fn a_forecast_applies_only_to_unchanged_original_flights() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, windy, hot, ..] = ids_of(&state);
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    click_flight(&mut state, &mut app, windy, keyboard::Modifiers::COMMAND);
    let _ = state.update(Message::Edit(Edit::Latitude(Some(35.0))), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::SiteAltitude(622.0)), app.ctx_mut());
    let _ = state.update(Message::ForecastOpen(true), app.ctx_mut());
    let _ = state.update(Message::ForecastTime("2026-11-16T01:00".into()), app.ctx_mut());
    let _ = state.update(Message::ForecastTemperature(false), app.ctx_mut());
    let _ = state.update(Message::ForecastFetch, app.ctx_mut());
    let serial = state.forecast.as_ref().unwrap().pending_id().unwrap();

    click_flight(&mut state, &mut app, windy, keyboard::Modifiers::empty());
    let _ = state.update(Message::Edit(Edit::SiteAltitude(900.0)), app.ctx_mut());
    click_flight(&mut state, &mut app, hot, keyboard::Modifiers::empty());
    let _ = state.update(Message::ForecastTemperature(true), app.ctx_mut());
    let before = [nominal, windy, hot].map(|id| state.flight(id).unwrap().spec.clone());
    let answer = forecast::parse(include_str!("../../../tests/data/openmeteo.json"), 622.0).unwrap();
    let _ = state.update(Message::ForecastDone(serial, Ok(answer.clone())), app.ctx_mut());

    assert_eq!(state.flight(nominal).unwrap().spec.wind_speed, answer.ground.speed);
    assert_eq!(state.flight(nominal).unwrap().spec.temperature, before[0].temperature, "use the temperature setting from the request");
    assert_eq!(state.flight(windy).unwrap().spec, before[1], "the flight moved while the request was pending");
    assert_eq!(state.flight(hot).unwrap().spec, before[2], "the new selection was not part of the request");
}

#[test]
fn mixed_forecast_sites_and_replaced_requests_do_not_write_weather() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, windy, ..] = ids_of(&state);
    let _ = state.update(Message::Edit(Edit::Latitude(Some(35.0))), app.ctx_mut());
    let _ = state.update(Message::ForecastOpen(true), app.ctx_mut());
    let _ = state.update(Message::ForecastTime("2026-11-16T01:00".into()), app.ctx_mut());
    let _ = state.update(Message::ForecastFetch, app.ctx_mut());
    let previous = state.forecast.as_ref().unwrap().pending_id().unwrap();
    let _ = state.update(Message::ForecastOpen(false), app.ctx_mut());
    let _ = state.update(Message::ForecastOpen(true), app.ctx_mut());
    click_flight(&mut state, &mut app, windy, keyboard::Modifiers::empty());
    let _ = state.update(Message::Edit(Edit::Latitude(Some(48.0))), app.ctx_mut());
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::COMMAND);
    let _ = state.update(Message::ForecastFetch, app.ctx_mut());
    assert!(state.forecast.as_ref().unwrap().pending_id().is_none(), "mixed sites must not start a bulk fetch");

    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    let _ = state.update(Message::ForecastTime("2026-11-16T01:00".into()), app.ctx_mut());
    let _ = state.update(Message::ForecastFetch, app.ctx_mut());
    let current = state.forecast.as_ref().unwrap().pending_id().unwrap();
    let before = state.selected_flight().spec.clone();
    let answer = forecast::parse(include_str!("../../../tests/data/openmeteo.json"), 622.0).unwrap();
    let _ = state.update(Message::ForecastDone(previous, Ok(answer.clone())), app.ctx_mut());
    assert_eq!(state.selected_flight().spec, before);
    assert_eq!(state.forecast.as_ref().unwrap().pending_id(), Some(current));
    let _ = state.update(Message::ForecastDone(current, Ok(answer.clone())), app.ctx_mut());
    assert_eq!(state.selected_flight().spec.wind_speed, answer.ground.speed);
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
    let bigger_cfg = fresh.ctx().doc.rocket().configurations().iter().find(|c| c.name == "I284W").unwrap().id;
    assert_eq!(named(&loaded, "Bigger motor").spec.motor, MotorChoice::Config(bigger_cfg));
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
    let id = named(&app.simulate, "Hot day").id;
    let _ = app.update(super::Message::Mode(crate::app::Mode::Simulate));
    let _ = app.update(super::Message::Simulate(Message::StartRename(id)));
    let _ = app.update(super::Message::Simulate(Message::RenameInput("Cold day".into())));
    let _ = app.update(super::Message::Key(super::KeyPress {
        key: keyboard::Key::Named(keyboard::key::Named::Escape),
        modifiers: keyboard::Modifiers::empty(),
        captured: false,
    }));
    assert_eq!(app.simulate.flight(id).unwrap().name, "Hot day");
    assert!(app.simulate.renaming.is_none());
    let mut state = state_for(&app);
    let _ = state.update(Message::StartRename(id), app.ctx_mut());
    let _ = state.update(Message::RenameInput("Cold day".into()), app.ctx_mut());
    let _ = state.update(Message::CommitRename, app.ctx_mut());
    assert_eq!(state.flight(id).unwrap().name, "Cold day");
    assert!(app.ctx().doc.rocket().flights().iter().any(|f| f.name == "Cold day"));
    assert_eq!(app.ctx_mut().doc.undo().as_deref(), Some("Rename flight"));
    state.sync(app.ctx(), false);
    assert_eq!(state.flight(id).unwrap().name, "Hot day");
}

/// A right-click on a flight outside the selection opens its menu on that flight alone; Delete removes just it and closes the menu,
/// and a rename left by clicking away keeps what was typed.
#[test]
fn the_flight_menu_acts_on_the_flight_right_clicked_and_a_rename_commits_on_click_away() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let ids: Vec<_> = state.flights.iter().map(|f| f.id).collect();
    let (first, second) = (ids[0], ids[1]);
    let _ = state.update(Message::FlightMenu(Some(second)), app.ctx_mut());
    assert_eq!((state.primary(), state.flight_menu), (second, Some(second)));
    let _ = state.update(Message::RemoveFlight, app.ctx_mut());
    assert!(state.flight(second).is_none() && state.flight(first).is_some());
    assert_eq!(state.flight_menu, None);

    let _ = state.update(Message::FlightMenu(Some(first)), app.ctx_mut());
    let _ = state.update(Message::StartRename(first), app.ctx_mut());
    assert_eq!(state.flight_menu, None);
    let _ = state.update(Message::RenameInput("Calm".into()), app.ctx_mut());
    // What the field's press-outside sends when the user clicks elsewhere.
    let _ = state.update(Message::CommitRename, app.ctx_mut());
    assert_eq!(state.flight(first).unwrap().name, "Calm");
}
