//! Dropped stages: each stage let go at a separation is flown alone from the rocket's state at that instant to the ground (see [`Vehicle::dropped_stage`]).
//! The upper stack never depends on a branch; the dropped stage has no nose (stagnation drag on its open face, `docs/aero-references.md`).

use super::descent::{self, body_mass, canopy_label, eval_body_6dof, phase_label, Body, BodyInertia, BodyStart};
use super::record;
use super::run::{clamp_to_boundary, interpolate_touchdown, pointing, rel_air_speed, rk4_step, tilt, update_gust};
use super::{
    clearance, steady, Branch, BranchKind, BranchSummary, Chute, Ctx, Deploy, Descent, DescentJoint, DescentSection, Diag, Event, EventKind, Fidelity,
    FlightModel, Launch, Mode, OpeningShock, Raw, RecoveryDevice, SimInput, State, Trajectory, Tweaks,
};
use crate::aero::Aero;
use crate::attitude::{dot, rotate, Quat, Vec3};
use crate::rng::Rng;
use crate::staging::Timeline;
use crate::vehicle::Vehicle;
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

/// Mutable state for a dropped stage flown by [`fly`].
struct StageBranch<'a> {
    ctx: Ctx<'a>,
    stage: usize,
    fidelity: Fidelity,
    rigid_model: bool,
    t: f64,
    pos: Vec3,
    vel: Vec3,
    att: Quat,
    spin: Vec3,
    gust: [f64; 3],
    rng: Rng,
    intensity: f64,
    raws: Vec<Raw>,
    events: Vec<Event>,
    event_idx: Vec<usize>,
    deployed: Vec<bool>,
    deploy_at: Vec<Option<f64>>,
    step_times: Vec<f64>,
    chutes: Vec<Chute>,
    chute_device: Vec<usize>,
    label: Option<String>,
    rates: Vec<(String, f64)>,
    apogee: Option<f64>,
    burnout_pending: bool,
    body: Option<Body>,
    mine_sections: Vec<usize>,
    skip: Vec<bool>,
    released: Vec<BodyStart>,
    released_sections: Vec<Vec<usize>>,
    opening_shocks: Vec<OpeningShock>,
    last_event_t: f64,
    landed: bool,
    ground_hit: f64,
    ground_xy: [f64; 2],
    descent_rate: f64,
    final_raw: Option<Raw>,
}

