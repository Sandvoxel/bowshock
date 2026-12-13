//! Selecting flights, shared conditions, sites, forecasts and running.

use super::simulate_support::{click_flight, ids_of, state_for};
use super::App;
use bowshock_app_core::flight::Spec;
use bowshock_simulate::simulate::flight::{self};
use bowshock_simulate::simulate::{forecast, sites, Edit, Message, State};
use iced::keyboard;

#[test]
fn clicks_select_toggle_and_extend_a_range_while_ticks_stay_apart() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, windy, hot, bigger] = ids_of(&state);
    let (none, command, shift) = (keyboard::Modifiers::empty(), keyboard::Modifiers::COMMAND, keyboard::Modifiers::SHIFT);

    // A plain click selects one flight.
    click_flight(&mut state, &mut app, windy, none);
    assert_eq!((state.primary(), state.edit_ids()), (windy, vec![windy]));

    // Cmd/Ctrl-click adds a flight (it becomes the selected one) and takes it out again.
    click_flight(&mut state, &mut app, bigger, command);
    assert_eq!((state.primary(), state.edit_ids()), (bigger, vec![windy, bigger]));
    click_flight(&mut state, &mut app, bigger, command);
    assert_eq!((state.primary(), state.edit_ids()), (windy, vec![windy]), "the oldest remaining flight takes over");
    click_flight(&mut state, &mut app, windy, command);
    assert_eq!(state.edit_ids(), vec![windy], "a toggle never empties the selection");

    // Shift-click selects the range from the last click, in list order, whichever way it runs.
    click_flight(&mut state, &mut app, bigger, shift);
    assert_eq!((state.primary(), state.edit_ids()), (bigger, vec![windy, hot, bigger]));
    click_flight(&mut state, &mut app, nominal, shift);
    assert_eq!(state.edit_ids(), vec![nominal, windy], "a new range replaces the old one, from the same anchor");
    // With Cmd/Ctrl too the range is added to what is selected.
    click_flight(&mut state, &mut app, nominal, none);
    click_flight(&mut state, &mut app, hot, command);
    click_flight(&mut state, &mut app, bigger, command | shift);
    assert_eq!(state.edit_ids(), vec![nominal, hot, bigger]);
    click_flight(&mut state, &mut app, windy, none);
    assert_eq!(state.edit_ids(), vec![windy], "a plain click collapses the selection");

    // Cmd/Ctrl+A selects every flight; the key reaches the screen only when no widget took it.
    let a = keyboard::Key::Character("a".into());
    assert!(matches!(state.on_key(&a, command, app.ctx()), Some(Message::SelectAll)));
    assert!(state.on_key(&a, none, app.ctx()).is_none() && state.on_key(&a, command | shift, app.ctx()).is_none());
    let _ = state.update(Message::SelectAll, app.ctx_mut());
    assert_eq!((state.primary(), state.edit_ids()), (windy, vec![nominal, windy, hot, bigger]));

    // The compare ticks are independent of the edit selection, both ways (the first flight starts ticked).
    assert_eq!(state.edit_ids().len(), 4);
    click_flight(&mut state, &mut app, hot, none);
    assert_eq!((state.ticked(), state.flight(nominal).unwrap().slot), (1, Some(1)), "selecting does not tick");

    // A selection survives edits to the list that keep its flights and drops the ones that went.
    click_flight(&mut state, &mut app, windy, command);
    let _ = state.update(Message::RemoveFlight, app.ctx_mut());
    assert_eq!(state.flights.len(), 2);
    assert!(state.flight(state.primary()).is_some() && !state.selection.is_multi());
}

#[test]
fn conditions_the_flights_share_show_their_value_and_the_others_are_mixed() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, _, hot, _] = ids_of(&state);
    let shared = |state: &State, _app: &App| flight::Shared::of(&state.edit_flights());

    // One flight: everything is its own.
    let one = shared(&state, &app);
    assert_eq!((one.wind_speed, one.temperature), (Some(2.2), Some(288.15)));

    // Nominal and Hot day differ in the temperature alone.
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    click_flight(&mut state, &mut app, hot, keyboard::Modifiers::COMMAND);
    let pair = shared(&state, &app);
    assert_eq!((pair.temperature, pair.wind_speed, pair.rail_length), (None, Some(2.2), Some(Spec::default().rail_length)));

    // All four: wind (Windy) and temperature (Hot day) are mixed, the rest agree.
    let _ = state.update(Message::SelectAll, app.ctx_mut());
    let all = shared(&state, &app);
    assert_eq!((all.wind_speed, all.temperature), (None, None));
    let spec = Spec::default();
    assert_eq!(
        (all.rail_length, all.launch_angle, all.wind_from, all.turbulence, all.site_altitude, all.field_radius),
        (Some(spec.rail_length), Some(spec.launch_angle), Some(spec.wind_from), Some(spec.turbulence), Some(spec.site_altitude), Some(spec.field_radius))
    );

    // Setting the mixed field on every flight makes it shared.
    let _ = state.update(Message::Edit(Edit::Wind(4.0)), app.ctx_mut());
    assert_eq!(shared(&state, &app).wind_speed, Some(4.0));
    assert_eq!(shared(&state, &app).temperature, None, "a field that was not touched stays per-flight");
}

