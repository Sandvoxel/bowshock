//! Upper-stack trajectory integration and shared RK4/gust/touchdown stepping helpers.

use super::branch::{self, Handoff};
use super::descent::{self, canopy_label, phase_label, Body, BodyStart};
use super::record;
use super::{
    build_aeros, clearance, steady, touchdown, Branch, Chute, Ctx, Deploy, Diag, Event, EventKind, Fidelity, FlightModel, FlightResult, Launch, Mode, Raw,
    SimInput, Slope, State, Summary, Trajectory, Tweaks,
};
use crate::aero::Aero;
use crate::attitude::{dot, from_axis, rotate, Quat};
use crate::rng::Rng;
use crate::roll::roll_resonance;
use crate::staging::{Hits, Timeline};
use crate::vehicle::Trigger;
use crate::G0;

/// Flies `input` and returns the trajectory and summary of the upper stack, and the dropped stages flown on their own after
/// each separation ([`FlightResult::branches`]).
pub fn simulate(input: &SimInput) -> FlightResult {
    let aeros = build_aeros(input);
    let (mut result, handoffs, bodies) = track(input, &input.launch, Tweaks::NOMINAL, &aeros, Fidelity::Full);
    result.branches = handoffs.iter().flat_map(|h| branch::fly(input, &input.launch, Tweaks::NOMINAL, h, Fidelity::Full)).collect();
    result.branches.extend(fly_bodies(input, &input.launch, Tweaks::NOMINAL, &aeros, bodies, Fidelity::Full));
    result
}

/// Air speed (m/s) below which [`Summary::peak_angle_of_attack`] is not looked at: a rocket turning over near apogee, or sitting on the
/// pad in a breeze, is at a large angle of attack without being unstable.
const PEAK_ALPHA_MIN_SPEED: f64 = 30.0;

/// Flies `input` once, nominally, for the summary of the upper stack alone ([`Fidelity::Summary`]): no samples, no dropped stages or released bodies flown.
/// Apogee, speeds, stability and optimum delay match [`simulate`]'s within 1e-5.
pub fn simulate_summary(input: &SimInput) -> Summary {
    let aeros = build_aeros(input);
    run(input, &input.launch, Tweaks::NOMINAL, &aeros).summary
}

/// The upper stack's flight alone, without the dropped stages (what the staging timeline needs): its summary and events, no samples.
pub(crate) fn run(input: &SimInput, launch: &Launch, tw: Tweaks, aeros: &[Aero]) -> FlightResult {
    track(input, launch, tw, aeros, Fidelity::Summary).0
}

/// The upper stack's flight plus every dropped stage and released body flown to the ground (what a Monte Carlo run needs),
/// for the summaries alone ([`Fidelity::Summary`]): no samples are recorded.
pub(crate) fn run_with_bodies(input: &SimInput, launch: &Launch, tw: Tweaks, aeros: &[Aero]) -> FlightResult {
    let (mut result, handoffs, bodies) = track(input, launch, tw, aeros, Fidelity::Summary);
    result.branches = handoffs.iter().flat_map(|h| branch::fly(input, launch, tw, h, Fidelity::Summary)).collect();
    result.branches.extend(fly_bodies(input, launch, tw, aeros, bodies, Fidelity::Summary));
    result
}

