use std::sync::Arc;
use std::time::Duration;

use super::App;
use crate::app::Ctx;
use bowshock_app_core::flight::MotorChoice;
use bowshock_app_core::flight::{FlightId, Spec};
use bowshock_model::{PlotLayout, PlotX};
use bowshock_simulate::simulate::flight::{self, Flight};
use bowshock_simulate::simulate::layout::{self, Preset};
use bowshock_simulate::simulate::picker::Mode;
use bowshock_simulate::simulate::{ejection, forecast, format, imagery, left, results, sites, terrain, CentreView, Done, Edit, LayoutEdit, Message, State};
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::ground_track;
use bowshock_ui::widgets::ground_track::GroundMessage;
use bowshock_ui::widgets::plot::{PanelAction, PlotMessage, SeriesColor};
use iced::{keyboard, Point, Rectangle};
use std::time::Instant;

/// Flies flight `id` synchronously the way the worker thread does, and delivers the result.
fn fly(state: &mut State, ctx: &Ctx, id: FlightId) {
    let _task = state.launch(id, ctx);
    let f = state.flight(id).unwrap();
    let (ticket, spec) = (f.ticket, f.spec.clone());
    let (input, delay) = bowshock_app_core::flight::prepare(ctx, &spec).expect("the example flies");
    let started = Instant::now();
    let result = Arc::new(bowshock_sim::simulate(&input));
    let revision = state.stamp(ctx, &spec);
    state.finished(Done {
        flight: id,
        ticket,
        spec,
        revision,
        flat_ground: false,
        delay,
        dt: input.dt,
        outcome: Ok((result, started.elapsed())),
        input: Arc::new(input),
    });
}

fn named<'a>(state: &'a State, name: &str) -> &'a Flight {
    state.flights.iter().find(|f| f.name == name).unwrap()
}

/// A state holding the flights `app`'s document stores (the app's own sync does this after every message).
fn state_for(app: &App) -> State {
    let mut state = State::new();
    state.sync(app.ctx(), true);
    state
}

/// Every flight of a run lands: the report has no pending lines and each line an outcome; `until` is set for the toast.
#[test]
fn run_report_fills_as_flights_land() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let ids = state.flight_ids();
    state.update(Message::RunAll, app.ctx_mut());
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
        state.update(Message::Done(Box::new(done)), app.ctx_mut());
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
    state.update(Message::AddFlight, app.ctx_mut());
    let fifth = state.primary();
    state.update(Message::Click(ids[0]), app.ctx_mut());

    // Nominal, the first flight, starts ticked; tick Windy and Bigger motor (the fourth default): colours follow the tick order
    // and stay.
    assert_eq!(state.ticked(), 1);
    for id in [ids[1], ids[3]] {
        state.update(Message::Tick(id), app.ctx_mut());
    }
    let slot = |state: &State, id| state.flight(id).unwrap().slot;
    assert_eq!((slot(&state, ids[0]), slot(&state, ids[1]), slot(&state, ids[3])), (Some(1), Some(2), Some(3)));
    assert!(state.shown.compare);
    // Bigger motor has not run, so only two flights are on show.
    assert_eq!(state.shown.ids, vec![ids[0], ids[1]]);

    // Unticking the first does not repaint the others; the freed colour is the next one handed out.
    state.update(Message::Tick(ids[0]), app.ctx_mut());
    assert_eq!((slot(&state, ids[1]), slot(&state, ids[3])), (Some(2), Some(3)));
    state.update(Message::Tick(ids[2]), app.ctx_mut());
    assert_eq!(slot(&state, ids[2]), Some(1));

    // A fifth tick is refused while four are on.
    state.update(Message::Tick(ids[0]), app.ctx_mut());
    assert_eq!(state.ticked(), 4);
    state.update(Message::Tick(fifth), app.ctx_mut());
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

    state.update(Message::Edit(Edit::Wind(5.0)), app.ctx_mut());
    assert!(state.flight(id).unwrap().is_stale(state.revision(app.ctx())));
    state.update(Message::Edit(Edit::Wind(2.2)), app.ctx_mut());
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
    state.update(Message::Edit(Edit::Wind(4.0)), app.ctx_mut());
    state.update(Message::AddFlight, app.ctx_mut());
    assert_eq!(state.flights.len(), 5);
    assert_eq!(state.selected_flight().spec.wind_speed, 4.0, "a new flight starts from the selected one's conditions");
    state.update(Message::RemoveFlight, app.ctx_mut());
    assert_eq!(state.flights.len(), 4);
    assert_eq!(state.primary(), state.flights[0].id);
    for _ in 0..3 {
        state.update(Message::RemoveFlight, app.ctx_mut());
    }
    state.update(Message::RemoveFlight, app.ctx_mut());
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
    state.update(Message::Seek(4.2), app.ctx_mut());
    assert_eq!(state.plot.hover_x(), Some(4.2));
    state.update(Message::Ground(GroundMessage::Hover(None)), app.ctx_mut());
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
        state.update(message, app.ctx_mut());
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

    state.update(Message::Plot(PlotMessage::Band(Some((1.0, 5.0)))), app.ctx_mut());
    let message = state.on_key(&enter, keyboard::Modifiers::empty(), app.ctx()).expect("a band is showing");
    state.update(message, app.ctx_mut());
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
    state.update(Message::Click(windy), app.ctx_mut());
    state.update(Message::Edit(Edit::Wind(9.0)), app.ctx_mut());
    let stored = |app: &App| app.ctx().doc.rocket().flights().iter().find(|f| f.id == windy).unwrap().conditions.wind_speed;
    assert_eq!(stored(&app), 9.0);
    assert!(app.ctx().doc.is_dirty() && app.ctx().doc.can_undo());
    assert!(!state.flight(nominal).unwrap().is_stale(state.revision(app.ctx())), "another flight's result is not stale");

    // Scrubbing one field is one step.
    state.update(Message::Edit(Edit::Wind(9.5)), app.ctx_mut());
    state.update(Message::Edit(Edit::Wind(10.0)), app.ctx_mut());
    app.ctx_mut().doc.seal();
    assert_eq!(app.ctx_mut().doc.undo().as_deref(), Some("Edit flight"));
    state.sync(app.ctx(), false);
    assert_eq!(state.flight(windy).unwrap().spec.wind_speed, 7.0, "undo brings the stored flight back, and the screen follows");
    assert_eq!(stored(&app), 7.0);
    assert!(app.ctx_mut().doc.redo().is_some());
    state.sync(app.ctx(), false);
    assert_eq!(state.flight(windy).unwrap().spec.wind_speed, 10.0);

    // Adding and removing are steps too.
    state.update(Message::AddFlight, app.ctx_mut());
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
    state.update(Message::Click(hot), app.ctx_mut());
    state.update(Message::Edit(Edit::Temperature(300.0)), app.ctx_mut());
    state.update(Message::AddFlight, app.ctx_mut());
    state.update(Message::Edit(Edit::Turbulence(bowshock_sim::Turbulence::High)), app.ctx_mut());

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
    state.update(Message::RenameInput("Cold day".into()), app.ctx_mut());
    state.update(Message::CancelRename, app.ctx_mut());
    assert_eq!(state.flight(id).unwrap().name, "Hot day");
    assert!(state.renaming.is_none());
    let _ = state.update(Message::StartRename(id), app.ctx_mut());
    state.update(Message::RenameInput("Cold day".into()), app.ctx_mut());
    state.update(Message::CommitRename, app.ctx_mut());
    assert_eq!(state.flight(id).unwrap().name, "Cold day");
    assert!(app.ctx().doc.rocket().flights().iter().any(|f| f.name == "Cold day"));
    assert_eq!(app.ctx_mut().doc.undo().as_deref(), Some("Rename flight"));
    state.sync(app.ctx(), false);
    assert_eq!(state.flight(id).unwrap().name, "Hot day");
}

/// The source keys of every panel of `state`'s layout.
fn sources(state: &State) -> Vec<Vec<&str>> {
    state.layout.panels.iter().map(|p| p.sources.iter().map(String::as_str).collect()).collect()
}

