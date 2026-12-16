//! Flying designs: one flight to its [`Metrics`] and score, and the batch evaluator that flies many designs in parallel and reports them in a fixed order.

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use bowshock_model::{MotorRef, NoseShape, PartId};
use bowshock_sim::Summary;

use super::fly::{prepare, Base, Measured, Prepared};
use super::{Constraints, Event, Goal, Metrics, Problem, Stage};

/// Penalty weight of normalised constraint violations.
const PENALTY: f64 = 1e3;

/// Why a search step did not produce a score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stop {
    Limit,
    Cancelled,
}

impl Stop {
    /// The reason a search that stopped here reports.
    pub(super) fn reason(self) -> &'static str {
        match self {
            Stop::Limit => "evaluation limit",
            Stop::Cancelled => "cancelled",
        }
    }
}

fn below(v: f64, limit: f64) -> f64 {
    if v < limit {
        (limit - v) / if limit.abs() > 0.0 { limit.abs() } else { 1.0 }
    } else {
        0.0
    }
}

fn above(v: f64, limit: f64) -> f64 {
    if v > limit {
        (v - limit) / if limit.abs() > 0.0 { limit.abs() } else { 1.0 }
    } else {
        0.0
    }
}

/// How far a measured design is past each limit, as a fraction of the limit: zero where it keeps it.
pub(super) fn violations(c: &Constraints, m: &Metrics) -> [f64; 6] {
    [
        c.min_margin.map_or(0.0, |l| below(m.margin, l)),
        c.max_margin.map_or(0.0, |l| above(m.margin, l)),
        c.min_rail_exit.map_or(0.0, |l| below(m.rail_exit, l)),
        c.max_mach.map_or(0.0, |l| above(m.max_mach, l)),
        c.min_flutter_margin.zip(m.flutter_margin).map_or(0.0, |(l, v)| below(v, l)),
        c.max_apogee.map_or(0.0, |l| above(m.apogee, l)),
    ]
}

/// The score (to minimise) of a design with this goal `objective` and these `violations`, and whether it keeps every limit.
pub(super) fn score_from(objective: f64, violations: &[f64; 6]) -> (f64, bool) {
    if violations.iter().all(|&v| v == 0.0) {
        return (objective, true);
    }
    let viol_sq: f64 = violations.iter().map(|v| v * v).sum();
    let viol_lin: f64 = violations.iter().sum();
    (objective + PENALTY * objective.abs().max(1.0) * (viol_sq + 0.1 * viol_lin), false)
}

/// The score of a measured design (to minimise) and whether it keeps every constraint.
pub fn score(goal: Goal, c: &Constraints, m: &Metrics) -> (f64, bool) {
    score_from(goal.objective(goal.metric(m)), &violations(c, m))
}

/// One design asked of the evaluator: unit-box coordinates and optional discrete choices.
#[derive(Clone, PartialEq)]
pub(super) struct Point {
    pub(super) u: Vec<f64>,
    pub(super) motor: Option<MotorRef>,
    pub(super) nose_shape: Option<(PartId, NoseShape)>,
}

/// Resolved design key queued for flight.
struct Fresh {
    values: Vec<f64>,
    motor: Option<MotorRef>,
    nose_shape: Option<(PartId, NoseShape)>,
}

/// A design flown, at the point `u` of the unit box it was asked for.
#[derive(Clone)]
pub(super) struct Candidate {
    pub(super) u: Vec<f64>,
    pub(super) values: Vec<f64>,
    pub(super) motor: Option<MotorRef>,
    pub(super) nose_shape: Option<(PartId, NoseShape)>,
    pub(super) score: f64,
    pub(super) feasible: bool,
    /// The goal's objective (minimised), before penalties; infinite for a design that did not fly.
    pub(super) objective: f64,
    /// Summed normalised constraint violations; zero when feasible, infinite for a design that did not fly.
    pub(super) violation: f64,
    /// The design's numbers; `None` for a design that did not fly.
    pub(super) metrics: Option<Metrics>,
}

/// Ordering where feasible designs always beat infeasible ones, then lower score wins.
pub(super) fn cmp_candidate(a: &Candidate, b: &Candidate) -> std::cmp::Ordering {
    b.feasible.cmp(&a.feasible).then_with(|| a.score.total_cmp(&b.score))
}

/// How many designs a sweep hands to one [`Search::eval_batch`]: enough to keep every core busy, few enough that the UI keeps getting rows.
pub(super) fn batch_size() -> usize {
    4 * std::thread::available_parallelism().map_or(1, |n| n.get())
}

