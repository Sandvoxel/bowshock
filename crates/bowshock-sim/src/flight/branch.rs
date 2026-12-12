//! Dropped stages: each stage let go at a separation is flown alone from the rocket's state at that instant to the ground (see [`Vehicle::dropped_stage`]).
//! The upper stack never depends on a branch; the dropped stage has no nose (stagnation drag on its open face, `docs/aero-references.md`).

use super::descent::{self, body_mass, canopy_label, eval_body_6dof, phase_label, Body, BodyInertia, BodyStart};
use super::record;
use super::run::{pointing, tilt};
use super::{
    clearance, steady, touchdown, Branch, BranchKind, BranchSummary, Chute, Ctx, Deploy, Descent, DescentJoint, DescentSection, Diag, Event, EventKind,
    Fidelity, FlightModel, Launch, Mode, OpeningShock, Raw, RecoveryDevice, SimInput, Slope, State, Trajectory, Tweaks,
};
use crate::aero::Aero;
use crate::atmosphere::Atmosphere;
use crate::attitude::{dot, rotate, Quat, Vec3};
use crate::rng::Rng;
use crate::staging::Timeline;
use crate::vehicle::Vehicle;
use crate::G0;

/// The upper stack's state at a separation: where the dropped stage starts.
pub(super) struct Handoff {
    /// The stage that separated (firing order).
    pub stage: usize,
    /// Time (s) and the rocket's state then.
    pub t: f64,
    pub pos: Vec3,
    pub vel: Vec3,
    pub att: Quat,
    pub spin: Vec3,
    pub gust: [f64; 3],
    /// The rocket's CG station then (m from the nose tip): the point `pos` and `vel` are of.
    pub cg: f64,
    /// The staging timeline as it stood.
    pub sched: Timeline,
    /// The canopies already open that hang from the stage's devices: `(index into the vehicle's recovery list, canopy)`.
    pub chutes: Vec<(usize, Chute)>,
    /// Which recovery devices (by index) had deployed.
    pub deployed: Vec<bool>,
}

pub(super) fn push(events: &mut Vec<Event>, event_idx: &mut Vec<usize>, raws: &[Raw], e: Event) {
    event_idx.push(raws.len());
    events.push(e);
}

/// Stage `k` of `desc` on its own: its sections numbered from 0 as stage 0, its joints, and the devices `devices` (indices into
/// the upper stack's recovery list, in the order of the stage's own list). `None` when the stage has no joint to open.
fn stage_descent(desc: &Descent, k: usize, devices: &[usize]) -> Option<Descent> {
    let first = desc.sections.iter().position(|s| s.stage == k)?;
    let count = desc.sections[first..].iter().take_while(|s| s.stage == k).count();
    let local = |s: usize| (s >= first && s < first + count).then(|| s - first);
    let joints: Vec<DescentJoint> = desc
        .joints
        .iter()
        .filter(|j| local(j.fore).is_some() && local(j.fore + 1).is_some())
        .map(|j| DescentJoint {
            fore: j.fore - first,
            opened_by: j.opened_by.iter().filter_map(|&i| devices.iter().position(|&d| d == i)).collect(),
            tethered: j.tethered,
        })
        .collect();
    if joints.is_empty() {
        return None;
    }
    Some(Descent {
        sections: desc.sections[first..first + count].iter().map(|s| DescentSection { stage: 0, ..s.clone() }).collect(),
        joints,
        hangs: devices.iter().map(|&i| desc.hangs.get(i).copied().flatten().and_then(local)).collect(),
        motor_sections: vec![local(desc.motor_section(k)).unwrap_or(count - 1)],
    })
}