/// A click on the chrome of panel `panel`, as the plot canvas reports it.
fn click(state: &mut State, app: &mut App, panel: usize, action: PanelAction) {
    let chip = Rectangle::new(Point::new(100.0, 20.0), iced::Size::new(80.0, 18.0));
    let _ = state.update(Message::Plot(PlotMessage::Panel(panel, action, chip)), app.ctx_mut());
}

#[test]
fn a_new_screen_plots_the_flight_profile() {
    let app = App::with_example();
    let state = state_for(&app);
    assert_eq!(sources(&state), [["altitude"], ["vertical_velocity"], ["vertical_acceleration"]]);
    assert_eq!(Preset::of(&state.layout), Preset::FlightProfile);
    assert!(state.picker.is_none());
}

#[test]
fn choosing_a_source_in_the_picker_replaces_the_panels_source_as_one_undo_step() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let nominal = named(&state, "Nominal").id;
    fly(&mut state, app.ctx(), nominal);
    assert!(!app.ctx().doc.is_dirty());

    // The title opens the picker under its chip, in "primary" mode, with an empty search.
    click(&mut state, &mut app, 1, PanelAction::Pick);
    let picker = state.picker.as_ref().unwrap();
    assert_eq!((picker.panel, picker.mode, picker.query.as_str()), (1, Mode::Primary, ""));
    assert_eq!(picker.at, Point::new(100.0, 44.0));
    state.update(Message::PickerQuery("mach".into()), app.ctx_mut());
    assert_eq!(state.picker.as_ref().unwrap().query, "mach");

    state.update(Message::Layout(LayoutEdit::SetPrimary(1, "mach")), app.ctx_mut());
    assert!(state.picker.is_none(), "a choice closes the menu");
    assert_eq!(sources(&state), [vec!["altitude"], vec!["mach"], vec!["vertical_acceleration"]]);
    // The plots follow: the second panel is the Mach number of the run, and the document holds the layout.
    let group = state.shown.group.as_ref().unwrap();
    assert_eq!((group.panels[1].title.as_str(), group.panels[1].unit.as_str()), ("Mach number", ""));
    let max = group.panels[1].series[0].points.iter().map(|p| p.1).fold(0.0, f64::max);
    assert!((max - named(&state, "Nominal").run.as_ref().unwrap().result.summary.max_mach).abs() < 0.02, "{max}");
    assert_eq!(app.ctx().doc.rocket().plot_layout(), &state.layout);
    assert!(app.ctx().doc.is_dirty());
    // Changing the layout is not a change of the rocket: the run is still current.
    assert!(!state.flight(nominal).unwrap().is_stale(state.revision(app.ctx())));

    assert_eq!(app.ctx_mut().doc.undo().as_deref(), Some("Change plot source"));
    state.sync(app.ctx(), false);
    assert_eq!(sources(&state)[1], ["vertical_velocity"]);
    assert!(app.ctx_mut().doc.redo().is_some());
    state.sync(app.ctx(), false);
    assert_eq!(sources(&state)[1], ["mach"]);
}

#[test]
fn a_series_joins_only_with_the_same_unit_and_a_refusal_says_why() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let nominal = named(&state, "Nominal").id;
    fly(&mut state, app.ctx(), nominal);
    click(&mut state, &mut app, 0, PanelAction::AddSeries);
    assert_eq!(state.picker.as_ref().unwrap().mode, Mode::Add);

    // Ground distance is a length like altitude: it overlays.
    state.update(Message::Layout(LayoutEdit::ToggleSource(0, "ground_distance", layout::Side::Left)), app.ctx_mut());
    assert_eq!(sources(&state)[0], ["altitude", "ground_distance"]);
    let group = state.shown.group.as_ref().unwrap();
    assert_eq!(group.panels[0].title, "Distance");
    // A speed does not: nothing changes, nothing is written, and the status strip says why.
    let revision = app.ctx().doc.revision();
    state.update(Message::Layout(LayoutEdit::ToggleSource(0, "vertical_velocity", layout::Side::Left)), app.ctx_mut());
    assert_eq!(sources(&state)[0], ["altitude", "ground_distance"]);
    assert_eq!(app.ctx().doc.revision(), revision);
    let notice = app.ctx().notice.as_ref().map(|(text, _)| text.clone()).unwrap_or_default();
    assert!(notice.contains("Vertical velocity") && notice.contains("one y-axis"), "{notice}");
    // Toggling a source that is on the plot takes it off again.
    state.update(Message::Layout(LayoutEdit::ToggleSource(0, "ground_distance", layout::Side::Left)), app.ctx_mut());
    assert_eq!(sources(&state)[0], ["altitude"]);
}

#[test]
fn panels_are_added_moved_and_removed_through_the_document() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    state.update(Message::Layout(LayoutEdit::AddPanel), app.ctx_mut());
    assert_eq!(sources(&state).len(), 4);
    assert_eq!(app.ctx().doc.rocket().plot_layout().panels.len(), 4);

    // The chrome: the arrows move a panel, the cross removes it.
    click(&mut state, &mut app, 3, PanelAction::MoveUp);
    assert_eq!(sources(&state)[2], ["mach"]);
    click(&mut state, &mut app, 2, PanelAction::MoveDown);
    assert_eq!(sources(&state)[3], ["mach"]);
    click(&mut state, &mut app, 3, PanelAction::Remove);
    assert_eq!(sources(&state).len(), 3);
    assert_eq!(Preset::of(&state.layout), Preset::FlightProfile);
    assert!(state.picker.is_none());

    // The ends refuse to move, and the last panel stays.
    let revision = app.ctx().doc.revision();
    click(&mut state, &mut app, 0, PanelAction::MoveUp);
    assert_eq!(app.ctx().doc.revision(), revision);
    state.update(Message::Layout(LayoutEdit::Preset(Preset::Custom)), app.ctx_mut());
    assert_eq!(sources(&state), [["altitude"]]);
    click(&mut state, &mut app, 0, PanelAction::Remove);
    assert_eq!(sources(&state).len(), 1);
    assert!(app.ctx().notice.as_ref().is_some_and(|(text, _)| text.contains("last plot")));
}

#[test]
fn presets_set_the_layout_and_the_row_names_the_one_that_matches() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    for preset in [Preset::Aerodynamics, Preset::Forces, Preset::Stability, Preset::FlightProfile] {
        state.update(Message::Layout(LayoutEdit::Preset(preset)), app.ctx_mut());
        assert_eq!(state.layout, preset.layout());
        assert_eq!(Preset::of(&state.layout), preset);
    }
    // Editing a preset makes it Custom; choosing Custom while already custom changes nothing.
    state.update(Message::Layout(LayoutEdit::SetPrimary(0, "mach")), app.ctx_mut());
    assert_eq!(Preset::of(&state.layout), Preset::Custom);
    let revision = app.ctx().doc.revision();
    state.update(Message::Layout(LayoutEdit::Preset(Preset::Custom)), app.ctx_mut());
    assert_eq!(app.ctx().doc.revision(), revision);
}

#[test]
fn the_x_axis_is_one_undo_step_kept_by_presets_and_follows_the_units() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = named(&state, "Nominal").id;
    fly(&mut state, app.ctx(), id);
    state.update(Message::Layout(LayoutEdit::X(PlotX::Altitude)), app.ctx_mut());
    assert_eq!(app.ctx().doc.rocket().plot_layout().x, PlotX::Altitude);
    let apogee = named(&state, "Nominal").run.as_ref().unwrap().result.summary.apogee;
    assert!((state.plot.full().1 - apogee).abs() < 1.0, "{:?} vs {apogee}", state.plot.full());
    // A preset changes the panels, not what they are plotted against.
    state.update(Message::Layout(LayoutEdit::Preset(Preset::Forces)), app.ctx_mut());
    assert_eq!((state.layout.x, Preset::of(&state.layout)), (PlotX::Altitude, Preset::Forces));
    // In feet the zoom's full range is in feet too.
    app.ctx_mut().units = UnitSystem::FT_LB_S;
    state.sync(app.ctx(), false);
    assert!((state.plot.full().1 - apogee / 0.3048).abs() < 3.0, "{:?}", state.plot.full());
    let _ = app.update(crate::app::Message::Undo);
    let _ = app.update(crate::app::Message::Undo);
    assert_eq!(app.ctx().doc.rocket().plot_layout().x, PlotX::Time);
}