#[test]
fn editing_with_several_selected_sets_the_field_on_each_in_one_undo_step() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, windy, hot, bigger] = ids_of(&state);
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    click_flight(&mut state, &mut app, hot, keyboard::Modifiers::SHIFT);
    assert_eq!(state.edit_ids(), vec![nominal, windy, hot]);
    let rail = |state: &State, id| state.flight(id).unwrap().spec.rail_length;
    let before = rail(&state, nominal);

    // Scrubbing the field is one step, however many ticks it sends, and the label says what and how many.
    for v in [1.5, 2.0, 2.4] {
        let _ = state.update(Message::Edit(Edit::RailLength(v)), app.ctx_mut());
    }
    app.ctx_mut().doc.seal();
    for id in [nominal, windy, hot] {
        assert_eq!(rail(&state, id), 2.4);
        assert_eq!(app.ctx().doc.rocket().flights().iter().find(|f| f.id == id).unwrap().conditions.rail_length, 2.4, "stored too");
    }
    assert_eq!(rail(&state, bigger), before, "a flight outside the selection is untouched");
    // The other fields stay per-flight.
    assert_eq!(state.flight(windy).unwrap().spec.wind_speed, 7.0);
    assert!((state.flight(hot).unwrap().spec.temperature - 308.15).abs() < 1e-9);

    assert_eq!(app.ctx().doc.undo_label(), Some("Set rail length on 3 flights"));
    assert_eq!(app.ctx_mut().doc.undo().as_deref(), Some("Set rail length on 3 flights"));
    state.sync(app.ctx(), false);
    assert!([nominal, windy, hot, bigger].iter().all(|id| rail(&state, *id) == before), "one undo puts all three back");
    assert!(app.ctx_mut().doc.redo().is_some());
    state.sync(app.ctx(), false);
    assert_eq!(rail(&state, windy), 2.4);

    // One flight keeps the single-flight label.
    click_flight(&mut state, &mut app, bigger, keyboard::Modifiers::empty());
    let _ = state.update(Message::Edit(Edit::Wind(1.0)), app.ctx_mut());
    assert_eq!(app.ctx().doc.undo_label(), Some("Edit flight"));
}

/// Picking a site that rewrites a default temperature leaves no Typed or Imported source behind on it.
#[test]
fn a_site_that_rewrites_the_temperature_clears_its_source() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    let spec = |state: &State| state.flight(id).unwrap().spec.clone();
    let _ = state.update(Message::Edit(Edit::Temperature(288.15)), app.ctx_mut());
    state.flights.iter_mut().find(|f| f.id == id).unwrap().spec.provenance.0.temperature = Some(bowshock_model::ValueSource::typed());
    let far = sites::sites().iter().find(|s| s.name == "FAR (Mojave, CA)").unwrap();
    let _ = state.update(Message::Edit(Edit::Site(far.copy())), app.ctx_mut());
    let s = spec(&state);
    assert!((s.temperature - sites::isa_temperature(far.altitude)).abs() < 1e-9);
    assert!(s.provenance.0.temperature.is_none(), "{:?}", s.provenance.0.temperature);
}

