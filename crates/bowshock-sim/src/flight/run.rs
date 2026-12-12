use super::branch::{self, Handoff};
use super::descent::{self, canopy_label, phase_label, Body, BodyStart};
use super::record;
use super::{
    build_aeros, clearance, normal_gravity, steady, touchdown, Branch, Burn, Chute, Ctx, Deploy, Diag, Event, EventKind, Fidelity, FlightModel, FlightResult,
    Launch, Mode, Raw, SimInput, Slope, State, Summary, Trajectory, Tweaks, EARTH_RATE,
};
use crate::aero::Aero;
use crate::atmosphere::Atmosphere;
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

/// The flight of the upper stack, and the state of the rocket at every separation (the start of each dropped stage's own flight).
fn track(input: &SimInput, launch: &Launch, tw: Tweaks, aeros: &[Aero], fidelity: Fidelity) -> (FlightResult, Vec<Handoff>, Vec<BodyStart>) {
    let v = &input.vehicle;
    let n = v.stages.len();
    let atm = Atmosphere::new(launch.site_altitude, launch.ground_temperature);
    let th = launch.angle_from_vertical;
    let axis = [th.sin() * launch.direction.sin(), th.sin() * launch.direction.cos(), th.cos()];
    let (g_surface, omega) = match launch.latitude {
        Some(lat) => (normal_gravity(lat), Some([0.0, EARTH_RATE * lat.cos(), EARTH_RATE * lat.sin()])),
        None => (G0, None),
    };
    let mut ctx = Ctx {
        input,
        launch,
        tw,
        aeros,
        atm,
        sched: Timeline::resolve(v, &Hits::none(n)),
        wind: launch.wind_profile(),
        axis,
        a_ref: v.reference_area().max(1e-12),
        g_surface,
        omega,
        burns: Burn::of_stages(v),
        cross: std::cell::Cell::new(None),
        tumble_cda: super::airframe_tumble_cda(&input.vehicle),
    };

    // Altitude triggers that have fired (the time they fired, before their delay), and which staging events are on record.
    let mut hits = Hits::none(n);
    let (mut done_ignition, mut done_burnout, mut done_separation) = (vec![false; n], vec![false; n], vec![false; n]);
    // Step boundaries beyond the staging timeline (deployments relative to apogee or altitude).
    let mut step_times: Vec<f64> = Vec::new();
    let mut deploy_at: Vec<Option<f64>> = input.recovery.iter().map(|d| (d.deploy == Deploy::Launch).then_some(d.delay)).collect();
    let mut deployed = vec![false; input.recovery.len()];
    // The body flying as the primary once a device has deployed (see `descent.rs`), the devices that hang from bodies let go and so
    // never deploy on this track, and the bodies let go.
    let mut body: Option<Body> = None;
    let mut skip = vec![false; input.recovery.len()];
    let mut released: Vec<BodyStart> = Vec::new();
    let mut released_sections: Vec<Vec<usize>> = Vec::new();
    let mut primary_sections: Vec<usize> = Vec::new();
    // The stages dropped when `body` was last worked out.
    let mut body_nsep = 0;

    let mut rng = Rng::new(launch.seed ^ 0xA5A5_5A5A_1234_5678);
    // Gusts scale with the mean wind where the rocket is (see the gust update below).
    let intensity = launch.turbulence.intensity();
    let tau_gust = 1.5;
    let mut gust = [0.0; 3];

    let mut raws: Vec<Raw> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    let mut event_idx: Vec<usize> = Vec::new();
    let (mut t, mut pos, mut vel) = (0.0_f64, [0.0; 3], [0.0; 3]);
    // Attitude (body to inertial) and body angular rate: the rail axis at rest to begin with.
    let (mut att, mut spin) = (from_axis(axis), [0.0; 3]);
    let rigid_model = input.model == FlightModel::RigidBody;
    let mode_of = |rail: bool, chutes: &[Chute], body: &Option<Body>| {
        if rail {
            Mode::Rail
        } else if rigid_model && chutes.is_empty() && body.is_none() {
            Mode::Rigid
        } else {
            Mode::Point
        }
    };
    let mut on_rail = true;
    let mut apogee: Option<(f64, f64)> = None;
    let mut rail_exit_velocity = 0.0;
    let mut stability_off_rail = 0.0;
    let mut rates: Vec<(String, f64)> = Vec::new();
    let mut label: Option<String> = None;
    let mut chutes: Vec<Chute> = Vec::new();
    // The recovery device each deployed canopy of `chutes` belongs to, and the state at each separation (see `branch`).
    let mut chute_device: Vec<usize> = Vec::new();
    let mut opening_shocks: Vec<super::OpeningShock> = Vec::new();
    let mut handoffs: Vec<Handoff> = Vec::new();
    let mut last_event_t = f64::NEG_INFINITY;
    let mut landed = false;
    let mut ground_hit = 0.0;
    let mut ground_xy = [0.0; 2];
    let mut final_raw: Option<Raw> = None;

    let push_event = |events: &mut Vec<Event>, event_idx: &mut Vec<usize>, raws: &Vec<Raw>, e: Event| {
        event_idx.push(raws.len());
        events.push(e);
    };

    // An air start begins off the rail, at its altitude, already moving along the launch direction.
    if let Some((h, v0)) = launch.air_start {
        let (h, v0) = (h.max(0.0), v0.max(0.0));
        pos = [0.0, 0.0, h];
        vel = [axis[0] * v0, axis[1] * v0, axis[2] * v0];
        on_rail = false;
        rail_exit_velocity = v0;
        let air = atm.at_agl(h);
        let wind = ctx.wind_at(h);
        let rel = [vel[0] - wind[0], vel[1] - wind[1], vel[2]];
        let speed = dot(rel, rel).sqrt();
        let alpha = if rigid_model && speed > 1e-9 { (dot(axis, rel) / speed).clamp(-1.0, 1.0).acos() } else { 0.0 };
        stability_off_rail = aeros[0].margin_cal(speed / air.speed_of_sound, speed * air.density / air.viscosity, alpha, ctx.mass_props(0.0, 0).cg);
        push_event(&mut events, &mut event_idx, &raws, Event { t: 0.0, kind: EventKind::RailExit, altitude: h, stage: None });
    }

    while t < input.max_time {
        let nsep = ctx.sched.separated(t);
        // Where the rocket points now, for the tilt lockouts and tilt deployments: the rail, the body axis of the rigid body, or the
        // flight path of the point mass.
        let facing = pointing(on_rail, axis, rigid_model && chutes.is_empty() && body.is_none(), att, vel);
        // Staging events that are due; a stage dropped before its burnout never reports one.
        let mut due: Vec<Event> = Vec::new();
        let mut inhibited = false;
        for k in 0..n {
            let separation = ctx.sched.separation[k];
            if let Some(motor) = &v.stages[k].motor {
                if let Some(ti) = ctx.sched.ignition[k].filter(|ti| !done_ignition[k] && *ti <= t + 1e-9) {
                    done_ignition[k] = true;
                    // A motor whose tilt lockout the rocket leans past never lights (nor does anything that waits for it).
                    if motor.tilt_lockout.is_some_and(|limit| tilt(facing) > limit) {
                        hits.inhibited[k] = true;
                        inhibited = true;
                        due.push(Event { t: ti, kind: EventKind::IgnitionInhibited, altitude: 0.0, stage: Some(k) });
                    } else {
                        due.push(Event { t: ti, kind: EventKind::Ignition, altitude: 0.0, stage: Some(k) });
                    }
                }
                if let Some(tb) = ctx.sched.burnout[k].filter(|tb| !done_burnout[k] && *tb <= t + 1e-9) {
                    done_burnout[k] = true;
                    if !separation.is_some_and(|s| s < tb - 1e-9) {
                        due.push(Event { t: tb, kind: EventKind::Burnout, altitude: 0.0, stage: Some(k) });
                    }
                }
            }
            if let Some(ts) = separation.filter(|ts| !done_separation[k] && *ts <= t + 1e-9) {
                done_separation[k] = true;
                due.push(Event { t: ts, kind: EventKind::Separation, altitude: 0.0, stage: Some(k) });
            }
        }
        if inhibited {
            ctx.sched = Timeline::resolve(v, &hits);
        }
        due.sort_by(|a, b| a.t.total_cmp(&b.t));
        for mut e in due {
            e.t = t;
            e.altitude = pos[2];
            last_event_t = t;
            // The stage that separates is flown on its own from this state (see `branch`).
            if let (EventKind::Separation, Some(stage)) = (&e.kind, e.stage) {
                let whole = ctx.mass_props(t, stage).cg;
                handoffs.push(Handoff {
                    stage,
                    t,
                    pos,
                    vel,
                    att,
                    spin,
                    gust,
                    cg: whole,
                    sched: ctx.sched.clone(),
                    chutes: chutes.iter().zip(&chute_device).filter(|(_, &i)| input.recovery[i].stage == stage).map(|(c, &i)| (i, *c)).collect(),
                    deployed: deployed.clone(),
                });
                // The state is the CG's: the stack left flying goes on from its own CG, forward of the whole rocket's along the
                // axis, at the rocket's velocity there (`v + w × r`), as the stage does from its own (see `branch`).
                let along = whole - ctx.mass_props(t, stage + 1).cg;
                let offset = rotate(att, [along, 0.0, 0.0]);
                let turn = rotate(att, [0.0, spin[2] * along, -spin[1] * along]);
                for i in 0..3 {
                    pos[i] += offset[i];
                    vel[i] += turn[i];
                }
            }
            push_event(&mut events, &mut event_idx, &raws, e);
        }
        // Ejection deployments wait for their stage's charge, whenever the timeline learns of it.
        for (i, d) in input.recovery.iter().enumerate() {
            if d.deploy == Deploy::Ejection && deploy_at[i].is_none() && !skip[i] {
                deploy_at[i] = ctx.sched.ejection.get(d.stage).copied().flatten().map(|te| te + d.delay);
            }
        }
        // Devices whose stage has been dropped never deploy.
        for (i, d) in input.recovery.iter().enumerate() {
            if d.stage < nsep {
                deployed[i] = true;
            }
        }
        // A stage dropped once the airframe has come apart: the body goes on without the stage's sections.
        if let (Some(desc), true) = (input.descent.as_ref(), body.is_some() && nsep != body_nsep) {
            let groups = desc.groups(&deployed, nsep);
            let mine = desc.primary(&groups, nsep).clone();
            body = Some(Body::of(desc, &mine.sections, desc.any_open(&deployed, nsep), nsep));
            primary_sections.clone_from(&mine.sections);
            body_nsep = nsep;
        }
        let mode = mode_of(on_rail, &chutes, &body);
        let d0 = ctx.eval(t, &State { pos, vel, q: att, w: spin }, gust, nsep, mode, &chutes, body.as_ref());
        let raw = Raw { t, pos, vel, nsep, d: d0 };
        raws.push(raw);

        let last_burnout = ctx.sched.burnout.iter().flatten().copied().fold(0.0, f64::max);
        if on_rail && t > last_burnout + 0.5 && dot(vel, axis) <= 1e-9 {
            // Never left the pad: the thrust cannot lift the rocket.
            landed = true;
            final_raw = Some(raw);
            push_event(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Landing, altitude: 0.0, stage: None });
            break;
        }

        // Step size.
        let burning = d0.thrust > 0.0;
        let recent = t - last_event_t < 0.05;
        let pending = input.recovery.iter().enumerate().filter(|&(i, _)| !deployed[i] && !skip[i] && deploy_at[i].is_none()).map(|(_, d)| &d.deploy);
        let mut dt = if on_rail || recent {
            input.dt
        } else if burning {
            fidelity.burn_dt(input.dt)
        } else if let Some(step) = {
            let (above, rise) = clearance(input, pos, vel);
            steady(fidelity, mode, t, pos[2], above, vel[2], rise, apogee.is_some(), &d0, &chutes, pending)
        } {
            input.dt.max(step)
        } else if chutes.iter().any(|c| c.inflating_at(t)) {
            // Step finely through canopy inflation.
            input.dt.max(0.005)
        } else if !chutes.is_empty() {
            input.dt.max(0.02)
        } else {
            input.dt.max(0.01)
        };
        if mode == Mode::Rigid && d0.stiff > 0.0 {
            // Keep the fastest pitch/roll dynamics well inside the RK4 stability limit (about 2.8 / rate).
            dt = dt.min((0.3 / d0.stiff).max(1e-4));
        }
        let mut boundary = f64::INFINITY;
        for bt in ctx.sched.times().chain(step_times.iter().copied()).chain(deploy_at.iter().flatten().copied()) {
            if bt > t + 1e-9 && bt < boundary {
                boundary = bt;
            }
        }
        if boundary - t < dt {
            dt = boundary - t;
        } else if boundary - t < 1.5 * dt {
            dt = 0.5 * (boundary - t);
        }
        if dt < 1e-9 {
            dt = 1e-9;
        }

        // Gust update (held constant over the step): a first-order Gauss-Markov process whose spread is the turbulence
        // intensity times the mean wind at the rocket's altitude.
        let mean = ctx.wind_at(pos[2].max(0.0));
        let gust_sigma = intensity * mean[0].hypot(mean[1]);
        if gust_sigma > 0.0 {
            let a = (-dt / tau_gust).exp();
            let b = gust_sigma * (1.0 - a * a).sqrt();
            for (i, gi) in gust.iter_mut().enumerate() {
                let scale = if i == 2 { 0.5 } else { 1.0 };
                *gi = *gi * a + b * scale * rng.normal();
            }
        }

        // RK4 on position, velocity, attitude and body rate.
        let s0 = State { pos, vel, q: att, w: spin };
        let k1 = Slope::of(&s0, &d0);
        let s2 = s0.advanced(&k1, 0.5 * dt);
        let k2 = Slope::of(&s2, &ctx.eval(t + 0.5 * dt, &s2, gust, nsep, mode, &chutes, body.as_ref()));
        let s3 = s0.advanced(&k2, 0.5 * dt);
        let k3 = Slope::of(&s3, &ctx.eval(t + 0.5 * dt, &s3, gust, nsep, mode, &chutes, body.as_ref()));
        let s4 = s0.advanced(&k3, dt);
        let k4 = Slope::of(&s4, &ctx.eval(t + dt, &s4, gust, nsep, mode, &chutes, body.as_ref()));
        let next = s0.advanced(&Slope::rk4([&k1, &k2, &k3, &k4]), dt);
        let (t0, pos0, vel0) = (t, pos, vel);
        t += dt;
        (pos, vel, att, spin) = (next.pos, next.vel, next.q, next.w);

        // Rail exit.
        if on_rail {
            if dot(pos, axis) >= launch.rail_length {
                on_rail = false;
                rail_exit_velocity = dot(vel, vel).sqrt();
                let air = atm.at_agl(pos[2]);
                let wind = ctx.wind_at(pos[2].max(0.0));
                let rel = [vel[0] - wind[0], vel[1] - wind[1], vel[2]];
                let speed = dot(rel, rel).sqrt();
                let mach = speed / air.speed_of_sound;
                let cg = ctx.mass_props(t, nsep).cg;
                // The rigid body meets the air at the angle between its axis and the relative wind (the CP moves forward with it);
                // the point mass weathercocks perfectly.
                let alpha = if rigid_model && speed > 1e-9 { (dot(axis, rel) / speed).clamp(-1.0, 1.0).acos() } else { 0.0 };
                stability_off_rail = aeros[nsep.min(aeros.len() - 1)].margin_cal(mach, speed * air.density / air.viscosity, alpha, cg);
                last_event_t = t;
                push_event(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::RailExit, altitude: pos[2], stage: None });
            }
            continue;
        }

        // Altitude triggers of the staging fire the first step the rocket is at or above the altitude on the way up.
        if apogee.is_none() {
            let mut fired = false;
            for k in 0..n {
                if let Some(Trigger::Altitude(h)) = v.stages[k].motor.as_ref().map(|m| m.ignition.trigger) {
                    let armed = k == 0 || ctx.sched.ignition[k - 1].is_some_and(|i| i <= t);
                    if armed && hits.ignition[k].is_none() && pos[2] >= h {
                        hits.ignition[k] = Some(t);
                        fired = true;
                    }
                }
                if let (true, Trigger::Altitude(h)) = (k + 1 < n, v.stages[k].separation.trigger) {
                    let armed = ctx.sched.ignition[k].is_some_and(|i| i <= t);
                    if armed && hits.separation[k].is_none() && pos[2] >= h {
                        hits.separation[k] = Some(t);
                        fired = true;
                    }
                }
            }
            if fired {
                ctx.sched = Timeline::resolve(v, &hits);
            }
        }

        // Apogee.
        if apogee.is_none() && vel[2] <= 0.0 {
            let (ta, za) = if vel0[2] > 0.0 {
                let f = vel0[2] / (vel0[2] - vel[2]);
                (t0 + f * dt, pos0[2] + f * (pos[2] - pos0[2]))
            } else {
                (t, pos[2])
            };
            apogee = Some((ta, za));
            last_event_t = t;
            push_event(&mut events, &mut event_idx, &raws, Event { t: ta, kind: EventKind::Apogee, altitude: za, stage: None });
            for (i, d) in input.recovery.iter().enumerate() {
                if d.deploy == Deploy::Apogee && !deployed[i] && !skip[i] {
                    deploy_at[i] = Some(ta + d.delay);
                    if ta + d.delay > t {
                        step_times.push(ta + d.delay);
                    }
                }
            }
        }
        if apogee.is_some() {
            for (i, d) in input.recovery.iter().enumerate() {
                if let Deploy::Altitude(h) = d.deploy {
                    if !deployed[i] && !skip[i] && deploy_at[i].is_none() && pos[2] <= h {
                        deploy_at[i] = Some(t + d.delay);
                        if d.delay > 1e-9 {
                            step_times.push(t + d.delay);
                        }
                    }
                }
            }
        }
        // Speed and tilt deployments: descending slower than the speed, or leaning past the tilt off the rail.
        let air_speed = {
            let wind = ctx.wind_at(pos[2].max(0.0));
            ((vel[0] - wind[0]).powi(2) + (vel[1] - wind[1]).powi(2) + vel[2].powi(2)).sqrt()
        };
        let lean = tilt(pointing(on_rail, axis, rigid_model && chutes.is_empty() && body.is_none(), att, vel));
        for (i, d) in input.recovery.iter().enumerate() {
            let met = match d.deploy {
                Deploy::SpeedBelow(limit) => apogee.is_some() && air_speed < limit,
                Deploy::TiltAbove(limit) => lean > limit,
                _ => false,
            };
            if met && !deployed[i] && !skip[i] && deploy_at[i].is_none() {
                deploy_at[i] = Some(t + d.delay);
                if d.delay > 1e-9 {
                    step_times.push(t + d.delay);
                }
            }
        }

        let mut opened = false;
        // The devices that deploy this step, with whether a canopy was already open on the body when each did.
        let mut fresh: Vec<(usize, bool)> = Vec::new();
        for (i, d) in input.recovery.iter().enumerate() {
            if let Some(dt_at) = deploy_at[i] {
                if !deployed[i] && !skip[i] && t >= dt_at - 1e-9 {
                    deployed[i] = true;
                    opened = true;
                    let any_canopy = chutes.iter().any(|c| c.cd_area > 0.0);
                    fresh.push((i, any_canopy));
                    let wind = ctx.wind_at(pos[2].max(0.0));
                    let rel_speed = ((vel[0] - wind[0]).powi(2) + (vel[1] - wind[1]).powi(2) + vel[2].powi(2)).sqrt();
                    chutes.push(Chute::new(d.cd_area, t, rel_speed, d.deploy.drogue_class()));
                    chute_device.push(i);
                    // Under a canopy the descent is a point mass: the attitude follows the relative wind from here on.
                    spin = [0.0; 3];
                    last_event_t = t;
                    push_event(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Deploy(d.name.clone()), altitude: pos[2], stage: None });
                }
            }
        }
        // The phase changes with a canopy, or with the airframe coming apart when none is open yet (a device that went with a body
        // let go is that body's phase, not this one's: see below).
        let mut phase_changes = fresh.clone();
        let mut old_canopy_left = false;
        // The airframe after the deployments: nothing opens (one body, the whole rocket) or it comes apart, and the body holding the
        // motor mount goes on here while the others are let go.
        if let (true, Some(desc)) = (opened, input.descent.as_ref()) {
            let groups = desc.groups(&deployed, nsep);
            let mine = desc.primary(&groups, nsep).clone();
            body = Some(Body::of(desc, &mine.sections, desc.any_open(&deployed, nsep), nsep));
            body_nsep = nsep;
            primary_sections.clone_from(&mine.sections);
            let new_groups: Vec<&descent::Group> = groups.iter().filter(|g| g.sections != mine.sections && !released_sections.contains(&g.sections)).collect();
            for g in new_groups {
                released_sections.push(g.sections.clone());
                let theirs: Vec<(usize, Chute)> =
                    chutes.iter().zip(&chute_device).filter(|(_, &i)| g.sections.contains(&desc.hang(i))).map(|(c, &i)| (i, *c)).collect();
                for i in 0..input.recovery.len() {
                    if g.sections.contains(&desc.hang(i)) {
                        skip[i] = true;
                    }
                }
                let label_of = canopy_label(input, theirs.iter().map(|(i, _)| *i));
                released.push(BodyStart {
                    t,
                    pos,
                    vel,
                    att,
                    spin,
                    gust,
                    sched: ctx.sched.clone(),
                    sections: g.sections.clone(),
                    chutes: theirs,
                    deployed: deployed.clone(),
                    deploy_at: deploy_at.clone(),
                    step_times: step_times.clone(),
                    apogee: apogee.map(|a| a.0),
                    label: Some(label_of),
                });
            }
            phase_changes.retain(|(i, _)| mine.sections.contains(&desc.hang(*i)));
            // The canopies that hang from a body let go went with it.
            let keep: Vec<(Chute, usize)> =
                chutes.iter().zip(&chute_device).filter(|(_, &i)| mine.sections.contains(&desc.hang(i))).map(|(c, &i)| (*c, i)).collect();
            old_canopy_left = chute_device.iter().any(|i| !fresh.iter().any(|(f, _)| f == i) && !mine.sections.contains(&desc.hang(*i)));
            if keep.len() != chutes.len() {
                chutes = keep.iter().map(|(c, _)| *c).collect();
                chute_device = keep.iter().map(|(_, i)| *i).collect();
            }
        }
        for (i, any_canopy) in phase_changes {
            let d = &input.recovery[i];
            if d.cd_area > 0.0 {
                let wind = ctx.wind_at(pos[2].max(0.0));
                let rel_speed = ((vel[0] - wind[0]).powi(2) + (vel[1] - wind[1]).powi(2) + vel[2].powi(2)).sqrt();
                let t_inflate = chutes.iter().zip(&chute_device).rev().find(|(_, &dev)| dev == i).map_or(0.0, |(c, _)| c.t_inflate);
                let rho = atm.at_agl(pos[2]).density;
                let m = ctx.mass_props(t, nsep).mass;
                opening_shocks.push(super::OpeningShock::knacke(d.name.clone(), t, pos[2], rel_speed, rho, d.cd_area, t_inflate, m));
            }
            if d.cd_area > 0.0 || !any_canopy {
                if let Some(l) = label.take() {
                    rates.push((l, vel[2].abs()));
                }
                label = Some(if input.descent.is_some() { phase_label(d, any_canopy) } else { d.name.clone() });
            }
        }
        if old_canopy_left {
            // A canopy that was open before left with its body: this body is under what is left, or tumbling.
            if let Some(l) = label.take() {
                rates.push((l, vel[2].abs()));
            }
            label = Some(canopy_label(input, chute_device.iter().copied()));
        }

        // Landing.
        if let Some(f) = touchdown(input, pos0, pos) {
            let tl = t0 + f * dt;
            let mut lp = [0.0; 3];
            let mut lv = [0.0; 3];
            for i in 0..3 {
                lp[i] = pos0[i] + f * (pos[i] - pos0[i]);
                lv[i] = vel0[i] + f * (vel[i] - vel0[i]);
            }
            lp[2] = input.ground(lp[0], lp[1]);
            t = tl;
            pos = lp;
            vel = lv;
            ground_hit = dot(lv, lv).sqrt();
            ground_xy = [lp[0], lp[1]];
            if let Some(l) = label.take() {
                rates.push((l, ground_hit));
            }
            landed = true;
            let d = ctx.eval(t, &State { pos, vel, q: att, w: spin }, gust, nsep, mode_of(false, &chutes, &body), &chutes, body.as_ref());
            final_raw = Some(Raw { t, pos, vel, nsep, d: Diag { thrust: 0.0, ..d } });
            push_event(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Landing, altitude: lp[2], stage: None });
            break;
        }
    }
    if let Some(r) = final_raw {
        raws.push(r);
    } else if !landed {
        // Hit the time limit mid-flight: record the final state.
        let nsep = ctx.sched.separated(t);
        let d = ctx.eval(t, &State { pos, vel, q: att, w: spin }, gust, nsep, mode_of(on_rail, &chutes, &body), &chutes, body.as_ref());
        raws.push(Raw { t, pos, vel, nsep, d });
        ground_xy = [pos[0], pos[1]];
        ground_hit = dot(vel, vel).sqrt();
    }

    // Summary over the ascent (up to apogee, or the whole flight if there was none).
    let t_end_ascent = apogee.map_or(f64::INFINITY, |a| a.0);
    let (mut max_v, mut max_m, mut max_a, mut max_alpha) = (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    let rail_exit_t = events.iter().find(|e| e.kind == EventKind::RailExit).map_or(f64::INFINITY, |e| e.t);
    for r in raws.iter().filter(|r| r.t <= t_end_ascent) {
        if r.t > rail_exit_t && r.d.air_speed >= PEAK_ALPHA_MIN_SPEED {
            max_alpha = max_alpha.max(r.d.alpha);
        }
        max_v = max_v.max(dot(r.vel, r.vel).sqrt());
        max_m = max_m.max(r.d.mach);
        max_a = max_a.max(dot(r.d.acc, r.d.acc).sqrt());
    }
    let final_burn = n.checked_sub(1).and_then(|k| ctx.sched.burnout[k]).unwrap_or(0.0);

    // Spin: the roll rate at its peak, at the last burnout and at apogee (the last state at or before the event: a parachute
    // deployed at apogee stops the roll), and where it meets the pitch frequency.
    let roll = |r: &Raw| r.d.omega[0];
    let max_roll_rate = raws.iter().map(roll).fold(0.0, |m: f64, p| if p.abs() > m.abs() { p } else { m });
    let roll_at = |t: f64| raws.iter().rev().find(|r| r.t <= t + 1e-9).or(raws.first()).map_or(0.0, roll);
    let resonance = roll_resonance(raws.iter().map(|r| (r.t, roll(r), r.d.pitch_freq)));
    let flight_time = raws.last().map_or(0.0, |r| r.t);
    let bearing = ground_xy[0].atan2(ground_xy[1]).to_degrees().rem_euclid(360.0);
    let summary = Summary {
        apogee: apogee.map_or(0.0, |a| a.1),
        time_to_apogee: apogee.map_or(0.0, |a| a.0),
        optimum_delay: apogee.map_or(0.0, |a| (a.0 - final_burn).max(0.0)),
        max_velocity: max_v,
        max_mach: max_m,
        peak_angle_of_attack: max_alpha,
        max_acceleration_g: max_a / G0,
        rail_exit_velocity,
        stability_off_rail_cal: stability_off_rail,
        descent_rates: rates,
        ground_hit_velocity: ground_hit,
        landing_mass: raws.last().map_or(0.0, |r| r.d.mass),
        flight_time,
        landing: (ground_xy[0].hypot(ground_xy[1]), bearing),
        landing_position: ground_xy,
        max_roll_rate,
        roll_rate_at_burnout: roll_at(final_burn),
        roll_rate_at_apogee: apogee.map_or(0.0, |a| roll_at(a.0)),
        roll_resonance: resonance,
        body: match (&input.descent, &body) {
            (Some(desc), Some(_)) => desc.name(&primary_sections, &input.recovery),
            _ => "Rocket".to_string(),
        },
        canopies: chute_device.iter().filter(|&&i| input.recovery[i].cd_area > 0.0).map(|&i| input.recovery[i].name.clone()).collect(),
        peak_opening_shock: opening_shocks.iter().max_by(|a, b| a.peak_force.total_cmp(&b.peak_force)).cloned(),
        opening_shocks,
    };

    // Decimate.
    let samples = match fidelity {
        Fidelity::Full => record::samples(&raws, &event_idx, aeros, ctx.a_ref, launch.site_altitude),
        Fidelity::Summary => Vec::new(),
    };
    (FlightResult { trajectory: Trajectory { samples, events }, summary, branches: Vec::new() }, handoffs, released)
}