#[test]
fn the_layout_is_saved_with_the_file_and_loaded_back() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    state.update(Message::Layout(LayoutEdit::Preset(Preset::Stability)), app.ctx_mut());
    state.update(Message::Layout(LayoutEdit::ToggleSource(1, "stability_margin", layout::Side::Left)), app.ctx_mut());
    state.update(Message::Layout(LayoutEdit::AddPanel), app.ctx_mut());
    let layout = state.layout.clone();

    let path = std::env::temp_dir().join(format!("bowshock_plots_{}.bowshock", std::process::id()));
    app.ctx_mut().doc.save_as(&path, &bowshock_model::SaveInfo::anonymous()).expect("saves");
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(bowshock_model::MAGIC));
    let saved = bowshock_model::Rocket::from_bytes(&bytes).unwrap();
    assert!(saved.plot_layout().panels.iter().any(|p| p.sources.iter().any(|s| s == "cp_station")));

    let mut fresh = App::new();
    fresh.ctx_mut().doc.load(&path, |_| {}).expect("loads");
    let _ = std::fs::remove_file(&path);
    let mut loaded = State::new();
    loaded.sync(fresh.ctx(), true);
    assert_eq!(loaded.layout, layout);
    assert_eq!(sources(&loaded)[0], ["cg_station", "cp_station"]);

    // A new document goes back to the flight profile.
    app.ctx_mut().doc.new_document();
    state.sync(app.ctx(), true);
    assert_eq!(state.layout, PlotLayout::default());
}

#[test]
fn a_layout_from_a_newer_version_draws_what_it_knows() {
    let mut app = App::with_example();
    app.ctx_mut().doc.edit("Future plots", |r| {
        r.set_plot_layout(PlotLayout {
            panels: vec![
                bowshock_model::PlotPanel::new(&["future_channel", "mach"]),
                bowshock_model::PlotPanel::new(&["only_the_future"]),
                bowshock_model::PlotPanel::new(&["thrust", "mach"]),
            ],
            ..PlotLayout::default()
        })
    });
    let state = state_for(&app);
    assert_eq!(sources(&state), [vec!["mach"], vec!["thrust"]]);
}

#[test]
fn undoing_closes_the_picker_and_a_flight_can_be_overlaid_with_several_sources() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let (nominal, windy) = (named(&state, "Nominal").id, named(&state, "Windy").id);
    fly(&mut state, app.ctx(), nominal);
    fly(&mut state, app.ctx(), windy);
    // Nominal starts ticked; tick Windy too.
    state.update(Message::Tick(windy), app.ctx_mut());
    state.update(Message::Layout(LayoutEdit::ToggleSource(1, "air_speed", layout::Side::Left)), app.ctx_mut());
    assert_eq!(sources(&state)[1], ["vertical_velocity", "air_speed"]);
    // Two flights and two sources: four lines, colour by flight, style by source.
    let group = state.shown.group.as_ref().unwrap();
    assert_eq!(group.panels[1].series.len(), 4);
    let styles: Vec<_> = group.panels[1].series.iter().map(|s| (s.color, s.style)).collect();
    assert_eq!(styles[0].0, styles[1].0);
    assert_ne!(styles[0].0, styles[2].0);
    assert_ne!(styles[0].1, styles[1].1);
    assert_eq!(styles[0].1, styles[2].1);
    // Hover, zoom and the events of the reference are untouched by the layout.
    assert!(!group.events.is_empty() && group.right_margin == 0.0);

    click(&mut state, &mut app, 1, PanelAction::AddSeries);
    assert!(state.picker.is_some());
    assert!(app.ctx_mut().doc.undo().is_some());
    state.sync(app.ctx(), false);
    assert!(state.picker.is_none());
    assert_eq!(sources(&state)[1], ["vertical_velocity"]);
    // Esc closes it too.
    click(&mut state, &mut app, 0, PanelAction::Pick);
    assert!(state.dismiss_picker() && state.picker.is_none() && !state.dismiss_picker());
}

/// The ids of the example flights, in list order: Nominal, Windy, Hot day, Bigger motor.
fn ids_of(state: &State) -> [FlightId; 4] {
    let ids: Vec<FlightId> = state.flights.iter().map(|f| f.id).collect();
    ids.try_into().expect("the example stores four flights")
}

/// A click on flight `id` with `modifiers` held.
fn click_flight(state: &mut State, app: &mut App, id: FlightId, modifiers: keyboard::Modifiers) {
    state.update(Message::Modifiers(modifiers), app.ctx_mut());
    state.update(Message::Click(id), app.ctx_mut());
    state.update(Message::Modifiers(keyboard::Modifiers::empty()), app.ctx_mut());
}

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
    state.update(Message::SelectAll, app.ctx_mut());
    assert_eq!((state.primary(), state.edit_ids()), (windy, vec![nominal, windy, hot, bigger]));

    // The compare ticks are independent of the edit selection, both ways (the first flight starts ticked).
    assert_eq!(state.edit_ids().len(), 4);
    click_flight(&mut state, &mut app, hot, none);
    assert_eq!((state.ticked(), state.flight(nominal).unwrap().slot), (1, Some(1)), "selecting does not tick");

    // A selection survives edits to the list that keep its flights and drops the ones that went.
    click_flight(&mut state, &mut app, windy, command);
    state.update(Message::RemoveFlight, app.ctx_mut());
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
    state.update(Message::SelectAll, app.ctx_mut());
    let all = shared(&state, &app);
    assert_eq!((all.wind_speed, all.temperature), (None, None));
    let spec = Spec::default();
    assert_eq!(
        (all.rail_length, all.launch_angle, all.wind_from, all.turbulence, all.site_altitude, all.field_radius),
        (Some(spec.rail_length), Some(spec.launch_angle), Some(spec.wind_from), Some(spec.turbulence), Some(spec.site_altitude), Some(spec.field_radius))
    );

    // Setting the mixed field on every flight makes it shared.
    state.update(Message::Edit(Edit::Wind(4.0)), app.ctx_mut());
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
        state.update(Message::Edit(Edit::RailLength(v)), app.ctx_mut());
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
    state.update(Message::Edit(Edit::Wind(1.0)), app.ctx_mut());
    assert_eq!(app.ctx().doc.undo_label(), Some("Edit flight"));
}

