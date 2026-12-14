//! Rocket-agnostic derivative-free search: CMA-ES for one objective, NSGA-II for two.
//! Everything works on the unit box `[0, 1]^n`, minimises, and is deterministic from a `u64` seed.

pub(crate) mod cmaes;
pub(crate) mod nsga;
pub(crate) mod rng;
