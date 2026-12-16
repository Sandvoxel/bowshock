//! Descent of separated airframe bodies ([`Descent`]) flown to the ground as [`BranchKind::Body`] [`Branch`]es.
//! Translational drag keeps validated canopy plus airframe areas (`0.56 A_profile + 1.42 A_fin`, Niskanen 2013; `HANGING_CD` under main);
//! in `RigidBody` mode attitude and body rates evolve under canopy pendulum torque (White & Wolf 1968; Cockrell AGARD-AG-295) or free-fall Munk/crossflow tumble dynamics.

#[path = "descent_6dof.rs"]
mod rigid;

pub(super) use rigid::{body_mass, eval_body_6dof, BodyInertia};

use super::branch::push;
use super::run::{clamp_to_boundary, interpolate_touchdown, pointing, rel_air_speed, rk4_step, tilt, update_gust};
use super::{
    clearance, steady, Branch, BranchKind, BranchSummary, Chute, Ctx, Deploy, Descent, Diag, Event, EventKind, Fidelity, FlightModel, Launch, Mode,
    OpeningShock, Raw, SimInput, State, Trajectory, Tweaks, HANGING_CD,
};
use crate::aero::Aero;
use crate::attitude::{dot, Quat, Vec3};
use crate::rng::Rng;
use crate::staging::Timeline;

/// Sections tied together, with the devices deployed on them.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    /// Indices into [`Descent::sections`], fore to aft.
    pub sections: Vec<usize>,
}

impl Descent {
    /// How many sections the stages still flying have once the lowest `nsep` stages are dropped: the fore-most ones.
    pub(super) fn attached(&self, nsep: usize) -> usize {
        self.sections.iter().take_while(|s| s.stage >= nsep).count()
    }

    /// The section holding stage `stage`'s motor mount, or the aft-most section still flying with it when it has none.
    pub(super) fn motor_section(&self, stage: usize) -> usize {
        self.motor_sections.get(stage).copied().unwrap_or_else(|| self.attached(stage).saturating_sub(1))
    }

    /// The lowest stage `sections` belong to: the stages below it are no part of a body made of them.
    pub(super) fn floor(&self, sections: &[usize]) -> usize {
        sections.iter().map(|&s| self.sections[s].stage).min().unwrap_or(0)
    }

    /// The section recovery device `device` hangs from.
    pub(super) fn hang(&self, device: usize) -> usize {
        self.hangs.get(device).copied().flatten().unwrap_or_else(|| self.motor_section(0)).min(self.sections.len().saturating_sub(1))
    }

    /// Which joints are open once the devices flagged in `deployed` have deployed.
    pub(super) fn open(&self, deployed: &[bool]) -> Vec<bool> {
        self.joints.iter().map(|j| j.opened_by.iter().any(|&d| deployed.get(d).copied().unwrap_or(false))).collect()
    }

    /// Whether a joint of the stages still flying once `nsep` are dropped is open after the devices flagged in `deployed`.
    pub(super) fn any_open(&self, deployed: &[bool], nsep: usize) -> bool {
        let n = self.attached(nsep);
        self.open(deployed).iter().zip(&self.joints).any(|(o, j)| *o && j.fore + 1 < n)
    }

