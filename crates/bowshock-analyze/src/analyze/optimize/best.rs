//! `Mode::Best`: the baseline, a discrete screen (motors and/or nose shapes), a Latin Hypercube sweep per kept choice, then CMA-ES from the best diverse designs of each.

use bowshock_model::{MotorRef, NoseShape, PartId};

use super::evaluate::{cmp_candidate, Candidate, Point, Search};
use super::{fail, finish, latin_hypercube, same_motor_ref, Event, Stage};
use crate::analyze::search::cmaes::Cmaes;

/// The most of the budget the discrete screen takes when dimensions are searched too.
const SCREEN_SHARE: f64 = 0.35;
/// The most discrete choices kept past the screen.
const MAX_DISCRETE: usize = 5;
/// The share of a choice's budget its sweep takes.
const SWEEP_SHARE: f64 = 0.2;
/// The most CMA-ES instances per discrete choice.
const MAX_SEEDS: usize = 3;
/// Minimum separation in the unit box (per √dimension) between the seeds of one discrete choice.
const SEED_SEPARATION: f64 = 0.15;
/// Initial CMA-ES step in the unit box: the first seed of a choice, then the others.
const SIGMA_FIRST: f64 = 0.1;
const SIGMA_OTHER: f64 = 0.1;
/// Base of the CMA-ES seeds, xored with the instance index.
const CMA_SEED: u64 = 0xC4A0_5EED_B05C_0001;

/// Discrete choices held fixed across one sweep/polish branch.
#[derive(Clone, PartialEq)]
struct Discrete {
    motor: Option<MotorRef>,
    nose_shape: Option<(PartId, NoseShape)>,
}

/// One CMA-ES run of the search: its own discrete choice and budget of asked points.
struct Instance {
    cma: Cmaes,
    combo: Discrete,
    cap: usize,
    asked: usize,
    done: bool,
}

/// Picks up to `wanted` distinct discrete choices passing `filter`: half by feasible-first score, half by raw objective.
fn pick_discrete(pool: &mut [Candidate], wanted: usize, filter: impl Fn(&Discrete) -> bool) -> Vec<Discrete> {
    pool.sort_by(cmp_candidate);
    let mut kept: Vec<Discrete> = Vec::new();
    for c in pool.iter() {
        let d = Discrete { motor: c.motor.clone(), nose_shape: c.nose_shape };
        if kept.len() < wanted.div_ceil(2) && filter(&d) && !kept.contains(&d) {
            kept.push(d);
        }
    }
    pool.sort_by(|a, b| a.objective.total_cmp(&b.objective));
    for c in pool.iter() {
        let d = Discrete { motor: c.motor.clone(), nose_shape: c.nose_shape };
        if kept.len() < wanted && filter(&d) && !kept.contains(&d) {
            kept.push(d);
        }
    }
    pool.sort_by(cmp_candidate);
    kept
}
/// `pending` thinned evenly (by index, so across the impulse range the choices are sorted by) to at most `cap`.
fn thin<T: Copy>(pending: Vec<T>, cap: usize) -> Vec<T> {
    if pending.len() <= cap {
        pending
    } else if cap <= 1 {
        pending.into_iter().take(cap).collect()
    } else {
        (0..cap).map(|i| pending[i * (pending.len() - 1) / (cap - 1)]).collect()
    }
}

/// Runs the search for the one best design from the baseline `x0` (with optional baseline motor and nose cone shape).
pub(super) fn best(search: &Search<'_>, x0: &[f64], base_motor: Option<MotorRef>, base_nose: Option<(PartId, NoseShape)>) -> Event {
    let mut pool: Vec<Candidate> = Vec::new();
    if search.problem.motor_search.is_none() || base_motor.is_some() {
        let pt = Point { u: x0.to_vec(), motor: base_motor.clone(), nose_shape: base_nose };
        match search.eval(&pt, Stage::Baseline, search.limit) {
            Ok(c) => keep_finite(&mut pool, vec![c]),
            Err(stop) => return finish(search, stop.reason()),
        }
    }

    let combos = match screen_discrete_choices(search, x0, &base_motor, base_nose, &mut pool) {
        Ok(combos) => combos,
        Err(ScreenStop::Finish(reason)) => return finish(search, reason),
        Err(ScreenStop::Fail) => return fail(search),
    };
    run_sweep_and_polish(search, x0, &combos, &mut pool)
}

