//! The descent of the pieces of the airframe (see [`Descent`]). When a recovery device deploys, a joint may open and the rocket
//! splits into bodies: sets of sections tied together. The body holding the motor mount is the primary track and goes on in
//! `run.rs`; every other body is flown on its own from the state at the split to the ground, like a dropped stage
//! (`branch.rs`), and reported as a [`Branch`] of kind [`BranchKind::Body`]. A body that splits again (a device of its own
//! opening another joint) hands the pieces on the same way, the heaviest continuing.
//!
//! * **Mass.** The dry mass of the body's sections, plus the motor (its burnt-out casing, or what is left of the propellant
//!   when the split comes early) for the body holding the mount. Before anything opens the rocket keeps the mass of the
//!   whole-stack model; the sections add up to the same dry mass (the bridge checks it).
//! * **Drag.** A point mass; the drag is `1/2 rho v^2` times the drag area:
//!   * the canopies' `Cd A` (growing over the inflation time as before), plus
//!   * the airframe: with no canopy open on the body, it tumbles, `Cd A = 0.56 A_profile + 1.42 A_fin` summed over its
//!     sections (OpenRocket's measured values for a tumbling body, Niskanen 2013 / `BasicTumbleStepper`: drop tests of tubes
//!     and fins, predicted terminal velocities 3-14 % from measured); with a canopy open the sections hang in line below it
//!     and present `HANGING_CD = 0.5` on their end-on cross-section instead (the tumbling drag fades into it as the canopy
//!     fills). A body that is still the whole rocket keeps the old fading of the zero-lift build-up, which the hanging drag
//!     replaces as the canopy fills.

use super::branch::push;
use super::run::{pointing, tilt};
use super::{Branch, BranchKind, BranchSummary, Chute, Ctx, Deploy, Descent, Diag, Event, EventKind, Launch, Mode, Raw, SimInput, Slope, State};
use super::{Trajectory, Tweaks, HANGING_CD};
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
    /// The section recovery device `device` hangs from.
    pub(super) fn hang(&self, device: usize) -> usize {
        self.hangs.get(device).copied().flatten().unwrap_or(self.motor_section).min(self.sections.len().saturating_sub(1))
    }

    /// Which joints are open once the devices flagged in `deployed` have deployed.
    pub(super) fn open(&self, deployed: &[bool]) -> Vec<bool> {
        self.joints.iter().map(|j| j.opened_by.iter().any(|&d| deployed.get(d).copied().unwrap_or(false))).collect()
    }

    /// The bodies once the devices flagged in `deployed` have deployed: a closed or tethered joint ties its two sides.
    pub(super) fn groups(&self, deployed: &[bool]) -> Vec<Group> {
        let n = self.sections.len();
        let mut root: Vec<usize> = (0..n).collect();
        fn find(root: &mut [usize], mut i: usize) -> usize {
            while root[i] != i {
                root[i] = root[root[i]];
                i = root[i];
            }
            i
        }
        let open = self.open(deployed);
        for (j, o) in self.joints.iter().zip(&open) {
            if (!*o || j.tethered) && j.fore + 1 < n {
                let (a, b) = (find(&mut root, j.fore), find(&mut root, j.fore + 1));
                root[b] = a;
            }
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

    /// The group that goes on as the primary track: the one holding the motor mount.
    pub(super) fn primary<'a>(&self, groups: &'a [Group]) -> &'a Group {
        groups.iter().find(|g| g.sections.contains(&self.motor_section)).unwrap_or(&groups[0])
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
            _ if sections.len() == self.sections.len() => "Rocket".to_string(),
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
    /// Every section is in it (nothing let go): the mass is the whole stack's, and the zero-lift build-up of the airframe is the
    /// drag the canopies' fill fades out.
    pub whole: bool,
    /// A joint has opened: with no canopy the airframe tumbles, however it is tied.
    pub opened: bool,
}