    /// The bodies of the stages still flying once `nsep` are dropped, after the devices flagged in `deployed` have deployed: a
    /// closed or tethered joint ties its two sides, and so does the separation of two stages still together.
    pub(super) fn groups(&self, deployed: &[bool], nsep: usize) -> Vec<Group> {
        let n = self.attached(nsep);
        let mut root: Vec<usize> = (0..n).collect();
        fn find(root: &mut [usize], mut i: usize) -> usize {
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        let open = self.open(deployed);
        let stage_joints = (1..n).filter(|&s| self.sections[s - 1].stage != self.sections[s].stage).map(|s| s - 1);
        let ties: Vec<usize> =
            self.joints.iter().zip(&open).filter(|(j, o)| (!**o || j.tethered) && j.fore + 1 < n).map(|(j, _)| j.fore).chain(stage_joints).collect();
        for fore in ties {
            let (a, b) = (find(&mut root, fore), find(&mut root, fore + 1));
            root[b] = a;
        }
        let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
        for s in 0..n {
            let r = find(&mut root, s);
            match groups.iter_mut().find(|g| g.0 == r) {
                Some(g) => g.1.push(s),
                None => groups.push((r, vec![s])),
            }
        }
        groups.into_iter().map(|(_, sections)| Group { sections }).collect()
    }

    /// The group that goes on as the primary track once `nsep` stages are dropped: the one holding the motor mount of the
    /// aft-most stage still flying.
    pub(super) fn primary<'a>(&self, groups: &'a [Group], nsep: usize) -> &'a Group {
        let motor = self.motor_section(nsep);
        groups.iter().find(|g| g.sections.contains(&motor)).unwrap_or(&groups[0])
    }

    /// Dry mass of `sections` (kg).
    pub(super) fn dry_mass(&self, sections: &[usize]) -> f64 {
        sections.iter().map(|&s| self.sections[s].mass).sum()
    }

    /// The name of the body of `sections`: their names, then the canopies that hang from them (`Nose cone + Main`). A separation
    /// with no canopy has no name here.
    pub(super) fn name(&self, sections: &[usize], recovery: &[super::RecoveryDevice]) -> String {
        let names: Vec<&str> = sections.iter().map(|&s| self.sections[s].name.as_str()).collect();
        let mut out = match names.len() {
            0 => "Body".to_string(),
            _ if sections.len() == self.attached(self.floor(sections)) => "Rocket".to_string(),
            1 => names[0].to_string(),
            _ => format!("{} to {}", names[0].split(" to ").next().unwrap_or(names[0]), names[names.len() - 1].rsplit(" to ").next().unwrap_or("")),
        };
        for (i, d) in recovery.iter().enumerate().filter(|(_, d)| d.cd_area > 0.0) {
            if sections.contains(&self.hang(i)) {
                out.push_str(" + ");
                out.push_str(&d.name);
            }
        }
        out
    }
}

/// The body being flown: what its mass and airframe drag are (see the module docs).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Body {
    /// Dry mass of its sections (kg), before the Monte Carlo scale.
    pub dry: f64,
    /// It holds the motor mount: the motor goes with it.
    pub motor: bool,
    /// Drag area of the sections tumbling (m^2).
    pub tumble: f64,
    /// Drag area of the sections hanging in line under a canopy (m^2).
    pub hang: f64,
    /// Every section of the stages still flying is in it (nothing let go): the mass is the whole stack's, and the zero-lift
    /// build-up of the airframe is the drag the canopies' fill fades out.
    pub whole: bool,
    /// A joint has opened: with no canopy the airframe tumbles, however it is tied.
    pub opened: bool,
}

impl Body {
    /// The body of `sections` once the lowest `nsep` stages are dropped.
    pub(super) fn of(desc: &Descent, sections: &[usize], opened: bool, nsep: usize) -> Body {
        Body {
            dry: desc.dry_mass(sections),
            motor: sections.contains(&desc.motor_section(nsep)),
            tumble: sections.iter().map(|&s| desc.sections[s].tumble_cda).sum(),
            hang: sections.iter().map(|&s| HANGING_CD * desc.sections[s].frontal_area).sum(),
            whole: sections.len() == desc.attached(nsep),
            opened,
        }
    }
}

/// A body released from the primary or from another body: where it starts.
pub(super) struct BodyStart {
    pub t: f64,
    pub pos: Vec3,
    pub vel: Vec3,
    pub att: Quat,
    pub spin: Vec3,
    pub gust: [f64; 3],
    pub sched: Timeline,
    /// Its sections.
    pub sections: Vec<usize>,
    /// The canopies already open on it: `(device, canopy)`.
    pub chutes: Vec<(usize, Chute)>,
    /// Which devices have deployed anywhere, when each of the rest will, and the pending step boundaries.
    pub deployed: Vec<bool>,
    pub deploy_at: Vec<Option<f64>>,
    pub step_times: Vec<f64>,
    /// The time of apogee, if the rocket has passed it.
    pub apogee: Option<f64>,
    /// The label of the phase it starts in.
    pub label: Option<String>,
}

