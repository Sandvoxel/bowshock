//! Error type of the facade.

use std::fmt;

/// Failure of an analysis: bad input, unsupported combination, grid problem or GPU failure.
#[derive(Debug)]
pub enum Error {
    /// An input value is out of range or inconsistent.
    InvalidInput(String),
    /// The request is valid but not supported.
    Unsupported(String),
    /// The grid could not be built or is too poor.
    Grid(String),
    /// The GPU backend failed.
    Gpu(String),
    /// A solver invariant failed (a bug); the message names it.
    Internal(String),
    /// The progress callback ended the run ([`Analysis::on_progress`](bowshock_cfd::Analysis::on_progress)).
    Cancelled,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidInput(m) | Error::Unsupported(m) | Error::Grid(m) | Error::Gpu(m) | Error::Internal(m) => f.write_str(m),
            Error::Cancelled => f.write_str("cancelled"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(feature = "gpu")]
impl From<crate::solver::gpu::GpuError> for Error {
    fn from(e: crate::solver::gpu::GpuError) -> Self {
        Error::Gpu(e.to_string())
    }
}

#[cfg(feature = "gpu")]
impl From<crate::solver::gpu::LumaError> for Error {
    fn from(e: crate::solver::gpu::LumaError) -> Self {
        Error::Gpu(e.to_string())
    }
}
