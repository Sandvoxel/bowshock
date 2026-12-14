//! `Mode::TradeOff`: NSGA-II over the goal's objective and one more metric, the motor an extra gene.

use bowshock_model::MotorRef;

use super::evaluate::Search;
use super::{fail, finish, latin_hypercube, same_motor_ref, Candidate, Event, ParetoAxis, Stage};
use crate::analyze::search::nsga::{Individual, Nsga};

const NSGA_SEED: u64 = 0x2B6A_5EED_B05C_0002;

/// A design as the genes the search moves: the unit-box dimensions, then (with a motor search) the position among the impulse-sorted motors.
fn decode(genes: &[f64], dims: usize, motors: &[MotorRef]) -> (Vec<f64>, Option<MotorRef>) {
    let motor = (!motors.is_empty()).then(|| motors[(genes[dims].clamp(0.0, 1.0) * (motors.len() - 1) as f64).round() as usize].clone());
    (genes[..dims].to_vec(), motor)
}

/// The individual a flown design makes: minimised goal objective against the axis metric, and how far it is past its limits.
fn individual(genes: Vec<f64>, axis: ParetoAxis, c: &Candidate) -> Individual {
    match c.metrics {
        Some(m) if c.objective.is_finite() => Individual { x: genes, f: [c.objective, axis.value(&m)], violation: c.violation },
        _ => Individual { x: genes, f: [f64::INFINITY; 2], violation: f64::INFINITY },
    }
}

/// Evolves a population from the baseline `x0` and a Latin Hypercube until the budget, a cancel, or two generations that fly nothing new.
pub(super) fn tradeoff(search: &Search<'_>, axis: ParetoAxis, x0: &[f64], base_motor: Option<MotorRef>) -> Event {
    let problem = search.problem;
    let limit = search.limit;
    let dims = x0.len();
    let motors: &[MotorRef] = problem.motor_search.as_ref().map_or(&[], |ms| &ms.choices);
    let genes = dims + usize::from(!motors.is_empty());
    let size = (limit / 8).clamp(12, 100).next_multiple_of(2);
    let mut population: Vec<Individual> = Vec::with_capacity(size);

    if problem.motor_search.is_none() || base_motor.is_some() {
        match search.eval(x0, base_motor.as_ref(), Stage::Baseline, limit) {
            Ok(c) => {
                // Only a baseline whose motor is among the choices is a point of the gene space.
                let at = match &base_motor {
                    None => Some(0.0),
                    Some(b) => motors.iter().position(|m| same_motor_ref(m, b)).map(|i| i as f64 / (motors.len() - 1).max(1) as f64),
                };
                if let Some(at) = at {
                    let mut g = x0.to_vec();
                    g.extend((!motors.is_empty()).then_some(at));
                    population.push(individual(g, axis, &c));
                }
            }
            Err(stop) => return finish(search, stop.reason()),
        }
    }
    let samples = latin_hypercube(genes, size - population.len());
    let points: Vec<_> = samples.iter().map(|g| decode(g, dims, motors)).collect();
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
        let points: Vec<_> = offspring.iter().map(|g| decode(g, dims, motors)).collect();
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
