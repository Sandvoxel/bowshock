//! The live state of a CFD solve as pure data, with no clock of its own: [`Tracker`] folds the worker's [`Iteration`] and [`PointDone`] reports
//! into per-unit state, a progress fraction weighted by expected solver iterations and a time estimate from the machines' combined throughput.

use bowshock_model::{CfdLiftPoint, CfdPoint, CfdQuality};

/// Units that must be finished before a time left is given.
pub const MIN_DONE_FOR_ETA: usize = 2;
/// Iterations assumed for a unit whose neighbours are not solved yet: the example table averages about 2 900 per Mach point
/// (HANDOFF.md, RTX 3090, relative drag rule).
pub const PRIOR_ITERATIONS: f64 = 3000.0;
/// Most monitor samples kept per unit for the live trace; past it every second sample is dropped (the trace keeps its shape).
pub const HISTORY_CAP: usize = 240;
/// Smallest share of a running unit's iterations still expected after the cap of its prediction is passed.
const TAIL: f64 = 0.15;

/// Which part of the solve is on show: the drag points (one unit per Mach number at zero incidence) or the 3D angles (one unit per
/// Mach number and angle of attack). One solve has both, the drag first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The drag table's points.
    Drag,
    /// The stability points at angles of attack.
    Stability,
}

/// How a unit ended, as the screen words it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The residual dropped by the requested orders.
    Converged,
    /// The residual did not drop enough but the monitored quantity settled (the solver's stop rule fired).
    Settled,
    /// The iteration cap was reached before the quantity settled: the point is kept, flagged.
    Stalled,
    /// The solver gave no usable point; the table is interpolated from its neighbours there.
    Fallback,
}

impl Outcome {
    /// From the quality of the stored point; `None` is a point the solver could not give.
    pub fn from_quality(q: Option<CfdQuality>) -> Outcome {
        match q {
            Some(CfdQuality::Converged) => Outcome::Converged,
            Some(CfdQuality::Stationary) => Outcome::Settled,
            Some(CfdQuality::Stalled) => Outcome::Stalled,
            None => Outcome::Fallback,
        }
    }

    /// Whether the point can be trusted as the solver's answer (converged or settled).
    pub fn is_settled(self) -> bool {
        matches!(self, Outcome::Converged | Outcome::Settled)
    }

    /// The word for a list row.
    pub fn word(self) -> &'static str {
        match self {
            Outcome::Converged => "converged",
            Outcome::Settled => "settled",
            Outcome::Stalled => "not settled",
            Outcome::Fallback => "fallback",
        }
    }
}

/// One unit of work: a Mach number, and for the 3D solve an angle of attack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    /// Mach number.
    pub mach: f64,
    /// Angle of attack (degrees) of a stability unit; `None` for a drag unit (zero incidence).
    pub alpha_deg: Option<f64>,
}

impl Unit {
    fn is(&self, mach: f64, alpha_deg: Option<f64>) -> bool {
        (self.mach - mach).abs() < 1e-6
            && match (self.alpha_deg, alpha_deg) {
                (None, None) => true,
                (Some(a), Some(b)) => (a - b).abs() < 1e-6,
                _ => false,
            }
    }
}

/// A report from the running unit (throttled on the worker).
#[derive(Debug, Clone, PartialEq)]
pub struct Iteration {
    /// The machine that reports (its index in [`Tracker::machines`]).
    pub machine: usize,
    /// Seconds since the solve began.
    pub at: f64,
    /// Mach number of the running unit.
    pub mach: f64,
    /// Its angle of attack (degrees), for the 3D solve.
    pub alpha_deg: Option<f64>,
    /// Iterations done.
    pub iteration: usize,
    /// The iteration cap.
    pub max_iterations: usize,
    /// Orders of magnitude the residual has dropped from its peak.
    pub residual_orders: f64,
    /// What the stop rule watches (Cd of the drag table, CN of the 3D solve); NaN before the first sample.
    pub monitor: f64,
    /// Range of the monitor over the stop rule's window relative to its mean; `None` while the window is not full.
    pub spread: Option<f64>,
    /// The relative range below which the stop rule fires.
    pub tolerance: Option<f64>,
}