/// Picking a site that rewrites a default temperature leaves no Typed or Imported source behind on it.
#[test]
fn a_site_that_rewrites_the_temperature_clears_its_source() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    let spec = |state: &State| state.flight(id).unwrap().spec.clone();
    state.update(Message::Edit(Edit::Temperature(288.15)), app.ctx_mut());
    state.flights.iter_mut().find(|f| f.id == id).unwrap().spec.provenance.0.temperature = Some(bowshock_model::ValueSource::typed());
    let far = sites::sites().iter().find(|s| s.name == "FAR (Mojave, CA)").unwrap();
    state.update(Message::Edit(Edit::Site(far.copy())), app.ctx_mut());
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
    state.update(Message::Edit(Edit::Site(far.copy())), app.ctx_mut());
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
    state.update(Message::CoordInput(false, "45.5".into()), app.ctx_mut());
    state.update(Message::CoordCommit, app.ctx_mut());
    assert_eq!(spec(&state).location, Some(bowshock_model::Location { latitude: 45.5, longitude: 0.0 }));
    assert_eq!(app.ctx().doc.undo_label(), Some("Set launch location"));
    let launch = bowshock_app_core::flight::launch_of(&spec(&state));
    assert!((launch.latitude.unwrap() - 45.5f64.to_radians()).abs() < 1e-12);
    state.update(Message::CoordInput(false, " ".into()), app.ctx_mut());
    state.update(Message::CoordCommit, app.ctx_mut());
    assert_eq!(spec(&state).location, None);

    // A wind profile is stored sorted and reaches the flight.
    let level = |altitude: f64, speed: f64| bowshock_model::WindLevel { altitude, speed, from: 0.0 };
    state.update(Message::Edit(Edit::WindLevels(vec![level(1000.0, 20.0), level(300.0, 8.0)])), app.ctx_mut());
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
    state.update(Message::ForecastOpen(true), app.ctx_mut());
    // No location: the fetch says what is missing instead of asking.
    state.update(Message::ForecastFetch, app.ctx_mut());
    assert_eq!(state.forecast.as_ref().unwrap().error.as_deref(), Some("Set the launch latitude and longitude first"));
    let f = forecast::parse(include_str!("../../../tests/data/openmeteo.json"), 622.0).unwrap();
    state.update(Message::ForecastDone(Ok(f.clone())), app.ctx_mut());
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
    assert_eq!(stored(&app).site, None);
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
    state.update(Message::ForecastOpen(true), app.ctx_mut());
    state.update(Message::ForecastDone(Ok(f.clone())), app.ctx_mut());
    let forecast_source = f.source.clone();
    // The same wind committed again is not an edit; the forecast stays the source.
    let wind = state.flight(nominal).unwrap().spec.wind_speed;
    state.update(Message::Edit(Edit::Wind(wind)), app.ctx_mut());
    assert_eq!(stored(&app).wind, Some(forecast_source.clone()));
    // A new temperature is typed and leaves the wind's source alone.
    state.update(Message::Edit(Edit::Temperature(300.0)), app.ctx_mut());
    assert_eq!(stored(&app).temperature, Some(bowshock_model::ValueSource::typed()));
    assert_eq!(stored(&app).wind, Some(forecast_source));
    // Changing the wind, a wind level or the place by hand is typed too.
    state.update(Message::Edit(Edit::Wind(wind + 1.0)), app.ctx_mut());
    assert_eq!(stored(&app).wind, Some(bowshock_model::ValueSource::typed()));
    state.update(Message::Edit(Edit::SiteAltitude(900.0)), app.ctx_mut());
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
    state.update(Message::Run, app.ctx_mut());
    let running = |state: &State, id| state.flight(id).unwrap().running;
    assert_eq!([nominal, windy, hot, bigger].map(|id| running(&state, id)), [false, true, false, true]);

    // One selected flight runs alone, as before.
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    state.update(Message::Run, app.ctx_mut());
    assert!(running(&state, nominal) && !running(&state, hot));

    // Remove takes every selected flight in one step; it never takes the last ones.
    click_flight(&mut state, &mut app, windy, keyboard::Modifiers::empty());
    click_flight(&mut state, &mut app, hot, keyboard::Modifiers::COMMAND);
    state.update(Message::RemoveFlight, app.ctx_mut());
    assert_eq!(state.flights.iter().map(|f| f.id).collect::<Vec<_>>(), vec![nominal, bigger]);
    assert_eq!(app.ctx().doc.undo_label(), Some("Remove flights"));
    state.update(Message::SelectAll, app.ctx_mut());
    state.update(Message::RemoveFlight, app.ctx_mut());
    assert_eq!(state.flights.len(), 2, "removing every flight is refused");
}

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
    state.update(Message::Edit(Edit::Drag(bowshock_model::DragSource::CfdTable)), app.ctx_mut());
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
    state.update(Message::Edit(Edit::Drag(bowshock_model::DragSource::CfdTable)), app.ctx_mut());
    assert!(state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
    state.update(Message::Edit(Edit::Drag(bowshock_model::DragSource::Extended)), app.ctx_mut());
    assert!(!state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));

    // Storing a table is not a document revision, but a flight on the CFD table goes stale (an Extended one does not).
    let geometry = current_geometry(&app);
    assert!(app.ctx_mut().doc.store_cfd_table(cfd_table(geometry)));
    assert!(!state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
    state.update(Message::Edit(Edit::Drag(bowshock_model::DragSource::CfdTable)), app.ctx_mut());
    fly(&mut state, app.ctx(), id);
    assert!(!state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
    assert!(app.ctx_mut().doc.store_cfd_table(cfd_table(geometry ^ 3)));
    assert!(state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
}

/// The example's fin group and a flight of it run on a fresh state: the pieces the cant tests share.
fn example_with_fins() -> (App, bowshock_model::PartId) {
    let mut app = App::with_example();
    let fins = app.ctx().doc.rocket().radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap();
    app.ctx_mut().selection = crate::app::Selection::Part(fins);
    (app, fins)
}

/// The roll of the nominal flight as the summary reports it: `(max roll rate rad/s, summary)`, flown on the document as it stands.
fn nominal_spin(app: &App) -> (f64, bowshock_sim::Summary) {
    let mut state = state_for(app);
    let nominal = named(&state, "Nominal").id;
    fly(&mut state, app.ctx(), nominal);
    let summary = named(&state, "Nominal").run.as_ref().unwrap().result.summary.clone();
    (summary.max_roll_rate, summary)
}

#[test]
fn a_cant_typed_in_the_inspector_is_one_undo_step_and_the_next_flight_spins_clockwise_seen_from_behind() {
    use crate::app::Message as AppMessage;
    use bowshock_build::build::inspector::{Field, Message as Inspector, State as InspectorState};
    use bowshock_model::Dim;

    let (mut app, fins) = example_with_fins();
    let cant = |app: &App| app.ctx().doc.rocket().radial(fins).unwrap().cant;
    let mut state = state_for(&app);
    let nominal = named(&state, "Nominal").id;
    fly(&mut state, app.ctx(), nominal);
    assert_eq!(named(&state, "Nominal").run.as_ref().unwrap().result.summary.max_roll_rate, 0.0, "straight fins do not spin it");
    assert!(!named(&state, "Nominal").is_stale(state.stamp(app.ctx(), &named(&state, "Nominal").spec)));

    // Typing 3 and Enter is one commit, one undo step.
    let mut inspector = InspectorState::new();
    let _ = inspector.update(Inspector::Edit(Field::Dim(Dim::Cant), 3.0_f64.to_radians(), false), &mut app.build_ctx());
    app.sync();
    assert!((cant(&app) - 3.0_f64.to_radians()).abs() < 1e-12);

    // The result that was on show is out of date, and the next flight carries the cant into the simulation as a positive roll.
    assert!(named(&state, "Nominal").is_stale(state.stamp(app.ctx(), &named(&state, "Nominal").spec)));
    let spec = named(&state, "Nominal").spec.clone();
    let (input, _) = bowshock_app_core::flight::prepare(app.ctx(), &spec).expect("flies");
    assert!(input.vehicle.fin_sets.iter().all(|f| (f.cant - 3.0_f64.to_radians()).abs() < 1e-12), "{:?}", input.vehicle.fin_sets);
    let (max, summary) = nominal_spin(&app);
    // A 3 inch rocket on an H128W with 3 degrees of cant turns at about 20 turns a second at burnout: over a thousand rpm,
    // clockwise (positive) seen from behind, and more than the pitch frequency: it passes through it spinning up.
    assert!(max > 0.0 && format::rpm(max) > 500.0 && format::rpm(max) < 3000.0, "{} rpm", format::rpm(max));
    assert!(summary.roll_rate_at_burnout > 0.9 * max && format::spin_sense(max) == "CW");
    assert!(summary.roll_resonance.is_some_and(|r| r.crossed), "{:?}", summary.roll_resonance);

    // One undo puts the fins straight, and the flight stops spinning with them.
    let _ = app.update(AppMessage::Undo);
    assert_eq!(cant(&app), 0.0);
    assert_eq!(nominal_spin(&app).0, 0.0);
    let _ = app.update(AppMessage::Redo);
    assert!((cant(&app) - 3.0_f64.to_radians()).abs() < 1e-12);

    // Scrubbing the field is live edits that merge, then the commit of the value the scrub ended on: still one step.
    let _ = app.update(AppMessage::Undo);
    assert_eq!(cant(&app), 0.0);
    for degrees in [1.0, 2.0, 4.0] {
        let _ = inspector.update(Inspector::Edit(Field::Dim(Dim::Cant), f64::to_radians(degrees), true), &mut app.build_ctx());
    }
    let _ = inspector.update(Inspector::Edit(Field::Dim(Dim::Cant), 4.0_f64.to_radians(), false), &mut app.build_ctx());
    app.sync();
    assert!((cant(&app) - 4.0_f64.to_radians()).abs() < 1e-12);
    let _ = app.update(AppMessage::Undo);
    assert_eq!(cant(&app), 0.0, "the whole scrub is one step");
}

#[test]
fn the_other_way_of_cant_spins_the_other_way_and_fin_b_alone_a_third_as_fast() {
    use bowshock_build::build::inspector::{Field, Message as Inspector, State as InspectorState};
    use bowshock_model::Dim;

    let (mut app, fins) = example_with_fins();
    let cant_field = Field::Dim(Dim::Cant);
    let mut inspector = InspectorState::new();
    let mut send = |app: &mut App, message: Inspector| {
        let _ = inspector.update(message, &mut app.build_ctx());
        app.sync();
    };
    send(&mut app, Inspector::Edit(cant_field, 2.0_f64.to_radians(), false));
    let all = nominal_spin(&app).0;
    send(&mut app, Inspector::Edit(cant_field, -2.0_f64.to_radians(), false));
    let back = nominal_spin(&app).0;
    assert!(all > 0.0 && (back + all).abs() < 1e-6 * all, "{all} {back}");

    // Straight fins again, then Unlink the Cant of fin B (the copy the header letter shows) and cant that fin alone: the three
    // fins share one geometry and one roll damping, so a third of the forcing makes a third of the spin.
    send(&mut app, Inspector::Edit(cant_field, 0.0, false));
    app.ctx_mut().symmetry.instance = Some((fins, 1));
    send(&mut app, Inspector::Unlink(cant_field));
    send(&mut app, Inspector::Edit(cant_field, 2.0_f64.to_radians(), false));
    let rocket = app.ctx().doc.rocket();
    let group = rocket.radial(fins).unwrap();
    assert_eq!((group.effective(0).cant, group.effective(1).cant, group.effective(2).cant), (0.0, 2.0_f64.to_radians(), 0.0));
    let one = nominal_spin(&app).0;
    assert!((one / all - 1.0 / 3.0).abs() < 0.01, "{one} vs {all}");
}

/// A dropped stage for the flight tests: a booster separated at 1.6 s that lands at 8 s.
fn booster() -> bowshock_sim::Branch {
    use bowshock_sim::{Branch, BranchSummary, Event, EventKind, Sample, Trajectory};
    let sample = |t: f64, altitude: f64| Sample { t, altitude, position: [t, 0.0, altitude], ..Sample::default() };
    let event = |t, kind| Event { t, kind, altitude: 0.0, stage: None };
    Branch {
        name: "Booster".into(),
        kind: Default::default(),
        canopies: Vec::new(),
        stage: 0,
        start: 1.6,
        trajectory: Trajectory {
            samples: vec![sample(1.6, 100.0), sample(4.0, 150.0), sample(8.0, 0.0)],
            events: vec![event(1.6, EventKind::Separation), event(8.0, EventKind::Landing)],
        },
        summary: BranchSummary { flight_time: 8.0, ..BranchSummary::default() },
    }
}

#[test]
fn a_dropped_stage_is_drawn_with_its_flight_and_the_header_toggle_hides_it() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.flights[0].id;
    fly(&mut state, app.ctx(), id);
    // A single-stage flight has nothing dropped: no toggle, no extra lines, no strip row, one ground track.
    assert!(!state.shown.has_dropped);
    let lines = |state: &State| state.shown.group.as_ref().unwrap().panels[0].series.len();
    let before = lines(&state);
    assert_eq!(state.shown.ground.tracks.len(), 1);
    assert!(state.shown.group.as_ref().unwrap().rows.is_empty());

    // Give the run a booster: its lines, a strip row and a ground track join the flight's.
    let mut run = state.flights[0].run.clone().unwrap();
    let mut result = (*run.result).clone();
    result.branches.push(booster());
    run.result = Arc::new(result);
    state.flights[0].run = Some(run);
    state.rebuild();
    assert!(state.shown.has_dropped && state.dropped);
    assert!(lines(&state) > before);
    assert_eq!(state.shown.group.as_ref().unwrap().rows.len(), 1);
    assert_eq!(state.shown.ground.tracks.len(), 2);

    // The header toggle hides the lines and the row; the ground track keeps the landing.
    state.update(Message::Dropped(false), app.ctx_mut());
    assert_eq!(lines(&state), before);
    assert!(state.shown.group.as_ref().unwrap().rows.is_empty());
    assert_eq!(state.shown.ground.tracks.len(), 2);

    // A click on the booster's landing selects the flight it was dropped from.
    state.select_only(ids_of(&state)[1]);
    state.update(Message::Ground(GroundMessage::Select(1)), app.ctx_mut());
    assert_eq!(state.selected_id(), id);
}

#[test]
fn the_centre_keeps_the_view_chosen_when_a_run_lands_and_the_panels_remember_their_sections() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    assert_eq!(state.view, CentreView::Plots);
    state.update(Message::View(CentreView::Map), app.ctx_mut());
    let id = state.flights[0].id;
    fly(&mut state, app.ctx(), id);
    assert_eq!(state.view, CentreView::Map);
    // Undo and redo (an outside change of the document) keep it too.
    state.update(Message::AddFlight, app.ctx_mut());
    app.ctx_mut().doc.undo();
    state.sync(app.ctx(), false);
    assert_eq!(state.view, CentreView::Map);

    // The results are an accordion: the first section is open until another is chosen, and that one stays.
    assert_eq!(state.results.open("results", Some("apogee")), Some("apogee"));
    state.update(Message::Section(bowshock_ui::widgets::accordion::Message::Set { key: "results", open: Some("ascent") }), app.ctx_mut());
    assert_eq!(state.results.open("results", Some("apogee")), Some("ascent"));
    state.update(Message::Disclose("launch"), app.ctx_mut());
    assert!(state.disclosed.is_open("launch") && !state.disclosed.is_open("site"));

    state.update(Message::ConditionsOpen(false), app.ctx_mut());
    state.update(Message::SummaryOpen(false), app.ctx_mut());
    assert!(!state.conditions_open && !state.summary_open);
}

