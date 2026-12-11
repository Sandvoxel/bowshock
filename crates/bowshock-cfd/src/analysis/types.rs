//! The result and setting types of an [`Analysis`](super::Analysis): backends, resolution, drag, quality, warnings and the polar.

use crate::engine::result::StopReason;
use crate::field::three_d::Field3;
use crate::field::Field;
use crate::uncertainty::Band;

#[cfg(doc)]
use super::Analysis;

/// Where a sweep runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Backend {
    /// The GPU when one is available, otherwise the CPU (reported in [`Polar::fallback`]). Luma's CPU backend counts as no GPU.
    Auto,
    /// The CPU solver.
    Cpu,
    /// The GPU solver; an error if none is available.
    Gpu,
}

/// Backend that produced a [`Polar`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum BackendUsed {
    /// The CPU solver.
    Cpu,
    /// The GPU solver.
    Gpu,
}

/// Grid resolution (grid level 0, 1, 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Resolution {
    /// Grid level 0 with wall functions on the body and the fins and about a quarter of the cells (`Tier::Draft`): the 3D engine's quick option at zero incidence
    /// with the viscous terms (below Mach 0.8 its safe variant, `Case3::draft_subsonic`); everywhere else (Euler, the angles, the legacy engine) it is [`Resolution::Coarse`].
    Draft,
    /// Grid level 0.
    Coarse,
    /// Grid level 1.
    Medium,
    /// Grid level 2.
    Fine,
}

impl Resolution {
    pub(super) fn level(self) -> u32 {
        match self {
            Resolution::Draft | Resolution::Coarse => 0,
            Resolution::Medium => 1,
            Resolution::Fine => 2,
        }
    }
}

/// Drag of the fin set, both parts on the reference area. Fin-body interference drag is neglected.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FinDrag {
    /// Skin friction of the fins.
    pub friction: f64,
    /// Pressure drag of the fins: leading and trailing edges, plus Ackeret wave drag of the sharp (double-wedge, hexagonal, biconvex) and custom sections.
    pub pressure: f64,
}

/// Drag coefficients referenced to the reference area (by default the largest cross-section).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Drag {
    /// Pressure drag of the nose and the aft body.
    pub forebody_pressure: f64,
    /// Skin friction, if it was computed.
    pub friction: Option<f64>,
    /// Base drag: from a correlation when `base_modelled`, otherwise from the solver. With a motor it is the base drag of the annulus
    /// around the nozzle exit only; the jet's thrust is not a drag term. NaN at an angle of attack.
    #[cfg_attr(feature = "serde", serde(deserialize_with = "nan_or_f64"))]
    pub base: f64,
    /// `base` comes from a correlation (the inviscid wake gives no physical base pressure).
    pub base_modelled: bool,
    /// Fin drag; `Some` when fins were given.
    pub fins: Option<FinDrag>,
    /// Total drag: forebody pressure + friction + base + fins (non-finite only for a [`Quality::Failed`] point and at an angle of attack).
    #[cfg_attr(feature = "serde", serde(deserialize_with = "nan_or_f64"))]
    pub total: f64,
}

/// Overall trust in a point, derived from how its run stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Quality {
    /// The residual dropped by the requested number of orders.
    Converged,
    /// The residual did not drop enough, but the monitored quantity is stationary.
    Stationary,
    /// The iteration cap was reached without a stop criterion.
    Stalled,
    /// Non-finite or non-physical state (including a pressure at the outer boundaries more than 100 % off the free stream), or
    /// non-finite drag.
    Failed,
}

