//! The axisymmetric compressible Euler / RANS (Menter SST k-omega) finite-volume solver: CPU kernels ([`gas`], [`flux`], [`grid`], [`bc`], [`solver`],
//! [`implicit`], [`multigrid`], [`viscous`], [`turbulence`]) and, with feature `gpu`, the same solver in Luma array ops (`bowshock_cfd::solver::gpu`).

#![allow(missing_docs)]

pub mod axisymmetric;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod implicit_params;
pub mod limiter;
pub mod sst;
pub mod three_d;
pub mod timing;