/// The label of the phase that begins when `device` deploys on a body that has canopies `open`.
pub(super) fn phase_label(device: &super::RecoveryDevice, any_canopy: bool) -> String {
    if device.cd_area > 0.0 || any_canopy {
        device.name.clone()
    } else {
        "Tumble".to_string()
    }
}

/// The label of the phase of a body whose open canopies are the devices `open`, in deployment order: its latest canopy, or the
/// tumble of a body with none.
pub(super) fn canopy_label(parent: &SimInput, open: impl DoubleEndedIterator<Item = usize>) -> String {
    open.rev().find(|&i| parent.recovery[i].cd_area > 0.0).map_or_else(|| "Tumble".to_string(), |i| parent.recovery[i].name.clone())
}

/// Mutable state for a detached airframe body flown to the ground by [`fly_body`].
struct BodyFlight<'a> {
    ctx: Ctx<'a>,
    desc: &'a Descent,
    fidelity: Fidelity,
    rigid_model: bool,
    start_t: f64,
    t: f64,
    pos: Vec3,
    vel: Vec3,
    att: Quat,
    spin: Vec3,
    gust: [f64; 3],
    rng: Rng,
    intensity: f64,
    sections: Vec<usize>,
    floor: usize,
    body: Body,
    deployed: Vec<bool>,
    deploy_at: Vec<Option<f64>>,
    step_times: Vec<f64>,
    chutes: Vec<Chute>,
    chute_device: Vec<usize>,
    label: Option<String>,
    rates: Vec<(String, f64)>,
    apogee: Option<f64>,
    children: Vec<BodyStart>,
    raws: Vec<Raw>,
    events: Vec<Event>,
    event_idx: Vec<usize>,
    opening_shocks: Vec<OpeningShock>,
    last_event_t: f64,
    landed: bool,
    ground_hit: f64,
    ground_xy: [f64; 2],
    descent_rate: f64,
    final_raw: Option<Raw>,
}

impl<'a> BodyFlight<'a> {
    fn new(parent: &'a SimInput, desc: &'a Descent, launch: &'a Launch, tw: Tweaks<'a>, aeros: &'a [Aero], start: BodyStart, fidelity: Fidelity) -> Self {
        let ctx = Ctx::build(parent, launch, tw, aeros, start.sched);
        let (t, pos, vel) = (start.t, start.pos, start.vel);
        let sections = start.sections;
        let floor = desc.floor(&sections);
        let body = Body::of(desc, &sections, true, floor);
        let mut fl = Self {
            ctx,
            desc,
            fidelity,
            rigid_model: parent.model == FlightModel::RigidBody,
            start_t: t,
            t,
            pos,
            vel,
            att: start.att,
            spin: start.spin,
            gust: start.gust,
            rng: Rng::new(launch.seed ^ 0xA5A5_5A5A_1234_5678 ^ ((sections[0] as u64 + 7) << 20) ^ (t.to_bits() >> 12)),
            intensity: launch.turbulence.intensity(),
            sections,
            floor,
            body,
            deployed: start.deployed,
            deploy_at: start.deploy_at,
            step_times: start.step_times,
            chutes: start.chutes.iter().map(|(_, c)| *c).collect(),
            chute_device: start.chutes.iter().map(|(i, _)| *i).collect(),
            label: start.label,
            rates: Vec::new(),
            apogee: start.apogee,
            children: Vec::new(),
            raws: Vec::new(),
            events: Vec::new(),
            event_idx: Vec::new(),
            opening_shocks: Vec::new(),
            last_event_t: t,
            landed: false,
            ground_hit: 0.0,
            ground_xy: [0.0; 2],
            descent_rate: 0.0,
            final_raw: None,
        };
        push(&mut fl.events, &mut fl.event_idx, &fl.raws, Event { t, kind: EventKind::Separation, altitude: pos[2], stage: None });
        // Record canopies that opened at the moment of release (the one this body hangs from).
        for (i, c) in &start.chutes {
            if c.t_deploy >= t - 1e-9 {
                push(
                    &mut fl.events,
                    &mut fl.event_idx,
                    &fl.raws,
                    Event { t, kind: EventKind::Deploy(parent.recovery[*i].name.clone()), altitude: pos[2], stage: None },
                );
                if c.cd_area > 0.0 {
                    let air = fl.ctx.atm.at_agl(pos[2].max(0.0));
                    let rel_speed = rel_air_speed(&fl.ctx, pos, vel);
                    fl.opening_shocks.push(OpeningShock::knacke(
                        parent.recovery[*i].name.clone(),
                        t,
                        pos[2],
                        rel_speed,
                        air.density,
                        c.cd_area,
                        c.t_inflate,
                        body_mass(&fl.ctx, t, Some(&fl.body)),
                    ));
                }
            }
        }
        fl
    }

