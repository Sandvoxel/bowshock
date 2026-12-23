//! Recorded apogees: they are saved and undoable but are not flight conditions, pin the motor, and correct the other flights.

use super::simulate_support::{fly, named};
use super::App;
use crate::app::{Message, Mode};
use bowshock_app_core::flight::{FlightId, MotorChoice};
use bowshock_model::FlightMotor;
use bowshock_simulate::simulate::Message as Sim;
use bowshock_ui::units::Quantity;

fn shows(app: &App, text: &str) -> bool {
    let mut screen = iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1280.0, 800.0), app.view());
    screen.find(text).is_ok()
}

/// Selects `id`, types `metres` into the measured field (in the display unit) and presses Enter.
fn record(app: &mut App, id: FlightId, metres: Option<f64>) {
    let _ = app.update(Message::Simulate(Sim::Click(id)));
    let unit = Quantity::Altitude.unit_for(app.ctx().units);
    let text = metres.map(|m| bowshock_ui::units::format_in(m, unit)).unwrap_or_default();
    let _ = app.update(Message::Simulate(Sim::MeasuredInput(text)));
    let _ = app.update(Message::Simulate(Sim::MeasuredCommit));
}

fn simulate() -> (App, FlightId, FlightId) {
    let mut app = App::with_example();
    let _ = app.update(Message::Mode(Mode::Simulate));
    let (a, b) = (app.simulate.flights[0].id, app.simulate.flights[1].id);
    for id in [a, b] {
        fly(&mut app.simulate, &app.ctx, id);
    }
    (app, a, b)
}

#[test]
fn a_measurement_is_saved_and_undoable_and_does_not_stale_the_run() {
    let (mut app, a, _) = simulate();
    record(&mut app, a, Some(300.0));
    assert_eq!(app.ctx().doc.rocket().flights()[0].measured_apogee, Some(300.0));
    assert!(app.ctx().doc.is_dirty());
    let flight = app.simulate.flight(a).unwrap();
    assert!(!flight.running, "no re-fly");
    assert!(!flight.is_stale(app.simulate.stamp(app.ctx(), &flight.spec)));
    assert!(app.ctx_mut().doc.undo().is_some());
    assert_eq!(app.ctx().doc.rocket().flights()[0].measured_apogee, None);
}

#[test]
fn recording_pins_a_flight_that_follows_the_active_configuration() {
    let (mut app, a, _) = simulate();
    assert_eq!(app.simulate.flight(a).unwrap().spec.motor, MotorChoice::Active);
    record(&mut app, a, Some(300.0));
    let active = app.ctx().doc.rocket().active_config_id();
    assert_eq!(app.ctx().doc.rocket().flights()[0].motor, FlightMotor::Config(active));
    assert_eq!(app.simulate.flight(a).unwrap().spec.motor, MotorChoice::Config(active));
    assert!(!app.simulate.flight(a).unwrap().running, "pinning keeps the result");
    // Undo is one step: the pin and the value go together.
    assert!(app.ctx_mut().doc.undo().is_some());
    assert_eq!(app.ctx().doc.rocket().flights()[0].motor, FlightMotor::Active);
}

#[test]
fn a_duplicate_does_not_copy_the_measurement() {
    let (mut app, a, _) = simulate();
    record(&mut app, a, Some(300.0));
    let _ = app.update(Message::Simulate(Sim::DuplicateFlight));
    let copy = app.simulate.selected_flight();
    assert_ne!(copy.id, a);
    assert_eq!(copy.measured, None);
    assert_eq!(app.simulate.flight(a).unwrap().measured, Some(300.0));
}

#[test]
fn a_flight_does_not_correct_itself_and_others_show_the_correction() {
    let (mut app, a, b) = simulate();
    record(&mut app, b, Some(250.0));
    let simulated = |app: &App, id| app.simulate.flight(id).unwrap().run.as_ref().unwrap().result.summary.apogee;
    let ctx = app.ctx();
    let correction = |id| app.simulate.past_correction(ctx, app.simulate.flight(id).unwrap());
    assert_eq!(correction(b), None, "the only recorded flight is this one");
    let c = correction(a).expect("the other flight has a record");
    assert_eq!(c.flights, 1);
    assert!((c.apply(simulated(&app, a)) - simulated(&app, a) * c.factor).abs() < 1e-9);

    let _ = app.update(Message::Simulate(Sim::Click(a)));
    assert!(shows(&app, "From past flights"));
    assert!(!shows(&app, "Measured"));
    let _ = app.update(Message::Simulate(Sim::Click(b)));
    assert!(!shows(&app, "From past flights"));
    assert!(shows(&app, "Measured"));
    let _ = named(&app.simulate, "Nominal");
}

#[test]
fn two_recorded_flights_both_show_the_row() {
    let (mut app, a, b) = simulate();
    record(&mut app, a, Some(300.0));
    record(&mut app, b, Some(280.0));
    for id in [a, b] {
        let _ = app.update(Message::Simulate(Sim::Click(id)));
        assert!(shows(&app, "From past flights") && shows(&app, "Measured"));
    }
}
