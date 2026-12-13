//! Helpers shared by the Simulate screen tests.

use std::sync::Arc;

use super::App;
use crate::app::Ctx;
use bowshock_app_core::flight::FlightId;
use bowshock_simulate::simulate::flight::Flight;
use bowshock_simulate::simulate::{Done, Message, State};
use iced::keyboard;
use std::time::Instant;

/// Flies flight `id` synchronously the way the worker thread does, and delivers the result.
pub(super) fn fly(state: &mut State, ctx: &Ctx, id: FlightId) {
    let _task = state.launch(id, ctx);
    let f = state.flight(id).unwrap();
    let (ticket, spec) = (f.ticket, f.spec.clone());
    let (mut input, delay) = bowshock_app_core::flight::prepare(ctx, &spec).expect("the example flies");
    let (terrain, flat_ground) = state.terrain_for(ctx, &spec);
    input.terrain = terrain;
    let started = Instant::now();
    let result = Arc::new(bowshock_sim::simulate(&input));
    let revision = state.stamp(ctx, &spec);
    state.finished(Done {
        flight: id,
        ticket,
        spec,
        revision,
        vehicle_revision: state.revision(ctx),
        flat_ground,
        delay,
        dt: input.dt,
        outcome: Ok((result, started.elapsed())),
        input: Arc::new(input),
    });
}

pub(super) fn named<'a>(state: &'a State, name: &str) -> &'a Flight {
    state.flights.iter().find(|f| f.name == name).unwrap()
}

/// A state holding the flights `app`'s document stores (the app's own sync does this after every message).
pub(super) fn state_for(app: &App) -> State {
    let mut state = State::new();
    state.sync(app.ctx(), true);
    state
}

/// The ids of the example flights, in list order: Nominal, Windy, Hot day, Bigger motor.
pub(super) fn ids_of(state: &State) -> [FlightId; 4] {
    let ids: Vec<FlightId> = state.flights.iter().map(|f| f.id).collect();
    ids.try_into().expect("the example stores four flights")
}

/// A click on flight `id` with `modifiers` held.
pub(super) fn click_flight(state: &mut State, app: &mut App, id: FlightId, modifiers: keyboard::Modifiers) {
    let _ = state.update(Message::Modifiers(modifiers), app.ctx_mut());
    let _ = state.update(Message::Click(id), app.ctx_mut());
    let _ = state.update(Message::Modifiers(keyboard::Modifiers::empty()), app.ctx_mut());
}
