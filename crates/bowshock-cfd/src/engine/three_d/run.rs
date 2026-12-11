//! CPU runner of a `Case3`: iterates the `Solver3` to a converged or stationary monitor and integrates the wall pressure (plus shear) into force coefficients on `S_ref = pi/4`.
//! Lengths are in nose diameters; the solved domain spans `theta_span` of the azimuth, so forces are scaled by `2 pi / theta_span`; wall faces are classified by [`Wall`].

mod cfl;
mod drift;
mod forces;
mod result;
mod runner;
mod stop;
#[cfg(test)]
mod tests;
mod walls;

pub use cfl::{collapsed, CflControl, CflEvent, CFL_BACKOFF, COLLAPSE_FLOOR, GIVEUP_ROLLBACKS, ROLLBACK_RESIDUAL};
pub use forces::{
    breakdown_of, breakdown_on, drag_parts, drag_parts_from, drag_parts_on, forces_on, lift_forces, lift_forces_upto, DragParts, FrictionParts, LiftBreakdown,
    LiftForces, PartForces, Wall, WallForces,
};
pub use result::{PointResult3, WindowMean};
pub use runner::{run3_cold, run3_on};
pub use stop::{StopRule3, MEAN_EVERY, MONITOR_LIMIT, SAMPLE_EVERY};
pub use walls::{base_cp, wall_forces, wall_samples, wall_shear, y_plus_at, y_plus_max, y_plus_max_of, WallSample};

pub(crate) use forces::{breakdown_from, coefficients, forces_from, wall_class, zero_incidence};
pub(crate) use walls::{wall_classes, wall_faces, wall_pressure, WallFaceRef};