    fn mine(&self, device: usize) -> bool {
        self.sections.contains(&self.desc.hang(device))
    }

    fn state(&self) -> State {
        State { pos: self.pos, vel: self.vel, q: self.att, w: self.spin }
    }

    fn eval(&self, t: f64, st: &State) -> Diag {
        let base = self.ctx.eval(t, st, self.gust, 0, Mode::Point, &self.chutes, Some(&self.body));
        if self.rigid_model {
            let inertia = BodyInertia::for_sections(&self.ctx, self.desc, &self.sections, &self.body, base.mass, self.ctx.mass_props(t, 0));
            let mean = self.ctx.wind_at(st.pos[2].max(0.0));
            let rel = [st.vel[0] - (mean[0] + self.gust[0]), st.vel[1] - (mean[1] + self.gust[1]), st.vel[2] - self.gust[2]];
            eval_body_6dof(base, st, rel, inertia, self.chutes.iter().any(|c| c.cd_area > 0.0))
        } else {
            base
        }
    }

    fn step_size(&self, d0: &Diag) -> f64 {
        let parent = self.ctx.input;
        let fine = self.t - self.last_event_t < 0.05;
        let pending =
            parent.recovery.iter().enumerate().filter(|&(i, _)| !self.deployed[i] && self.deploy_at[i].is_none() && self.mine(i)).map(|(_, d)| &d.deploy);
        let mut dt = if fine {
            parent.dt.max(0.005)
        } else if let Some(step) = {
            let (above, rise) = clearance(parent, self.pos, self.vel);
            steady(self.fidelity, Mode::Point, self.t, self.pos[2], above, self.vel[2], rise, self.apogee.is_some(), d0, &self.chutes, pending)
        } {
            parent.dt.max(step)
        } else if self.chutes.iter().any(|c| c.inflating_at(self.t)) {
            parent.dt.max(0.005)
        } else if !self.chutes.is_empty() {
            parent.dt.max(0.02)
        } else {
            parent.dt.max(0.01)
        };
        if self.rigid_model && d0.stiff > 0.0 {
            let cap = if self.fidelity == Fidelity::Full { 0.3 } else { 0.8 };
            dt = dt.min((cap / d0.stiff).max(1e-4));
        }
        let deploy_bounds = self.deploy_at.iter().enumerate().filter_map(|(i, at)| at.filter(|_| !self.deployed[i] && self.mine(i)));
        clamp_to_boundary(self.t, dt, deploy_bounds.chain(self.step_times.iter().copied()))
    }