#[test]
fn a_launch_site_is_one_step_and_the_location_and_wind_profile_fly() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, ..] = ids_of(&state);
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    let spec = |state: &State| state.flight(nominal).unwrap().spec.clone();
    let far = sites::sites().iter().find(|s| s.name == "FAR (Mojave, CA)").unwrap();
    let _ = state.update(Message::Edit(Edit::Site(far.copy())), app.ctx_mut());
    app.ctx_mut().doc.seal();
    let s = spec(&state);
    assert_eq!(s.site_altitude, far.altitude);
    assert_eq!(s.site, Some(far.copy()), "the flight keeps a copy of the site");
    let stored = &app.ctx().doc.rocket().flights().iter().find(|f| f.id == nominal).unwrap().conditions;
    assert_eq!(stored.site, Some(far.copy()), "and so does the document, in the same undo step");
    assert_eq!(sites::matching(s.location, s.site_altitude), Some(far));
    assert!((s.temperature - sites::isa_temperature(far.altitude)).abs() < 1e-9, "the standard day at the site");
    assert_eq!(app.ctx().doc.undo_label(), Some("Set launch site"));
    assert_eq!(app.ctx_mut().doc.undo().as_deref(), Some("Set launch site"));
    state.sync(app.ctx(), false);
    assert_eq!(spec(&state).location, None, "one undo takes the altitude, location and temperature back");

    // Typing a latitude makes a location (longitude 0); a blank field clears it.
    let _ = state.update(Message::CoordInput(false, "45.5".into()), app.ctx_mut());
    let _ = state.update(Message::CoordCommit, app.ctx_mut());
    assert_eq!(spec(&state).location, Some(bowshock_model::Location { latitude: 45.5, longitude: 0.0 }));
    assert_eq!(app.ctx().doc.undo_label(), Some("Set launch location"));
    let launch = bowshock_app_core::flight::launch_of(&spec(&state));
    assert!((launch.latitude.unwrap() - 45.5f64.to_radians()).abs() < 1e-12);
    let _ = state.update(Message::CoordInput(false, " ".into()), app.ctx_mut());
    let _ = state.update(Message::CoordCommit, app.ctx_mut());
    assert_eq!(spec(&state).location, None);

    // A wind profile is stored sorted and reaches the flight.
    let level = |altitude: f64, speed: f64| bowshock_model::WindLevel { altitude, speed, from: 0.0 };
    let _ = state.update(Message::Edit(Edit::WindLevels(vec![level(1000.0, 20.0), level(300.0, 8.0)])), app.ctx_mut());
    assert_eq!(app.ctx().doc.undo_label(), Some("Set wind profile"));
    let stored = &app.ctx().doc.rocket().flights().iter().find(|f| f.id == nominal).unwrap().conditions.wind_levels;
    assert_eq!(stored.iter().map(|l| l.altitude).collect::<Vec<_>>(), [300.0, 1000.0]);
    assert_eq!(bowshock_app_core::flight::launch_of(&spec(&state)).wind_levels.len(), 2);
}

#[test]
fn a_forecast_sets_the_wind_and_temperature_in_one_step() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, ..] = ids_of(&state);
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    let _ = state.update(Message::ForecastOpen(true), app.ctx_mut());
    // No location: the fetch says what is missing instead of asking.
    let _ = state.update(Message::ForecastFetch, app.ctx_mut());
    assert_eq!(state.forecast.as_ref().unwrap().error.as_deref(), Some("Set the launch latitude and longitude first"));
    let f = forecast::parse(include_str!("../../../tests/data/openmeteo.json"), 622.0).unwrap();
    let _ = state.update(Message::Edit(Edit::Latitude(Some(35.0))), app.ctx_mut());
    let _ = state.update(Message::ForecastTime("2026-11-16T01:00".into()), app.ctx_mut());
    let _ = state.update(Message::ForecastFetch, app.ctx_mut());
    let request = state.forecast.as_ref().unwrap().pending_id().unwrap();
    let _ = state.update(Message::ForecastDone(request, Ok(f.clone())), app.ctx_mut());
    assert_eq!(app.ctx().doc.undo_label(), Some("Wind from forecast"));
    let spec = &state.flight(nominal).unwrap().spec;
    assert_eq!((spec.wind_speed, spec.wind_levels.len()), (f.ground.speed, f.levels.len()));
    assert!((spec.temperature - f.temperature_k.unwrap()).abs() < 1e-9);
    assert!(state.forecast.is_none(), "the row closes once applied");
    // The flight keeps where the numbers came from: the service, the hour, the grid cell; the fetch time is stamped by `fetch`, not
    // by reading a recorded answer.
    let stored = |app: &App| app.ctx().doc.rocket().flights().iter().find(|f| f.id == nominal).unwrap().conditions.provenance.clone();
    let source = stored(&app).wind.expect("the wind has a source");
    assert_eq!((source.kind, source.service.as_str()), (bowshock_model::SourceKind::Forecast, "Open-Meteo"));
    assert_eq!(source.valid, "2026-11-16T01:00:00-08:00");
    assert_eq!(source.grid, Some(bowshock_model::Location { latitude: 35.352352, longitude: -117.818504 }));
    assert_eq!(stored(&app).temperature, Some(source), "the temperature was taken from the same forecast");
    assert_eq!(stored(&app).site, Some(bowshock_model::ValueSource::typed()), "the forecast does not change the site's source");
}