/// `f` over `items` on `available_parallelism()` scoped workers that take items by an atomic index, the results in item order.
/// Workers take no new item once `cancel` is set, so the items run are a prefix of `items` and the rest are `None`.
pub(super) fn par_map<T: Sync, R: Send>(items: &[T], cancel: &AtomicBool, f: impl Fn(&T) -> R + Sync) -> Vec<Option<R>> {
    let mut results: Vec<Option<R>> = items.iter().map(|_| None).collect();
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    if workers <= 1 {
        for (slot, item) in results.iter_mut().zip(items) {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            *slot = Some(f(item));
        }
        return results;
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    while !cancel.load(Ordering::Relaxed) {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(item) = items.get(i) else { break };
                        done.push((i, f(item)));
                    }
                    done
                })
            })
            .collect();
        for handle in handles {
            for (i, r) in handle.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)) {
                results[i] = Some(r);
            }
        }
    });
    results
}

/// The search state shared across stages. Only the calling thread touches it: the workers of a batch fly designs and nothing else.
pub(super) struct Search<'a> {
    pub(super) problem: &'a Problem,
    base: Base,
    pub(super) cancel: &'a AtomicBool,
    emit: &'a (dyn Fn(Event) + Sync),
    count: Cell<usize>,
    pub(super) limit: usize,
    pub(super) last_error: RefCell<Option<String>>,
    pub(super) best: RefCell<Option<Candidate>>,
    /// Every design flown, by its resolved values and motor: clamping and stock sizes map many points to one design.
    flown: RefCell<Vec<(Vec<f64>, Candidate)>>,
    /// Lookups answered from `flown`; bounded so a search stuck on flown designs still ends.
    repeats: Cell<usize>,
}

/// What one point of a batch turned out to be.
enum Slot {
    /// A design flown before the batch, at this index of the cache.
    Known(usize),
    /// The design the batch flies at this index of its new designs, which an earlier point of the batch may have asked for too.
    New(usize),
}

impl<'a> Search<'a> {
    pub(super) fn new(problem: &'a Problem, cancel: &'a AtomicBool, emit: &'a (dyn Fn(Event) + Sync), limit: usize) -> Self {
        Search {
            problem,
            base: Base::new(problem),
            cancel,
            emit,
            count: Cell::new(0),
            limit,
            last_error: RefCell::new(None),
            best: RefCell::new(None),
            flown: RefCell::new(Vec::new()),
            repeats: Cell::new(0),
        }
    }

    fn value_of(&self, u: &[f64]) -> Vec<f64> {
        self.problem.variables.iter().zip(u).map(|(v, &u)| v.resolve(u)).collect()
    }

    /// Designs flown (and reported) so far.
    pub(super) fn evals(&self) -> usize {
        self.count.get()
    }

    /// Flies one design `point` and reports it: a batch of one.
    pub(super) fn eval(&self, point: &Point, stage: Stage, cap: usize) -> Result<Candidate, Stop> {
        let (mut candidates, stop) = self.eval_batch(std::slice::from_ref(point), stage, cap);
        candidates.pop().ok_or_else(|| stop.unwrap_or(Stop::Limit))
    }

    /// [`Search::eval_batch`] over `points` in chunks of [`batch_size`], so rows keep arriving during a long sweep; stops at the first chunk cut short.
    pub(super) fn eval_chunks(&self, points: &[Point], stage: Stage, cap: usize) -> (Vec<Candidate>, Option<Stop>) {
        let mut all = Vec::with_capacity(points.len());
        for chunk in points.chunks(batch_size()) {
            let (flown, stop) = self.eval_batch(chunk, stage, cap);
            all.extend(flown);
            if stop.is_some() {
                return (all, stop);
            }
        }
        (all, None)
    }

    /// Flies the designs in two parallel passes, so a few designs with many flights still keep every core busy: first each design is built,
    /// then every flight of every built design is flown as one flat job list. Returns the outcomes of the leading designs that finished before
    /// a cancel, in design order.
    fn fly_all(&self, fresh: &[Fresh]) -> Vec<Result<Measured, String>> {
        let problem = self.problem;
        let base = &self.base;
        let built = par_map(fresh, self.cancel, |f| prepare(base, problem, &f.values, f.motor.as_ref(), f.nose_shape));
        let built: Vec<Result<Prepared, String>> = built.into_iter().map_while(|r| r).collect();
        let jobs: Vec<(&Prepared, usize)> = built.iter().filter_map(|r| r.as_ref().ok()).flat_map(|p| (0..p.flights()).map(move |i| (p, i))).collect();
        let flown: Vec<Option<Summary>> = par_map(&jobs, self.cancel, |&(p, i)| p.fly(i));
        drop(jobs);
        let mut flown = flown.into_iter();
        let mut outcomes = Vec::with_capacity(built.len());
        for design in built {
            match design {
                Err(e) => outcomes.push(Err(e)),
                Ok(p) => {
                    let summaries: Vec<Summary> = flown.by_ref().take(p.flights()).map_while(|s| s).collect();
                    if summaries.len() < p.flights() {
                        break;
                    }
                    outcomes.push(p.measure(problem, &summaries));
                }
            }
        }
        outcomes
    }

