//! 3-D body-fitted grids around a body with thick fins: the meridian grid of the 2-D case ([`crate::engine::axisymmetric::body_grid`]) revolved into `nk` azimuthal cells.
//! The domain ([`Domain3`]) is the half domain, a fin sector or the single-cell wedge of an axisymmetric flow; fins are solid layers in `k`.

mod build;
mod diagnostics;
mod fin_rows;
mod layers;
mod params;
mod plan;
#[cfg(test)]
mod tests;

pub use build::{body_grid3, wedge_of_meridian};
pub use diagnostics::{print_le_quality, print_quality};
pub use params::{Domain3, FinPhase, FinStack, Fins3, Grid3Params, TIP_CHORD_FLOOR, WEDGE_ANGLE};