    fn check_recovery_triggers(&mut self, t0: f64, vel0: Vec3, dt: f64) {
        let parent = self.ctx.input;
        if self.apogee.is_none() && self.vel[2] <= 0.0 {
            let ta = if vel0[2] > 0.0 { t0 + vel0[2] / (vel0[2] - self.vel[2]) * dt } else { self.t };
            self.apogee = Some(ta);
            for (i, d) in parent.recovery.iter().enumerate() {
                if d.deploy == Deploy::Apogee && !self.deployed[i] && self.deploy_at[i].is_none() && self.mine(i) {
                    self.deploy_at[i] = Some(ta + d.delay);
                    if ta + d.delay > self.t {
                        self.step_times.push(ta + d.delay);
                    }
                }
            }
        }
        let air_speed = rel_air_speed(&self.ctx, self.pos, self.vel);
        let lean = tilt(pointing(false, self.ctx.axis, self.rigid_model, self.att, self.vel));
        for (i, d) in parent.recovery.iter().enumerate() {
            if self.deployed[i] || self.deploy_at[i].is_some() || !self.mine(i) {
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

    /// Opens due canopies on this body, splits any newly opened joints, and records opening shocks.
    fn deploy_due_devices(&mut self) {
        let parent = self.ctx.input;
        let mut opened = false;
        let mut fresh_chutes: Vec<(usize, Chute, f64)> = Vec::new();
        for (i, d) in parent.recovery.iter().enumerate() {
            let Some(at) = self.deploy_at[i] else { continue };
            if self.deployed[i] || !self.mine(i) || self.t < at - 1e-9 {
                continue;
            }
            self.deployed[i] = true;
            opened = true;
            let any_canopy = self.chutes.iter().any(|c| c.cd_area > 0.0);
            let rel_speed = rel_air_speed(&self.ctx, self.pos, self.vel);
            let chute = Chute::new(d.cd_area, self.t, rel_speed, d.deploy.drogue_class());
            self.chutes.push(chute);
            self.chute_device.push(i);
            if d.cd_area > 0.0 {
                fresh_chutes.push((i, chute, rel_speed));
            }
            if d.cd_area > 0.0 || !any_canopy {
                if let Some(l) = self.label.take() {
                    self.rates.push((l, self.vel[2].abs()));
                }
                self.label = Some(phase_label(d, any_canopy));
            }
            self.last_event_t = self.t;
            push(
                &mut self.events,
                &mut self.event_idx,
                &self.raws,
                Event { t: self.t, kind: EventKind::Deploy(d.name.clone()), altitude: self.pos[2], stage: None },
            );
        }
        if opened {
            self.split_on_open_joints();
        }
        if !fresh_chutes.is_empty() {
            let air = self.ctx.atm.at_agl(self.pos[2].max(0.0));
            let mass = body_mass(&self.ctx, self.t, Some(&self.body));
            for (i, c, rel_speed) in fresh_chutes {
                if self.mine(i) {
                    self.opening_shocks.push(OpeningShock::knacke(
                        parent.recovery[i].name.clone(),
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
    }

    fn split_on_open_joints(&mut self) {
        let parent = self.ctx.input;
        let groups: Vec<Group> = self.desc.groups(&self.deployed, self.floor).into_iter().filter(|g| self.sections.contains(&g.sections[0])).collect();
        if groups.len() <= 1 {
            return;
        }
        let keep = groups
            .iter()
            .max_by(|a, b| self.desc.dry_mass(&a.sections).total_cmp(&self.desc.dry_mass(&b.sections)))
            .map(|g| g.sections.clone())
            .unwrap_or_default();
        for g in groups.iter().filter(|g| g.sections != keep) {
            let theirs: Vec<(usize, Chute)> =
                self.chutes.iter().zip(&self.chute_device).filter(|(_, &i)| g.sections.contains(&self.desc.hang(i))).map(|(c, &i)| (i, *c)).collect();
            let label = Some(canopy_label(parent, theirs.iter().map(|(i, _)| *i)));
            self.children.push(BodyStart {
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
                apogee: self.apogee,
                label,
            });
        }
        self.sections = keep;
        self.body = Body::of(self.desc, &self.sections, true, self.floor);
        let keep_chutes: Vec<(Chute, usize)> = self.chutes.iter().zip(&self.chute_device).filter(|(_, &i)| self.mine(i)).map(|(c, &i)| (*c, i)).collect();
        self.chutes = keep_chutes.iter().map(|(c, _)| *c).collect();
        self.chute_device = keep_chutes.iter().map(|(_, i)| *i).collect();
        if let Some(l) = self.label.take() {
            self.rates.push((l, self.vel[2].abs()));
        }
        self.label = Some(canopy_label(parent, self.chute_device.iter().copied()));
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
        let d = self.eval(self.t, &self.state());
        self.final_raw = Some(Raw { t: self.t, pos: self.pos, vel: self.vel, nsep: 0, d: Diag { thrust: 0.0, ..d } });
        push(&mut self.events, &mut self.event_idx, &self.raws, Event { t: self.t, kind: EventKind::Landing, altitude: lp[2], stage: None });
        true
    }

    fn finalize(mut self) -> (Branch, Vec<BodyStart>) {
        if let Some(r) = self.final_raw.take() {
            self.raws.push(r);
        } else if !self.landed {
            let d = self.eval(self.t, &self.state());
            self.raws.push(Raw { t: self.t, pos: self.pos, vel: self.vel, nsep: 0, d });
            self.ground_xy = [self.pos[0], self.pos[1]];
            self.ground_hit = dot(self.vel, self.vel).sqrt();
            self.descent_rate = (-self.vel[2]).max(0.0);
        }
        let parent = self.ctx.input;
        let bearing = self.ground_xy[0].atan2(self.ground_xy[1]).to_degrees().rem_euclid(360.0);
        let peak_opening_shock = self.opening_shocks.iter().map(|s| s.peak_force).fold(0.0, f64::max);
        let summary = BranchSummary {
            max_velocity: self.raws.iter().map(|r| dot(r.vel, r.vel).sqrt()).fold(0.0, f64::max),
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
            Fidelity::Full => super::record::samples(&self.raws, &self.event_idx, self.ctx.aeros, self.ctx.launch.site_altitude),
            Fidelity::Summary => Vec::new(),
        };
        let canopies = self.chute_device.iter().filter(|&&i| parent.recovery[i].cd_area > 0.0).map(|&i| parent.recovery[i].name.clone()).collect();
        let branch = Branch {
            kind: BranchKind::Body,
            name: self.desc.name(&self.sections, &parent.recovery),
            canopies,
            stage: 0,
            start: self.start_t,
            trajectory: Trajectory { samples, events: self.events },
            summary,
        };
        (branch, self.children)
    }
}

/// Flies the body of `start` to the ground with `fidelity`, then the bodies it let go on the way.
pub(super) fn fly_body(parent: &SimInput, launch: &Launch, tw: Tweaks, aeros: &[Aero], start: BodyStart, fidelity: Fidelity, out: &mut Vec<Branch>) {
    let Some(desc) = parent.descent.as_ref() else { return };
    let mut fl = BodyFlight::new(parent, desc, launch, tw, aeros, start, fidelity);
    while fl.t < parent.max_time {
        let s0 = fl.state();
        let d0 = fl.eval(fl.t, &s0);
        fl.raws.push(Raw { t: fl.t, pos: fl.pos, vel: fl.vel, nsep: 0, d: d0 });

        let dt = fl.step_size(&d0);
        let mean = fl.ctx.wind_at(fl.pos[2].max(0.0));
        update_gust(&mut fl.gust, mean, fl.intensity, dt, &mut fl.rng);
        let next = rk4_step(fl.t, dt, s0, &d0, |ts, s| fl.eval(ts, s));
        let (t0, pos0, vel0) = (fl.t, fl.pos, fl.vel);
        fl.t += dt;
        (fl.pos, fl.vel, fl.att, fl.spin) = (next.pos, next.vel, next.q, next.w);

        fl.check_recovery_triggers(t0, vel0, dt);
        fl.deploy_due_devices();
        if fl.check_touchdown(t0, pos0, vel0, dt) {
            break;
        }
    }
    let (branch, children) = fl.finalize();
    out.push(branch);
    for c in children {
        fly_body(parent, launch, tw, aeros, c, fidelity, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{DescentJoint, DescentSection, RecoveryDevice};
    use super::*;

    fn section(name: &str, mass: f64) -> DescentSection {
        DescentSection { name: name.to_string(), stage: 0, mass, tumble_cda: 0.01 * mass, frontal_area: 0.004 }
    }

    fn device(name: &str, cd_area: f64) -> RecoveryDevice {
        RecoveryDevice { name: name.to_string(), stage: 0, cd_area, deploy: Deploy::Apogee, delay: 0.0 }
    }

    /// Nose | middle | booster; device 0 (drogue) opens the booster joint and device 1 (main) the nose joint.
    fn descent(tethered: [bool; 2]) -> Descent {
        Descent {
            sections: vec![section("Nose cone", 0.1), section("Middle", 0.3), section("Booster", 0.5)],
            joints: vec![
                DescentJoint { fore: 0, opened_by: vec![1], tethered: tethered[0] },
                DescentJoint { fore: 1, opened_by: vec![0], tethered: tethered[1] },
            ],
            hangs: vec![Some(2), Some(1)],
            motor_sections: vec![2],
        }
    }

    #[test]
    fn bodies_are_the_sections_a_closed_or_tethered_joint_ties() {
        let d = descent([false, true]);
        assert_eq!(d.groups(&[false, false], 0).len(), 1, "nothing deployed: one body");
        // The drogue opens a tethered joint: still one body.
        assert_eq!(d.groups(&[true, false], 0).len(), 1);
        // The main opens an untethered one: the nose is let go, the rest stay tied.
        let g = d.groups(&[true, true], 0);
        assert_eq!(g.iter().map(|g| g.sections.clone()).collect::<Vec<_>>(), vec![vec![0], vec![1, 2]]);
        assert_eq!(d.primary(&g, 0).sections, vec![1, 2], "the body holding the motor mount");
        // Untether both and everything parts.
        assert_eq!(descent([false, false]).groups(&[true, true], 0).len(), 3);
        assert_eq!(d.open(&[false, true]), vec![true, false]);
    }

    /// Sustainer (stage 1): nose | body (motor); booster (stage 0): band | tube (motor). Device 0 opens the sustainer's joint
    /// (untethered), device 1 the booster's.
    fn staged() -> Descent {
        let mut sections = vec![section("Nose cone", 0.1), section("Body", 0.4), section("Band", 0.1), section("Tube", 0.5)];
        sections[0].stage = 1;
        sections[1].stage = 1;
        Descent {
            sections,
            joints: vec![DescentJoint { fore: 0, opened_by: vec![0], tethered: false }, DescentJoint { fore: 2, opened_by: vec![1], tethered: true }],
            hangs: vec![Some(1), Some(3)],
            motor_sections: vec![3, 1],
        }
    }

    #[test]
    fn the_stages_hold_together_until_one_is_dropped() {
        let d = staged();
        assert_eq!((d.attached(0), d.attached(1)), (4, 2));
        // Both stages on: the separation ties them, so the stack is one body until a joint opens.
        let g = d.groups(&[false, false], 0);
        assert_eq!(g.len(), 1);
        assert_eq!(d.primary(&g, 0).sections, vec![0, 1, 2, 3]);
        // The booster dropped: only the sustainer's sections, and its motor section leads.
        let g = d.groups(&[true, true], 1);
        assert_eq!(g.iter().map(|g| g.sections.clone()).collect::<Vec<_>>(), vec![vec![0], vec![1]]);
        assert_eq!(d.primary(&g, 1).sections, vec![1]);
        // The booster's own joint opening is nothing to the sustainer.
        assert!(!d.any_open(&[false, true], 1) && d.any_open(&[false, true], 0) && d.any_open(&[true, false], 1));
        let b = Body::of(&d, &[0, 1], false, 1);
        assert!(b.whole && b.motor);
        assert!(!Body::of(&d, &[0, 1], false, 0).whole);
        assert_eq!(d.name(&[0, 1], &[device("Drogue", 0.05), device("Main", 0.5)]), "Rocket + Drogue");
        assert_eq!(d.floor(&[1, 2]), 0);
    }

    #[test]
    fn a_body_is_the_mass_and_drag_area_of_its_sections_and_is_named_by_them_and_their_canopies() {
        let d = descent([false, true]);
        let b = Body::of(&d, &[1, 2], true, 0);
        assert!((b.dry - 0.8).abs() < 1e-12 && b.motor && !b.whole && b.opened);
        assert!((b.tumble - 0.008).abs() < 1e-12);
        assert!((b.hang - 2.0 * crate::flight::HANGING_CD * 0.004).abs() < 1e-12);
        assert!(!Body::of(&d, &[0], true, 0).motor);
        assert!(Body::of(&d, &[0, 1, 2], false, 0).whole);
        let recovery = vec![device("Drogue", 0.05), device("Main", 0.5), device("Separation", 0.0)];
        assert_eq!(d.name(&[0], &recovery), "Nose cone");
        assert_eq!(d.name(&[1, 2], &recovery), "Middle to Booster + Drogue + Main");
        assert_eq!(d.name(&[0, 1, 2], &recovery), "Rocket + Drogue + Main");
        // A device hung from the nose names it.
        let mut hung = d.clone();
        hung.hangs[1] = Some(0);
        assert_eq!(hung.name(&[0], &recovery), "Nose cone + Main");
    }
}