/// A unit that ended.
#[derive(Debug, Clone, PartialEq)]
pub struct PointDone {
    /// The machine that solved it.
    pub machine: usize,
    /// Seconds since the solve began.
    pub at: f64,
    /// Mach number.
    pub mach: f64,
    /// Angle of attack (degrees), for the 3D solve.
    pub alpha_deg: Option<f64>,
    /// How it ended.
    pub outcome: Outcome,
    /// The stored drag point (drag table, when the solver gave one).
    pub point: Option<CfdPoint>,
    /// The stored 3D point (3D solve, when the solver gave one).
    pub lift: Option<CfdLiftPoint>,
    /// Iterations it took.
    pub iterations: usize,
    /// It ran on the CPU.
    pub cpu: bool,
    /// Why the GPU was not used, when it was not.
    pub fallback: Option<String>,
}

/// A finished unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Done {
    /// The machine that solved it.
    pub machine: usize,
    /// It ran on the CPU.
    pub cpu: bool,
    /// How it ended.
    pub outcome: Outcome,
    /// Cd (drag table) or CN (3D solve) of the point; `None` for a fallback.
    pub value: Option<f64>,
    /// CP from the nose tip (m), for the 3D solve.
    pub cp: Option<f64>,
    /// Iterations it took.
    pub iterations: usize,
    /// Seconds it took, set-up included.
    pub seconds: f64,
    /// The stored drag point.
    pub point: Option<CfdPoint>,
    /// The stored 3D point.
    pub lift: Option<CfdLiftPoint>,
}

/// Where a unit is.
#[derive(Debug, Clone, PartialEq)]
pub enum Slot {
    /// Not started.
    Pending,
    /// Reporting; `ended` is set once the next unit began (the 3D solve hands its results over per Mach number, so a unit can
    /// have ended without its result being in).
    Running {
        /// The machine running it.
        machine: usize,
        /// Seconds since the solve began when the unit began.
        started: f64,
        /// Iterations reported so far.
        iterations: usize,
        /// When the next unit began, if it has.
        ended: Option<f64>,
    },
    /// Finished.
    Done(Done),
}

/// The unit in flight: where its iteration is, and the monitor's trace.
#[derive(Debug, Clone, PartialEq)]
pub struct Live {
    /// The machine it runs on.
    pub machine: usize,
    /// Index of the unit.
    pub unit: usize,
    /// Iterations done.
    pub iteration: usize,
    /// The iteration cap.
    pub max_iterations: usize,
    /// Orders the residual has dropped.
    pub residual_orders: f64,
    /// The latest monitor sample (NaN before one).
    pub monitor: f64,
    /// The monitor's relative range over the stop rule's window.
    pub spread: Option<f64>,
    /// The stop rule's tolerance.
    pub tolerance: Option<f64>,
    /// `(iteration, monitor)` samples, at most [`HISTORY_CAP`].
    pub history: Vec<(usize, f64)>,
}

/// A machine a solve runs on, as the screen is told of it first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineInfo {
    /// What the screen calls it (`This computer`, the machine's label).
    pub name: String,
    /// It is another computer over SSH, not this one.
    pub remote: bool,
}

/// Where a machine is in the solve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachineState {
    /// Connecting or setting up (a remote's worker is built on its first use); the step, empty until one is known.
    Connecting(String),
    /// Ready, on this device (the GPU's name, `CPU`, or `<gpu> on <host>`).
    Ready(String),
    /// Never took part: it could not connect. The reason.
    Skipped(String),
    /// Took part and was lost: its connection failed mid-solve. The reason; its unit went back to the others.
    Dropped(String),
}

/// A machine of the solve and what it has done.
#[derive(Debug, Clone, PartialEq)]
pub struct MachineRow {
    /// What the screen calls it.
    pub name: String,
    /// It is another computer over SSH.
    pub remote: bool,
    /// Where it is.
    pub state: MachineState,
    /// The device it was ready on, kept after it left.
    device: Option<String>,
    /// Units it finished.
    pub done: usize,
    /// Of those, on its CPU.
    pub cpu_done: usize,
    cursor: f64,
}