/// The bodies let go under recovery, each flown on its own (and the bodies they let go), in order of release.
fn fly_bodies(input: &SimInput, launch: &Launch, tw: Tweaks, aeros: &[Aero], starts: Vec<BodyStart>, fidelity: Fidelity) -> Vec<Branch> {
    let mut out = Vec::new();
    for s in starts {
        descent::fly_body(input, launch, tw, aeros, s, fidelity, &mut out);
    }
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// The direction the rocket points (a unit vector): the rail `axis` on the rail; with `rigid` the body axis of attitude `att`;
/// otherwise the flight path of velocity `vel` (the rail axis while it is too slow to have one).
pub(super) fn pointing(on_rail: bool, axis: [f64; 3], rigid: bool, att: Quat, vel: [f64; 3]) -> [f64; 3] {
    let speed = dot(vel, vel).sqrt();
    if on_rail {
        axis
    } else if rigid {
        rotate(att, [1.0, 0.0, 0.0])
    } else if speed > 1e-6 {
        [vel[0] / speed, vel[1] / speed, vel[2] / speed]
    } else {
        axis
    }
}

/// The angle of unit vector `dir` from vertical (rad).
pub(super) fn tilt(dir: [f64; 3]) -> f64 {
    dir[2].clamp(-1.0, 1.0).acos()
}

/// Clamps `dt` so the step lands on (or splits evenly before) the nearest future event boundary.
pub(super) fn clamp_to_boundary(t: f64, dt: f64, boundaries: impl IntoIterator<Item = f64>) -> f64 {
    let mut boundary = f64::INFINITY;
    for bt in boundaries {
        if bt > t + 1e-9 && bt < boundary {
            boundary = bt;
        }
    }
    let dt = if boundary - t < dt {
        boundary - t
    } else if boundary - t < 1.5 * dt {
        0.5 * (boundary - t)
    } else {
        dt
    };
    dt.max(1e-9)
}

/// Advances the first-order Gauss-Markov gust vector over `dt` (held constant during the step).
pub(super) fn update_gust(gust: &mut [f64; 3], mean: [f64; 2], intensity: f64, dt: f64, rng: &mut Rng) {
    let gust_sigma = intensity * mean[0].hypot(mean[1]);
    if gust_sigma > 0.0 {
        let a = (-dt / 1.5).exp();
        let b = gust_sigma * (1.0 - a * a).sqrt();
        for (i, gi) in gust.iter_mut().enumerate() {
            let scale = if i == 2 { 0.5 } else { 1.0 };
            *gi = *gi * a + b * scale * rng.normal();
        }
    }
}

/// Advances `s0` by `dt` with classic 4th-order Runge-Kutta given its initial derivative `d0`.
pub(super) fn rk4_step(t: f64, dt: f64, s0: State, d0: &Diag, mut eval: impl FnMut(f64, &State) -> Diag) -> State {
    let k1 = Slope::of(&s0, d0);
    let s2 = s0.advanced(&k1, 0.5 * dt);
    let k2 = Slope::of(&s2, &eval(t + 0.5 * dt, &s2));
    let s3 = s0.advanced(&k2, 0.5 * dt);
    let k3 = Slope::of(&s3, &eval(t + 0.5 * dt, &s3));
    let s4 = s0.advanced(&k3, dt);
    let k4 = Slope::of(&s4, &eval(t + dt, &s4));
    s0.advanced(&Slope::rk4([&k1, &k2, &k3, &k4]), dt)
}

/// Interpolates time, position (clamped to terrain), and velocity at ground impact if the step touched down.
pub(super) fn interpolate_touchdown(
    input: &SimInput,
    t0: f64,
    dt: f64,
    pos0: [f64; 3],
    pos: [f64; 3],
    vel0: [f64; 3],
    vel: [f64; 3],
) -> Option<(f64, [f64; 3], [f64; 3])> {
    let f = touchdown(input, pos0, pos)?;
    let (mut lp, mut lv) = ([0.0; 3], [0.0; 3]);
    for i in 0..3 {
        lp[i] = pos0[i] + f * (pos[i] - pos0[i]);
        lv[i] = vel0[i] + f * (vel[i] - vel0[i]);
    }
    lp[2] = input.ground(lp[0], lp[1]);
    Some((t0 + f * dt, lp, lv))
}

/// Air-relative speed using the mean wind at `pos[2]`.
pub(super) fn rel_air_speed(ctx: &Ctx<'_>, pos: [f64; 3], vel: [f64; 3]) -> f64 {
    let wind = ctx.wind_at(pos[2].max(0.0));
    ((vel[0] - wind[0]).powi(2) + (vel[1] - wind[1]).powi(2) + vel[2].powi(2)).sqrt()
}

/// Mutable state for an upper-stack flight integrated by [`track`].
struct Track<'a> {
    ctx: Ctx<'a>,
    fidelity: Fidelity,
    rigid_model: bool,
    hits: Hits,
    done_ignition: Vec<bool>,
    done_burnout: Vec<bool>,
    done_separation: Vec<bool>,
    step_times: Vec<f64>,
    deploy_at: Vec<Option<f64>>,
    deployed: Vec<bool>,
    body: Option<Body>,
    skip: Vec<bool>,
    released: Vec<BodyStart>,
    released_sections: Vec<Vec<usize>>,
    primary_sections: Vec<usize>,
    body_nsep: usize,
    rng: Rng,
    intensity: f64,
    gust: [f64; 3],
    raws: Vec<Raw>,
    events: Vec<Event>,
    event_idx: Vec<usize>,
    t: f64,
    pos: [f64; 3],
    vel: [f64; 3],
    att: Quat,
    spin: [f64; 3],
    on_rail: bool,
    apogee: Option<(f64, f64)>,
    rail_exit_velocity: f64,
    stability_off_rail: f64,
    rates: Vec<(String, f64)>,
    label: Option<String>,
    chutes: Vec<Chute>,
    chute_device: Vec<usize>,
    opening_shocks: Vec<super::OpeningShock>,
    handoffs: Vec<Handoff>,
    last_event_t: f64,
    landed: bool,
    ground_hit: f64,
    ground_xy: [f64; 2],
    final_raw: Option<Raw>,
}