#[test]
fn any_source_can_be_the_x_axis_and_a_right_axis_takes_another_unit() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.flights[0].id;
    fly(&mut state, app.ctx(), id);
    state.update(Message::Layout(LayoutEdit::XKey("total_velocity")), app.ctx_mut());
    assert_eq!(app.ctx().doc.rocket().plot_layout().x_key.as_deref(), Some("total_velocity"));
    assert_eq!(app.ctx().doc.undo_label(), Some("Set plot x axis"));
    assert_eq!(state.shown.group.as_ref().unwrap().x.title(), "Total velocity · m/s");
    // A preset keeps the x source; a PlotX choice replaces it.
    state.update(Message::Layout(LayoutEdit::X(PlotX::Mach)), app.ctx_mut());
    assert_eq!((state.layout.x, state.layout.x_key.clone()), (PlotX::Mach, None));
    state.update(Message::Layout(LayoutEdit::X(PlotX::Time)), app.ctx_mut());

    // A speed on the right of the altitude plot: a second axis, one undo step.
    state.update(Message::Layout(LayoutEdit::ToggleSource(0, "total_velocity", layout::Side::Right)), app.ctx_mut());
    assert_eq!(state.layout.panels[0].right, ["total_velocity"]);
    let panel = &state.shown.group.as_ref().unwrap().panels[0];
    let right = panel.right.as_ref().expect("a right axis");
    assert_eq!((right.unit.as_str(), right.series.len()), ("m/s", 1));
    app.ctx_mut().doc.undo();
    state.sync(app.ctx(), false);
    assert!(state.shown.group.as_ref().unwrap().panels[0].right.is_none());
}

