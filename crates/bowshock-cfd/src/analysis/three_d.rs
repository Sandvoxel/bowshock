//! The [`Engine::Solver3`] route of [`Analysis::run`]: every condition on the 3D solver and the base-wake grid (wedge at zero incidence, sector with fins, half domain at an angle of attack).
//! Coefficients are rescaled from the engine's nose-base area to the reference area in one place ([`Analysis::area_ratio`]).

#[cfg(doc)]
use super::{Analysis, Engine};

mod case;
#[cfg(feature = "gpu")]
mod gpu;
mod plausible;
mod point;
mod prefetch;
mod probes;
mod runner;
mod start;
mod sweep;
#[cfg(test)]
mod tests;
mod timing;

pub use prefetch::release_prefetch;
pub use start::warm_runs;
pub use timing::{take_facade_timings, FacadeTiming};

/// The solved domain of a condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Wedge,
    Sector,
    Half,
}