impl<'a> Track<'a> {
    fn new(input: &'a SimInput, launch: &'a Launch, tw: Tweaks<'a>, aeros: &'a [Aero], fidelity: Fidelity) -> Self {
        let v = &input.vehicle;
        let n = v.stages.len();
        let ctx = Ctx::build(input, launch, tw, aeros, Timeline::resolve(v, &Hits::none(n)));
        let axis = ctx.axis;
        let deploy_at = input.recovery.iter().map(|d| (d.deploy == Deploy::Launch).then_some(d.delay)).collect();
        let mut tr = Self {
            ctx,
            fidelity,
            rigid_model: input.model == FlightModel::RigidBody,
            hits: Hits::none(n),
            done_ignition: vec![false; n],
            done_burnout: vec![false; n],
            done_separation: vec![false; n],
            step_times: Vec::new(),
            deploy_at,
            deployed: vec![false; input.recovery.len()],
            body: None,
            skip: vec![false; input.recovery.len()],
            released: Vec::new(),
            released_sections: Vec::new(),
            primary_sections: Vec::new(),
            body_nsep: 0,
            rng: Rng::new(launch.seed ^ 0xA5A5_5A5A_1234_5678),
            intensity: launch.turbulence.intensity(),
            gust: [0.0; 3],
            raws: Vec::new(),
            events: Vec::new(),
            event_idx: Vec::new(),
            t: 0.0,
            pos: [0.0; 3],
            vel: [0.0; 3],
            att: from_axis(axis),
            spin: [0.0; 3],
            on_rail: true,
            apogee: None,
            rail_exit_velocity: 0.0,
            stability_off_rail: 0.0,
            rates: Vec::new(),
            label: None,
            chutes: Vec::new(),
            chute_device: Vec::new(),
            opening_shocks: Vec::new(),
            handoffs: Vec::new(),
            last_event_t: f64::NEG_INFINITY,
            landed: false,
            ground_hit: 0.0,
            ground_xy: [0.0; 2],
            final_raw: None,
        };
        // An air start begins off the rail, at its altitude, already moving along the launch direction.
        if let Some((h, v0)) = launch.air_start {
            let (h, v0) = (h.max(0.0), v0.max(0.0));
            tr.pos = [0.0, 0.0, h];
            tr.vel = [axis[0] * v0, axis[1] * v0, axis[2] * v0];
            tr.on_rail = false;
            tr.rail_exit_velocity = v0;
            tr.stability_off_rail = tr.off_rail_stability(0);
            tr.push_event(Event { t: 0.0, kind: EventKind::RailExit, altitude: h, stage: None });
        }
        tr
    }

    fn mode(&self, on_rail: bool) -> Mode {
        if on_rail {
            Mode::Rail
        } else if self.rigid_model && self.chutes.is_empty() && self.body.is_none() {
            Mode::Rigid
        } else {
            Mode::Point
        }
    }

    fn state(&self) -> State {
        State { pos: self.pos, vel: self.vel, q: self.att, w: self.spin }
    }

    fn push_event(&mut self, e: Event) {
        self.event_idx.push(self.raws.len());
        self.events.push(e);
    }

    fn off_rail_stability(&self, nsep: usize) -> f64 {
        let air = self.ctx.atm.at_agl(self.pos[2]);
        let wind = self.ctx.wind_at(self.pos[2].max(0.0));
        let rel = [self.vel[0] - wind[0], self.vel[1] - wind[1], self.vel[2]];
        let speed = dot(rel, rel).sqrt();
        let alpha = if self.rigid_model && speed > 1e-9 { (dot(self.ctx.axis, rel) / speed).clamp(-1.0, 1.0).acos() } else { 0.0 };
        let cg = self.ctx.mass_props(self.t, nsep).cg;
        let aero = &self.ctx.aeros[nsep.min(self.ctx.aeros.len() - 1)];
        aero.margin_cal(speed / air.speed_of_sound, speed * air.density / air.viscosity, alpha, cg)
    }