#[test]
fn editing_a_weather_value_by_hand_makes_its_source_typed() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, ..] = ids_of(&state);
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    let stored = |app: &App| app.ctx().doc.rocket().flights().iter().find(|f| f.id == nominal).unwrap().conditions.provenance.clone();
    assert!(stored(&app).is_empty(), "nothing is recorded for a new document's values");
    let f = forecast::parse(include_str!("../../../tests/data/openmeteo.json"), 622.0).unwrap();
    let _ = state.update(Message::ForecastOpen(true), app.ctx_mut());
    let _ = state.update(Message::Edit(Edit::Latitude(Some(35.0))), app.ctx_mut());
    let _ = state.update(Message::ForecastTime("2026-11-16T01:00".into()), app.ctx_mut());
    let _ = state.update(Message::ForecastFetch, app.ctx_mut());
    let request = state.forecast.as_ref().unwrap().pending_id().unwrap();
    let _ = state.update(Message::ForecastDone(request, Ok(f.clone())), app.ctx_mut());
    let forecast_source = f.source.clone();
    // The same wind committed again is not an edit; the forecast stays the source.
    let wind = state.flight(nominal).unwrap().spec.wind_speed;
    let _ = state.update(Message::Edit(Edit::Wind(wind)), app.ctx_mut());
    assert_eq!(stored(&app).wind, Some(forecast_source.clone()));
    // A new temperature is typed and leaves the wind's source alone.
    let _ = state.update(Message::Edit(Edit::Temperature(300.0)), app.ctx_mut());
    assert_eq!(stored(&app).temperature, Some(bowshock_model::ValueSource::typed()));
    assert_eq!(stored(&app).wind, Some(forecast_source));
    // Changing the wind, a wind level or the place by hand is typed too.
    let _ = state.update(Message::Edit(Edit::Wind(wind + 1.0)), app.ctx_mut());
    assert_eq!(stored(&app).wind, Some(bowshock_model::ValueSource::typed()));
    let _ = state.update(Message::Edit(Edit::SiteAltitude(900.0)), app.ctx_mut());
    assert_eq!(stored(&app).site, Some(bowshock_model::ValueSource::typed()));
    // The source is saved with the document and does not make a finished flight stale.
    let again = bowshock_model::Rocket::from_bytes(&app.ctx().doc.rocket().to_bytes()).unwrap();
    assert_eq!(again.flights().iter().find(|f| f.id == nominal).unwrap().conditions.provenance, stored(&app));
    let spec = state.flight(nominal).unwrap().spec.clone();
    let mut other = spec.clone();
    other.provenance = Default::default();
    assert_eq!(spec, other, "provenance is not part of what a flight flies");
}

#[test]
fn run_flies_the_selected_flights_and_removing_takes_them_all() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let [nominal, windy, hot, bigger] = ids_of(&state);
    click_flight(&mut state, &mut app, windy, keyboard::Modifiers::empty());
    click_flight(&mut state, &mut app, bigger, keyboard::Modifiers::COMMAND);
    let _ = state.update(Message::Run, app.ctx_mut());
    let running = |state: &State, id| state.flight(id).unwrap().running;
    assert_eq!([nominal, windy, hot, bigger].map(|id| running(&state, id)), [false, true, false, true]);
    for id in [windy, bigger] {
        let flight = state.flight(id).unwrap();
        let (input, delay) = bowshock_app_core::flight::prepare(app.ctx(), &flight.spec).unwrap();
        let done = bowshock_simulate::simulate::Done {
            flight: id,
            ticket: flight.ticket,
            spec: flight.spec.clone(),
            revision: state.stamp(app.ctx(), &flight.spec),
            vehicle_revision: state.revision(app.ctx()),
            flat_ground: false,
            delay,
            dt: input.dt,
            outcome: Err("Worker stopped".to_string()),
            input: std::sync::Arc::new(input),
        };
        let _ = state.update(Message::Done(Box::new(done)), app.ctx_mut());
    }

    // One selected flight runs alone, as before.
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    let _ = state.update(Message::Run, app.ctx_mut());
    assert!(running(&state, nominal) && !running(&state, hot));

    // Remove takes every selected flight in one step; it never takes the last ones.
    click_flight(&mut state, &mut app, windy, keyboard::Modifiers::empty());
    click_flight(&mut state, &mut app, hot, keyboard::Modifiers::COMMAND);
    let _ = state.update(Message::RemoveFlight, app.ctx_mut());
    assert_eq!(state.flights.iter().map(|f| f.id).collect::<Vec<_>>(), vec![nominal, bigger]);
    assert_eq!(app.ctx().doc.undo_label(), Some("Remove flights"));
    let _ = state.update(Message::SelectAll, app.ctx_mut());
    let _ = state.update(Message::RemoveFlight, app.ctx_mut());
    assert_eq!(state.flights.len(), 2, "removing every flight is refused");
}
