//! Flying flights on worker threads, storing what lands, and the uncertainty study that follows each run.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use bowshock_sim::FlightResult;
use iced::Task;

use bowshock_app_core::flight::FlightId;
use bowshock_app_core::{Action, Ctx, RunLine, RunReport, RunSummary};

use super::flight::{Run, Times};
use super::{BandDone, Done, Message, State};

/// The next launch ticket; shared by every flight of every document.
static NEXT_TICKET: AtomicU64 = AtomicU64::new(1);

/// What a dead worker thread reports.
pub(super) const STOPPED: &str = "the simulation stopped unexpectedly";

/// Flies `input` on a worker thread and waits for it without blocking the UI's executor.
async fn compute(input: Arc<bowshock_sim::SimInput>) -> Result<(Arc<FlightResult>, Duration), String> {
    bowshock_app_core::worker::offload(move || {
        let started = Instant::now();
        let result = bowshock_sim::simulate(&input);
        (Arc::new(result), started.elapsed())
    })
    .await
    .ok_or_else(|| STOPPED.to_string())
}

impl State {
    /// Starts the simulation of flight `id` on a worker thread.
    pub fn launch(&mut self, id: FlightId, ctx: &Ctx) -> Task<Action<Message>> {
        let Some(spec) = self.flight(id).filter(|f| !f.running).map(|f| f.spec.clone()) else { return Task::none() };
        let revision = self.stamp(ctx, &spec);
        let vehicle_revision = self.revision(ctx);
        let (terrain, flat_ground) = self.terrain_for(ctx, &spec);
        let Some(flight) = self.flights.iter_mut().find(|f| f.id == id) else { return Task::none() };
        let (mut input, delay) = match bowshock_app_core::flight::prepare(ctx, &spec) {
            Ok(prepared) => prepared,
            Err(message) => {
                log::warn!(target: "bowshock::sim", "flight={:?} motor={:?} drag={:?} prepare_err={message:?}", flight.name, spec.motor, spec.drag);
                flight.error = Some(message);
                return Task::none();
            }
        };
        log::info!(
            target: "bowshock::sim",
            "launch flight={:?} motor={:?} drag={:?} wind={:.1}m/s@{:.0}deg tilt={:.1}deg rail={:.2}m site={:?} alt={:.0}m temp={:.0}K",
            flight.name,
            spec.motor,
            spec.drag,
            spec.wind_speed,
            spec.wind_from.to_degrees(),
            spec.launch_angle.to_degrees(),
            spec.rail_length,
            spec.site.as_ref().map_or("custom", |s| s.name.as_str()),
            spec.site_altitude,
            spec.temperature
        );
        // Unique across the whole process, so a result from a document that was since reloaded (flights rebuilt with ticket 0)
        // can never match a new run.
        flight.ticket = NEXT_TICKET.fetch_add(1, Ordering::Relaxed);
        flight.running = true;
        flight.error = None;
        let (ticket, dt) = (flight.ticket, input.dt);
        input.terrain = terrain;
        let input = Arc::new(input);
        let flown = input.clone();
        Task::perform(compute(input), move |outcome| {
            Action::Own(Message::Done(Box::new(Done {
                flight: id,
                ticket,
                spec: spec.clone(),
                revision,
                vehicle_revision,
                flat_ground,
                delay,
                dt,
                outcome,
                input: flown.clone(),
            })))
        })
    }

    pub(super) fn launch_all(&mut self, ids: Vec<FlightId>, ctx: &mut Ctx) -> Task<Action<Message>> {
        if let Some(reason) = ctx.run_blocked() {
            ctx.notify(reason);
            return Task::none();
        }
        let task = Task::batch(ids.iter().map(|&id| self.launch(id, ctx)));
        // The run's report (the toast away from this screen): flying flights are pending, ones that could not start carry why.
        let lines = ids
            .iter()
            .filter_map(|&id| self.flight(id))
            .map(|f| RunLine { id: f.id, name: f.name.clone(), ticket: f.running.then_some(f.ticket), outcome: f.error.clone().map(Err) })
            .collect();
        ctx.start_run(lines);
        task
    }

    /// Selects a flight from the toast, preferring an available result over a flight still running or a failure.
    pub fn reveal_run(&mut self, report: &RunReport) {
        let comparing = self.ticked() >= 2;
        let target = report.lines.iter().filter_map(|line| {
            let flight = self.flight(line.id)?;
            if line.ticket.is_some_and(|ticket| flight.ticket != ticket) {
                return None;
            }
            let status = match &line.outcome {
                Some(Ok(_)) => 0,
                None => 1,
                Some(Err(_)) => 2,
            };
            Some((flight, status))
        });
        let Some((flight, _)) = target.min_by_key(|(flight, status)| (*status, comparing && flight.slot.is_none())) else { return };
        let id = flight.id;
        self.solo_run = comparing && flight.slot.is_none();
        self.select_only(id);
        self.summary_open = true;
        self.compact_summary = true;
        self.rebuild();
    }

    pub(super) fn accept_done(&mut self, done: Done, ctx: &mut Ctx) -> Task<Action<Message>> {
        let (ticket, input) = (done.ticket, done.outcome.is_ok().then(|| done.input.clone()));
        if let Some((id, outcome)) = self.finished(done) {
            ctx.finish_run_line(ticket, outcome);
            if let Some(input) = input {
                return self.start_band(id, ticket, input);
            }
        } else {
            ctx.finish_run_line(ticket, Err("The flight was removed".to_string()));
        }
        Task::none()
    }