    /// Processes staging events due at `self.t`, enforcing tilt lockouts and recording separation handoffs.
    fn step_due_events(&mut self) {
        let v = &self.ctx.input.vehicle;
        let n = v.stages.len();
        let facing = pointing(self.on_rail, self.ctx.axis, self.rigid_model && self.chutes.is_empty() && self.body.is_none(), self.att, self.vel);
        let mut due: Vec<Event> = Vec::new();
        let mut inhibited = false;
        for k in 0..n {
            let separation = self.ctx.sched.separation[k];
            if let Some(motor) = &v.stages[k].motor {
                if let Some(ti) = self.ctx.sched.ignition[k].filter(|ti| !self.done_ignition[k] && *ti <= self.t + 1e-9) {
                    self.done_ignition[k] = true;
                    if motor.tilt_lockout.is_some_and(|limit| tilt(facing) > limit) {
                        self.hits.inhibited[k] = true;
                        inhibited = true;
                        due.push(Event { t: ti, kind: EventKind::IgnitionInhibited, altitude: 0.0, stage: Some(k) });
                    } else {
                        due.push(Event { t: ti, kind: EventKind::Ignition, altitude: 0.0, stage: Some(k) });
                    }
                }
                if let Some(tb) = self.ctx.sched.burnout[k].filter(|tb| !self.done_burnout[k] && *tb <= self.t + 1e-9) {
                    self.done_burnout[k] = true;
                    if !separation.is_some_and(|s| s < tb - 1e-9) {
                        due.push(Event { t: tb, kind: EventKind::Burnout, altitude: 0.0, stage: Some(k) });
                    }
                }
            }
            if let Some(ts) = separation.filter(|ts| !self.done_separation[k] && *ts <= self.t + 1e-9) {
                self.done_separation[k] = true;
                due.push(Event { t: ts, kind: EventKind::Separation, altitude: 0.0, stage: Some(k) });
            }
        }
        if inhibited {
            self.ctx.sched = Timeline::resolve(v, &self.hits);
        }
        due.sort_by(|a, b| a.t.total_cmp(&b.t));
        for mut e in due {
            e.t = self.t;
            e.altitude = self.pos[2];
            self.last_event_t = self.t;
            if let (EventKind::Separation, Some(stage)) = (&e.kind, e.stage) {
                self.record_separation_handoff(stage);
            }
            self.push_event(e);
        }
    }

    /// Captures the separating stage's state and shifts the remaining upper stack to its own CG.
    fn record_separation_handoff(&mut self, stage: usize) {
        let whole = self.ctx.mass_props(self.t, stage).cg;
        self.handoffs.push(Handoff {
            stage,
            t: self.t,
            pos: self.pos,
            vel: self.vel,
            att: self.att,
            spin: self.spin,
            gust: self.gust,
            cg: whole,
            sched: self.ctx.sched.clone(),
            chutes: self.chutes.iter().zip(&self.chute_device).filter(|(_, &i)| self.ctx.input.recovery[i].stage == stage).map(|(c, &i)| (i, *c)).collect(),
            deployed: self.deployed.clone(),
        });
        let along = whole - self.ctx.mass_props(self.t, stage + 1).cg;
        let offset = rotate(self.att, [along, 0.0, 0.0]);
        let turn = rotate(self.att, [0.0, self.spin[2] * along, -self.spin[1] * along]);
        for i in 0..3 {
            self.pos[i] += offset[i];
            self.vel[i] += turn[i];
        }
    }

    /// Schedules ejection-triggered devices, retires dropped-stage devices, and refreshes the descent body.
    fn schedule_ejection_deploys(&mut self, nsep: usize) {
        let input = self.ctx.input;
        for (i, d) in input.recovery.iter().enumerate() {
            if d.deploy == Deploy::Ejection && self.deploy_at[i].is_none() && !self.skip[i] {
                self.deploy_at[i] = self.ctx.sched.ejection.get(d.stage).copied().flatten().map(|te| te + d.delay);
            }
            if d.stage < nsep {
                self.deployed[i] = true;
            }
        }
        if let (Some(desc), true) = (input.descent.as_ref(), self.body.is_some() && nsep != self.body_nsep) {
            let groups = desc.groups(&self.deployed, nsep);
            let mine = desc.primary(&groups, nsep).clone();
            self.body = Some(Body::of(desc, &mine.sections, desc.any_open(&self.deployed, nsep), nsep));
            self.primary_sections.clone_from(&mine.sections);
            self.body_nsep = nsep;
        }
    }