impl Body {
    pub(super) fn of(desc: &Descent, sections: &[usize], opened: bool) -> Body {
        Body {
            dry: desc.dry_mass(sections),
            motor: sections.contains(&desc.motor_section),
            tumble: sections.iter().map(|&s| desc.sections[s].tumble_cda).sum(),
            hang: sections.iter().map(|&s| HANGING_CD * desc.sections[s].frontal_area).sum(),
            whole: sections.len() == desc.sections.len(),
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

/// Flies the body of `start` to the ground, then the bodies it let go on the way.
pub(super) fn fly_body(parent: &SimInput, launch: &Launch, tw: Tweaks, aeros: &[Aero], start: BodyStart, out: &mut Vec<Branch>) {
    let Some(desc) = parent.descent.as_ref() else { return };
    let ctx = Ctx::build(parent, launch, tw, aeros, start.sched.clone());
    let axis = ctx.axis;
    let (mut t, mut pos, mut vel, mut att, mut spin, mut gust) = (start.t, start.pos, start.vel, start.att, start.spin, start.gust);
    let mut rng = Rng::new(launch.seed ^ 0xA5A5_5A5A_1234_5678 ^ ((start.sections[0] as u64 + 7) << 20) ^ (t.to_bits() >> 12));
    let intensity = launch.turbulence.intensity();
    let tau_gust = 1.5;

    let mut sections = start.sections.clone();
    let mut body = Body::of(desc, &sections, true);
    let mut deployed = start.deployed.clone();
    let mut deploy_at = start.deploy_at.clone();
    let mut step_times = start.step_times.clone();
    let mut chutes: Vec<Chute> = start.chutes.iter().map(|(_, c)| *c).collect();
    let mut chute_device: Vec<usize> = start.chutes.iter().map(|(i, _)| *i).collect();
    let mut label = start.label.clone();
    let mut rates: Vec<(String, f64)> = Vec::new();
    let mut apogee = start.apogee;
    let mut children: Vec<BodyStart> = Vec::new();

    let mut raws: Vec<Raw> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    let mut event_idx: Vec<usize> = Vec::new();
    push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Separation, altitude: pos[2], stage: None });
    // The canopies that opened at the release (the one this body hangs from, which let it go).
    for (i, c) in &start.chutes {
        if c.t_deploy >= t - 1e-9 {
            push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Deploy(parent.recovery[*i].name.clone()), altitude: pos[2], stage: None });
        }
    }
    let mut last_event_t = t;
    let (mut landed, mut ground_hit, mut ground_xy, mut descent_rate) = (false, 0.0, [0.0; 2], 0.0);
    let mut final_raw: Option<Raw> = None;
    let mine = |i: usize, sections: &[usize]| sections.contains(&desc.hang(i));

    while t < parent.max_time {
        let d0 = ctx.eval(t, &State { pos, vel, q: att, w: spin }, gust, 0, Mode::Point, &chutes, Some(&body));
        raws.push(Raw { t, pos, vel, nsep: 0, d: d0 });
        // Step: the descent rules of the primary track.
        let fine = t - last_event_t < 0.05;
        let mut dt = if fine || chutes.iter().any(|c| t < c.t_deploy + c.t_inflate) {
            parent.dt.max(0.005)
        } else if !chutes.is_empty() {
            parent.dt.max(0.02)
        } else {
            parent.dt.max(0.01)
        };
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
        let k2 = Slope::of(&s2, &ctx.eval(t + 0.5 * dt, &s2, gust, 0, Mode::Point, &chutes, Some(&body)));
        let s3 = s0.advanced(&k2, 0.5 * dt);
        let k3 = Slope::of(&s3, &ctx.eval(t + 0.5 * dt, &s3, gust, 0, Mode::Point, &chutes, Some(&body)));
        let s4 = s0.advanced(&k3, dt);
        let k4 = Slope::of(&s4, &ctx.eval(t + dt, &s4, gust, 0, Mode::Point, &chutes, Some(&body)));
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
        let lean = tilt(pointing(false, axis, false, att, vel));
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
            chutes.push(Chute::new(d.cd_area, t, rel_speed));
            chute_device.push(i);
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
            let groups: Vec<Group> = desc.groups(&deployed).into_iter().filter(|g| sections.contains(&g.sections[0])).collect();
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
                body = Body::of(desc, &sections, true);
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

        if pos[2] <= 0.0 {
            let f = if pos0[2] > pos[2] { pos0[2] / (pos0[2] - pos[2]) } else { 1.0 };
            let tl = t0 + f * dt;
            let (mut lp, mut lv) = ([0.0; 3], [0.0; 3]);
            for i in 0..3 {
                lp[i] = pos0[i] + f * (pos[i] - pos0[i]);
                lv[i] = vel0[i] + f * (vel[i] - vel0[i]);
            }
            lp[2] = 0.0;
            t = tl;
            (pos, vel) = (lp, lv);
            ground_hit = dot(lv, lv).sqrt();
            descent_rate = (-lv[2]).max(0.0);
            ground_xy = [lp[0], lp[1]];
            if let Some(l) = label.take() {
                rates.push((l, ground_hit));
            }
            landed = true;
            let d = ctx.eval(t, &State { pos, vel, q: att, w: spin }, gust, 0, Mode::Point, &chutes, Some(&body));
            final_raw = Some(Raw { t, pos, vel, nsep: 0, d: Diag { thrust: 0.0, ..d } });
            push(&mut events, &mut event_idx, &raws, Event { t, kind: EventKind::Landing, altitude: 0.0, stage: None });
            break;
        }
    }
    if let Some(r) = final_raw {
        raws.push(r);
    } else if !landed {
        let d = ctx.eval(t, &State { pos, vel, q: att, w: spin }, gust, 0, Mode::Point, &chutes, Some(&body));
        raws.push(Raw { t, pos, vel, nsep: 0, d });
        ground_xy = [pos[0], pos[1]];
        ground_hit = dot(vel, vel).sqrt();
        descent_rate = (-vel[2]).max(0.0);
    }

    let bearing = ground_xy[0].atan2(ground_xy[1]).to_degrees().rem_euclid(360.0);
    let summary = BranchSummary {
        max_velocity: raws.iter().map(|r| dot(r.vel, r.vel).sqrt()).fold(0.0, f64::max),
        descent_rates: rates,
        descent_rate,
        ground_hit_velocity: ground_hit,
        landing_mass: raws.last().map_or(0.0, |r| r.d.mass),
        flight_time: raws.last().map_or(t, |r| r.t),
        landing: (ground_xy[0].hypot(ground_xy[1]), bearing),
        landing_position: ground_xy,
    };
    let samples = super::record::samples(&raws, &event_idx, aeros, ctx.a_ref, launch.site_altitude);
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
        fly_body(parent, launch, tw, aeros, c, out);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{DescentJoint, DescentSection, RecoveryDevice};
    use super::*;

    fn section(name: &str, mass: f64) -> DescentSection {
        DescentSection { name: name.to_string(), mass, tumble_cda: 0.01 * mass, frontal_area: 0.004 }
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
            motor_section: 2,
        }
    }

    #[test]
    fn bodies_are_the_sections_a_closed_or_tethered_joint_ties() {
        let d = descent([false, true]);
        assert_eq!(d.groups(&[false, false]).len(), 1, "nothing deployed: one body");
        // The drogue opens a tethered joint: still one body.
        assert_eq!(d.groups(&[true, false]).len(), 1);
        // The main opens an untethered one: the nose is let go, the rest stay tied.
        let g = d.groups(&[true, true]);
        assert_eq!(g.iter().map(|g| g.sections.clone()).collect::<Vec<_>>(), vec![vec![0], vec![1, 2]]);
        assert_eq!(d.primary(&g).sections, vec![1, 2], "the body holding the motor mount");
        // Untether both and everything parts.
        assert_eq!(descent([false, false]).groups(&[true, true]).len(), 3);
        assert_eq!(d.open(&[false, true]), vec![true, false]);
    }

    #[test]
    fn a_body_is_the_mass_and_drag_area_of_its_sections_and_is_named_by_them_and_their_canopies() {
        let d = descent([false, true]);
        let b = Body::of(&d, &[1, 2], true);
        assert!((b.dry - 0.8).abs() < 1e-12 && b.motor && !b.whole && b.opened);
        assert!((b.tumble - 0.008).abs() < 1e-12);
        assert!((b.hang - 2.0 * crate::flight::HANGING_CD * 0.004).abs() < 1e-12);
        assert!(!Body::of(&d, &[0], true).motor);
        assert!(Body::of(&d, &[0, 1, 2], false).whole);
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