#[test]
fn plot_views_are_saved_in_the_document_applied_and_undone() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    state.update(Message::Layout(LayoutEdit::Preset(Preset::Forces)), app.ctx_mut());
    let forces = state.layout.clone();
    state.update(Message::StartSaveView, app.ctx_mut());
    state.update(Message::ViewName("  Forces view ".into()), app.ctx_mut());
    state.update(Message::CommitSaveView, app.ctx_mut());
    assert!(state.naming_view.is_none());
    let views = app.ctx().doc.rocket().plot_views().to_vec();
    assert_eq!((views.len(), views[0].name.as_str()), (1, "Forces view"));
    assert_eq!(app.ctx().doc.undo_label(), Some("Save plot view"));
    // An empty name saves nothing.
    state.update(Message::StartSaveView, app.ctx_mut());
    state.update(Message::CommitSaveView, app.ctx_mut());
    assert_eq!(app.ctx().doc.rocket().plot_views().len(), 1);

    state.update(Message::Layout(LayoutEdit::Preset(Preset::Aerodynamics)), app.ctx_mut());
    assert_ne!(state.layout, forces);
    state.update(Message::ApplyView(0), app.ctx_mut());
    assert_eq!(state.layout, forces);
    assert_eq!(app.ctx().doc.undo_label(), Some("Apply plot view"));
    app.ctx_mut().doc.undo();
    state.sync(app.ctx(), false);
    assert_ne!(state.layout, forces);

    state.update(Message::DeleteView(0), app.ctx_mut());
    assert!(app.ctx().doc.rocket().plot_views().is_empty());
    app.ctx_mut().doc.undo();
    assert_eq!(app.ctx().doc.rocket().plot_views().len(), 1);
}

#[test]
fn the_replay_opens_at_its_own_time_and_steps_finely_and_by_event() {
    use bowshock_simulate::simulate::replay::ReplayMsg;
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.flights[0].id;
    fly(&mut state, app.ctx(), id);
    // A seek on the plots does not carry into a 3D view that is not showing.
    state.update(Message::Seek(30.0), app.ctx_mut());
    state.update(Message::View(CentreView::ThreeD), app.ctx_mut());
    state.sync(app.ctx(), false);
    assert_eq!(state.replay.t, 0.0);
    // While it shows, a result number moves it.
    state.update(Message::Seek(5.0), app.ctx_mut());
    assert_eq!(state.replay.t, 5.0);
    // The keys: a fine step, a coarse one, the next and previous event, home.
    let key = |state: &State, ctx: &Ctx, named, shift| {
        let modifiers = if shift { keyboard::Modifiers::SHIFT } else { keyboard::Modifiers::empty() };
        state.on_key(&keyboard::Key::Named(named), modifiers, ctx)
    };
    use keyboard::key::Named;
    let step = key(&state, app.ctx(), Named::ArrowRight, false).expect("a step");
    state.update(step, app.ctx_mut());
    assert!((state.replay.t - 5.1).abs() < 1e-9);
    let back = key(&state, app.ctx(), Named::ArrowLeft, true).expect("a step back");
    state.update(back, app.ctx_mut());
    assert!((state.replay.t - 4.1).abs() < 1e-9);
    let apogee = state.flights[0].run.as_ref().unwrap().result.summary.time_to_apogee;
    state.update(Message::Replay(ReplayMsg::Event(true)), app.ctx_mut());
    // The next event after 4.1 s (the ejection charge, 8 s after burnout, then the apogee).
    let events: Vec<f64> = state.flights[0].run.as_ref().unwrap().result.trajectory.events.iter().map(|e| e.t).collect();
    assert!(
        events.iter().any(|t| (state.replay.t - t).abs() < 1e-6) && state.replay.t > 4.1 && state.replay.t <= apogee + 1e-6,
        "{} vs apogee {apogee}",
        state.replay.t
    );
    state.update(Message::Replay(ReplayMsg::Event(false)), app.ctx_mut());
    assert!(state.replay.t < apogee && state.replay.t > 0.0, "the burnout before it");
    let home = key(&state, app.ctx(), Named::Home, false).expect("home");
    state.update(home, app.ctx_mut());
    assert_eq!(state.replay.t, 0.0);
    // Away from the 3D view the keys are not the replay's.
    state.update(Message::View(CentreView::Plots), app.ctx_mut());
    assert!(key(&state, app.ctx(), Named::ArrowRight, false).is_none());
}

/// Satellite imagery follows the site and the setting: none in a session that neither downloads nor keeps a cache (tests, a
/// headless drive), none at a site without a location or with Preferences > Satellite imagery off. A tile delivered as fetched
/// lands under the map with its credit; a fetch for an earlier site is dropped. Nothing here touches the network.
#[test]
fn satellite_imagery_follows_the_site_and_the_setting() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    state.update(Message::View(CentreView::Map), app.ctx_mut());
    let _ = state.refresh(app.ctx());
    assert!(!state.imagery.is_on(), "a test session has no imagery");
    // A session with a cache (as the windowed app has) but no location: still none.
    app.ctx_mut().env.imagery_cache = Some(std::env::temp_dir().join(format!("bowshock-imagery-state-{}", std::process::id())));
    state.update(Message::Edit(Edit::Latitude(None)), app.ctx_mut());
    state.sync(app.ctx(), false);
    let _ = state.refresh(app.ctx());
    assert!(!state.imagery.is_on() && state.imagery_note(None).is_none());
    // Cape Canaveral: the map asks for its tiles.
    state.update(Message::Edit(Edit::Latitude(Some(28.61))), app.ctx_mut());
    state.update(Message::Edit(Edit::Longitude(Some(-80.60))), app.ctx_mut());
    state.sync(app.ctx(), false);
    let _ = state.refresh(app.ctx());
    assert!(state.imagery.is_on());
    assert_eq!(state.imagery_note(None).as_deref(), Some("Loading satellite imagery…"));
    let (x, y) = imagery::tile_xy(28.61, -80.60, 15);
    let key = imagery::TileKey { z: 15, x: x as u32, y: y as u32 };
    let tile = imagery::Outcome::Tile(imagery::Source::Usgs, imagery::Pixels(vec![90; (imagery::TILE_PX * imagery::TILE_PX * 4) as usize]));
    state.update(Message::Imagery(state.imagery.serial() - 1, key, Some(tile.clone())), app.ctx_mut());
    assert!(state.imagery.map_tiles().is_empty(), "a tile fetched for an earlier site is dropped");
    state.update(Message::Imagery(state.imagery.serial(), key, Some(tile)), app.ctx_mut());
    assert_eq!(state.imagery.map_tiles().len(), 1);
    assert!(state.imagery_note(None).is_some_and(|n| n.starts_with("Imagery: USGS")));
    // The map reports what it shows; the 3D view drapes the same site.
    let region = ground_track::initial_region(&state.shown.ground, iced::Size::new(400.0, 300.0));
    state.update(Message::Ground(GroundMessage::Region(region)), app.ctx_mut());
    assert_eq!(state.imagery.map_region(), Some(region));
    state.update(Message::View(CentreView::ThreeD), app.ctx_mut());
    let _ = state.refresh(app.ctx());
    assert!(state.imagery.ground().is_some());
    // Switched off in Preferences: gone.
    app.ctx_mut().satellite_imagery = false;
    let _ = state.refresh(app.ctx());
    assert!(!state.imagery.is_on() && state.imagery.map_tiles().is_empty() && state.imagery.ground().is_none());
}