impl MachineRow {
    fn new(name: impl Into<String>, remote: bool) -> MachineRow {
        MachineRow { name: name.into(), remote, state: MachineState::Connecting(String::new()), device: None, done: 0, cpu_done: 0, cursor: 0.0 }
    }

    /// Whether it can still take work (not skipped, not dropped).
    pub fn alive(&self) -> bool {
        !matches!(self.state, MachineState::Skipped(_) | MachineState::Dropped(_))
    }

    /// The device it was ready on, once known.
    pub fn device(&self) -> Option<&str> {
        self.device.as_deref()
    }
}

/// The state of a solve, built from its events.
#[derive(Debug, Clone)]
pub struct Tracker {
    units: Vec<Unit>,
    slots: Vec<Slot>,
    /// The units in flight, one per busy machine.
    live: Vec<Live>,
    machines: Vec<MachineRow>,
    /// Why the GPU was not used, when it was not.
    pub fallback: Option<String>,
    clock: f64,
    fraction: f64,
}

impl Tracker {
    /// A solve of `units` (in the order they are asked for); its machines are named by [`Tracker::set_machines`].
    pub fn new(units: Vec<Unit>) -> Tracker {
        let slots = vec![Slot::Pending; units.len()];
        Tracker { units, slots, live: Vec::new(), machines: Vec::new(), fallback: None, clock: 0.0, fraction: 0.0 }
    }

    /// The units of a drag table at `nodes`.
    pub fn drag_units(nodes: &[f64]) -> Vec<Unit> {
        nodes.iter().map(|&mach| Unit { mach, alpha_deg: None }).collect()
    }

    /// The units of a 3D solve at `nodes` and `alphas` (degrees): Mach number outermost, as the solver runs them.
    pub fn stability_units(nodes: &[f64], alphas: &[f64]) -> Vec<Unit> {
        nodes.iter().flat_map(|&mach| alphas.iter().map(move |&a| Unit { mach, alpha_deg: Some(a) })).collect()
    }

    /// The units of a whole solve: the drag points at `nodes`, then the stability points at `stability` Mach numbers and `alphas`.
    pub fn solve_units(nodes: &[f64], stability: &[f64], alphas: &[f64]) -> Vec<Unit> {
        let mut units = Tracker::drag_units(nodes);
        units.extend(Tracker::stability_units(stability, alphas));
        units
    }

    /// Which part of the solve is on show: what is in flight, else the stability part once every drag point is in (and there is
    /// one), else the drag part.
    pub fn phase(&self) -> Phase {
        if let Some((u, _)) = self.lives().next() {
            return if u.alpha_deg.is_some() { Phase::Stability } else { Phase::Drag };
        }
        let drag_in = self.units.iter().zip(&self.slots).filter(|(u, _)| u.alpha_deg.is_none()).all(|(_, s)| matches!(s, Slot::Done(_)));
        if drag_in && self.units.iter().any(|u| u.alpha_deg.is_some()) {
            Phase::Stability
        } else {
            Phase::Drag
        }
    }

    /// The drag units: how many, the first of them.
    pub fn drag_count(&self) -> usize {
        self.units.iter().filter(|u| u.alpha_deg.is_none()).count()
    }

    /// The Mach numbers of the stability units, each once, in order.
    pub fn stability_machs(&self) -> Vec<f64> {
        let mut m: Vec<f64> = Vec::new();
        for u in self.units.iter().filter(|u| u.alpha_deg.is_some()) {
            if m.last().is_none_or(|l| (l - u.mach).abs() > 1e-9) {
                m.push(u.mach);
            }
        }
        m
    }

    /// Every unit, in running order.
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    /// Where unit `i` is.
    pub fn slot(&self, i: usize) -> &Slot {
        &self.slots[i]
    }

    /// The units in flight (one per busy machine) and their state.
    pub fn lives(&self) -> impl Iterator<Item = (&Unit, &Live)> {
        self.live.iter().map(|l| (&self.units[l.unit], l))
    }

