//! The precision-independent handles of the GPU solvers.

mod axisymmetric;
mod three_d;

/// Iterations of one `iterate_until_all` submission inside [`GpuSolver::run`]: the host waits once per `RUN_SYNC` iterations.
const RUN_SYNC: usize = 50;

pub use axisymmetric::GpuSolver;
pub use three_d::{GpuSolver3, Snapshot3, TractionFace3, VisProbe, WallFace3};
