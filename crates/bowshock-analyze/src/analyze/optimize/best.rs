//! `Mode::Best`: the baseline, a motor screen, a Latin Hypercube sweep per kept motor, then CMA-ES from the best diverse designs of each.

use bowshock_model::MotorRef;

use super::evaluate::{cmp_candidate, Candidate, Search};
use super::{fail, finish, latin_hypercube, same_motor_ref, Event, Stage};
use crate::analyze::search::cmaes::Cmaes;

/// The most of the budget the motor screen takes when dimensions are searched too.
const SCREEN_SHARE: f64 = 0.35;
/// The most motors kept past the screen.
const MAX_MOTORS: usize = 5;
/// The share of a motor's budget its sweep takes.
const SWEEP_SHARE: f64 = 0.2;
/// The most CMA-ES instances per motor.
const MAX_SEEDS: usize = 3;
/// Minimum separation in the unit box (per √dimension) between the seeds of one motor.
const SEED_SEPARATION: f64 = 0.15;
/// Initial CMA-ES step in the unit box: the first seed of a motor, then the others.
const SIGMA_FIRST: f64 = 0.1;
const SIGMA_OTHER: f64 = 0.1;
/// Base of the CMA-ES seeds, xored with the instance index.
const CMA_SEED: u64 = 0xC4A0_5EED_B05C_0001;

/// One CMA-ES run of the search: its own motor and budget of asked points.
struct Instance {
    cma: Cmaes,
    motor: Option<MotorRef>,
    cap: usize,
    asked: usize,
    done: bool,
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

/// Runs the search for the one best design from the baseline `x0` (with `base_motor` when a motor is searched).
pub(super) fn best(search: &Search<'_>, x0: &[f64], base_motor: Option<MotorRef>) -> Event {
    let problem = search.problem;
    let n = problem.variables.len();
    let limit = search.limit;
    let mut pool: Vec<Candidate> = Vec::new();
    let keep = |pool: &mut Vec<Candidate>, flown: Vec<Candidate>| pool.extend(flown.into_iter().filter(|c| c.score.is_finite()));

    if problem.motor_search.is_none() || base_motor.is_some() {
        match search.eval(x0, base_motor.as_ref(), Stage::Baseline, limit) {
            Ok(c) => keep(&mut pool, vec![c]),
            Err(stop) => return finish(search, stop.reason()),
        }
    }

    // The motors to search: the screen's best, or the one motor the rocket has.
    let motors: Vec<Option<MotorRef>> = match &problem.motor_search {
        None => vec![None],
        Some(ms) => {
            let pending: Vec<&MotorRef> = ms.choices.iter().filter(|m| base_motor.as_ref().is_none_or(|b| !same_motor_ref(m, b))).collect();
            let cap = if n == 0 { limit.saturating_sub(search.evals()) } else { ((SCREEN_SHARE * limit as f64) as usize).max(1) };
            let all_tested = pending.len() <= cap;
            let screen: Vec<(Vec<f64>, Option<MotorRef>)> = thin(pending, cap).into_iter().map(|m| (x0.to_vec(), Some(m.clone()))).collect();
            let (flown, stop) = search.eval_chunks(&screen, Stage::Screen, limit);
            keep(&mut pool, flown);
            if let Some(stop) = stop {
                return finish(search, stop.reason());
            }
            if pool.is_empty() {
                return fail(search);
            }
            if n == 0 {
                return finish(search, if all_tested { "converged" } else { "evaluation limit" });
            }
            let wanted = (limit.saturating_sub(search.evals()) / (12 * (n + 1))).clamp(1, MAX_MOTORS);
            // Most by score, feasible first; the rest by raw objective, because a stronger motor that breaks a limit at the baseline
            // dimensions may keep it with others.
            pool.sort_by(cmp_candidate);
            let mut kept: Vec<Option<MotorRef>> = Vec::new();
            for c in &pool {
                if kept.len() < wanted.div_ceil(2) && !kept.contains(&c.motor) {
                    kept.push(c.motor.clone());
                }
            }
            pool.sort_by(|a, b| a.objective.total_cmp(&b.objective));
            for c in &pool {
                if kept.len() < wanted && !kept.contains(&c.motor) {
                    kept.push(c.motor.clone());
                }
            }
            pool.sort_by(cmp_candidate);
            kept
        }
    };

    // Each motor's share of what is left, and the sweep it opens with.
    let lambda = Cmaes::new(x0, SIGMA_FIRST, None, 0).lambda();
    let remaining = limit.saturating_sub(search.evals());
    let shares: Vec<usize> = (0..motors.len())
        .map(|i| if i + 1 == motors.len() { remaining - (motors.len() - 1) * (remaining / motors.len()) } else { remaining / motors.len() })
        .collect();
    let sweeps: Vec<usize> = shares.iter().map(|&share| ((SWEEP_SHARE * share as f64) as usize).max(4).min(share.saturating_sub(2 * lambda))).collect();
    let points: Vec<(Vec<f64>, Option<MotorRef>)> =
        motors.iter().zip(&sweeps).flat_map(|(motor, &count)| latin_hypercube(n, count).into_iter().map(move |u| (u, motor.clone()))).collect();
    let (flown, stop) = search.eval_chunks(&points, Stage::Sweep, limit);
    keep(&mut pool, flown);
    if let Some(stop) = stop {
        return finish(search, stop.reason());
    }
    if pool.is_empty() {
        return fail(search);
    }

    // CMA-ES from the best diverse designs of each motor.
    let mut instances: Vec<Instance> = Vec::new();
    for ((motor, share), sweep) in motors.iter().zip(&shares).zip(&sweeps) {
        let cma_share = share - sweep;
        let mut mine: Vec<&Candidate> = pool.iter().filter(|c| c.motor == *motor).collect();
        mine.sort_by(|a, b| cmp_candidate(a, b));
        let Some(&first) = mine.first() else { continue };
        let wanted = (cma_share / (30 * lambda)).clamp(1, MAX_SEEDS);
        let min_sep = SEED_SEPARATION * (n as f64).sqrt();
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
            instances.push(Instance { cma, motor: motor.clone(), cap, asked: 0, done: false });
        }
    }

    // Rounds: every live instance asks, all the points fly as one batch, and each tells its own scores.
    loop {
        let active: Vec<usize> = (0..instances.len()).filter(|&i| !instances[i].done).collect();
        if active.is_empty() {
            break;
        }
        let mut asked = Vec::with_capacity(active.len() * lambda);
        for &i in &active {
            let inst = &mut instances[i];
            asked.extend(inst.cma.ask().into_iter().map(|u| (u, inst.motor.clone())));
        }
        let (flown, stop) = search.eval_batch(&asked, Stage::Polish, limit);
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