/// A flight at a site with a location flies over its terrain once that has arrived, over flat ground before;
/// the terrain's arrival makes a flat run stale; the flight lands on the terrain; `From terrain` takes the pad's height as the
/// site altitude; the 3D replay lands its rig on the same ground. Terrain off brings flat ground back. No network.
#[test]
fn flights_land_on_the_sites_terrain_once_it_has_arrived() {
    use bowshock_sim::terrain::Terrain;
    let mut app = App::with_example();
    let mut state = state_for(&app);
    app.ctx_mut().env.imagery_cache = Some(std::env::temp_dir().join(format!("bowshock-terrain-state-{}", std::process::id())));
    let site = bowshock_model::Location { latitude: 39.75, longitude: -105.2 };
    state.update(Message::Edit(Edit::Latitude(Some(site.latitude))), app.ctx_mut());
    state.update(Message::Edit(Edit::Longitude(Some(site.longitude))), app.ctx_mut());
    state.sync(app.ctx(), false);
    let _ = state.refresh(app.ctx());
    let id = state.selected_id();
    let spec = state.flight(id).unwrap().spec.clone();
    assert!(matches!(state.terrain_for(app.ctx(), &spec), (None, true)), "waiting for the terrain: flat ground for now");
    fly(&mut state, app.ctx(), id);
    let flat_stamp = state.stamp(app.ctx(), &spec);
    assert!(!state.flight(id).unwrap().is_stale(flat_stamp));

    // The terrain arrives: a slope rising 0.2 m per metre to the east, on a pad 1888 m up.
    let slope = Arc::new(Terrain::sampled(1888.0, 20_000.0, |e, _| 0.2 * e));
    state.update(Message::TerrainBuilt(terrain::site_key(site), Some(slope.clone())), app.ctx_mut());
    assert!(state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &spec)), "a flat run goes stale when the terrain lands");
    let (terrain, waiting) = state.terrain_for(app.ctx(), &spec);
    assert!(!waiting && terrain.as_ref().is_some_and(|t| t.id() == slope.id()));

    // Flown again it lands on the slope.
    let (mut input, _) = bowshock_app_core::flight::prepare(app.ctx(), &spec).unwrap();
    input.terrain = terrain;
    let result = bowshock_sim::simulate(&input);
    let last = result.trajectory.samples.last().unwrap();
    assert!((last.position[2] - 0.2 * last.position[0]).abs() < 0.01, "on the slope: {:?}", last.position);
    let flat = state.flight(id).unwrap().run.as_ref().unwrap().result.summary.flight_time;
    assert_ne!(result.summary.flight_time, flat);

    // `From terrain`: the site altitude becomes the pad's height above sea level.
    state.update(Message::SiteFromTerrain, app.ctx_mut());
    state.sync(app.ctx(), false);
    assert_eq!(state.flight(id).unwrap().spec.site_altitude, 1888.0);

    // The 3D replay lands its rig on the same ground.
    state.update(Message::View(CentreView::ThreeD), app.ctx_mut());
    state.sync(app.ctx(), false);
    assert_eq!(state.replay_terrain(app.ctx()).map(|t| t.id()), Some(slope.id()));
    assert!(state.terrain_line(app.ctx()).is_some_and(|l| l.starts_with("Terrain: Mapzen")));

    // Terrain off: flat ground again.
    app.ctx_mut().terrain = false;
    let spec = state.flight(id).unwrap().spec.clone();
    assert!(matches!(state.terrain_for(app.ctx(), &spec), (None, false)));
    assert!(state.replay_terrain(app.ctx()).is_none() && state.terrain_line(app.ctx()).is_none());
}

/// The load on each joint that opens in a run is worked out once and kept, and the summary has two rows for each (the charge, and
/// what it asks of the pins).
#[test]
fn a_run_has_the_load_on_each_joint_that_opens_and_the_summary_shows_it() {
    let app = App::with_example();
    let mut state = state_for(&app);
    let id = state.flight_ids()[0];
    fly(&mut state, app.ctx(), id);
    let run = state.flight(id).unwrap().run.as_ref().unwrap();
    let loads = ejection::loads(run, app.ctx());
    assert!(!loads.is_empty(), "the example's chute opens a joint");
    assert!(loads.iter().all(|r| r.open_at > 0.0 && r.load.peak.is_finite() && r.load.peak >= 0.0));
    assert!(std::rc::Rc::ptr_eq(&loads, &ejection::loads(run, app.ctx())), "kept for as long as the run lives");
    assert_eq!(results::ejection_rows(run, app.ctx()).len(), 2 * loads.len());
}

/// A scratch file for the user sites of one test.
fn sites_file(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bowshock_user_sites_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir.join("sites.toml")
}