    /// The machines of the solve.
    pub fn machines(&self) -> &[MachineRow] {
        &self.machines
    }

    /// Names the machines of the solve (sent first).
    pub fn set_machines(&mut self, infos: &[MachineInfo]) {
        self.machines = infos.iter().map(|i| MachineRow::new(i.name.clone(), i.remote)).collect();
    }

    fn machine_mut(&mut self, i: usize) -> &mut MachineRow {
        while self.machines.len() <= i {
            self.machines.push(MachineRow::new("This computer", false));
        }
        &mut self.machines[i]
    }

    /// Folds in a change of a machine's state at `at` seconds.
    pub fn on_machine(&mut self, index: usize, at: f64, state: MachineState) {
        self.clock = self.clock.max(at);
        let ready = matches!(state, MachineState::Ready(_));
        let row = self.machine_mut(index);
        if let MachineState::Ready(device) = &state {
            row.device = Some(device.clone());
        }
        row.state = state;
        if ready {
            // its first unit starts now, not when the solve began (a remote's worker may have been built first)
            row.cursor = row.cursor.max(at);
        }
        if !self.machines[index].alive() {
            // what it had in flight went back to the others
            self.live.retain(|l| l.machine != index);
            for slot in &mut self.slots {
                if matches!(slot, Slot::Running { machine, .. } if *machine == index) {
                    *slot = Slot::Pending;
                }
            }
        }
    }

    /// Where the solve runs, for the lines that name it: the devices of the machines that solved something, else of those that are
    /// ready, joined; empty before one is.
    pub fn device(&self) -> String {
        let used: Vec<&MachineRow> = self.machines.iter().filter(|m| m.done > 0).collect();
        let pool: Vec<&MachineRow> = if used.is_empty() { self.machines.iter().collect() } else { used };
        pool.iter().filter_map(|m| m.device()).collect::<Vec<_>>().join(", ")
    }

    /// Drag units finished.
    pub fn drag_done(&self) -> usize {
        self.units.iter().zip(&self.slots).filter(|(u, s)| u.alpha_deg.is_none() && matches!(s, Slot::Done(_))).count()
    }

    /// Units finished.
    pub fn done_count(&self) -> usize {
        self.slots.iter().filter(|s| matches!(s, Slot::Done(_))).count()
    }

    /// Units in all.
    pub fn total(&self) -> usize {
        self.units.len()
    }

    fn find(&self, mach: f64, alpha_deg: Option<f64>) -> Option<usize> {
        self.units.iter().position(|u| u.is(mach, alpha_deg))
    }

    /// Folds in a report from the running unit of a machine.
    pub fn on_iteration(&mut self, it: &Iteration) {
        let Some(idx) = self.find(it.mach, it.alpha_deg) else { return };
        self.clock = self.clock.max(it.at);
        let m = it.machine;
        self.machine_mut(m);
        if let Some(pos) = self.live.iter().position(|l| l.machine == m && l.unit != idx) {
            // The unit before this one on the machine is over (the 3D solve reports a Mach number's results only when all its
            // angles are done).
            let before = self.live.remove(pos).unit;
            if let Slot::Running { ended, .. } = &mut self.slots[before] {
                ended.get_or_insert(it.at);
            }
            let row = &mut self.machines[m];
            row.cursor = row.cursor.max(it.at);
        }
        if let Slot::Pending = self.slots[idx] {
            self.slots[idx] = Slot::Running { machine: m, started: self.machines[m].cursor, iterations: 0, ended: None };
        }
        if let Slot::Running { iterations, .. } = &mut self.slots[idx] {
            *iterations = it.iteration;
        }
        let pos = match self.live.iter().position(|l| l.machine == m) {
            Some(pos) => pos,
            None => {
                self.live.push(Live {
                    machine: m,
                    unit: idx,
                    iteration: 0,
                    max_iterations: it.max_iterations,
                    residual_orders: 0.0,
                    monitor: f64::NAN,
                    spread: None,
                    tolerance: None,
                    history: Vec::new(),
                });
                self.live.len() - 1
            }
        };
        let live = &mut self.live[pos];
        live.iteration = it.iteration;
        live.max_iterations = it.max_iterations;
        live.residual_orders = it.residual_orders;
        live.monitor = it.monitor;
        live.spread = it.spread;
        live.tolerance = it.tolerance;
        if it.monitor.is_finite() && live.history.last().is_none_or(|h| h.0 < it.iteration) {
            live.history.push((it.iteration, it.monitor));
            if live.history.len() > HISTORY_CAP {
                let kept: Vec<(usize, f64)> = live.history.iter().copied().step_by(2).collect();
                live.history = kept;
            }
        }
        self.refresh_fraction();
    }

