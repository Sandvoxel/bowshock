//! The changes of the rig over a flight: which joints have opened and canopies come out, and which trajectory each group of tied sections flies.

use bowshock_sim::{BranchKind, Event, EventKind, FlightResult, Sample};

use super::math::field;
use super::{Device, Group, PuffAt, Rig, Src, Step, Timeline};

impl Timeline {
    /// The index of the step in force at `t`.
    pub(super) fn step_at(&self, t: f64) -> usize {
        self.steps.iter().rposition(|s| s.t <= t).unwrap_or(0)
    }
}

/// The samples of trajectory `src`.
pub(in crate::simulate) fn trajectory(result: &FlightResult, src: Src) -> &[Sample] {
    match src {
        Src::Main => &result.trajectory.samples,
        Src::Branch(i) => result.branches.get(i).map_or(&[][..], |b| &b.trajectory.samples),
    }
}

/// The events of trajectory `src`.
fn events(result: &FlightResult, src: Src) -> &[Event] {
    match src {
        Src::Main => &result.trajectory.events,
        Src::Branch(i) => result.branches.get(i).map_or(&[][..], |b| &b.trajectory.events),
    }
}

/// Walks the events of every trajectory in time order (the main track first at a tie) and records each change of the rig.
pub(in crate::simulate) fn timeline(rig: &Rig, result: &FlightResult) -> Timeline {
    let srcs = std::iter::once(Src::Main).chain((0..result.branches.len()).map(Src::Branch));
    let mut all: Vec<(Src, &Event)> = srcs.flat_map(|src| events(result, src).iter().map(move |e| (src, e))).collect();
    all.sort_by(|a, b| a.1.t.total_cmp(&b.1.t));

    let mut step = Step {
        t: f64::NEG_INFINITY,
        open: vec![None; rig.joints.len()],
        deployed: vec![None; rig.canopies.len()],
        groups: vec![Group { first: 0, last: rig.sections.len() - 1, src: Src::Main }],
    };
    let mut steps = vec![step.clone()];
    let mut puffs = Vec::new();
    let mut triggered = vec![false; rig.devices.len()];
    let mut used = vec![false; result.branches.len()];
    for (src, e) in all {
        let t = e.t;
        let mut opened = false;
        let mut fresh = Vec::new();
        match &e.kind {
            EventKind::Deploy(name) => {
                let on = |d: &Device| step.groups.iter().find(|g| (g.first..=g.last).contains(&d.home)).map(|g| g.src) == Some(src);
                let pick = (0..rig.devices.len()).filter(|&i| !triggered[i] && rig.devices[i].name == *name).min_by_key(|&i| !on(&rig.devices[i]));
                if let Some(i) = pick {
                    triggered[i] = true;
                    let d = &rig.devices[i];
                    if let Some(j) = d.joint {
                        if step.open[j].is_none() {
                            step.open[j] = Some(t);
                            opened = true;
                        }
                        puffs.push(PuffAt { t, section: j, station: rig.joints[j].station });
                    } else if let Some(c) = d.canopy {
                        puffs.push(PuffAt { t, section: rig.canopies[c].section, station: rig.canopies[c].attach });
                    }
                    fresh.extend(d.canopy);
                }
            }
            EventKind::Separation if src == Src::Main => {
                let joint = e.stage.and_then(|k| rig.joints.iter().position(|j| j.stage == Some(k)));
                if let Some(j) = joint.filter(|&j| step.open[j].is_none()) {
                    step.open[j] = Some(t);
                    opened = true;
                    puffs.push(PuffAt { t, section: j, station: rig.joints[j].station });
                }
            }
            _ => {}
        }
        if opened {
            step.groups = rig.regroup(result, &step, t, &mut used);
        }
        for &c in &fresh {
            let section = rig.canopies[c].section;
            let src = step.groups.iter().find(|g| (g.first..=g.last).contains(&section)).map_or(Src::Main, |g| g.src);
            step.deployed[c] = Some((t, src));
        }
        if opened || !fresh.is_empty() {
            step.t = t;
            match steps.last_mut() {
                Some(last) if (last.t - t).abs() < 1e-9 => *last = step.clone(),
                _ => steps.push(step.clone()),
            }
        }
    }
    Timeline { steps, puffs }
}

impl Rig {
    /// How many stages `step` has dropped: its opened stage separations.
    fn dropped(&self, step: &Step) -> usize {
        self.joints.iter().zip(&step.open).filter(|(j, o)| j.stage.is_some() && o.is_some()).count()
    }

    /// The section that stays on the main trajectory in `step`: the motor section of the aft-most stage still on the stack.
    pub(super) fn main_section(&self, step: &Step) -> usize {
        let dropped = self.dropped(step);
        self.motor_sections.get(dropped).or(self.motor_sections.last()).copied().unwrap_or(0)
    }