/// Flies the stage of `h` to the ground with `fidelity`, then the bodies it let go on the way (see the module docs); empty for
/// a vehicle that has no such stage.
pub(super) fn fly(parent: &SimInput, launch: &Launch, tw: Tweaks, h: &Handoff, fidelity: Fidelity) -> Vec<Branch> {
    let k = h.stage;
    let Some(vehicle): Option<Vehicle> = parent.vehicle.dropped_stage(k) else { return Vec::new() };
    let joint = parent.vehicle.stages[k + 1].aft_station;
    // The stage's devices, by their index in the upper stack's list: on this body they are the whole list, as stage 0.
    let devices: Vec<usize> = parent.recovery.iter().enumerate().filter(|(_, d)| d.stage == k).map(|(i, _)| i).collect();
    let local = |i: usize| devices.iter().position(|&d| d == i);
    let input = SimInput {
        vehicle,
        launch: launch.clone(),
        recovery: devices.iter().map(|&i| RecoveryDevice { stage: 0, ..parent.recovery[i].clone() }).collect(),
        dt: parent.dt,
        max_time: parent.max_time,
        model: parent.model,
        drag_tables: Vec::new(),
        descent: parent.descent.as_ref().and_then(|d| stage_descent(d, k, &devices)),
        terrain: parent.terrain.clone(),
        jet_base_drag: parent.jet_base_drag,
    };
    let aeros = vec![if input.jet_base_drag { Aero::new(&input.vehicle) } else { Aero::new(&input.vehicle).without_jet() }];

    let th = launch.angle_from_vertical;
    let axis = [th.sin() * launch.direction.sin(), th.sin() * launch.direction.cos(), th.cos()];
    let (g_surface, omega) = match launch.latitude {
        Some(lat) => (super::normal_gravity(lat), Some([0.0, super::EARTH_RATE * lat.cos(), super::EARTH_RATE * lat.sin()])),
        None => (G0, None),
    };
    let has_motor = input.vehicle.stages[0].motor.is_some();
    let ctx = Ctx {
        input: &input,
        launch,
        tw,
        aeros: &aeros,
        atm: Atmosphere::new(launch.site_altitude, launch.ground_temperature),
        sched: Timeline { ignition: vec![h.sched.ignition[k]], burnout: vec![h.sched.burnout[k]], separation: vec![None], ejection: vec![h.sched.ejection[k]] },
        wind: launch.wind_profile(),
        axis,
        a_ref: input.vehicle.reference_area().max(1e-12),
        g_surface,
        omega,
        burns: super::Burn::of_stages(&input.vehicle),
        cross: std::cell::Cell::new(None),
        tumble_cda: super::airframe_tumble_cda(&input.vehicle),
    };

    let rigid_model = input.model == FlightModel::RigidBody;
    let mode_of = |chutes: &[Chute], body: &Option<Body>| if rigid_model && chutes.is_empty() && body.is_none() { Mode::Rigid } else { Mode::Point };
    let (mut t, mut pos, mut vel, mut att, mut spin, mut gust) = (h.t, h.pos, h.vel, h.att, h.spin, h.gust);
    // The handoff state is the whole rocket's, at its CG: the stage flies from its own CG, `cg - stage cg` aft of that along
    // the axis (body x is towards the nose), moving with the rocket's velocity there (`v + w × r`).
    let along = h.cg - (ctx.mass_props(t, 0).cg + joint);
    let offset = rotate(att, [along, 0.0, 0.0]);
    let turn = rotate(att, [0.0, spin[2] * along, -spin[1] * along]);
    for i in 0..3 {
        pos[i] += offset[i];
        vel[i] += turn[i];
    }
    let mut rng = Rng::new(launch.seed ^ 0xA5A5_5A5A_1234_5678 ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let intensity = launch.turbulence.intensity();
    let tau_gust = 1.5;

    let mut raws: Vec<Raw> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    let mut event_idx: Vec<usize> = Vec::new();
    push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Separation, altitude: pos[2], stage: Some(k) });

    // The devices on this body: whether each has deployed, when it will, and the canopies already open.
    let mut deployed: Vec<bool> = devices.iter().map(|&i| h.deployed.get(i).copied().unwrap_or(false)).collect();
    let mut deploy_at: Vec<Option<f64>> =
        input.recovery.iter().zip(&deployed).map(|(d, &done)| (!done && d.deploy == Deploy::Launch).then_some(d.delay)).collect();
    let mut step_times: Vec<f64> = Vec::new();
    let mut chutes: Vec<Chute> = h.chutes.iter().map(|(_, c)| *c).collect();
    let mut chute_device: Vec<usize> = h.chutes.iter().map(|(i, _)| local(*i).unwrap_or(0)).collect();
    let mut label: Option<String> = h.chutes.last().map(|(i, _)| parent.recovery[*i].name.clone());
    let mut rates: Vec<(String, f64)> = Vec::new();
    let mut apogee: Option<f64> = None;
    // A burnout that has not happened yet is reported (the upper stack's own record holds the ones before the separation).
    let mut burnout_pending = has_motor && ctx.sched.burnout[0].is_some_and(|tb| tb > t + 1e-9);
    // Once the stage comes apart (see `descent.rs`): the body flying as this branch, the devices that went with a body let go,
    // and the bodies let go.
    let mut body: Option<Body> = None;
    let mut mine_sections: Vec<usize> = Vec::new();
    let mut skip = vec![false; input.recovery.len()];
    let mut released: Vec<BodyStart> = Vec::new();
    let mut released_sections: Vec<Vec<usize>> = Vec::new();
    let mut opening_shocks: Vec<OpeningShock> = Vec::new();

    let mut last_event_t = t;
    let mut landed = false;
    let (mut ground_hit, mut ground_xy, mut descent_rate) = (0.0, [0.0; 2], 0.0);
    let mut final_raw: Option<Raw> = None;
    let eval = |t: f64, st: &State, gust: [f64; 3], mode: Mode, chutes: &[Chute], body: Option<&Body>, sections: &[usize]| -> Diag {
        let base = ctx.eval(t, st, gust, 0, mode, chutes, body);
        if rigid_model && mode == Mode::Point {
            let props = ctx.mass_props(t, 0);
            let inertia = match (input.descent.as_ref(), body) {
                (Some(desc), Some(b)) if !sections.is_empty() => BodyInertia::for_sections(&ctx, desc, sections, b, base.mass, props),
                _ => BodyInertia::for_stage(&ctx, props),
            };
            let mean = ctx.wind_at(st.pos[2].max(0.0));
            let rel = [st.vel[0] - (mean[0] + gust[0]), st.vel[1] - (mean[1] + gust[1]), st.vel[2] - gust[2]];
            eval_body_6dof(base, st, rel, inertia, chutes.iter().any(|c| c.cd_area > 0.0))
        } else {
            base
        }
    };
    while t < input.max_time {
        if burnout_pending && ctx.sched.burnout[0].is_some_and(|tb| tb <= t + 1e-9) {
            burnout_pending = false;
            last_event_t = t;
            push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Burnout, altitude: pos[2], stage: Some(k) });
        }
        // Ejection deployments wait for the stage's own charge.
        for (j, d) in input.recovery.iter().enumerate() {
            if d.deploy == Deploy::Ejection && !deployed[j] && !skip[j] && deploy_at[j].is_none() {
                deploy_at[j] = ctx.sched.ejection[0].map(|te| te + d.delay);
            }
        }
        let mode = mode_of(&chutes, &body);
        let d0 = eval(t, &State { pos, vel, q: att, w: spin }, gust, mode, &chutes, body.as_ref(), &mine_sections);
        raws.push(Raw { t, pos, vel, nsep: 0, d: d0 });

        // Step size, by the upper stack's rules.
        let recent = t - last_event_t < 0.05;
        let pending = input.recovery.iter().enumerate().filter(|&(j, _)| !deployed[j] && !skip[j] && deploy_at[j].is_none()).map(|(_, d)| &d.deploy);
        let mut dt = if recent {
            input.dt
        } else if d0.thrust > 0.0 {
            fidelity.burn_dt(input.dt)
        } else if let Some(step) = {
            let (above, rise) = clearance(&input, pos, vel);
            steady(fidelity, mode, t, pos[2], above, vel[2], rise, apogee.is_some(), &d0, &chutes, pending)
        } {
            input.dt.max(step)
        } else if chutes.iter().any(|c| c.inflating_at(t)) {
            input.dt.max(0.005)
        } else if !chutes.is_empty() {
            input.dt.max(0.02)
        } else {
            input.dt.max(0.01)
        };
        if rigid_model && d0.stiff > 0.0 {
            let cap = if mode == Mode::Rigid || fidelity == Fidelity::Full { 0.3 } else { 0.8 };
            dt = dt.min((cap / d0.stiff).max(1e-4));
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

        // Gust, held constant over the step.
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
        let k2 = Slope::of(&s2, &eval(t + 0.5 * dt, &s2, gust, mode, &chutes, body.as_ref(), &mine_sections));
        let s3 = s0.advanced(&k2, 0.5 * dt);
        let k3 = Slope::of(&s3, &eval(t + 0.5 * dt, &s3, gust, mode, &chutes, body.as_ref(), &mine_sections));
        let s4 = s0.advanced(&k3, dt);
        let k4 = Slope::of(&s4, &eval(t + dt, &s4, gust, mode, &chutes, body.as_ref(), &mine_sections));
        let next = s0.advanced(&Slope::rk4([&k1, &k2, &k3, &k4]), dt);
        let (t0, pos0, vel0) = (t, pos, vel);
        t += dt;
        (pos, vel, att, spin) = (next.pos, next.vel, next.q, next.w);

        // The stage's own apogee, for the devices that wait for it.
        if apogee.is_none() && vel[2] <= 0.0 {
            let ta = if vel0[2] > 0.0 { t0 + vel0[2] / (vel0[2] - vel[2]) * dt } else { t };
            apogee = Some(ta);
            for (j, d) in input.recovery.iter().enumerate() {
                if d.deploy == Deploy::Apogee && !deployed[j] && !skip[j] {
                    deploy_at[j] = Some(ta + d.delay);
                    if ta + d.delay > t {
                        step_times.push(ta + d.delay);
                    }
                }
            }
        }
        if apogee.is_some() {
            for (j, d) in input.recovery.iter().enumerate() {
                if let Deploy::Altitude(height) = d.deploy {
                    if !deployed[j] && !skip[j] && deploy_at[j].is_none() && pos[2] <= height {
                        deploy_at[j] = Some(t + d.delay);
                        if d.delay > 1e-9 {
                            step_times.push(t + d.delay);
                        }
                    }
                }
            }
        }
        // Speed and tilt deployments.
        let air_speed = {
            let wind = ctx.wind_at(pos[2].max(0.0));
            ((vel[0] - wind[0]).powi(2) + (vel[1] - wind[1]).powi(2) + vel[2].powi(2)).sqrt()
        };
        let lean = tilt(pointing(false, axis, rigid_model, att, vel));
        for (j, d) in input.recovery.iter().enumerate() {
            let met = match d.deploy {
                Deploy::SpeedBelow(limit) => apogee.is_some() && air_speed < limit,
                Deploy::TiltAbove(limit) => lean > limit,
                _ => false,
            };
            if met && !deployed[j] && !skip[j] && deploy_at[j].is_none() {
                deploy_at[j] = Some(t + d.delay);
                if d.delay > 1e-9 {
                    step_times.push(t + d.delay);
                }
            }
        }
        // The devices that deploy this step, with whether a canopy was already open on the body when each did.
        let pre_spin = spin;
        let mut fresh: Vec<(usize, bool)> = Vec::new();
        let mut fresh_chutes: Vec<(usize, Chute, f64)> = Vec::new();
        for (j, d) in input.recovery.iter().enumerate() {
            if let Some(at) = deploy_at[j] {
                if !deployed[j] && !skip[j] && t >= at - 1e-9 {
                    deployed[j] = true;
                    fresh.push((j, chutes.iter().any(|c| c.cd_area > 0.0)));
                    let wind = ctx.wind_at(pos[2].max(0.0));
                    let rel_speed = ((vel[0] - wind[0]).powi(2) + (vel[1] - wind[1]).powi(2) + vel[2].powi(2)).sqrt();
                    let chute = Chute::new(d.cd_area, t, rel_speed, d.deploy.drogue_class());
                    chutes.push(chute);
                    chute_device.push(j);
                    if d.cd_area > 0.0 {
                        fresh_chutes.push((j, chute, rel_speed));
                    }
                    if !rigid_model {
                        spin = [0.0; 3];
                    }
                    last_event_t = t;
                    push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Deploy(d.name.clone()), altitude: pos[2], stage: None });
                }
            }
        }
        // The phase changes with each deployment; once the stage can come apart, as on the upper stack (see `run.rs`).
        let mut phase_changes = fresh.clone();
        let mut old_canopy_left = false;
        if let (false, Some(desc)) = (fresh.is_empty(), input.descent.as_ref()) {
            let groups = desc.groups(&deployed, 0);
            let mine = desc.primary(&groups, 0).clone();
            mine_sections.clone_from(&mine.sections);
            body = Some(Body::of(desc, &mine.sections, desc.any_open(&deployed, 0), 0));
            let new_groups: Vec<&descent::Group> = groups.iter().filter(|g| g.sections != mine.sections && !released_sections.contains(&g.sections)).collect();
            for g in new_groups {
                released_sections.push(g.sections.clone());
                let theirs: Vec<(usize, Chute)> =
                    chutes.iter().zip(&chute_device).filter(|(_, &j)| g.sections.contains(&desc.hang(j))).map(|(c, &j)| (j, *c)).collect();
                for (j, s) in skip.iter_mut().enumerate() {
                    *s |= g.sections.contains(&desc.hang(j));
                }
                let label_of = canopy_label(&input, theirs.iter().map(|(j, _)| *j));
                released.push(BodyStart {
                    t,
                    pos,
                    vel,
                    att,
                    spin: pre_spin,
                    gust,
                    sched: ctx.sched.clone(),
                    sections: g.sections.clone(),
                    chutes: theirs,
                    deployed: deployed.clone(),
                    deploy_at: deploy_at.clone(),
                    step_times: step_times.clone(),
                    apogee,
                    label: Some(label_of),
                });
            }
            phase_changes.retain(|(j, _)| mine.sections.contains(&desc.hang(*j)));
            // The canopies that hang from a body let go went with it.
            let keep: Vec<(Chute, usize)> =
                chutes.iter().zip(&chute_device).filter(|(_, &j)| mine.sections.contains(&desc.hang(j))).map(|(c, &j)| (*c, j)).collect();
            old_canopy_left = chute_device.iter().any(|j| !fresh.iter().any(|(f, _)| f == j) && !mine.sections.contains(&desc.hang(*j)));
            if keep.len() != chutes.len() {
                chutes = keep.iter().map(|(c, _)| *c).collect();
                chute_device = keep.iter().map(|(_, j)| *j).collect();
            }
        }
        if !fresh_chutes.is_empty() {
            let air = ctx.atm.at_agl(pos[2].max(0.0));
            let mass = body_mass(&ctx, t, body.as_ref());
            for (j, c, rel_speed) in fresh_chutes {
                if input.descent.is_none() || chute_device.contains(&j) {
                    opening_shocks.push(OpeningShock::knacke(input.recovery[j].name.clone(), t, pos[2], rel_speed, air.density, c.cd_area, c.t_inflate, mass));
                }
            }
        }
        for (j, any_canopy) in phase_changes {
            let d = &input.recovery[j];
            if input.descent.is_none() || d.cd_area > 0.0 || !any_canopy {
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
            label = Some(canopy_label(&input, chute_device.iter().copied()));
        }

        // Landing.
        if let Some(f) = touchdown(&input, pos0, pos) {
            let tl = t0 + f * dt;
            let mut lp = [0.0; 3];
            let mut lv = [0.0; 3];
            for i in 0..3 {
                lp[i] = pos0[i] + f * (pos[i] - pos0[i]);
                lv[i] = vel0[i] + f * (vel[i] - vel0[i]);
            }
            lp[2] = input.ground(lp[0], lp[1]);
            t = tl;
            (pos, vel) = (lp, lv);
            ground_hit = dot(lv, lv).sqrt();
            descent_rate = (-lv[2]).max(0.0);
            ground_xy = [lp[0], lp[1]];
            if let Some(l) = label.take() {
                rates.push((l, ground_hit));
            }
            landed = true;
            let d = eval(t, &State { pos, vel, q: att, w: spin }, gust, mode_of(&chutes, &body), &chutes, body.as_ref(), &mine_sections);
            final_raw = Some(Raw { t, pos, vel, nsep: 0, d: Diag { thrust: 0.0, ..d } });
            push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Landing, altitude: lp[2], stage: None });
            break;
        }
    }
    if let Some(r) = final_raw {
        raws.push(r);
    } else if !landed {
        // Hit the time limit in the air: record the final state.
        let d = eval(t, &State { pos, vel, q: att, w: spin }, gust, mode_of(&chutes, &body), &chutes, body.as_ref(), &mine_sections);
        raws.push(Raw { t, pos, vel, nsep: 0, d });
        ground_xy = [pos[0], pos[1]];
        ground_hit = dot(vel, vel).sqrt();
        descent_rate = (-vel[2]).max(0.0);
    }

    let max_velocity = raws.iter().map(|r| dot(r.vel, r.vel).sqrt()).fold(0.0, f64::max);
    let bearing = ground_xy[0].atan2(ground_xy[1]).to_degrees().rem_euclid(360.0);
    let peak_opening_shock = opening_shocks.iter().map(|s| s.peak_force).fold(0.0, f64::max);
    let summary = BranchSummary {
        max_velocity,
        descent_rates: rates,
        descent_rate,
        ground_hit_velocity: ground_hit,
        landing_mass: raws.last().map_or(0.0, |r| r.d.mass),
        flight_time: raws.last().map_or(t, |r| r.t),
        landing: (ground_xy[0].hypot(ground_xy[1]), bearing),
        landing_position: ground_xy,
        opening_shocks,
        peak_opening_shock,
    };
    let samples = match fidelity {
        Fidelity::Full => record::samples(&raws, &event_idx, &aeros, ctx.a_ref, launch.site_altitude),
        Fidelity::Summary => Vec::new(),
    };
    let name = if parent.vehicle.stages.len() == 2 { "Booster".to_string() } else { format!("Stage {}", k + 1) };
    let mut out = vec![Branch {
        kind: BranchKind::Stage,
        canopies: chute_device.iter().filter(|&&j| input.recovery[j].cd_area > 0.0).map(|&j| input.recovery[j].name.clone()).collect(),
        name,
        stage: k,
        start: h.t,
        trajectory: Trajectory { samples, events },
        summary,
    }];
    let mut bodies = Vec::new();
    for s in released {
        descent::fly_body(&input, launch, tw, &aeros, s, fidelity, &mut bodies);
    }
    bodies.sort_by(|a, b| a.start.total_cmp(&b.start));
    out.extend(bodies);
    // The stage's own stations are from the joint; the samples quote them from the nose tip of the whole rocket.
    for s in out.iter_mut().flat_map(|b| &mut b.trajectory.samples) {
        s.cg += joint;
        s.cp += joint;
    }
    out
}