impl<'a> StageBranch<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        parent: &SimInput,
        input: &'a SimInput,
        launch: &'a Launch,
        tw: Tweaks<'a>,
        aeros: &'a [Aero],
        h: &Handoff,
        devices: &[usize],
        joint: f64,
        fidelity: Fidelity,
    ) -> Self {
        let k = h.stage;
        let sched =
            Timeline { ignition: vec![h.sched.ignition[k]], burnout: vec![h.sched.burnout[k]], separation: vec![None], ejection: vec![h.sched.ejection[k]] };
        let ctx = Ctx::build(input, launch, tw, aeros, sched);
        let (t, mut pos, mut vel, att, spin, gust) = (h.t, h.pos, h.vel, h.att, h.spin, h.gust);
        // Shift from the whole rocket's CG to the separated stage's own CG, with `v + w × r`.
        let along = h.cg - (ctx.mass_props(t, 0).cg + joint);
        let offset = rotate(att, [along, 0.0, 0.0]);
        let turn = rotate(att, [0.0, spin[2] * along, -spin[1] * along]);
        for i in 0..3 {
            pos[i] += offset[i];
            vel[i] += turn[i];
        }
        let deployed: Vec<bool> = devices.iter().map(|&i| h.deployed.get(i).copied().unwrap_or(false)).collect();
        let deploy_at = input.recovery.iter().zip(&deployed).map(|(d, &done)| (!done && d.deploy == Deploy::Launch).then_some(d.delay)).collect();
        let local = |i: usize| devices.iter().position(|&d| d == i);
        let burnout_pending = input.vehicle.stages[0].motor.is_some() && ctx.sched.burnout[0].is_some_and(|tb| tb > t + 1e-9);
        let mut br = Self {
            ctx,
            stage: k,
            fidelity,
            rigid_model: input.model == FlightModel::RigidBody,
            t,
            pos,
            vel,
            att,
            spin,
            gust,
            rng: Rng::new(launch.seed ^ 0xA5A5_5A5A_1234_5678 ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
            intensity: launch.turbulence.intensity(),
            raws: Vec::new(),
            events: Vec::new(),
            event_idx: Vec::new(),
            deployed,
            deploy_at,
            step_times: Vec::new(),
            chutes: h.chutes.iter().map(|(_, c)| *c).collect(),
            chute_device: h.chutes.iter().map(|(i, _)| local(*i).unwrap_or(0)).collect(),
            label: h.chutes.last().map(|(i, _)| parent.recovery[*i].name.clone()),
            rates: Vec::new(),
            apogee: None,
            burnout_pending,
            body: None,
            mine_sections: Vec::new(),
            skip: vec![false; input.recovery.len()],
            released: Vec::new(),
            released_sections: Vec::new(),
            opening_shocks: Vec::new(),
            last_event_t: t,
            landed: false,
            ground_hit: 0.0,
            ground_xy: [0.0; 2],
            descent_rate: 0.0,
            final_raw: None,
        };
        push(&mut br.events, &mut br.event_idx, &br.raws, Event { t, kind: EventKind::Separation, altitude: pos[2], stage: Some(k) });
        br
    }

    fn mode(&self) -> Mode {
        if self.rigid_model && self.chutes.is_empty() && self.body.is_none() {
            Mode::Rigid
        } else {
            Mode::Point
        }
    }

    fn state(&self) -> State {
        State { pos: self.pos, vel: self.vel, q: self.att, w: self.spin }
    }

    fn eval(&self, t: f64, st: &State, mode: Mode) -> Diag {
        let base = self.ctx.eval(t, st, self.gust, 0, mode, &self.chutes, self.body.as_ref());
        if self.rigid_model && mode == Mode::Point {
            let props = self.ctx.mass_props(t, 0);
            let inertia = match (self.ctx.input.descent.as_ref(), self.body.as_ref()) {
                (Some(desc), Some(b)) if !self.mine_sections.is_empty() => BodyInertia::for_sections(&self.ctx, desc, &self.mine_sections, b, base.mass, props),
                _ => BodyInertia::for_stage(&self.ctx, props),
            };
            let mean = self.ctx.wind_at(st.pos[2].max(0.0));
            let rel = [st.vel[0] - (mean[0] + self.gust[0]), st.vel[1] - (mean[1] + self.gust[1]), st.vel[2] - self.gust[2]];
            eval_body_6dof(base, st, rel, inertia, self.chutes.iter().any(|c| c.cd_area > 0.0))
        } else {
            base
        }
    }

    fn step_size(&self, mode: Mode, d0: &Diag) -> f64 {
        let input = self.ctx.input;
        let recent = self.t - self.last_event_t < 0.05;
        let pending =
            input.recovery.iter().enumerate().filter(|&(j, _)| !self.deployed[j] && !self.skip[j] && self.deploy_at[j].is_none()).map(|(_, d)| &d.deploy);
        let mut dt = if recent {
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
        if self.rigid_model && d0.stiff > 0.0 {
            let cap = if mode == Mode::Rigid || self.fidelity == Fidelity::Full { 0.3 } else { 0.8 };
            dt = dt.min((cap / d0.stiff).max(1e-4));
        }
        let boundaries = self.ctx.sched.times().chain(self.step_times.iter().copied()).chain(self.deploy_at.iter().flatten().copied());
        clamp_to_boundary(self.t, dt, boundaries)
    }

    /// Checks stage apogee and schedules apogee, altitude, speed-below, and tilt-above deployments.
    fn check_recovery_triggers(&mut self, t0: f64, vel0: Vec3, dt: f64) {
        let input = self.ctx.input;
        if self.apogee.is_none() && self.vel[2] <= 0.0 {
            let ta = if vel0[2] > 0.0 { t0 + vel0[2] / (vel0[2] - self.vel[2]) * dt } else { self.t };
            self.apogee = Some(ta);
            for (j, d) in input.recovery.iter().enumerate() {
                if d.deploy == Deploy::Apogee && !self.deployed[j] && !self.skip[j] {
                    self.deploy_at[j] = Some(ta + d.delay);
                    if ta + d.delay > self.t {
                        self.step_times.push(ta + d.delay);
                    }
                }
            }
        }
        let air_speed = rel_air_speed(&self.ctx, self.pos, self.vel);
        let lean = tilt(pointing(false, self.ctx.axis, self.rigid_model, self.att, self.vel));
        for (j, d) in input.recovery.iter().enumerate() {
            if self.deployed[j] || self.skip[j] || self.deploy_at[j].is_some() {
                continue;
            }
            let met = match d.deploy {
                Deploy::Altitude(height) => self.apogee.is_some() && self.pos[2] <= height,
                Deploy::SpeedBelow(limit) => self.apogee.is_some() && air_speed < limit,
                Deploy::TiltAbove(limit) => lean > limit,
                _ => false,
            };
            if met {
                self.deploy_at[j] = Some(self.t + d.delay);
                if d.delay > 1e-9 {
                    self.step_times.push(self.t + d.delay);
                }
            }
        }
    }

    /// Deploys due devices on the stage, releases detached bodies, and records shocks and phase labels.
    fn deploy_due_devices(&mut self) {
        let input = self.ctx.input;
        let pre_spin = self.spin;
        let mut fresh: Vec<(usize, bool)> = Vec::new();
        let mut fresh_chutes: Vec<(usize, Chute, f64)> = Vec::new();
        for (j, d) in input.recovery.iter().enumerate() {
            if let Some(at) = self.deploy_at[j] {
                if !self.deployed[j] && !self.skip[j] && self.t >= at - 1e-9 {
                    self.deployed[j] = true;
                    fresh.push((j, self.chutes.iter().any(|c| c.cd_area > 0.0)));
                    let rel_speed = rel_air_speed(&self.ctx, self.pos, self.vel);
                    let chute = Chute::new(d.cd_area, self.t, rel_speed, d.deploy.drogue_class());
                    self.chutes.push(chute);
                    self.chute_device.push(j);
                    if d.cd_area > 0.0 {
                        fresh_chutes.push((j, chute, rel_speed));
                    }
                    if !self.rigid_model {
                        self.spin = [0.0; 3];
                    }
                    self.last_event_t = self.t;
                    push(
                        &mut self.events,
                        &mut self.event_idx,
                        &self.raws,
                        Event { t: self.t, kind: EventKind::Deploy(d.name.clone()), altitude: self.pos[2], stage: None },
                    );
                }
            }
        }
        let mut phase_changes = fresh.clone();
        let old_canopy_left = match (fresh.is_empty(), input.descent.as_ref()) {
            (false, Some(desc)) => self.split_released_bodies(desc, pre_spin, &fresh, &mut phase_changes),
            _ => false,
        };
        if !fresh_chutes.is_empty() {
            let air = self.ctx.atm.at_agl(self.pos[2].max(0.0));
            let mass = body_mass(&self.ctx, self.t, self.body.as_ref());
            for (j, c, rel_speed) in fresh_chutes {
                if input.descent.is_none() || self.chute_device.contains(&j) {
                    self.opening_shocks.push(OpeningShock::knacke(
                        input.recovery[j].name.clone(),
                        self.t,
                        self.pos[2],
                        rel_speed,
                        air.density,
                        c.cd_area,
                        c.t_inflate,
                        mass,
                    ));
                }
            }
        }
        for (j, any_canopy) in phase_changes {
            let d = &input.recovery[j];
            if input.descent.is_none() || d.cd_area > 0.0 || !any_canopy {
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

    fn split_released_bodies(&mut self, desc: &Descent, pre_spin: Vec3, fresh: &[(usize, bool)], phase_changes: &mut Vec<(usize, bool)>) -> bool {
        let input = self.ctx.input;
        let groups = desc.groups(&self.deployed, 0);
        let mine = desc.primary(&groups, 0).clone();
        self.mine_sections.clone_from(&mine.sections);
        self.body = Some(Body::of(desc, &mine.sections, desc.any_open(&self.deployed, 0), 0));
        let new_groups: Vec<&descent::Group> = groups.iter().filter(|g| g.sections != mine.sections && !self.released_sections.contains(&g.sections)).collect();
        for g in new_groups {
            self.released_sections.push(g.sections.clone());
            let theirs: Vec<(usize, Chute)> =
                self.chutes.iter().zip(&self.chute_device).filter(|(_, &j)| g.sections.contains(&desc.hang(j))).map(|(c, &j)| (j, *c)).collect();
            for (j, s) in self.skip.iter_mut().enumerate() {
                *s |= g.sections.contains(&desc.hang(j));
            }
            let label_of = canopy_label(input, theirs.iter().map(|(j, _)| *j));
            self.released.push(BodyStart {
                t: self.t,
                pos: self.pos,
                vel: self.vel,
                att: self.att,
                spin: pre_spin,
                gust: self.gust,
                sched: self.ctx.sched.clone(),
                sections: g.sections.clone(),
                chutes: theirs,
                deployed: self.deployed.clone(),
                deploy_at: self.deploy_at.clone(),
                step_times: self.step_times.clone(),
                apogee: self.apogee,
                label: Some(label_of),
            });
        }
        phase_changes.retain(|(j, _)| mine.sections.contains(&desc.hang(*j)));
        let keep: Vec<(Chute, usize)> =
            self.chutes.iter().zip(&self.chute_device).filter(|(_, &j)| mine.sections.contains(&desc.hang(j))).map(|(c, &j)| (*c, j)).collect();
        let old_canopy_left = self.chute_device.iter().any(|j| !fresh.iter().any(|(f, _)| f == j) && !mine.sections.contains(&desc.hang(*j)));
        if keep.len() != self.chutes.len() {
            self.chutes = keep.iter().map(|(c, _)| *c).collect();
            self.chute_device = keep.iter().map(|(_, j)| *j).collect();
        }
        old_canopy_left
    }

    fn check_touchdown(&mut self, t0: f64, pos0: Vec3, vel0: Vec3, dt: f64) -> bool {
        let Some((tl, lp, lv)) = interpolate_touchdown(self.ctx.input, t0, dt, pos0, self.pos, vel0, self.vel) else {
            return false;
        };
        self.t = tl;
        (self.pos, self.vel) = (lp, lv);
        self.ground_hit = dot(lv, lv).sqrt();
        self.descent_rate = (-lv[2]).max(0.0);
        self.ground_xy = [lp[0], lp[1]];
        if let Some(l) = self.label.take() {
            self.rates.push((l, self.ground_hit));
        }
        self.landed = true;
        let d = self.eval(self.t, &self.state(), self.mode());
        self.final_raw = Some(Raw { t: self.t, pos: self.pos, vel: self.vel, nsep: 0, d: Diag { thrust: 0.0, ..d } });
        push(&mut self.events, &mut self.event_idx, &self.raws, Event { t: self.t, kind: EventKind::Landing, altitude: lp[2], stage: None });
        true
    }

    fn into_branches(mut self, parent: &SimInput, start_t: f64, joint: f64) -> Vec<Branch> {
        if let Some(r) = self.final_raw.take() {
            self.raws.push(r);
        } else if !self.landed {
            let d = self.eval(self.t, &self.state(), self.mode());
            self.raws.push(Raw { t: self.t, pos: self.pos, vel: self.vel, nsep: 0, d });
            self.ground_xy = [self.pos[0], self.pos[1]];
            self.ground_hit = dot(self.vel, self.vel).sqrt();
            self.descent_rate = (-self.vel[2]).max(0.0);
        }
        let input = self.ctx.input;
        let max_velocity = self.raws.iter().map(|r| dot(r.vel, r.vel).sqrt()).fold(0.0, f64::max);
        let bearing = self.ground_xy[0].atan2(self.ground_xy[1]).to_degrees().rem_euclid(360.0);
        let peak_opening_shock = self.opening_shocks.iter().map(|s| s.peak_force).fold(0.0, f64::max);
        let summary = BranchSummary {
            max_velocity,
            descent_rates: self.rates,
            descent_rate: self.descent_rate,
            ground_hit_velocity: self.ground_hit,
            landing_mass: self.raws.last().map_or(0.0, |r| r.d.mass),
            flight_time: self.raws.last().map_or(self.t, |r| r.t),
            landing: (self.ground_xy[0].hypot(self.ground_xy[1]), bearing),
            landing_position: self.ground_xy,
            opening_shocks: self.opening_shocks,
            peak_opening_shock,
        };
        let samples = match self.fidelity {
            Fidelity::Full => record::samples(&self.raws, &self.event_idx, self.ctx.aeros, self.ctx.launch.site_altitude),
            Fidelity::Summary => Vec::new(),
        };
        let name = if parent.vehicle.stages.len() == 2 { "Booster".to_string() } else { format!("Stage {}", self.stage + 1) };
        let mut out = vec![Branch {
            kind: BranchKind::Stage,
            canopies: self.chute_device.iter().filter(|&&j| input.recovery[j].cd_area > 0.0).map(|&j| input.recovery[j].name.clone()).collect(),
            name,
            stage: self.stage,
            start: start_t,
            trajectory: Trajectory { samples, events: self.events },
            summary,
        }];
        let mut bodies = Vec::new();
        for s in self.released {
            descent::fly_body(input, self.ctx.launch, self.ctx.tw, self.ctx.aeros, s, self.fidelity, &mut bodies);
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
}

/// Flies the stage of `h` to the ground with `fidelity`, then the bodies it let go on the way (see the module docs); empty for
/// a vehicle that has no such stage.
pub(super) fn fly(parent: &SimInput, launch: &Launch, tw: Tweaks, h: &Handoff, fidelity: Fidelity) -> Vec<Branch> {
    let k = h.stage;
    let Some(vehicle): Option<Vehicle> = parent.vehicle.dropped_stage(k) else { return Vec::new() };
    let joint = parent.vehicle.stages[k + 1].aft_station;
    let devices: Vec<usize> = parent.recovery.iter().enumerate().filter(|(_, d)| d.stage == k).map(|(i, _)| i).collect();
    let input = SimInput {
        vehicle,
        launch: launch.clone(),
        recovery: devices.iter().map(|&i| RecoveryDevice { stage: 0, ..parent.recovery[i].clone() }).collect(),
        dt: parent.dt,
        max_time: parent.max_time,
        model: parent.model,
        descent: parent.descent.as_ref().and_then(|d| stage_descent(d, k, &devices)),
        terrain: parent.terrain.clone(),
        jet_base_drag: parent.jet_base_drag,
    };
    let aeros = vec![if input.jet_base_drag { Aero::new(&input.vehicle) } else { Aero::new(&input.vehicle).without_jet() }];
    let mut br = StageBranch::new(parent, &input, launch, tw, &aeros, h, &devices, joint, fidelity);

    while br.t < input.max_time {
        if br.burnout_pending && br.ctx.sched.burnout[0].is_some_and(|tb| tb <= br.t + 1e-9) {
            br.burnout_pending = false;
            br.last_event_t = br.t;
            push(&mut br.events, &mut br.event_idx, &br.raws, Event { t: br.t, kind: EventKind::Burnout, altitude: br.pos[2], stage: Some(k) });
        }
        for (j, d) in input.recovery.iter().enumerate() {
            if d.deploy == Deploy::Ejection && !br.deployed[j] && !br.skip[j] && br.deploy_at[j].is_none() {
                br.deploy_at[j] = br.ctx.sched.ejection[0].map(|te| te + d.delay);
            }
        }
        let mode = br.mode();
        let s0 = br.state();
        let d0 = br.eval(br.t, &s0, mode);
        br.raws.push(Raw { t: br.t, pos: br.pos, vel: br.vel, nsep: 0, d: d0 });

        let dt = br.step_size(mode, &d0);
        let mean = br.ctx.wind_at(br.pos[2].max(0.0));
        update_gust(&mut br.gust, mean, br.intensity, dt, &mut br.rng);
        let next = rk4_step(br.t, dt, s0, &d0, |ts, s| br.eval(ts, s, mode));
        let (t0, pos0, vel0) = (br.t, br.pos, br.vel);
        br.t += dt;
        (br.pos, br.vel, br.att, br.spin) = (next.pos, next.vel, next.q, next.w);

        br.check_recovery_triggers(t0, vel0, dt);
        br.deploy_due_devices();
        if br.check_touchdown(t0, pos0, vel0, dt) {
            break;
        }
    }
    br.into_branches(parent, h.t, joint)
}