/// A condition under which a point is less reliable than its [`Quality`] suggests.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Warning {
    /// Transonic Mach number and a convex profile corner sharper than 2 degrees (shock position and drag are sensitive).
    SharpCornerTransonic,
    /// The base pressure still oscillates by `cp_base_range` over the monitor window although the residual did not drop.
    UnsteadyWake {
        /// Range of the area-mean base Cp over the monitor window.
        cp_base_range: f64,
    },
    /// The pressure at the outer boundaries deviates from the free stream by `dp` (relative): the domain may be too small.
    FarFieldDisturbed {
        /// Relative pressure deviation.
        dp: f64,
    },
    /// The first cell at the wall is too thick for a wall-resolved boundary layer: `y+` of the first cell reaches `y_plus_max`.
    WallResolution {
        /// Largest `y+` of the first wall cell.
        y_plus_max: f64,
    },
    /// The total drag oscillated by `cd_range` (on the reference area) over the last two averaging windows, a bounded limit cycle
    /// with a stationary mean; the point is reported at the crossing of that mean.
    OscillatingDrag {
        /// Max - min of the total drag over the averaging windows.
        cd_range: f64,
    },
    /// The run went unstable and the solver's CFL controller took it back to an earlier state at a lower CFL limit (`rollbacks` times, from `cfl_from` to `cfl_to`
    /// in the end): the point converged, but on a second attempt at different numerics (see [`PointDetail::rollbacks`]).
    RestartedAtLowerCfl {
        /// How many times the run was taken back.
        rollbacks: usize,
        /// The CFL limit the run started with.
        cfl_from: f64,
        /// The CFL limit of the run that gave the result.
        cfl_to: f64,
    },
}

/// One answer of the solver's CFL controller to an unstable stretch of a run: the run went back to an earlier state (of iteration `restored_to`) with the CFL limit lowered.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rollback {
    /// Iteration at which the instability showed.
    pub iteration: usize,
    /// Iteration of the state the run went back to.
    pub restored_to: usize,
    /// The CFL limit before the answer.
    pub cfl_before: f64,
    /// The CFL limit after the answer.
    pub cfl_after: f64,
}

/// One flight condition of a run: a Mach number and an angle of attack.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Condition {
    /// Mach number.
    pub mach: f64,
    /// Angle of attack \[deg\]; 0 for the zero-lift drag.
    pub alpha_deg: f64,
}

impl Condition {
    /// The condition at Mach number `mach` and angle of attack `alpha_deg` (degrees).
    pub const fn new(mach: f64, alpha_deg: f64) -> Condition {
        Condition { mach, alpha_deg }
    }
}

impl From<f64> for Condition {
    /// A Mach number at zero incidence.
    fn from(mach: f64) -> Condition {
        Condition { mach, alpha_deg: 0.0 }
    }
}

/// Force coefficients of a point at an angle of attack, on the reference area; lengths in metres. Pressure forces only: the 3D solver
/// integrates the Euler equations.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Forces {
    /// Normal force coefficient, positive for positive incidence.
    pub cn: f64,
    /// Pitching-moment coefficient about the nose tip, `-cn x_cp / d_ref` (a normal force behind the tip pitches the nose down, so a
    /// positive CN gives a negative moment), on the reference area and the reference diameter; 0 when `x_cp` is NaN.
    pub cm: f64,
    /// Centre of pressure of the normal force, metres from the nose tip (NaN when the normal force vanishes).
    #[cfg_attr(feature = "serde", serde(deserialize_with = "nan_or_f64"))]
    pub x_cp: f64,
    /// Axial force coefficient of the surface pressure (no friction, no base), positive downstream.
    pub ca: f64,
}

/// One condition of a run ([`Analysis::run`]); `forces` is `Some` at an angle of attack, where `drag` holds the pressure axial force by surface
/// (legacy engine: `base`, `total`, `cd_nose`, `cp_base` and `y_plus_max` are NaN, `friction` and `fins` are `None`, no warnings, no uncertainty).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PolarPoint {
    /// Mach number of the point.
    pub mach: f64,
    /// Angle of attack \[deg\].
    pub alpha_deg: f64,
    /// Drag coefficients.
    pub drag: Drag,
    /// Normal force, moment, centre of pressure and axial pressure force: `Some` at an angle of attack.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub forces: Option<Forces>,
    /// Solver summary of the point.
    pub detail: PointDetail,
    /// Trust in the point.
    pub quality: Quality,
    /// Conditions that make the point less reliable.
    pub warnings: Vec<Warning>,
    /// Absolute difference of the total drag to the run at the neighbouring grid level, if [`Analysis::estimate_uncertainty`] was on and
    /// neither point failed.
    pub cd_uncertainty: Option<f64>,
    /// The 3D engine's band of the total drag from the measured terms of [`bowshock_cfd::uncertainty`], one-sided each way; `None` for the legacy engine and for
    /// a point without a finite drag. [`PolarPoint::cd_uncertainty`] is its larger half.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub cd_band: Option<Band>,
    /// The 3D engine's band of the centre of pressure [`Forces::x_cp`], in metres from the nose tip: `low` is how far forward the true one may be, `high` how far aft.
    /// `None` for the legacy engine and for a point without a centre of pressure.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub x_cp_band: Option<Band>,
    /// The final flow field of a zero-incidence point, on the grid its drag was computed on; `Some` only with [`Analysis::keep_fields`].
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub field: Option<Field>,
    /// The final flow field of a point at an angle of attack (lengths in metres); `Some` only with [`Analysis::keep_fields`].
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub field3: Option<Field3>,
}