    /// Flies the designs at `points` in parallel and reports them.
    ///
    /// A design flown before the batch, or asked for earlier in it, is reused and not reported again. The new designs take consecutive indices
    /// in point order, cut at the budget (`cap` or the search's limit, the lower); their events go out in index order from the calling
    /// thread once they have all flown, so the same problem gives the same events whatever the thread timing. Returns the candidates of the
    /// points before the first one that could not be answered, and why the batch stopped if it did not answer them all.
    pub(super) fn eval_batch(&self, points: &[Point], stage: Stage, cap: usize) -> (Vec<Candidate>, Option<Stop>) {
        if self.cancel.load(Ordering::Relaxed) {
            return (Vec::new(), Some(Stop::Cancelled));
        }
        let room = self.limit.min(cap).saturating_sub(self.evals());
        let mut slots: Vec<Slot> = Vec::with_capacity(points.len());
        let mut fresh: Vec<Fresh> = Vec::new();
        // The point each new design was first asked at.
        let mut first: Vec<usize> = Vec::new();
        let mut stop = None;
        {
            let flown = self.flown.borrow();
            for point in points {
                let values = self.value_of(&point.u);
                let slot = if let Some(at) = flown.iter().position(|(key, c)| c.motor == point.motor && c.nose_shape == point.nose_shape && *key == values) {
                    Slot::Known(at)
                } else if let Some(k) = fresh.iter().position(|f| f.values == values && f.motor == point.motor && f.nose_shape == point.nose_shape) {
                    Slot::New(k)
                } else if fresh.len() >= room {
                    stop = Some(Stop::Limit);
                    break;
                } else {
                    fresh.push(Fresh { values, motor: point.motor.clone(), nose_shape: point.nose_shape });
                    first.push(slots.len());
                    slots.push(Slot::New(fresh.len() - 1));
                    continue;
                };
                // Known or repeated within the batch: no flight, but bounded.
                let repeats = self.repeats.get();
                self.repeats.set(repeats + 1);
                if repeats >= self.limit {
                    stop = Some(Stop::Limit);
                    break;
                }
                slots.push(slot);
            }
        }

        let outcomes = self.fly_all(&fresh);
        let done = outcomes.len();
        let base = self.evals();
        let mut made: Vec<Candidate> = Vec::with_capacity(done);
        let mut events = Vec::with_capacity(done);
        for (k, (outcome, Fresh { values: requested, motor, nose_shape })) in outcomes.into_iter().zip(fresh).enumerate() {
            let index = base + k;
            let u = points[first[k]].u.clone();
            let (event, cand) = match outcome {
                Ok(m) => {
                    let violations = violations(&self.problem.constraints, &m.metrics);
                    let (score, feasible) = score_from(m.objective, &violations);
                    let cand = Candidate {
                        u,
                        values: m.values.clone(),
                        motor: motor.clone(),
                        nose_shape,
                        score,
                        feasible,
                        objective: m.objective,
                        violation: violations.iter().sum(),
                        metrics: Some(m.metrics),
                    };
                    self.flown.borrow_mut().push((requested, cand.clone()));
                    (Event::Evaluated { index, stage, values: m.values, motor, nose_shape, goal: m.goal, score, feasible, metrics: Some(m.metrics) }, cand)
                }
                Err(e) => {
                    *self.last_error.borrow_mut() = Some(e);
                    let cand = Candidate {
                        u,
                        values: requested.clone(),
                        motor: motor.clone(),
                        nose_shape,
                        score: f64::INFINITY,
                        feasible: false,
                        objective: f64::INFINITY,
                        violation: f64::INFINITY,
                        metrics: None,
                    };
                    (
                        Event::Evaluated {
                            index,
                            stage,
                            values: requested,
                            motor,
                            nose_shape,
                            goal: f64::NAN,
                            score: f64::INFINITY,
                            feasible: false,
                            metrics: None,
                        },
                        cand,
                    )
                }
            };
            if cand.score.is_finite() {
                let mut best = self.best.borrow_mut();
                if best.as_ref().is_none_or(|b| cmp_candidate(&cand, b).is_lt()) {
                    *best = Some(cand.clone());
                }
            }
            made.push(cand);
            events.push(event);
        }
        self.count.set(base + done);
        for event in events {
            (self.emit)(event);
        }

        let mut answered = Vec::with_capacity(slots.len());
        for (slot, point) in slots.into_iter().zip(points) {
            match slot {
                Slot::Known(at) => answered.push(Candidate { u: point.u.clone(), ..self.flown.borrow()[at].1.clone() }),
                Slot::New(k) if k < done => answered.push(Candidate { u: point.u.clone(), ..made[k].clone() }),
                Slot::New(_) => {
                    stop = Some(Stop::Cancelled);
                    break;
                }
            }
        }
        (answered, stop)
    }
}
