//! `bowshock-cfd`: rocket drag and stability from CFD (axisymmetric and 3D Euler / k-omega SST RANS on the GPU via Luma or the CPU), plus empirical fin drag and a motor-on base flow.
//! Describe a [`BodySpec`], optionally add [`FinSpec`] fins and a [`MotorSpec`] motor, give [`FlightConditions`] and run an [`Analysis`] to get a [`Polar`]; `examples/quick_start.rs` shows a run.

#![warn(missing_docs)]

pub mod analysis;
pub mod atmosphere;
#[cfg(feature = "validation")]
pub mod cases;
mod device;
#[doc(hidden)]
pub mod engine;
pub mod error;
pub mod field;
mod fins;
#[cfg(all(feature = "validation", feature = "gpu"))]
pub mod gpu_cases;
pub mod progress;
#[cfg(feature = "remote")]
pub mod remote;
pub mod solver;
pub mod spec;
pub mod uncertainty;

#[cfg(feature = "gpu")]
#[doc(hidden)]
pub use crate::solver::gpu::Precision;
#[doc(hidden)]
pub use analysis::{release_prefetch, take_facade_timings, warm_runs, Engine, FacadeTiming};
pub use analysis::{
    Analysis, AnalysisSpec, Backend, BackendUsed, Condition, Drag, FinDrag, Forces, PointDetail, Polar, PolarPoint, Quality, Resolution, Rollback, WallCp,
    Warning,
};
pub use atmosphere::{AirState, Atmosphere, FlightConditions};
pub use device::gpu_name;
pub use engine::meshing::Wake;
pub use engine::result::StopReason;
pub use error::Error;
pub use field::three_d::{Field3, Part, Symmetry, Tile, WallFace};
pub use field::Field;
pub use progress::{Progress, ProgressSink};
#[doc(hidden)]
pub use spec::FinOutline;
pub use spec::{AftSpec, BodySpec, FinProfile, FinSpec, MotorSpec, NoseShape, NoseSpec, SharpShape};
pub use uncertainty::Band;

/// Compiles and runs the code blocks of the library chapters of the guide (`guide/src/library/*.md`) as doctests.
#[cfg(doctest)]
mod guide {
    #[doc = include_str!("../../../guide/src/library/index.md")]
    pub mod introduction {}
    #[doc = include_str!("../../../guide/src/library/getting-started.md")]
    pub mod getting_started {}
    #[doc = include_str!("../../../guide/src/library/body.md")]
    pub mod body {}
    #[doc = include_str!("../../../guide/src/library/fins.md")]
    pub mod fins {}
    #[doc = include_str!("../../../guide/src/library/flight.md")]
    pub mod flight {}
    #[doc = include_str!("../../../guide/src/library/sweeps.md")]
    pub mod sweeps {}
    #[doc = include_str!("../../../guide/src/library/motor.md")]
    pub mod motor {}
    #[doc = include_str!("../../../guide/src/library/results.md")]
    pub mod results {}
    #[doc = include_str!("../../../guide/src/library/validation.md")]
    pub mod validation {}
    #[doc = include_str!("../../../guide/src/library/performance.md")]
    pub mod performance {}
    #[doc = include_str!("../../../guide/src/library/faq.md")]
    pub mod faq {}
}