    fn step_size(&self, mode: Mode, d0: &Diag) -> f64 {
        let input = self.ctx.input;
        let recent = self.t - self.last_event_t < 0.05;
        let pending =
            input.recovery.iter().enumerate().filter(|&(i, _)| !self.deployed[i] && !self.skip[i] && self.deploy_at[i].is_none()).map(|(_, d)| &d.deploy);
        let mut dt = if self.on_rail || recent {
            input.dt
        } else if d0.thrust > 0.0 {
            self.fidelity.burn_dt(input.dt)
        } else if let Some(step) = {
            let (above, rise) = clearance(input, self.pos, self.vel);
            steady(self.fidelity, mode, self.t, self.pos[2], above, self.vel[2], rise, self.apogee.is_some(), d0, &self.chutes, pending)
        } {
            input.dt.max(step)
        } else if self.chutes.iter().any(|c| c.inflating_at(self.t)) {
            input.dt.max(0.005)
        } else if !self.chutes.is_empty() {
            input.dt.max(0.02)
        } else {
            input.dt.max(0.01)
        };
        if mode == Mode::Rigid && d0.stiff > 0.0 {
            dt = dt.min((0.3 / d0.stiff).max(1e-4));
        }
        let boundaries = self.ctx.sched.times().chain(self.step_times.iter().copied()).chain(self.deploy_at.iter().flatten().copied());
        clamp_to_boundary(self.t, dt, boundaries)
    }

    fn check_rail_exit(&mut self, nsep: usize) {
        if dot(self.pos, self.ctx.axis) >= self.ctx.launch.rail_length {
            self.on_rail = false;
            self.rail_exit_velocity = dot(self.vel, self.vel).sqrt();
            self.stability_off_rail = self.off_rail_stability(nsep);
            self.last_event_t = self.t;
            self.push_event(Event { t: self.t, kind: EventKind::RailExit, altitude: self.pos[2], stage: None });
        }
    }

    fn check_altitude_staging(&mut self) {
        if self.apogee.is_some() {
            return;
        }
        let v = &self.ctx.input.vehicle;
        let n = v.stages.len();
        let mut fired = false;
        for k in 0..n {
            if let Some(Trigger::Altitude(h)) = v.stages[k].motor.as_ref().map(|m| m.ignition.trigger) {
                let armed = k == 0 || self.ctx.sched.ignition[k - 1].is_some_and(|i| i <= self.t);
                if armed && self.hits.ignition[k].is_none() && self.pos[2] >= h {
                    self.hits.ignition[k] = Some(self.t);
                    fired = true;
                }
            }
            if let (true, Trigger::Altitude(h)) = (k + 1 < n, v.stages[k].separation.trigger) {
                let armed = self.ctx.sched.ignition[k].is_some_and(|i| i <= self.t);
                if armed && self.hits.separation[k].is_none() && self.pos[2] >= h {
                    self.hits.separation[k] = Some(self.t);
                    fired = true;
                }
            }
        }
        if fired {
            self.ctx.sched = Timeline::resolve(v, &self.hits);
        }
    }

    /// Detects apogee and schedules apogee, altitude, speed-below, and tilt-above recovery deployments.
    fn check_recovery_triggers(&mut self, t0: f64, pos0: [f64; 3], vel0: [f64; 3], dt: f64) {
        let input = self.ctx.input;
        if self.apogee.is_none() && self.vel[2] <= 0.0 {
            let (ta, za) = if vel0[2] > 0.0 {
                let f = vel0[2] / (vel0[2] - self.vel[2]);
                (t0 + f * dt, pos0[2] + f * (self.pos[2] - pos0[2]))
            } else {
                (self.t, self.pos[2])
            };
            self.apogee = Some((ta, za));
            self.last_event_t = self.t;
            self.push_event(Event { t: ta, kind: EventKind::Apogee, altitude: za, stage: None });
            for (i, d) in input.recovery.iter().enumerate() {
                if d.deploy == Deploy::Apogee && !self.deployed[i] && !self.skip[i] {
                    self.deploy_at[i] = Some(ta + d.delay);
                    if ta + d.delay > self.t {
                        self.step_times.push(ta + d.delay);
                    }
                }
            }
        }
        let air_speed = rel_air_speed(&self.ctx, self.pos, self.vel);
        let lean = tilt(pointing(self.on_rail, self.ctx.axis, self.rigid_model && self.chutes.is_empty() && self.body.is_none(), self.att, self.vel));
        for (i, d) in input.recovery.iter().enumerate() {
            if self.deployed[i] || self.skip[i] || self.deploy_at[i].is_some() {
                continue;
            }
            let met = match d.deploy {
                Deploy::Altitude(h) => self.apogee.is_some() && self.pos[2] <= h,
                Deploy::SpeedBelow(limit) => self.apogee.is_some() && air_speed < limit,
                Deploy::TiltAbove(limit) => lean > limit,
                _ => false,
            };
            if met {
                self.deploy_at[i] = Some(self.t + d.delay);
                if d.delay > 1e-9 {
                    self.step_times.push(self.t + d.delay);
                }
            }
        }
    }

