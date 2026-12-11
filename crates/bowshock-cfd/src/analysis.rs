//! Analysis of a body over flight conditions: one entry, [`Analysis::run`], takes Mach numbers at zero incidence (the viscous drag
//! solver) and Mach number and angle of attack pairs (the 3D solver, which gives the normal force and centre of pressure).

use crate::atmosphere::{FlightConditions, SUTHERLAND_S};
use crate::engine::axisymmetric::body_grid::BaseBody;
use crate::engine::meshing::{Jet, Wake};
use crate::engine::numerics::Numerics;
use crate::engine::three_d::case::Case3;
use crate::engine::three_d::field::Snapshots3;
use crate::error::Error;
use crate::field::FieldSink;
use crate::progress::ProgressSink;
use crate::solver::sst::{Turbulence, Viscous};
use crate::solver::three_d::gas::GAMMA;
use crate::spec::{BodySpec, FinOutline, FinSpec, MotorSpec};

mod builder;
mod cases;
mod engine_choice;
mod legacy_drag;
mod legacy_lift;
mod run;
mod three_d;
mod types;
mod validate;

pub use builder::AnalysisSpec;
pub use engine_choice::Engine;
#[doc(hidden)]
pub use three_d::{release_prefetch, take_facade_timings, warm_runs, FacadeTiming};
pub use types::{Backend, BackendUsed, Condition, Drag, FinDrag, Forces, PointDetail, Polar, PolarPoint, Quality, Resolution, Rollback, WallCp, Warning};

/// Lowest and highest Mach number of a zero-incidence condition.
const MACH_RANGE: (f64, f64) = (0.1, 3.0);
/// Mach range and largest angle of attack \[deg\] of a condition with an angle of attack.
const LIFT_MACH_RANGE: (f64, f64) = (0.3, 3.0);
const LIFT_ALPHA_MAX_DEG: f64 = 15.0;

/// Configuration of a sweep over Mach number for one body.
#[derive(Clone, Debug)]
pub struct Analysis {
    body: BaseBody,
    /// The dimensional body description of [`Analysis::new`] (`None` for [`Analysis::from_internal`]).
    body_spec: Option<BodySpec>,
    /// Nose diameter and reference diameter, in the same unit (metres, or internal units).
    d_nose: f64,
    d_ref: f64,
    /// Built from a dimensional [`BodySpec`] (`d_nose` in metres).
    dimensional: bool,
    /// Equivalent sand-grain roughness of the body surface \[m\].
    roughness_m: f64,
    resolution: Resolution,
    wake: Option<Wake>,
    flight: Option<FlightConditions>,
    fins: Option<FinSpec>,
    motor: Option<MotorSpec>,
    backend: Backend,
    numerics: Option<Numerics>,
    max_iterations: Option<usize>,
    drag_tolerance: Option<f64>,
    warm_start: bool,
    seed_axisymmetric: bool,
    wall_temperature_ratio: Option<f64>,
    estimate_uncertainty: bool,
    grid_mach: Option<f64>,
    case3_hook: Option<fn(&mut Case3)>,
    progress: Option<ProgressSink>,
    keep_fields: bool,
    field_sink: Option<FieldSink>,
    field3_sink: Option<Snapshots3>,
    engine: Engine,
    fin_outline: FinOutline,
}

/// Free stream of a viscous sweep.
struct Rans {
    re_c: f64,
    sutherland: f64,
    mach_max: f64,
    jet: Option<Jet>,
}

impl Analysis {
    /// Wake treatment in use: the one set with [`Analysis::wake`], else a base wake for a viscous analysis and a sting otherwise.
    fn wake_used(&self) -> Wake {
        self.wake.unwrap_or(if self.flight.is_some() { Wake::Base } else { Wake::Sting })
    }

    /// Length of a solver length unit (a nose diameter) in the unit of a [`Field`](crate::field::Field)'s coordinates: metres for a dimensional body.
    fn field_scale(&self) -> f64 {
        if self.dimensional {
            self.d_nose
        } else {
            1.0
        }
    }

    /// Ratio of the engine's nose-base area to the reference area: the one factor that takes the engine's coefficients to the facade's.
    fn area_ratio(&self) -> f64 {
        (self.d_nose / self.d_ref).powi(2)
    }

    /// Free-stream Reynolds number, Sutherland constant and highest Mach number of a viscous sweep; `None` for the Euler equations.
    fn rans(&self, machs: &[f64]) -> Result<Option<Rans>, Error> {
        let Some(flight) = self.flight else {
            return Ok(None);
        };
        if !self.dimensional {
            return Err(Error::InvalidInput("viscous analysis needs a dimensional BodySpec".into()));
        }
        let air = flight.atmosphere.state()?;
        let re_c = air.density * air.sound_speed * self.d_nose / air.viscosity;
        let sutherland = SUTHERLAND_S / air.temperature_k;
        // jet at the nozzle exit in solver units (rho = 1, c = 1, p = 1/gamma, T = 1 of the free stream)
        let jet = self.motor.map(|m| {
            let t = m.total_temperature_k / (1.0 + 0.2 * m.exit_mach * m.exit_mach) / air.temperature_k;
            let p = m.exit_pressure_pa / air.pressure_pa;
            let rho = p / t;
            let u = m.exit_mach * t.sqrt();
            let k = 1.5 * (0.01 * u).powi(2);
            let mu = Viscous { re_c, sutherland, turbulence: Turbulence::Sst, wall_i_start: 0, roughness: 0.0 }.mu(t);
            Jet { r_exit: 0.5 * m.exit_diameter / self.d_nose, state: [rho, u, 0.0, p / GAMMA], turb: [k, rho * k / (10.0 * mu)] }
        });
        let mach_max = self.grid_mach.unwrap_or_else(|| machs.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        Ok(Some(Rans { re_c, sutherland, mach_max, jet }))
    }

    /// A convex corner sharper than 2 degrees at the nose end or between two aft segments.
    fn has_sharp_corner(&self) -> bool {
        let limit = 2f64.to_radians();
        let segs = &self.body.segments;
        let Some(first) = segs.first() else { return false };
        let before = self.body.slope(self.body.body.nose_length() * (1.0 - 1e-9));
        before.atan() - first.slope.atan() > limit || segs.windows(2).any(|w| w[0].slope.atan() - w[1].slope.atan() > limit)
    }
}