#[test]
fn a_typed_place_is_saved_as_a_site_and_flights_keep_a_copy() {
    let path = sites_file("save");
    let mut app = App::with_example();
    app.ctx_mut().user_sites = bowshock_app_core::user_sites::UserSites::at(Some(path.clone()));
    let mut state = state_for(&app);
    let [nominal, ..] = ids_of(&state);
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    let spec = |state: &State| state.flight(nominal).unwrap().spec.clone();
    state.update(Message::Edit(Edit::Latitude(Some(36.5))), app.ctx_mut());
    state.update(Message::Edit(Edit::Longitude(Some(-101.25))), app.ctx_mut());
    state.update(Message::Edit(Edit::SiteAltitude(640.0)), app.ctx_mut());
    assert_eq!(spec(&state).site, None, "a typed place is custom");
    let place = bowshock_model::SiteCopy {
        name: String::new(),
        latitude: 36.5,
        longitude: -101.25,
        altitude: 640.0,
        organiser: None,
        waiver_ft: None,
        note: None,
        origin: bowshock_model::SiteOrigin::User,
    };
    state.update(Message::SaveSiteOpen(place), app.ctx_mut());
    state.update(Message::SaveSiteName("  Back forty ".into()), app.ctx_mut());
    state.update(Message::SaveSiteCommit, app.ctx_mut());
    let saved = app.ctx().user_sites.sites();
    assert_eq!(saved.len(), 1);
    assert_eq!((saved[0].name.as_str(), saved[0].latitude, saved[0].altitude), ("Back forty", 36.5, 640.0));
    assert!(std::fs::read_to_string(&path).unwrap().contains("Back forty"), "the file has it");
    let s = spec(&state);
    assert_eq!(s.site.as_ref().map(|c| (c.name.as_str(), c.origin)), Some(("Back forty", bowshock_model::SiteOrigin::User)));
    assert_eq!((s.location, s.site_altitude), (Some(bowshock_model::Location { latitude: 36.5, longitude: -101.25 }), 640.0), "saving moves nothing");
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::User(0));

    // A name that is taken is refused and the prompt stays open.
    state.update(Message::SaveSiteOpen(bowshock_model::SiteCopy { name: String::new(), ..s.site.clone().unwrap() }), app.ctx_mut());
    state.update(Message::SaveSiteName("back FORTY".into()), app.ctx_mut());
    state.update(Message::SaveSiteCommit, app.ctx_mut());
    assert_eq!(app.ctx().user_sites.sites().len(), 1);

    // Rename and delete rewrite the file.
    state.update(Message::SiteRename(0), app.ctx_mut());
    state.update(Message::SiteRenameInput("Front forty".into()), app.ctx_mut());
    state.update(Message::SiteRenameCommit, app.ctx_mut());
    assert!(std::fs::read_to_string(&path).unwrap().contains("Front forty"));
    state.update(Message::SiteDelete(0), app.ctx_mut());
    assert!(app.ctx().user_sites.sites().is_empty());
    assert!(!std::fs::read_to_string(&path).unwrap().contains("forty"));
    // The flight did not move: its copy now belongs to the rocket alone.
    let s = spec(&state);
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::InRocket);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_site_the_lists_lack_stays_in_the_rocket_and_can_be_saved_to_my_sites() {
    let path = sites_file("rocket");
    let mut app = App::with_example();
    app.ctx_mut().user_sites = bowshock_app_core::user_sites::UserSites::at(Some(path.clone()));
    let mut flights = app.ctx().doc.rocket().flights().to_vec();
    let copy = bowshock_model::SiteCopy {
        name: "Cousin's pasture".to_string(),
        latitude: 41.2,
        longitude: -96.1,
        altitude: 330.0,
        organiser: Some("The cousins".to_string()),
        waiver_ft: Some(2000.0),
        note: None,
        origin: bowshock_model::SiteOrigin::User,
    };
    flights[0].conditions.site = Some(copy.clone());
    flights[0].conditions.location = Some(bowshock_model::Location { latitude: 41.2, longitude: -96.1 });
    flights[0].conditions.site_altitude = 330.0;
    app.ctx_mut().doc.edit("Load site", |r| r.set_flights(flights));
    let mut state = state_for(&app);
    let [first, ..] = ids_of(&state);
    let s = state.flight(first).unwrap().spec.clone();
    assert_eq!(s.site, Some(copy.clone()));
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::InRocket);

    state.update(Message::SaveSiteOpen(copy), app.ctx_mut());
    let saved = app.ctx().user_sites.sites();
    assert_eq!(saved.len(), 1, "saved under its own name without asking");
    assert_eq!((saved[0].organiser.as_deref(), saved[0].waiver_ft), (Some("The cousins"), Some(2000.0)));
    let s = state.flight(first).unwrap().spec.clone();
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::User(0));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn editing_a_flight_at_my_site_offers_to_update_it_and_a_taken_name_replaces_it() {
    let path = sites_file("update");
    let mut app = App::with_example();
    app.ctx_mut().user_sites = bowshock_app_core::user_sites::UserSites::at(Some(path.clone()));
    let site = bowshock_app_core::user_sites::UserSite {
        name: "Back forty".to_string(),
        latitude: 36.5,
        longitude: -101.25,
        altitude: 640.0,
        organiser: Some("Club".to_string()),
        waiver_ft: None,
        note: None,
    };
    app.ctx_mut().user_sites.add(site.clone()).unwrap();
    let mut state = state_for(&app);
    let [nominal, ..] = ids_of(&state);
    click_flight(&mut state, &mut app, nominal, keyboard::Modifiers::empty());
    let spec = |state: &State| state.flight(nominal).unwrap().spec.clone();
    state.update(Message::PickSite(bowshock_simulate::simulate::SitePick::User(0)), app.ctx_mut());
    assert_eq!(spec(&state).site, Some(site.copy()));

    // Moving the altitude makes it custom, and remembers the site it left.
    state.update(Message::Edit(Edit::SiteAltitude(700.0)), app.ctx_mut());
    assert_eq!(spec(&state).site, None);
    let s = spec(&state);
    let place = bowshock_model::SiteCopy { name: "Back forty".to_string(), altitude: s.site_altitude, ..site.copy() };
    let place = bowshock_model::SiteCopy { latitude: s.location.unwrap().latitude, longitude: s.location.unwrap().longitude, ..place };
    app.ctx_mut().doc.seal();
    state.update(Message::SiteUpdate(place), app.ctx_mut());
    let saved = &app.ctx().user_sites.sites()[0];
    assert_eq!((saved.altitude, saved.organiser.as_deref()), (700.0, Some("Club")), "the place is replaced, the organiser kept");
    assert_eq!(app.ctx().user_sites.sites().len(), 1);
    let s = spec(&state);
    assert_eq!(s.site.as_ref().map(|c| (c.name.as_str(), c.altitude)), Some(("Back forty", 700.0)), "the flight is at the updated site");
    let resolved = sites::resolve(sites::sites(), app.ctx().user_sites.sites(), s.location, s.site_altitude, s.site.as_ref());
    assert_eq!(resolved.chosen, sites::Chosen::User(0));

    // A new place saved under the name of one of my sites replaces it.
    state.update(Message::Edit(Edit::Latitude(Some(40.0))), app.ctx_mut());
    let place = bowshock_model::SiteCopy { name: String::new(), latitude: 40.0, ..s.site.clone().unwrap() };
    state.update(Message::SaveSiteOpen(place), app.ctx_mut());
    state.update(Message::SaveSiteName("BACK forty".into()), app.ctx_mut());
    state.update(Message::SaveSiteCommit, app.ctx_mut());
    assert_eq!(app.ctx().user_sites.sites().len(), 1);
    assert_eq!(app.ctx().user_sites.sites()[0].latitude, 40.0);
    assert_eq!(spec(&state).site.as_ref().map(|c| c.latitude), Some(40.0));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// The band of a finished run lands on the run it was flown for, brackets the flight, and a study of a replaced run is dropped; the
/// example flies inside what the model has data for, so it carries no notices.
#[test]
fn a_finished_run_gets_its_uncertainty_band_and_the_example_stays_inside_the_envelope() {
    use bowshock_simulate::simulate::BandDone;
    let mut app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    fly(&mut state, app.ctx(), id);
    let run = state.flight(id).unwrap().run.as_ref().unwrap();
    assert!(run.notices.is_empty(), "{:?}", run.notices);
    assert!(run.band.is_none() && !run.band_running);
    let (ticket, apogee) = (run.ticket, run.result.summary.apogee);
    assert_eq!(ticket, state.flight(id).unwrap().ticket);

    // The study the app starts after the result lands: flown here the way the worker does.
    let (input, _) = bowshock_app_core::flight::prepare(app.ctx(), &state.flight(id).unwrap().spec).unwrap();
    let band = bowshock_app_core::uncertainty::band(&input, 30);
    let done = |ticket| Message::Band(BandDone { flight: id, ticket, band: Some(band.clone()) });
    state.update(done(ticket + 1), app.ctx_mut());
    assert!(state.flight(id).unwrap().run.as_ref().unwrap().band.is_none(), "a study of another launch is ignored");
    state.update(done(ticket), app.ctx_mut());
    let run = state.flight(id).unwrap().run.as_ref().unwrap();
    let got = run.band.as_ref().expect("stored");
    assert!(got.apogee.low < apogee && apogee < got.apogee.high, "{got:?} against {apogee}");
    assert_eq!(got.runs, 30);
    // Each canopy of the flight has the range of its own rate, around the nominal one.
    let rates = &run.result.summary.descent_rates;
    assert!(!rates.is_empty() && got.descent.len() == rates.len(), "{:?} against {rates:?}", got.descent);
    for ((name, i), (n, rate)) in got.descent.iter().zip(rates) {
        assert!(name == n && i.low < *rate && *rate < i.high, "{name}: {i:?} against {rate}");
    }

    // Edit the document: the result is stale, and so is the band (faint with the numbers; nothing recomputes it).
    app.ctx_mut().doc.edit("Rename", |r| r.name = "Other".into());
    assert!(state.flight(id).unwrap().is_stale(state.stamp(app.ctx(), &state.flight(id).unwrap().spec)));
}

/// A flight that goes faster than the model's data says so, as notices on the run and not as an error: the severity is untouched.
#[test]
fn a_supersonic_flight_carries_envelope_notices_and_stays_ok() {
    use bowshock_app_core::envelope::Kind;
    let app = App::with_example();
    let mut state = state_for(&app);
    let id = state.primary();
    let motor = app.ctx().physics.motors().find("M1650LC").expect("the catalogue has it").clone();
    let flight = state.flights.iter_mut().find(|f| f.id == id).unwrap();
    flight.spec.motor = MotorChoice::Motor(bowshock_sim::from_model::motor_ref(&motor));
    fly(&mut state, app.ctx(), id);
    let run = state.flight(id).unwrap().run.as_ref().unwrap();
    let kinds: Vec<Kind> = run.notices.iter().map(|n| n.kind).collect();
    assert!(run.result.summary.max_mach > 2.5, "mach {}", run.result.summary.max_mach);
    assert_eq!(kinds, [Kind::HighMach, Kind::PowerOnBase], "{:?}", run.notices);
    assert_ne!(run.severity(&app.ctx().effective_checks()), bowshock_ui::widgets::chip::Severity::Err);
}