    /// The groups once the joints of `step` are open, at `t`: the group holding the [`main_section`](Self::main_section) takes the main track, one holding a
    /// dropped stage's motor section that stage's branch; others keep their trajectory, a new one takes its own branch or its parent's.
    fn regroup(&self, result: &FlightResult, step: &Step, t: f64, used: &mut [bool]) -> Vec<Group> {
        let n = self.sections.len();
        let main = self.main_section(step);
        let dropped = self.dropped(step);
        let stage_branch = |a: usize, b: usize| {
            let k = (0..dropped).find(|&k| self.motor_sections.get(k).is_some_and(|m| (a..=b).contains(m)))?;
            result.branches.iter().position(|br| br.kind == BranchKind::Stage && br.stage == k)
        };
        let mut out = Vec::new();
        let mut first = 0;
        for i in 0..n {
            if i + 1 == n || (step.open[i].is_some() && !self.joints[i].tethered) {
                let (a, b) = (first, i);
                first = i + 1;
                let src = if (a..=b).contains(&main) {
                    Src::Main
                } else if let Some(k) = stage_branch(a, b) {
                    Src::Branch(k)
                } else if let Some(g) = step.groups.iter().find(|g| g.first == a && g.last == b) {
                    g.src
                } else if let Some(k) = self.branch_for(result, a, b, t, used) {
                    used[k] = true;
                    Src::Branch(k)
                } else {
                    step.groups.iter().find(|g| (g.first..=g.last).contains(&a)).map_or(Src::Main, |g| g.src)
                };
                out.push(Group { first: a, last: b, src });
            }
        }
        out
    }

    /// The branch the simulation recorded for the body of sections `a..=b` let go at `t`: by name (as `Descent::name` builds
    /// it), else by the name of its sections and its start.
    fn branch_for(&self, result: &FlightResult, a: usize, b: usize, t: f64, used: &[bool]) -> Option<usize> {
        let free = |i: &usize| !used[*i];
        let (sections, full) = self.body_name(a, b);
        let bodies: Vec<usize> = (0..result.branches.len()).filter(free).filter(|&i| result.branches[i].kind == BranchKind::Body).collect();
        bodies.iter().copied().find(|&i| result.branches[i].name == full).or_else(|| {
            bodies.iter().copied().find(|&i| {
                let br = &result.branches[i];
                (br.start - t).abs() < 1e-3 && (br.name == sections || br.name.starts_with(&format!("{sections} + ")))
            })
        })
    }

    /// The name the simulation gives the body of sections `a..=b`: the sections' part alone, and with the canopies that hang
    /// from them (`Nose cone + Main`).
    fn body_name(&self, a: usize, b: usize) -> (String, String) {
        let names: Vec<&str> = (a..=b).map(|i| self.sections[i].name.as_str()).collect();
        let sections = if b + 1 - a == self.sections.len() {
            "Rocket".to_string()
        } else if names.len() == 1 {
            names[0].to_string()
        } else {
            let head = names[0].split(" to ").next().unwrap_or(names[0]);
            let tail = names[names.len() - 1].rsplit(" to ").next().unwrap_or("");
            format!("{head} to {tail}")
        };
        let mut full = sections.clone();
        for c in self.canopies.iter().filter(|c| (a..=b).contains(&c.section)) {
            full.push_str(" + ");
            full.push_str(&c.name);
        }
        (sections, full)
    }
}

/// When trajectory `src` ends: its landing, else its last sample; never for one with no samples.
pub(in crate::simulate) fn landed_at(result: &FlightResult, src: Src) -> f64 {
    events(result, src)
        .iter()
        .find(|e| e.kind == EventKind::Landing)
        .map(|e| e.t)
        .or_else(|| trajectory(result, src).last().map(|s| s.t))
        .unwrap_or(f64::INFINITY)
}

/// How far canopy deployed at `t_deploy` on trajectory `src` has filled at `t`: the share of the trajectory's `recovery_cd_area` gain (from just before the
/// deployment to just before its next event or end) reached by `t`; 1 when nothing is gained.
pub(in crate::simulate) fn inflation(result: &FlightResult, src: Src, t_deploy: f64, t: f64) -> f64 {
    let samples = trajectory(result, src);
    let end = events(result, src)
        .iter()
        .filter(|e| e.t > t_deploy + 1e-6 && matches!(e.kind, EventKind::Deploy(_) | EventKind::Separation | EventKind::Landing))
        .map(|e| e.t)
        .fold(samples.last().map_or(t_deploy, |s| s.t + 1.0), f64::min);
    if t >= end {
        return 1.0;
    }
    let cda = |at: f64| field(samples, at, |s| s.recovery_cd_area);
    let before = cda(t_deploy - 1e-6);
    let after = cda(end - 1e-6);
    if after - before <= 1e-12 {
        return 1.0;
    }
    ((cda(t) - before) / (after - before)).clamp(0.0, 1.0)
}
