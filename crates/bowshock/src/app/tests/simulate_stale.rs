//! How the app says that Simulate's results are out of date: the tab's dot, the banner and the fade.

use super::simulate_support::{fly, state_for};
use super::App;
use crate::app::{Message, Mode};

fn shows(app: &App, text: &str) -> bool {
    let mut screen = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1280.0, 800.0), app.view());
    screen.find(text).is_ok()
}

#[test]
fn a_flight_is_stale_only_after_the_rocket_changes_following_its_run() {
    let mut app = App::with_example();
    let mut state = state_for(&app);
    assert!(!state.has_stale(app.ctx()), "nothing has run");
    let id = state.flights[0].id;
    fly(&mut state, app.ctx(), id);
    assert!(!state.has_stale(app.ctx()), "the result matches the rocket");
    app.ctx_mut().doc.edit("Rename", |r| r.name = "Renamed".into());
    assert!(state.has_stale(app.ctx()));
    fly(&mut state, app.ctx(), id);
    assert!(!state.has_stale(app.ctx()), "flying it again brings it up to date");
}

#[test]
fn the_banner_says_a_result_is_being_flown_again_or_that_the_run_failed() {
    let mut app = App::with_example();
    let _ = app.update(Message::Mode(Mode::Simulate));
    let id = app.simulate.primary();
    fly(&mut app.simulate, &app.ctx, id);
    assert!(!shows(&app, "Out of date — re-flying…"), "a current result has no banner");

    // An edit outdates the result; the screen flies it again and says so meanwhile.
    app.ctx_mut().doc.edit("Rename", |r| r.name = "Renamed".into());
    let _ = app.update(Message::Cancel);
    assert!(app.simulate.flight(id).unwrap().running);
    assert!(shows(&app, "Out of date — re-flying…"));

    // A run that failed keeps the old result on show, with the reason and the way out.
    let flight = app.simulate.flights.iter_mut().find(|f| f.id == id).unwrap();
    flight.running = false;
    flight.error = Some("the rocket has no motor".into());
    assert!(shows(&app, "Out of date — the last run failed: the rocket has no motor. Press Run to retry."));
}
