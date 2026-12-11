//! GPU solvers (feature `gpu`) in plain Luma array ops, 2-D axisymmetric ([`GpuSolver`]) and 3-D ([`GpuSolver3`]), Euler or Navier-Stokes with the SST model, mirroring the CPU solvers.
//! The same sources are included once per precision ([`f32s`], [`df32s`]); the implicit left-hand side is f32 in both.

mod device_memory;
mod handle;

pub use device_memory::device_bytes3;
pub use handle::{GpuSolver, GpuSolver3, Snapshot3, TractionFace3, VisProbe, WallFace3};
pub use luma::LumaError;

/// Errors of the GPU solver: a Luma failure or a configuration the GPU solver does not implement.
#[derive(Debug, Clone)]
pub enum GpuError {
    /// Failure reported by Luma (adapter, device, kernel build, buffer transfer).
    Luma(LumaError),
    /// The requested scheme / block / viscous combination is not implemented on the GPU.
    Unsupported(&'static str),
}

impl From<LumaError> for GpuError {
    fn from(e: LumaError) -> GpuError {
        GpuError::Luma(e)
    }
}

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GpuError::Luma(e) => write!(f, "{e}"),
            GpuError::Unsupported(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for GpuError {}

/// Result of the GPU solver operations.
pub type Result<T> = std::result::Result<T, GpuError>;

/// Precision of the state, the residual and the time step.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Precision {
    /// `Array<f32>` everywhere ([`f32s`]); the density residual stalls about 4-4.6 orders below its peak at f32 round-off.
    F32,
    /// Double-float (`Array<Df32>`, ~48 bit) state, residual and time step ([`df32s`]): converges like the f64 CPU solver.
    #[default]
    Extended,
}

/// How much of the order of evaluation is left to Luma's fusion engine (`LazySolver::staging`, see README).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Staging {
    /// No `cache()` anywhere: the whole step is one lazy expression and Luma's fusion decides where to cut.
    Fusion,
    /// The padded primitive record (state with its ghost layers) is evaluated once per residual evaluation.
    Lines,
    /// Additionally the face fluxes are evaluated: three kernels per Runge-Kutta stage (padded state, i fluxes, j fluxes),
    /// the stage update and the residual fuse into the padded-state kernel of the next stage.
    Fluxes,
    /// Additionally the reconstructed states and the shock weight are evaluated before the Riemann solvers.
    Split,
}

/// Single precision.
pub mod f32s {
    include!("precision_f32.rs");
    include!("sources.rs");
}

/// Double-float state, residual and time step.
pub mod df32s {
    include!("precision_df32.rs");
    include!("sources.rs");
}