    /// Stores a finished run. Returns the flight and how it ended for the run report, or `None` when the result is stale.
    pub fn finished(&mut self, done: Done) -> Option<(FlightId, Result<RunSummary, String>)> {
        let flight = self.flights.iter_mut().find(|f| f.id == done.flight && f.ticket == done.ticket && f.running)?;
        flight.running = false;
        let outcome = match done.outcome {
            Ok((result, took)) => {
                log_flight_done(&flight.name, &done.spec, &result, took);
                let s = &result.summary;
                let summary = RunSummary { apogee: s.apogee, max_speed: s.max_velocity, flight_time: s.flight_time };
                let times = Times::of(&result);
                let notices = bowshock_app_core::envelope::notices(&done.input.vehicle, &result);
                flight.run = Some(Run {
                    spec: done.spec,
                    revision: done.revision,
                    vehicle_revision: done.vehicle_revision,
                    terrain: done.input.terrain.clone(),
                    flat_ground: done.flat_ground,
                    result,
                    took,
                    dt: done.dt,
                    delay: done.delay,
                    times,
                    ticket: done.ticket,
                    notices,
                    band: None,
                    band_running: false,
                });
                flight.error = None;
                Ok(summary)
            }
            Err(message) => {
                log::warn!(target: "bowshock::sim", "flight={:?} failed err={message}", flight.name);
                flight.error = Some(message.clone());
                Err(message)
            }
        };
        self.rebuild();
        Some((done.flight, outcome))
    }

    /// Starts the uncertainty study of the run of flight `id` that launch `ticket` flew, on a worker thread.
    pub(super) fn start_band(&mut self, id: FlightId, ticket: u64, input: Arc<bowshock_sim::SimInput>) -> Task<Action<Message>> {
        let Some(run) = self.flights.iter_mut().find(|f| f.id == id).and_then(|f| f.run.as_mut()).filter(|r| r.ticket == ticket) else {
            return Task::none();
        };
        run.band_running = true;
        bowshock_app_core::worker::perform(
            move || bowshock_app_core::uncertainty::band(&input, bowshock_app_core::uncertainty::RUNS),
            move |band| Action::Own(Message::Band(BandDone { flight: id, ticket, band })),
        )
    }

    /// Stores a finished study on the run it was flown for; a run that has been replaced since has no use for it.
    pub(super) fn band_finished(&mut self, done: BandDone) {
        let Some(run) = self.flights.iter_mut().find(|f| f.id == done.flight).and_then(|f| f.run.as_mut()).filter(|r| r.ticket == done.ticket) else {
            return;
        };
        run.band_running = false;
        run.band = done.band;
    }
}

fn log_flight_done(name: &str, spec: &bowshock_app_core::flight::Spec, result: &FlightResult, took: Duration) {
    let s = &result.summary;
    let aoa_deg = s.peak_angle_of_attack.to_degrees();
    let dt_ms = took.as_secs_f64() * 1000.0;
    if log::log_enabled!(target: "bowshock::sim", log::Level::Info) {
        let shocks = match &s.peak_opening_shock {
            Some(sh) => format!("{:.0}N/{:.1}g", sh.peak_force, sh.peak_decel_g),
            None => "none".to_string(),
        };
        log::info!(
            target: "bowshock::sim",
            "flight={name:?} wind={:.1}m/s@{:.0}deg rail={:.2}m angle={:.1}deg apogee={:.1}m max_mach={:.2} max_v={:.1}m/s max_g={:.1}g rail_v={:.1}m/s off_rail_cal={:.2} peak_aoa={aoa_deg:.1}deg landing={:.0}m@{:.0}deg hit_v={:.1}m/s shocks={shocks} branches={} dt_ms={dt_ms:.1}",
            spec.wind_speed,
            spec.wind_from.to_degrees(),
            spec.rail_length,
            spec.launch_angle.to_degrees(),
            s.apogee,
            s.max_mach,
            s.max_velocity,
            s.max_acceleration_g,
            s.rail_exit_velocity,
            s.stability_off_rail_cal,
            s.landing.0,
            s.landing.1,
            s.ground_hit_velocity,
            result.branches.len()
        );
    }
    let mut flags = Vec::new();
    if s.rail_exit_velocity <= 0.0 {
        flags.push("never_left_rail");
    }
    if aoa_deg > 25.0 {
        flags.push("unstable");
    }
    if s.ground_hit_velocity > 15.0 {
        flags.push("hard_hit");
    }
    if !s.apogee.is_finite() || !s.max_velocity.is_finite() || !s.max_mach.is_finite() || !s.ground_hit_velocity.is_finite() || !s.landing.0.is_finite() {
        flags.push("non_finite");
    }
    if !flags.is_empty() {
        log::warn!(
            target: "bowshock::sim",
            "flight={name:?} anomaly={} rail_v={:.1}m/s peak_aoa={aoa_deg:.1}deg hit_v={:.1}m/s apogee={:.1}m",
            flags.join(","),
            s.rail_exit_velocity,
            s.ground_hit_velocity,
            s.apogee
        );
    }
}