/// Reads an `f64` that a format without NaN (JSON) wrote as `null` back as NaN.
#[cfg(feature = "serde")]
fn nan_or_f64<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    use serde::Deserialize;
    Ok(Option::<f64>::deserialize(d)?.unwrap_or(f64::NAN))
}

/// Solver summary of one point; lengths in metres (internal units for `from_internal`), coefficients referenced to the reference area.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PointDetail {
    /// Iterations run.
    pub iterations: usize,
    /// Orders of magnitude the residual dropped from its peak to the last iteration.
    pub residual_drop_orders: f64,
    /// Why the iteration stopped.
    pub stop_reason: StopReason,
    /// Pressure drag of the nose; NaN at an angle of attack.
    #[cfg_attr(feature = "serde", serde(deserialize_with = "nan_or_f64"))]
    pub cd_nose: f64,
    /// Pressure drag of each aft section, one per [`AftSpec`](bowshock_cfd::AftSpec).
    pub cd_aft: Vec<f64>,
    /// Skin-friction drag; 0 for the Euler equations.
    pub cd_friction: f64,
    /// Base drag computed by the solver; NaN without a base wake.
    #[cfg_attr(feature = "serde", serde(deserialize_with = "nan_or_f64"))]
    pub cd_base_solver: f64,
    /// Area-mean base pressure coefficient (over the annulus around the nozzle exit with a motor); NaN without a base wake.
    #[cfg_attr(feature = "serde", serde(deserialize_with = "nan_or_f64"))]
    pub cp_base: f64,
    /// Body-surface faces in axial order (no sting extension).
    pub wall: Vec<WallCp>,
    /// Largest `y+` of the first wall cell; NaN for the Euler equations.
    #[cfg_attr(feature = "serde", serde(deserialize_with = "nan_or_f64"))]
    pub y_plus_max: f64,
    /// Largest relative pressure deviation from the free stream at the outer boundaries.
    pub farfield_dp: f64,
    /// The implicit CFL limit of the run that gave the point (the 3D engine; `None` for the legacy one).
    #[cfg_attr(feature = "serde", serde(default))]
    pub cfl_limit: Option<f64>,
    /// The answers of the CFL controller in order (empty: the run went through at its first CFL limit).
    #[cfg_attr(feature = "serde", serde(default))]
    pub rollbacks: Vec<Rollback>,
}

impl PointDetail {
    /// How many attempts the point took: the run, and one more for every rollback.
    pub fn attempts(&self) -> usize {
        1 + self.rollbacks.len()
    }
}

/// Pressure coefficient at one body-surface face.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WallCp {
    /// Axial position of the face centre.
    pub x: f64,
    /// Radius of the face centre.
    pub r: f64,
    /// Pressure coefficient.
    pub cp: f64,
}

/// Result of [`Analysis::run`], in the order of the requested conditions.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Polar {
    /// One point per requested condition.
    pub points: Vec<PolarPoint>,
    /// Backend that ran the sweep.
    pub backend: BackendUsed,
    /// Why the GPU was not used under [`Backend::Auto`].
    pub fallback: Option<String>,
    /// The analysis had a motor: the base flow contains the jet.
    pub motor_on: bool,
}

impl Quality {
    /// The quality a run's stop reason alone gives; the guards on the state come first.
    pub(super) fn of_stop(stop: StopReason) -> Quality {
        match stop {
            StopReason::ResidualDrop => Quality::Converged,
            StopReason::CdStationary | StopReason::MeanStationary | StopReason::Settled | StopReason::BasePressureStationary | StopReason::ResidualPlateau => {
                Quality::Stationary
            }
            StopReason::MaxIterations => Quality::Stalled,
            StopReason::NonFinite | StopReason::GaveUp | StopReason::Cancelled => Quality::Failed,
        }
    }
}