    /// Deploys due devices, releases newly detached airframe bodies, and records shocks and descent phases.
    fn deploy_due_devices(&mut self, nsep: usize) {
        let input = self.ctx.input;
        let mut opened = false;
        let mut fresh: Vec<(usize, bool)> = Vec::new();
        for (i, d) in input.recovery.iter().enumerate() {
            if let Some(dt_at) = self.deploy_at[i] {
                if !self.deployed[i] && !self.skip[i] && self.t >= dt_at - 1e-9 {
                    self.deployed[i] = true;
                    opened = true;
                    fresh.push((i, self.chutes.iter().any(|c| c.cd_area > 0.0)));
                    let rel_speed = rel_air_speed(&self.ctx, self.pos, self.vel);
                    self.chutes.push(Chute::new(d.cd_area, self.t, rel_speed, d.deploy.drogue_class()));
                    self.chute_device.push(i);
                    self.spin = [0.0; 3];
                    self.last_event_t = self.t;
                    self.push_event(Event { t: self.t, kind: EventKind::Deploy(d.name.clone()), altitude: self.pos[2], stage: None });
                }
            }
        }
        let mut phase_changes = fresh.clone();
        let old_canopy_left = match (opened, input.descent.as_ref()) {
            (true, Some(desc)) => self.split_released_bodies(desc, nsep, &fresh, &mut phase_changes),
            _ => false,
        };
        for (i, any_canopy) in phase_changes {
            let d = &input.recovery[i];
            if d.cd_area > 0.0 {
                let rel_speed = rel_air_speed(&self.ctx, self.pos, self.vel);
                let t_inflate = self.chutes.iter().zip(&self.chute_device).rev().find(|(_, &dev)| dev == i).map_or(0.0, |(c, _)| c.t_inflate);
                let rho = self.ctx.atm.at_agl(self.pos[2]).density;
                let m = self.ctx.mass_props(self.t, nsep).mass;
                self.opening_shocks.push(super::OpeningShock::knacke(d.name.clone(), self.t, self.pos[2], rel_speed, rho, d.cd_area, t_inflate, m));
            }
            if d.cd_area > 0.0 || !any_canopy {
                if let Some(l) = self.label.take() {
                    self.rates.push((l, self.vel[2].abs()));
                }
                self.label = Some(if input.descent.is_some() { phase_label(d, any_canopy) } else { d.name.clone() });
            }
        }
        if old_canopy_left {
            if let Some(l) = self.label.take() {
                self.rates.push((l, self.vel[2].abs()));
            }
            self.label = Some(canopy_label(input, self.chute_device.iter().copied()));
        }
    }

    /// Updates the primary body and queues any newly separated airframe groups; returns whether an older canopy left with them.
    fn split_released_bodies(&mut self, desc: &super::Descent, nsep: usize, fresh: &[(usize, bool)], phase_changes: &mut Vec<(usize, bool)>) -> bool {
        let input = self.ctx.input;
        let groups = desc.groups(&self.deployed, nsep);
        let mine = desc.primary(&groups, nsep).clone();
        self.body = Some(Body::of(desc, &mine.sections, desc.any_open(&self.deployed, nsep), nsep));
        self.body_nsep = nsep;
        self.primary_sections.clone_from(&mine.sections);
        let new_groups: Vec<&descent::Group> = groups.iter().filter(|g| g.sections != mine.sections && !self.released_sections.contains(&g.sections)).collect();
        for g in new_groups {
            self.released_sections.push(g.sections.clone());
            let theirs: Vec<(usize, Chute)> =
                self.chutes.iter().zip(&self.chute_device).filter(|(_, &i)| g.sections.contains(&desc.hang(i))).map(|(c, &i)| (i, *c)).collect();
            for (i, s) in self.skip.iter_mut().enumerate() {
                *s |= g.sections.contains(&desc.hang(i));
            }
            let label_of = canopy_label(input, theirs.iter().map(|(i, _)| *i));
            self.released.push(BodyStart {
                t: self.t,
                pos: self.pos,
                vel: self.vel,
                att: self.att,
                spin: self.spin,
                gust: self.gust,
                sched: self.ctx.sched.clone(),
                sections: g.sections.clone(),
                chutes: theirs,
                deployed: self.deployed.clone(),
                deploy_at: self.deploy_at.clone(),
                step_times: self.step_times.clone(),
                apogee: self.apogee.map(|a| a.0),
                label: Some(label_of),
            });
        }
        phase_changes.retain(|(i, _)| mine.sections.contains(&desc.hang(*i)));
        let keep: Vec<(Chute, usize)> =
            self.chutes.iter().zip(&self.chute_device).filter(|(_, &i)| mine.sections.contains(&desc.hang(i))).map(|(c, &i)| (*c, i)).collect();
        let old_canopy_left = self.chute_device.iter().any(|i| !fresh.iter().any(|(f, _)| f == i) && !mine.sections.contains(&desc.hang(*i)));
        if keep.len() != self.chutes.len() {
            self.chutes = keep.iter().map(|(c, _)| *c).collect();
            self.chute_device = keep.iter().map(|(_, i)| *i).collect();
        }
        old_canopy_left
    }

