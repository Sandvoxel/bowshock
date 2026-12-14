//! `Mode::TradeOff`: NSGA-II over the goal's objective and one more metric, with optional motor and nose-shape genes.

use bowshock_model::{MotorRef, NoseShape, PartId};

use super::evaluate::{Point, Search};
use super::{fail, finish, latin_hypercube, same_motor_ref, Candidate, Event, ParetoAxis, Stage};
use crate::analyze::search::nsga::{Individual, Nsga};

const NSGA_SEED: u64 = 0x2B6A_5EED_B05C_0002;

/// Decodes genes into unit-box dimensions plus optional motor and nose cone shape choices.
fn decode(genes: &[f64], dims: usize, motors: &[MotorRef], nose: Option<(PartId, &[NoseShape])>) -> Point {
    let mut cursor = dims;
    let motor = if !motors.is_empty() {
        let g = genes[cursor].clamp(0.0, 1.0);
        cursor += 1;
        Some(motors[(g * (motors.len() - 1) as f64).round() as usize].clone())
    } else {
        None
    };
    let nose_shape = nose.map(|(part, shapes)| {
        let g = genes[cursor].clamp(0.0, 1.0);
        (part, shapes[(g * (shapes.len() - 1) as f64).round() as usize])
    });
    Point { u: genes[..dims].to_vec(), motor, nose_shape }
}

/// The individual a flown design makes: minimised goal objective against the axis metric, and how far it is past its limits.
fn individual(genes: Vec<f64>, axis: ParetoAxis, c: &Candidate) -> Individual {
    match c.metrics {
        Some(m) if c.objective.is_finite() => Individual { x: genes, f: [c.objective, axis.value(&m)], violation: c.violation },
        _ => Individual { x: genes, f: [f64::INFINITY; 2], violation: f64::INFINITY },
    }
}

/// Evolves a population from the baseline `x0` and a Latin Hypercube until the budget, a cancel, or two generations that fly nothing new.
pub(super) fn tradeoff(search: &Search<'_>, axis: ParetoAxis, x0: &[f64], base_motor: Option<MotorRef>, base_nose: Option<(PartId, NoseShape)>) -> Event {
    let problem = search.problem;
    let limit = search.limit;
    let dims = x0.len();
    let motors: &[MotorRef] = problem.motor_search.as_ref().map_or(&[], |ms| &ms.choices);
    let nose: Option<(PartId, &[NoseShape])> = problem.nose_shape.as_ref().map(|ns| (ns.part, ns.choices.as_slice()));
    let genes = dims + usize::from(!motors.is_empty()) + usize::from(nose.is_some());
    let size = (limit / 8).clamp(12, 100).next_multiple_of(2);
    let mut population: Vec<Individual> = Vec::with_capacity(size);

    if problem.motor_search.is_none() || base_motor.is_some() {
        let pt = Point { u: x0.to_vec(), motor: base_motor.clone(), nose_shape: base_nose };
        match search.eval(&pt, Stage::Baseline, limit) {
            Ok(c) => {
                // Only a baseline whose discrete choices are among the searched choices is a point of the gene space.
                let motor_at = match &base_motor {
                    None => Some(None),
                    Some(b) => motors.iter().position(|m| same_motor_ref(m, b)).map(|i| Some(i as f64 / (motors.len() - 1).max(1) as f64)),
                };
                let nose_at = match (base_nose, nose) {
                    (_, None) => Some(None),
                    (Some((_, bs)), Some((_, shapes))) => shapes.iter().position(|&s| s == bs).map(|i| Some(i as f64 / (shapes.len() - 1).max(1) as f64)),
                    (None, Some(_)) => None,
                };
                if let (Some(ma), Some(na)) = (motor_at, nose_at) {
                    let mut g = x0.to_vec();
                    g.extend(ma);
                    g.extend(na);
                    population.push(individual(g, axis, &c));
                }
            }
            Err(stop) => return finish(search, stop.reason()),
        }
    }
    let samples = latin_hypercube(genes, size - population.len());
    let points: Vec<_> = samples.iter().map(|g| decode(g, dims, motors, nose)).collect();
    let (flown, stop) = search.eval_chunks(&points, Stage::Sweep, limit);
    population.extend(samples.into_iter().zip(&flown).map(|(g, c)| individual(g, axis, c)));
    if let Some(stop) = stop {
        return finish(search, stop.reason());
    }
    if population.iter().all(|i| !i.f[0].is_finite()) {
        return fail(search);
    }

    let mut nsga = Nsga::new(genes, size, NSGA_SEED);
    nsga.set_population(population);
    let mut idle = 0;
    loop {
        let offspring = nsga.offspring();
        let points: Vec<_> = offspring.iter().map(|g| decode(g, dims, motors, nose)).collect();
        let before = search.evals();
        let (flown, stop) = search.eval_batch(&points, Stage::Evolve, limit);
        nsga.select(offspring.into_iter().zip(&flown).map(|(g, c)| individual(g, axis, c)).collect());
        if let Some(stop) = stop {
            return finish(search, stop.reason());
        }
        idle = if search.evals() == before { idle + 1 } else { 0 };
        if idle >= 2 {
            return finish(search, "converged");
        }
    }
}