    /// Folds in a finished unit.
    pub fn on_done(&mut self, d: &PointDone) {
        let Some(idx) = self.find(d.mach, d.alpha_deg) else { return };
        self.clock = self.clock.max(d.at);
        let m = d.machine;
        let cursor = self.machine_mut(m).cursor;
        let (started, ended) = match self.slots[idx] {
            Slot::Running { started, ended, .. } => (started, ended),
            _ => (cursor, None),
        };
        let seconds = (ended.unwrap_or(d.at) - started).max(0.0);
        let (value, cp) = match (&d.point, &d.lift) {
            (Some(p), _) => (Some(p.cd), None),
            (_, Some(l)) => (Some(l.cn), Some(l.x_cp)),
            _ => (None, None),
        };
        self.slots[idx] =
            Slot::Done(Done { machine: m, cpu: d.cpu, outcome: d.outcome, value, cp, iterations: d.iterations, seconds, point: d.point, lift: d.lift });
        self.live.retain(|l| l.unit != idx);
        let row = &mut self.machines[m];
        row.cursor = row.cursor.max(d.at);
        row.done += 1;
        if d.cpu {
            row.cpu_done += 1;
            row.device = Some("CPU".to_string());
            if matches!(row.state, MachineState::Ready(_)) {
                row.state = MachineState::Ready("CPU".to_string());
            }
            self.fallback = d.fallback.clone().or_else(|| self.fallback.take());
        }
        self.refresh_fraction();
    }

    /// Marks the solve as complete.
    pub fn finish(&mut self) {
        self.live.clear();
        self.fraction = 1.0;
    }

    /// Marks the solve as stopped: nothing is in flight any more (its last report stays in the unit's slot).
    pub fn halt(&mut self) {
        self.live.clear();
    }

    /// Seconds since the solve began on the worker's clock, as of the latest event.
    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// Iterations a unit still to do is expected to take: interpolated in Mach from settled neighbours (same angle when there are
    /// some), nearest-held at the ends, [`PRIOR_ITERATIONS`] without any. Unsettled units stopped on the cap, so are left out.
    fn predicted(&self, unit: usize) -> f64 {
        let want = &self.units[unit];
        let settled = |same_alpha: bool| -> Vec<(f64, f64)> {
            let mut v: Vec<(f64, f64)> = self
                .units
                .iter()
                .zip(&self.slots)
                .filter_map(|(u, s)| match s {
                    Slot::Done(d) if d.outcome.is_settled() && d.iterations > 0 && (!same_alpha || u.alpha_deg == want.alpha_deg) => {
                        Some((u.mach, d.iterations as f64))
                    }
                    _ => None,
                })
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        };
        let mut known = settled(true);
        if known.is_empty() {
            known = settled(false);
        }
        let (Some(first), Some(last)) = (known.first().copied(), known.last().copied()) else { return PRIOR_ITERATIONS };
        if want.mach <= first.0 {
            return first.1;
        }
        if want.mach >= last.0 {
            return last.1;
        }
        let i = known.partition_point(|p| p.0 <= want.mach);
        let (a, b) = (known[i - 1], known[i]);
        a.1 + (b.1 - a.1) * (want.mach - a.0) / (b.0 - a.0)
    }

    /// Iterations a unit still has to do.
    fn remaining(&self, unit: usize) -> f64 {
        match &self.slots[unit] {
            Slot::Done(_) => 0.0,
            Slot::Running { ended: Some(_), .. } => 0.0,
            Slot::Running { iterations, .. } => {
                let done = *iterations as f64;
                (self.predicted(unit) - done).max(TAIL * done)
            }
            Slot::Pending => self.predicted(unit),
        }
    }