/// Early termination from the discrete screen.
enum ScreenStop {
    Finish(&'static str),
    Fail,
}

fn keep_finite(pool: &mut Vec<Candidate>, flown: Vec<Candidate>) {
    pool.extend(flown.into_iter().filter(|c| c.score.is_finite()));
}

fn is_same_base(m: &Option<MotorRef>, ns: Option<(PartId, NoseShape)>, base_motor: &Option<MotorRef>, base_nose: Option<(PartId, NoseShape)>) -> bool {
    let m_same = match (m, base_motor) {
        (Some(a), Some(b)) => same_motor_ref(a, b),
        (None, None) => true,
        _ => false,
    };
    m_same && ns == base_nose
}

/// Screens candidate motors and/or nose cone shapes at `x0` and returns the discrete branches to optimize.
fn screen_discrete_choices(
    search: &Search<'_>,
    x0: &[f64],
    base_motor: &Option<MotorRef>,
    base_nose: Option<(PartId, NoseShape)>,
    pool: &mut Vec<Candidate>,
) -> Result<Vec<Discrete>, ScreenStop> {
    let problem = search.problem;
    if problem.motor_search.is_none() && problem.nose_shape.is_none() {
        return Ok(vec![Discrete { motor: None, nose_shape: None }]);
    }
    let n = problem.variables.len();
    let limit = search.limit;
    let motors: Vec<Option<MotorRef>> = match &problem.motor_search {
        Some(ms) => ms.choices.iter().cloned().map(Some).collect(),
        None => vec![None],
    };
    let noses: Vec<Option<(PartId, NoseShape)>> = match &problem.nose_shape {
        Some(ns) => ns.choices.iter().map(|&s| Some((ns.part, s))).collect(),
        None => vec![None],
    };
    let cap = if n == 0 { limit.saturating_sub(search.evals()) } else { ((SCREEN_SHARE * limit as f64) as usize).max(1) };
    let total_pairs = motors.len().saturating_mul(noses.len());
    let all_tested = if problem.motor_search.is_some() && problem.nose_shape.is_some() && total_pairs > cap {
        screen_two_phase(search, x0, base_motor, base_nose, &motors, &noses, cap, pool)?;
        false
    } else {
        screen_all_pairs(search, x0, base_motor, base_nose, &motors, &noses, cap, pool)?
    };
    if pool.is_empty() {
        return Err(ScreenStop::Fail);
    }
    if n == 0 {
        return Err(ScreenStop::Finish(if all_tested { "converged" } else { "evaluation limit" }));
    }
    let wanted = (limit.saturating_sub(search.evals()) / (12 * (n + 1))).clamp(1, MAX_DISCRETE);
    let is_allowed = |d: &Discrete| {
        let m_ok = match &problem.motor_search {
            None => true,
            Some(ms) => d.motor.as_ref().is_some_and(|m| ms.choices.iter().any(|c| same_motor_ref(c, m))),
        };
        let n_ok = match &problem.nose_shape {
            None => true,
            Some(ns) => d.nose_shape.is_some_and(|(p, s)| p == ns.part && ns.choices.contains(&s)),
        };
        m_ok && n_ok
    };
    let mut kept = pick_discrete(pool, wanted, is_allowed);
    if kept.is_empty() {
        kept = pick_discrete(pool, wanted, |_| true);
    }
    Ok(kept)
}

/// Screens motors at the baseline nose shape, then crosses the top motors with all candidate shapes.
#[allow(clippy::too_many_arguments)]
fn screen_two_phase(
    search: &Search<'_>,
    x0: &[f64],
    base_motor: &Option<MotorRef>,
    base_nose: Option<(PartId, NoseShape)>,
    motors: &[Option<MotorRef>],
    noses: &[Option<(PartId, NoseShape)>],
    cap: usize,
    pool: &mut Vec<Candidate>,
) -> Result<(), ScreenStop> {
    let shape_ref = base_nose.or(noses[0]);
    let pending_motors: Vec<usize> = (0..motors.len()).filter(|&i| !is_same_base(&motors[i], shape_ref, base_motor, base_nose)).collect();
    let motor_cap = cap.saturating_sub(noses.len()).max(1);
    let screen_m: Vec<Point> =
        thin(pending_motors, motor_cap).into_iter().map(|i| Point { u: x0.to_vec(), motor: motors[i].clone(), nose_shape: shape_ref }).collect();
    let (flown, stop) = search.eval_chunks(&screen_m, Stage::Screen, search.limit);
    keep_finite(pool, flown);
    if let Some(stop) = stop {
        return Err(ScreenStop::Finish(stop.reason()));
    }
    if pool.is_empty() {
        return Err(ScreenStop::Fail);
    }
    let mut top_motors: Vec<Option<MotorRef>> =
        pick_discrete(pool, MAX_DISCRETE, |d| d.motor.as_ref().is_some_and(|m| motors.iter().flatten().any(|c| same_motor_ref(c, m))))
            .into_iter()
            .map(|d| d.motor)
            .collect();
    if top_motors.is_empty() {
        top_motors.push(base_motor.clone());
    }
    let mut pending_pairs: Vec<(Option<MotorRef>, Option<(PartId, NoseShape)>)> = Vec::new();
    for m in &top_motors {
        for &ns in noses {
            if !is_same_base(m, ns, base_motor, base_nose) && ns != shape_ref {
                pending_pairs.push((m.clone(), ns));
            }
        }
    }
    let rem_cap = cap.saturating_sub(screen_m.len()).max(1);
    let screen_p: Vec<Point> = thin((0..pending_pairs.len()).collect(), rem_cap)
        .into_iter()
        .map(|i| Point { u: x0.to_vec(), motor: pending_pairs[i].0.clone(), nose_shape: pending_pairs[i].1 })
        .collect();
    let (flown, stop) = search.eval_chunks(&screen_p, Stage::Screen, search.limit);
    keep_finite(pool, flown);
    if let Some(stop) = stop {
        return Err(ScreenStop::Finish(stop.reason()));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn screen_all_pairs(
    search: &Search<'_>,
    x0: &[f64],
    base_motor: &Option<MotorRef>,
    base_nose: Option<(PartId, NoseShape)>,
    motors: &[Option<MotorRef>],
    noses: &[Option<(PartId, NoseShape)>],
    cap: usize,
    pool: &mut Vec<Candidate>,
) -> Result<bool, ScreenStop> {
    let mut pending: Vec<(usize, usize)> = Vec::new();
    for i in 0..motors.len() {
        for j in 0..noses.len() {
            if !is_same_base(&motors[i], noses[j], base_motor, base_nose) {
                pending.push((i, j));
            }
        }
    }
    let all_tested = pending.len() <= cap;
    let screen: Vec<Point> = thin(pending, cap).into_iter().map(|(i, j)| Point { u: x0.to_vec(), motor: motors[i].clone(), nose_shape: noses[j] }).collect();
    let (flown, stop) = search.eval_chunks(&screen, Stage::Screen, search.limit);
    keep_finite(pool, flown);
    if let Some(stop) = stop {
        return Err(ScreenStop::Finish(stop.reason()));
    }
    Ok(all_tested)
}

/// Runs the Latin Hypercube sweep per discrete choice, then polishes diverse seeds with CMA-ES.
fn run_sweep_and_polish(search: &Search<'_>, x0: &[f64], combos: &[Discrete], pool: &mut Vec<Candidate>) -> Event {
    let n = search.problem.variables.len();
    let limit = search.limit;
    let lambda = Cmaes::new(x0, SIGMA_FIRST, None, 0).lambda();
    let remaining = limit.saturating_sub(search.evals());
    let shares: Vec<usize> = (0..combos.len())
        .map(|i| if i + 1 == combos.len() { remaining - (combos.len() - 1) * (remaining / combos.len()) } else { remaining / combos.len() })
        .collect();
    let sweeps: Vec<usize> = shares.iter().map(|&share| ((SWEEP_SHARE * share as f64) as usize).max(4).min(share.saturating_sub(2 * lambda))).collect();
    let points: Vec<Point> = combos
        .iter()
        .zip(&sweeps)
        .flat_map(|(combo, &count)| latin_hypercube(n, count).into_iter().map(move |u| Point { u, motor: combo.motor.clone(), nose_shape: combo.nose_shape }))
        .collect();
    let (flown, stop) = search.eval_chunks(&points, Stage::Sweep, limit);
    keep_finite(pool, flown);
    if let Some(stop) = stop {
        return finish(search, stop.reason());
    }
    if pool.is_empty() {
        return fail(search);
    }

    let mut instances = seed_cma_instances(pool, combos, &shares, &sweeps, lambda, n);
    run_polish_rounds(search, &mut instances, lambda)
}

fn seed_cma_instances(pool: &[Candidate], combos: &[Discrete], shares: &[usize], sweeps: &[usize], lambda: usize, n: usize) -> Vec<Instance> {
    let mut instances: Vec<Instance> = Vec::new();
    let min_sep = SEED_SEPARATION * (n as f64).sqrt();
    for ((combo, share), sweep) in combos.iter().zip(shares).zip(sweeps) {
        let cma_share = share - sweep;
        let mut mine: Vec<&Candidate> = pool.iter().filter(|c| c.motor == combo.motor && c.nose_shape == combo.nose_shape).collect();
        mine.sort_by(|a, b| cmp_candidate(a, b));
        let Some(&first) = mine.first() else { continue };
        let wanted = (cma_share / (30 * lambda)).clamp(1, MAX_SEEDS);
        let mut seeds = vec![first];
        for &c in &mine[1..] {
            if seeds.len() >= wanted || (first.feasible && !c.feasible) {
                break;
            }
            if seeds.iter().all(|s| dist(&s.u, &c.u) >= min_sep) {
                seeds.push(c);
            }
        }
        let cap = cma_share / seeds.len();
        for (j, seed) in seeds.into_iter().enumerate() {
            let cma = Cmaes::new(&seed.u, if j == 0 { SIGMA_FIRST } else { SIGMA_OTHER }, None, CMA_SEED ^ instances.len() as u64);
            instances.push(Instance { cma, combo: combo.clone(), cap, asked: 0, done: false });
        }
    }
    instances
}

/// Runs synchronized CMA-ES rounds: every live instance asks, all points fly in one batch, then each tells its scores.
fn run_polish_rounds(search: &Search<'_>, instances: &mut [Instance], lambda: usize) -> Event {
    loop {
        let active: Vec<usize> = (0..instances.len()).filter(|&i| !instances[i].done).collect();
        if active.is_empty() {
            break;
        }
        let mut asked = Vec::with_capacity(active.len() * lambda);
        for &i in &active {
            let inst = &mut instances[i];
            asked.extend(inst.cma.ask().into_iter().map(|u| Point { u, motor: inst.combo.motor.clone(), nose_shape: inst.combo.nose_shape }));
        }
        let (flown, stop) = search.eval_batch(&asked, Stage::Polish, search.limit);
        if let Some(stop) = stop {
            return finish(search, stop.reason());
        }
        let mut scores = flown.iter().map(|c| c.score);
        for &i in &active {
            let inst = &mut instances[i];
            let own: Vec<f64> = scores.by_ref().take(lambda).collect();
            inst.cma.tell(&own);
            inst.asked += lambda;
            inst.done = inst.cma.converged() || inst.asked + lambda > inst.cap;
        }
    }
    finish(search, if instances.iter().all(|i| i.cma.converged()) { "converged" } else { "evaluation limit" })
}

fn dist(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt()
}