    fn check_touchdown(&mut self, t0: f64, pos0: [f64; 3], vel0: [f64; 3], dt: f64, nsep: usize) -> bool {
        let Some((tl, lp, lv)) = interpolate_touchdown(self.ctx.input, t0, dt, pos0, self.pos, vel0, self.vel) else {
            return false;
        };
        self.t = tl;
        self.pos = lp;
        self.vel = lv;
        self.ground_hit = dot(lv, lv).sqrt();
        self.ground_xy = [lp[0], lp[1]];
        if let Some(l) = self.label.take() {
            self.rates.push((l, self.ground_hit));
        }
        self.landed = true;
        let d = self.ctx.eval(self.t, &self.state(), self.gust, nsep, self.mode(false), &self.chutes, self.body.as_ref());
        self.final_raw = Some(Raw { t: self.t, pos: self.pos, vel: self.vel, nsep, d: Diag { thrust: 0.0, ..d } });
        self.push_event(Event { t: self.t, kind: EventKind::Landing, altitude: lp[2], stage: None });
        true
    }

    fn finalize(mut self) -> (FlightResult, Vec<Handoff>, Vec<BodyStart>) {
        if let Some(r) = self.final_raw.take() {
            self.raws.push(r);
        } else if !self.landed {
            let nsep = self.ctx.sched.separated(self.t);
            let d = self.ctx.eval(self.t, &self.state(), self.gust, nsep, self.mode(self.on_rail), &self.chutes, self.body.as_ref());
            self.raws.push(Raw { t: self.t, pos: self.pos, vel: self.vel, nsep, d });
            self.ground_xy = [self.pos[0], self.pos[1]];
            self.ground_hit = dot(self.vel, self.vel).sqrt();
        }

        let input = self.ctx.input;
        let n = input.vehicle.stages.len();
        let t_end_ascent = self.apogee.map_or(f64::INFINITY, |a| a.0);
        let (mut max_v, mut max_m, mut max_a, mut max_alpha) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        let rail_exit_t = self.events.iter().find(|e| e.kind == EventKind::RailExit).map_or(f64::INFINITY, |e| e.t);
        for r in self.raws.iter().filter(|r| r.t <= t_end_ascent) {
            if r.t > rail_exit_t && r.d.air_speed >= PEAK_ALPHA_MIN_SPEED {
                max_alpha = max_alpha.max(r.d.alpha);
            }
            max_v = max_v.max(dot(r.vel, r.vel).sqrt());
            max_m = max_m.max(r.d.mach);
            max_a = max_a.max(dot(r.d.acc, r.d.acc).sqrt());
        }
        let final_burn = n.checked_sub(1).and_then(|k| self.ctx.sched.burnout[k]).unwrap_or(0.0);
        let roll = |r: &Raw| r.d.omega[0];
        let max_roll_rate = self.raws.iter().map(roll).fold(0.0, |m: f64, p| if p.abs() > m.abs() { p } else { m });
        let roll_at = |t: f64| self.raws.iter().rev().find(|r| r.t <= t + 1e-9).or(self.raws.first()).map_or(0.0, roll);
        let resonance = roll_resonance(self.raws.iter().map(|r| (r.t, roll(r), r.d.pitch_freq)));
        let flight_time = self.raws.last().map_or(0.0, |r| r.t);
        let bearing = self.ground_xy[0].atan2(self.ground_xy[1]).to_degrees().rem_euclid(360.0);
        let summary = Summary {
            apogee: self.apogee.map_or(0.0, |a| a.1),
            time_to_apogee: self.apogee.map_or(0.0, |a| a.0),
            optimum_delay: self.apogee.map_or(0.0, |a| (a.0 - final_burn).max(0.0)),
            max_velocity: max_v,
            max_mach: max_m,
            peak_angle_of_attack: max_alpha,
            max_acceleration_g: max_a / G0,
            rail_exit_velocity: self.rail_exit_velocity,
            stability_off_rail_cal: self.stability_off_rail,
            descent_rates: self.rates,
            ground_hit_velocity: self.ground_hit,
            landing_mass: self.raws.last().map_or(0.0, |r| r.d.mass),
            flight_time,
            landing: (self.ground_xy[0].hypot(self.ground_xy[1]), bearing),
            landing_position: self.ground_xy,
            max_roll_rate,
            roll_rate_at_burnout: roll_at(final_burn),
            roll_rate_at_apogee: self.apogee.map_or(0.0, |a| roll_at(a.0)),
            roll_resonance: resonance,
            body: match (&input.descent, &self.body) {
                (Some(desc), Some(_)) => desc.name(&self.primary_sections, &input.recovery),
                _ => "Rocket".to_string(),
            },
            canopies: self.chute_device.iter().filter(|&&i| input.recovery[i].cd_area > 0.0).map(|&i| input.recovery[i].name.clone()).collect(),
            peak_opening_shock: self.opening_shocks.iter().max_by(|a, b| a.peak_force.total_cmp(&b.peak_force)).cloned(),
            opening_shocks: self.opening_shocks,
        };
        let samples = match self.fidelity {
            Fidelity::Full => record::samples(&self.raws, &self.event_idx, self.ctx.aeros, self.ctx.launch.site_altitude),
            Fidelity::Summary => Vec::new(),
        };
        (FlightResult { trajectory: Trajectory { samples, events: self.events }, summary, branches: Vec::new() }, self.handoffs, self.released)
    }
}