    fn done_iterations(&self) -> f64 {
        self.slots
            .iter()
            .map(|s| match s {
                Slot::Done(d) => d.iterations as f64,
                Slot::Running { iterations, .. } => *iterations as f64,
                Slot::Pending => 0.0,
            })
            .sum()
    }

    fn refresh_fraction(&mut self) {
        let done = self.done_iterations();
        let left: f64 = (0..self.units.len()).map(|i| self.remaining(i)).sum();
        let f = if done + left > 0.0 { done / (done + left) } else { 0.0 };
        // never complete before it is, and never backwards
        self.fraction = self.fraction.max(f.min(0.99));
    }

    /// How far the solve is, 0 to 1: iterations done over iterations done plus expected, never decreasing.
    pub fn fraction(&self) -> f64 {
        self.fraction
    }

    /// Solver iterations per second over the finished units, set-up included, for the whole solve: the sum over the machines that
    /// can still work of their own rate (a machine with no finished unit adds nothing); `None` before one finished.
    pub fn throughput(&self) -> Option<f64> {
        let mut per: Vec<(f64, f64)> = vec![(0.0, 0.0); self.machines.len().max(1)];
        for slot in &self.slots {
            if let Slot::Done(d) = slot {
                if per.len() <= d.machine {
                    per.resize(d.machine + 1, (0.0, 0.0));
                }
                per[d.machine].0 += d.iterations as f64;
                per[d.machine].1 += d.seconds;
            }
        }
        let rate: f64 = per
            .iter()
            .enumerate()
            .filter(|(i, _)| self.machines.get(*i).is_none_or(MachineRow::alive))
            .filter(|(_, (iters, seconds))| *seconds > 0.0 && *iters > 0.0)
            .map(|(_, (iters, seconds))| iters / seconds)
            .sum();
        (rate > 0.0).then_some(rate)
    }

    /// Seconds left: the iterations still to do over the measured throughput. `None` ("estimating…") until
    /// [`MIN_DONE_FOR_ETA`] units are finished.
    pub fn eta(&self) -> Option<f64> {
        if self.done_count() < MIN_DONE_FOR_ETA {
            return None;
        }
        let rate = self.throughput()?;
        let left: f64 = (0..self.units.len()).map(|i| self.remaining(i)).sum();
        Some(left / rate)
    }

    /// How many drag units from the first are all finished: the gap-free part of the range a stopped solve covers (machines finish
    /// out of order). Stability units are counted by [`Tracker::stability_kept`].
    pub fn done_prefix(&self) -> usize {
        self.slots.iter().take(self.drag_count()).take_while(|s| matches!(s, Slot::Done(_))).count()
    }

    /// The stability part a stopped solve keeps: the leading Mach numbers whose angles all finished (a table needs every angle), with their
    /// points, how many Mach numbers that is, and the one left with only some of its angles, if any.
    pub fn stability_kept(&self) -> (Vec<CfdLiftPoint>, usize, Option<f64>) {
        let machs = self.stability_machs();
        let (mut points, mut kept, mut half) = (Vec::new(), 0, None);
        for &m in &machs {
            let group: Vec<&Slot> =
                self.units.iter().zip(&self.slots).filter(|(u, _)| u.alpha_deg.is_some() && (u.mach - m).abs() < 1e-9).map(|(_, s)| s).collect();
            if group.iter().all(|s| matches!(s, Slot::Done(_))) {
                points.extend(group.iter().filter_map(|s| if let Slot::Done(d) = s { d.lift } else { None }));
                kept += 1;
            } else {
                half = group.iter().any(|s| matches!(s, Slot::Done(_))).then_some(m);
                break;
            }
        }
        (points, kept, half)
    }

