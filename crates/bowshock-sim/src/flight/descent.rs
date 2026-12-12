//! Descent of separated airframe bodies ([`Descent`]) flown to the ground as [`BranchKind::Body`] [`Branch`]es.
//! Translational drag keeps validated canopy plus airframe areas (`0.56 A_profile + 1.42 A_fin`, Niskanen 2013; `HANGING_CD` under main);
//! in `RigidBody` mode attitude and body rates evolve under canopy pendulum torque (White & Wolf 1968; Cockrell AGARD-AG-295) or free-fall Munk/crossflow tumble dynamics.

#[path = "descent_6dof.rs"]
mod rigid;

pub(super) use rigid::{body_mass, eval_body_6dof, BodyInertia};

use super::branch::push;
use super::run::{pointing, tilt};
use super::{
    clearance, steady, touchdown, Branch, BranchKind, BranchSummary, Chute, Ctx, Deploy, Descent, Diag, Event, EventKind, Fidelity, FlightModel, Launch, Mode,
    OpeningShock, Raw, SimInput, Slope, State, Trajectory, Tweaks, HANGING_CD,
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

/// Flies the body of `start` to the ground with `fidelity`, then the bodies it let go on the way.
pub(super) fn fly_body(parent: &SimInput, launch: &Launch, tw: Tweaks, aeros: &[Aero], start: BodyStart, fidelity: Fidelity, out: &mut Vec<Branch>) {
    let Some(desc) = parent.descent.as_ref() else { return };
    let ctx = Ctx::build(parent, launch, tw, aeros, start.sched.clone());
    let axis = ctx.axis;
    let (mut t, mut pos, mut vel, mut att, mut spin, mut gust) = (start.t, start.pos, start.vel, start.att, start.spin, start.gust);
    let mut rng = Rng::new(launch.seed ^ 0xA5A5_5A5A_1234_5678 ^ ((start.sections[0] as u64 + 7) << 20) ^ (t.to_bits() >> 12));
    let intensity = launch.turbulence.intensity();
    let tau_gust = 1.5;

    let mut sections = start.sections.clone();
    // The stages below the body's own are none of its business.
    let floor = desc.floor(&sections);
    let mut body = Body::of(desc, &sections, true, floor);
    let mut deployed = start.deployed.clone();
    let mut deploy_at = start.deploy_at.clone();
    let mut step_times = start.step_times.clone();
    let mut chutes: Vec<Chute> = start.chutes.iter().map(|(_, c)| *c).collect();
    let mut chute_device: Vec<usize> = start.chutes.iter().map(|(i, _)| *i).collect();
    let mut label = start.label.clone();
    let mut rates: Vec<(String, f64)> = Vec::new();
    let mut apogee = start.apogee;
    let mut children: Vec<BodyStart> = Vec::new();
    let rigid_model = parent.model == FlightModel::RigidBody;
    let mut raws: Vec<Raw> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    let mut event_idx: Vec<usize> = Vec::new();
    let mut opening_shocks: Vec<OpeningShock> = Vec::new();
    push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Separation, altitude: pos[2], stage: None });
    // The canopies that opened at the release (the one this body hangs from, which let it go).
    for (i, c) in &start.chutes {
        if c.t_deploy >= t - 1e-9 {
            push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Deploy(parent.recovery[*i].name.clone()), altitude: pos[2], stage: None });
            if c.cd_area > 0.0 {
                let air = ctx.atm.at_agl(pos[2].max(0.0));
                let mean = ctx.wind_at(pos[2].max(0.0));
                let rel_speed = ((vel[0] - mean[0]).powi(2) + (vel[1] - mean[1]).powi(2) + vel[2].powi(2)).sqrt();
                opening_shocks.push(OpeningShock::knacke(
                    parent.recovery[*i].name.clone(),
                    t,
                    pos[2],
                    rel_speed,
                    air.density,
                    c.cd_area,
                    c.t_inflate,
                    body_mass(&ctx, t, Some(&body)),
                ));
            }
        }
    }
    let mut last_event_t = t;
    let (mut landed, mut ground_hit, mut ground_xy, mut descent_rate) = (false, 0.0, [0.0; 2], 0.0);
    let mut final_raw: Option<Raw> = None;
    let mine = |i: usize, sections: &[usize]| sections.contains(&desc.hang(i));
    let eval = |t: f64, st: &State, gust: [f64; 3], chutes: &[Chute], body: &Body, sections: &[usize]| -> Diag {
        let base = ctx.eval(t, st, gust, 0, Mode::Point, chutes, Some(body));
        if rigid_model {
            let inertia = BodyInertia::for_sections(&ctx, desc, sections, body, base.mass, ctx.mass_props(t, 0));
            let mean = ctx.wind_at(st.pos[2].max(0.0));
            let rel = [st.vel[0] - (mean[0] + gust[0]), st.vel[1] - (mean[1] + gust[1]), st.vel[2] - gust[2]];
            eval_body_6dof(base, st, rel, inertia, chutes.iter().any(|c| c.cd_area > 0.0))
        } else {
            base
        }
    };

    while t < parent.max_time {
        let d0 = eval(t, &State { pos, vel, q: att, w: spin }, gust, &chutes, &body, &sections);
        raws.push(Raw { t, pos, vel, nsep: 0, d: d0 });
        // Step: the descent rules of the primary track.
        let fine = t - last_event_t < 0.05;
        let pending = parent.recovery.iter().enumerate().filter(|&(i, _)| !deployed[i] && deploy_at[i].is_none() && mine(i, &sections)).map(|(_, d)| &d.deploy);
        let mut dt = if fine {
            parent.dt.max(0.005)
        } else if let Some(step) = {
            let (above, rise) = clearance(parent, pos, vel);
            steady(fidelity, Mode::Point, t, pos[2], above, vel[2], rise, apogee.is_some(), &d0, &chutes, pending)
        } {
            parent.dt.max(step)
        } else if chutes.iter().any(|c| c.inflating_at(t)) {
            parent.dt.max(0.005)
        } else if !chutes.is_empty() {
            parent.dt.max(0.02)
        } else {
            parent.dt.max(0.01)
        };
        if rigid_model && d0.stiff > 0.0 {
            let cap = if fidelity == Fidelity::Full { 0.3 } else { 0.8 };
            dt = dt.min((cap / d0.stiff).max(1e-4));
        }
        let mut boundary = f64::INFINITY;
        for (i, at) in deploy_at.iter().enumerate() {
            if let Some(bt) = at.filter(|_| !deployed[i] && mine(i, &sections)) {
                if bt > t + 1e-9 && bt < boundary {
                    boundary = bt;
                }
            }
        }
        for bt in step_times.iter().copied() {
            if bt > t + 1e-9 && bt < boundary {
                boundary = bt;
            }
        }
        if boundary - t < dt {
            dt = boundary - t;
        } else if boundary - t < 1.5 * dt {
            dt = 0.5 * (boundary - t);
        }
        dt = dt.max(1e-9);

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

        let s0 = State { pos, vel, q: att, w: spin };
        let k1 = Slope::of(&s0, &d0);
        let s2 = s0.advanced(&k1, 0.5 * dt);
        let k2 = Slope::of(&s2, &eval(t + 0.5 * dt, &s2, gust, &chutes, &body, &sections));
        let s3 = s0.advanced(&k2, 0.5 * dt);
        let k3 = Slope::of(&s3, &eval(t + 0.5 * dt, &s3, gust, &chutes, &body, &sections));
        let s4 = s0.advanced(&k3, dt);
        let k4 = Slope::of(&s4, &eval(t + dt, &s4, gust, &chutes, &body, &sections));
        let next = s0.advanced(&Slope::rk4([&k1, &k2, &k3, &k4]), dt);
        let (t0, pos0, vel0) = (t, pos, vel);
        t += dt;
        (pos, vel, att, spin) = (next.pos, next.vel, next.q, next.w);

        // The body's own apogee, when it is released before the rocket's.
        if apogee.is_none() && vel[2] <= 0.0 {
            let ta = if vel0[2] > 0.0 { t0 + vel0[2] / (vel0[2] - vel[2]) * dt } else { t };
            apogee = Some(ta);
            for (i, d) in parent.recovery.iter().enumerate() {
                if d.deploy == Deploy::Apogee && !deployed[i] && deploy_at[i].is_none() && mine(i, &sections) {
                    deploy_at[i] = Some(ta + d.delay);
                    if ta + d.delay > t {
                        step_times.push(ta + d.delay);
                    }
                }
            }
        }
        let air_speed = {
            let wind = ctx.wind_at(pos[2].max(0.0));
            ((vel[0] - wind[0]).powi(2) + (vel[1] - wind[1]).powi(2) + vel[2].powi(2)).sqrt()
        };
        let lean = tilt(pointing(false, axis, rigid_model, att, vel));
        for (i, d) in parent.recovery.iter().enumerate() {
            if deployed[i] || deploy_at[i].is_some() || !mine(i, &sections) {
                continue;
            }
            let met = match d.deploy {
                Deploy::Altitude(h) => apogee.is_some() && pos[2] <= h,
                Deploy::SpeedBelow(limit) => apogee.is_some() && air_speed < limit,
                Deploy::TiltAbove(limit) => lean > limit,
                _ => false,
            };
            if met {
                deploy_at[i] = Some(t + d.delay);
                if d.delay > 1e-9 {
                    step_times.push(t + d.delay);
                }
            }
        }
        let mut opened = false;
        let mut fresh_chutes: Vec<(usize, Chute, f64)> = Vec::new();
        for (i, d) in parent.recovery.iter().enumerate() {
            let Some(at) = deploy_at[i] else { continue };
            if deployed[i] || !mine(i, &sections) || t < at - 1e-9 {
                continue;
            }
            deployed[i] = true;
            opened = true;
            let any_canopy = chutes.iter().any(|c| c.cd_area > 0.0);
            let wind = ctx.wind_at(pos[2].max(0.0));
            let rel_speed = ((vel[0] - wind[0]).powi(2) + (vel[1] - wind[1]).powi(2) + vel[2].powi(2)).sqrt();
            let chute = Chute::new(d.cd_area, t, rel_speed, d.deploy.drogue_class());
            chutes.push(chute);
            chute_device.push(i);
            if d.cd_area > 0.0 {
                fresh_chutes.push((i, chute, rel_speed));
            }
            if d.cd_area > 0.0 || !any_canopy {
                if let Some(l) = label.take() {
                    rates.push((l, vel[2].abs()));
                }
                label = Some(phase_label(d, any_canopy));
            }
            last_event_t = t;
            push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Deploy(d.name.clone()), altitude: pos[2], stage: None });
        }
        if opened {
            // A joint of the body may have opened: the heaviest piece goes on, the others are let go.
            let groups: Vec<Group> = desc.groups(&deployed, floor).into_iter().filter(|g| sections.contains(&g.sections[0])).collect();
            if groups.len() > 1 {
                let keep = groups
                    .iter()
                    .max_by(|a, b| desc.dry_mass(&a.sections).total_cmp(&desc.dry_mass(&b.sections)))
                    .map(|g| g.sections.clone())
                    .unwrap_or_default();
                for g in groups.iter().filter(|g| g.sections != keep) {
                    children.push(BodyStart {
                        t,
                        pos,
                        vel,
                        att,
                        spin,
                        gust,
                        sched: start.sched.clone(),
                        sections: g.sections.clone(),
                        chutes: chutes.iter().zip(&chute_device).filter(|(_, &i)| g.sections.contains(&desc.hang(i))).map(|(c, &i)| (i, *c)).collect(),
                        deployed: deployed.clone(),
                        deploy_at: deploy_at.clone(),
                        step_times: step_times.clone(),
                        apogee,
                        label: None,
                    });
                    if let Some(c) = children.last_mut() {
                        c.label = Some(canopy_label(parent, c.chutes.iter().map(|(i, _)| *i)));
                    }
                }
                sections = keep;
                body = Body::of(desc, &sections, true, floor);
                let keep_chutes: Vec<(Chute, usize)> =
                    chutes.iter().zip(&chute_device).filter(|(_, &i)| sections.contains(&desc.hang(i))).map(|(c, &i)| (*c, i)).collect();
                chutes = keep_chutes.iter().map(|(c, _)| *c).collect();
                chute_device = keep_chutes.iter().map(|(_, i)| *i).collect();
                // What it is doing now: under its latest canopy, or tumbling.
                if let Some(l) = label.take() {
                    rates.push((l, vel[2].abs()));
                }
                label = Some(canopy_label(parent, chute_device.iter().copied()));
            }
        }
        if !fresh_chutes.is_empty() {
            let air = ctx.atm.at_agl(pos[2].max(0.0));
            let mass = body_mass(&ctx, t, Some(&body));
            for (i, c, rel_speed) in fresh_chutes {
                if sections.contains(&desc.hang(i)) {
                    opening_shocks.push(OpeningShock::knacke(parent.recovery[i].name.clone(), t, pos[2], rel_speed, air.density, c.cd_area, c.t_inflate, mass));
                }
            }
        }

        if let Some(f) = touchdown(parent, pos0, pos) {
            let tl = t0 + f * dt;
            let (mut lp, mut lv) = ([0.0; 3], [0.0; 3]);
            for i in 0..3 {
                lp[i] = pos0[i] + f * (pos[i] - pos0[i]);
                lv[i] = vel0[i] + f * (vel[i] - vel0[i]);
            }
            lp[2] = parent.ground(lp[0], lp[1]);
            t = tl;
            (pos, vel) = (lp, lv);
            ground_hit = dot(lv, lv).sqrt();
            descent_rate = (-lv[2]).max(0.0);
            ground_xy = [lp[0], lp[1]];
            if let Some(l) = label.take() {
                rates.push((l, ground_hit));
            }
            landed = true;
            let d = eval(t, &State { pos, vel, q: att, w: spin }, gust, &chutes, &body, &sections);
            final_raw = Some(Raw { t, pos, vel, nsep: 0, d: Diag { thrust: 0.0, ..d } });
            push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Landing, altitude: lp[2], stage: None });
            break;
        }
    }
    if let Some(r) = final_raw {
        raws.push(r);
    } else if !landed {
        let d = eval(t, &State { pos, vel, q: att, w: spin }, gust, &chutes, &body, &sections);
        raws.push(Raw { t, pos, vel, nsep: 0, d });
        ground_xy = [pos[0], pos[1]];
        ground_hit = dot(vel, vel).sqrt();
        descent_rate = (-vel[2]).max(0.0);
    }

    let bearing = ground_xy[0].atan2(ground_xy[1]).to_degrees().rem_euclid(360.0);
    let peak_opening_shock = opening_shocks.iter().map(|s| s.peak_force).fold(0.0, f64::max);
    let summary = BranchSummary {
        max_velocity: raws.iter().map(|r| dot(r.vel, r.vel).sqrt()).fold(0.0, f64::max),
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
        Fidelity::Full => super::record::samples(&raws, &event_idx, aeros, ctx.a_ref, launch.site_altitude),
        Fidelity::Summary => Vec::new(),
    };
    let canopies = chute_device.iter().filter(|&&i| parent.recovery[i].cd_area > 0.0).map(|&i| parent.recovery[i].name.clone()).collect();
    out.push(Branch {
        kind: BranchKind::Body,
        name: desc.name(&sections, &parent.recovery),
        canopies,
        stage: 0,
        start: start.t,
        trajectory: Trajectory { samples, events },
        summary,
    });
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