/// The flight of the upper stack, and the state of the rocket at every separation (the start of each dropped stage's own flight).
fn track(input: &SimInput, launch: &Launch, tw: Tweaks, aeros: &[Aero], fidelity: Fidelity) -> (FlightResult, Vec<Handoff>, Vec<BodyStart>) {
    let mut tr = Track::new(input, launch, tw, aeros, fidelity);
    while tr.t < input.max_time {
        let nsep = tr.ctx.sched.separated(tr.t);
        tr.step_due_events();
        tr.schedule_ejection_deploys(nsep);

        let mode = tr.mode(tr.on_rail);
        let s0 = tr.state();
        let d0 = tr.ctx.eval(tr.t, &s0, tr.gust, nsep, mode, &tr.chutes, tr.body.as_ref());
        let raw = Raw { t: tr.t, pos: tr.pos, vel: tr.vel, nsep, d: d0 };
        tr.raws.push(raw);

        let last_burnout = tr.ctx.sched.burnout.iter().flatten().copied().fold(0.0, f64::max);
        if tr.on_rail && tr.t > last_burnout + 0.5 && dot(tr.vel, tr.ctx.axis) <= 1e-9 {
            tr.landed = true;
            tr.final_raw = Some(raw);
            tr.push_event(Event { t: tr.t, kind: EventKind::Landing, altitude: 0.0, stage: None });
            break;
        }

        let dt = tr.step_size(mode, &d0);
        let mean = tr.ctx.wind_at(tr.pos[2].max(0.0));
        update_gust(&mut tr.gust, mean, tr.intensity, dt, &mut tr.rng);
        let next = rk4_step(tr.t, dt, s0, &d0, |ts, s| tr.ctx.eval(ts, s, tr.gust, nsep, mode, &tr.chutes, tr.body.as_ref()));
        let (t0, pos0, vel0) = (tr.t, tr.pos, tr.vel);
        tr.t += dt;
        (tr.pos, tr.vel, tr.att, tr.spin) = (next.pos, next.vel, next.q, next.w);

        if tr.on_rail {
            tr.check_rail_exit(nsep);
            continue;
        }
        tr.check_altitude_staging();
        tr.check_recovery_triggers(t0, pos0, vel0, dt);
        tr.deploy_due_devices(nsep);
        if tr.check_touchdown(t0, pos0, vel0, dt, nsep) {
            break;
        }
    }
    tr.finalize()
}