    /// For each machine that solved one of the kept units (the first [`Tracker::done_prefix`] drag units and the stability units of
    /// [`Tracker::stability_kept`]): its index, how many of them, and how many of those on its CPU.
    pub fn prefix_machines(&self) -> Vec<(usize, usize, usize)> {
        let mut out: Vec<(usize, usize, usize)> = Vec::new();
        let (_, kept, _) = self.stability_kept();
        let kept_machs: Vec<f64> = self.stability_machs().into_iter().take(kept).collect();
        let n = self.done_prefix();
        for (i, (u, slot)) in self.units.iter().zip(&self.slots).enumerate() {
            let Slot::Done(d) = slot else { continue };
            let keep = if u.alpha_deg.is_none() { i < n } else { kept_machs.iter().any(|m| (m - u.mach).abs() < 1e-9) };
            if !keep {
                continue;
            }
            match out.iter_mut().find(|e| e.0 == d.machine) {
                Some(e) => {
                    e.1 += 1;
                    e.2 += usize::from(d.cpu);
                }
                None => out.push((d.machine, 1, usize::from(d.cpu))),
            }
        }
        out.sort_unstable();
        out
    }

    /// The drag points of the first [`Tracker::done_prefix`] units.
    pub fn prefix_points(&self) -> Vec<CfdPoint> {
        self.slots.iter().take(self.done_prefix()).filter_map(|s| if let Slot::Done(d) = s { d.point } else { None }).collect()
    }

    /// The Mach numbers (with their angle) of the finished units that did not settle, in order.
    fn unsettled(&self) -> Vec<(Outcome, Unit)> {
        self.units
            .iter()
            .zip(&self.slots)
            .filter_map(|(u, s)| match s {
                Slot::Done(d) if !d.outcome.is_settled() => Some((d.outcome, *u)),
                _ => None,
            })
            .collect()
    }

    /// The one-line account of a finished solve: `Solved 10 Mach points in 2 min 14 s on Apple M1 Max · 9 converged, 1 fallback
    /// (Mach 1.05)`.
    pub fn summary(&self, seconds: f64) -> String {
        let what = bowshock_app_core::cfd_wording::solved_what(self.drag_done(), self.stability_machs().len());
        let head = format!("Solved {what} in {} on {}", duration_text(seconds), self.device());
        let settled = self.done_count() - self.unsettled().len();
        let mut parts = vec![if settled == self.done_count() { "all converged".to_string() } else { format!("{settled} converged") }];
        for outcome in [Outcome::Stalled, Outcome::Fallback] {
            let at: Vec<String> = self
                .unsettled()
                .into_iter()
                .filter(|(o, _)| *o == outcome)
                .map(|(_, u)| match u.alpha_deg {
                    Some(a) => format!("Mach {:.2}, {a:.0}°", u.mach),
                    None => format!("Mach {:.2}", u.mach),
                })
                .collect();
            if !at.is_empty() {
                parts.push(format!("{} {} ({})", at.len(), outcome.word(), at.join("; ")));
            }
        }
        format!("{head} · {}", parts.join(", "))
    }

    /// The toast's short form, for the narrow status strip (the verdict comes before the time, which is what a clipped line loses):
    /// `Solved 10 points · 1 not converged · 2 min 14 s`.
    pub fn brief(&self, seconds: f64) -> String {
        let what = bowshock_app_core::cfd_wording::solved_brief(self.drag_done(), !self.stability_machs().is_empty());
        let bad = self.unsettled().len();
        let verdict = if bad == 0 { "all converged".to_string() } else { format!("{bad} not converged") };
        format!("Solved {what} · {verdict} · {}", duration_text(seconds))
    }
}

/// `42 s`, `2 min 14 s`: how long a solve took.
pub fn duration_text(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    if s < 60 {
        format!("{s} s")
    } else {
        format!("{} min {} s", s / 60, s % 60)
    }
}

/// The time left, coarsely: `a few seconds`, `about 40 s`, `about 2 min`.
pub fn eta_text(seconds: f64) -> String {
    let s = seconds.max(0.0);
    if s < 10.0 {
        "a few seconds".to_string()
    } else if s < 90.0 {
        format!("about {} s", (s / 5.0).round() as u64 * 5)
    } else {
        format!("about {} min", (s / 60.0).round() as u64)
    }
}

/// `12,345`: an iteration count.
pub fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests;
