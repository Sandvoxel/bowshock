//! The axisymmetric case runners: case definition, CPU / GPU runs and the large-domain body grid.

pub mod body_grid;
pub mod case;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod run;
