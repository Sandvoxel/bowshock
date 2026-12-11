//! The serialisable [`AnalysisSpec`] and the builder methods of [`Analysis`].

use super::{Analysis, Backend, Engine, Resolution};
use crate::atmosphere::FlightConditions;
use crate::engine::axisymmetric::body_grid::BaseBody;
use crate::engine::meshing::Wake;
use crate::engine::numerics::Numerics;
use crate::engine::three_d::case::Case3;
use crate::engine::three_d::field::Snapshots3;
use crate::error::Error;
use crate::field::three_d::Field3;
use crate::field::{Field, FieldSink};
use crate::progress::{Progress, ProgressSink};
use crate::spec::{BodySpec, FinOutline, FinSpec, MotorSpec};
use std::ops::ControlFlow;

#[cfg(doc)]
use super::{Drag, PolarPoint};

#[cfg(feature = "serde")]
fn seed_default() -> bool {
    true
}

/// The serialisable configuration of an [`Analysis`] ([`Analysis::spec`], [`Analysis::from_spec`]): the dimensional body and every
/// builder setting except the progress callback. It is what a remote worker needs to rebuild the analysis.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AnalysisSpec {
    /// The body of [`Analysis::new`].
    pub body: BodySpec,
    /// Reference diameter \[m\] of the coefficients ([`Analysis::reference_diameter`]).
    pub reference_diameter: f64,
    /// Equivalent sand-grain roughness \[m\] ([`Analysis::roughness`]).
    pub roughness_m: f64,
    /// Grid resolution ([`Analysis::resolution`]).
    pub resolution: Resolution,
    /// Wake treatment, `None` for the default ([`Analysis::wake`]).
    pub wake: Option<Wake>,
    /// Flight conditions of a viscous analysis ([`Analysis::viscous`]).
    pub flight: Option<FlightConditions>,
    /// Fins ([`Analysis::fins`]).
    pub fins: Option<FinSpec>,
    /// Motor ([`Analysis::motor`]).
    pub motor: Option<MotorSpec>,
    /// Backend ([`Analysis::backend`]).
    pub backend: Backend,
    /// Iteration cap ([`Analysis::max_iterations`]).
    pub max_iterations: Option<usize>,
    /// Relative drag tolerance ([`Analysis::drag_tolerance`]).
    pub drag_tolerance: Option<f64>,
    /// Warm starts ([`Analysis::warm_start`]).
    pub warm_start: bool,
    /// Axisymmetric seeding of the finned sectors ([`Analysis::seed_axisymmetric`]); on when absent.
    #[doc(hidden)]
    #[cfg_attr(feature = "serde", serde(default = "seed_default"))]
    pub seed_axisymmetric: bool,
    /// Isothermal wall temperature over the free-stream static temperature ([`Analysis::wall_temperature_ratio`]); `None` (adiabatic walls) when absent.
    #[doc(hidden)]
    #[cfg_attr(feature = "serde", serde(default))]
    pub wall_temperature_ratio: Option<f64>,
    /// Grid-level uncertainty estimate ([`Analysis::estimate_uncertainty`]).
    pub estimate_uncertainty: bool,
    /// Keep the final flow field of every point ([`Analysis::keep_fields`]).
    #[cfg_attr(feature = "serde", serde(default))]
    pub keep_fields: bool,
    /// Mach number a viscous grid is sized for ([`Analysis::grid_mach`]), `None` for the highest Mach number of each run.
    #[cfg_attr(feature = "serde", serde(default))]
    pub grid_mach: Option<f64>,
    /// The outline of the fins ([`Analysis::fin_outline`]); the trapezoid when absent.
    #[doc(hidden)]
    #[cfg_attr(feature = "serde", serde(default))]
    pub fin_outline: FinOutline,
    /// The engine ([`Analysis::engine`]); [`Engine::DEFAULT`] when absent.
    #[doc(hidden)]
    #[cfg_attr(feature = "serde", serde(default))]
    pub engine: Engine,
}

impl Analysis {
    /// Analysis of a body in internal units (nose diameter 1, so drag coefficients refer to the nose base area). Defaults:
    /// medium resolution, sting wake, automatic backend, numerics chosen per Mach number, no warm starts, no uncertainty estimate.
    #[doc(hidden)]
    pub fn from_internal(body: BaseBody) -> Analysis {
        Analysis {
            body,
            body_spec: None,
            d_nose: 1.0,
            d_ref: 1.0,
            dimensional: false,
            roughness_m: 0.0,
            resolution: Resolution::Medium,
            wake: None,
            flight: None,
            fins: None,
            motor: None,
            backend: Backend::Auto,
            numerics: None,
            max_iterations: None,
            drag_tolerance: None,
            warm_start: false,
            seed_axisymmetric: true,
            wall_temperature_ratio: None,
            estimate_uncertainty: false,
            grid_mach: None,
            case3_hook: None,
            progress: None,
            keep_fields: false,
            field_sink: None,
            field3_sink: None,
            engine: Engine::Legacy,
            fin_outline: FinOutline::Trapezoid,
        }
    }

    /// Analysis of a dimensional body (defaults as [`Analysis::from_internal`], but the engine is [`Engine::from_env`]); drag coefficients refer to the largest
    /// cross-section of the body unless [`Analysis::reference_diameter`] says otherwise.
    pub fn new(spec: &BodySpec) -> Result<Analysis, Error> {
        let (body, scale) = spec.to_internal()?;
        let mut a = Analysis::from_internal(body);
        a.engine = Engine::from_env();
        a.d_nose = scale.d_nose;
        a.d_ref = spec.reference_diameter();
        a.dimensional = true;
        a.body_spec = Some(spec.clone());
        Ok(a)
    }

    /// [`Analysis::new`] on the legacy engine, whatever `BOWSHOCK_ENGINE` and the GPU say: what tests and tools that need the legacy engine ask for.
    #[doc(hidden)]
    pub fn legacy(spec: &BodySpec) -> Result<Analysis, Error> {
        Analysis::new(spec).map(|a| a.engine(Engine::Legacy))
    }

    /// The serialisable description of this analysis, everything but the progress callback; [`Analysis::from_spec`] rebuilds an equivalent one.
    /// Fails for an analysis from [`Analysis::from_internal`] and for one with fixed numerics or a 3D case hook (no serialisable form).
    pub fn spec(&self) -> Result<AnalysisSpec, Error> {
        let Some(body) = &self.body_spec else {
            return Err(Error::Unsupported("only an analysis built from a dimensional BodySpec has a spec".into()));
        };
        if self.numerics.is_some() || self.case3_hook.is_some() {
            return Err(Error::Unsupported("an analysis with fixed numerics or a 3D case hook has no spec".into()));
        }
        Ok(AnalysisSpec {
            body: body.clone(),
            reference_diameter: self.d_ref,
            roughness_m: self.roughness_m,
            resolution: self.resolution,
            wake: self.wake,
            flight: self.flight,
            fins: self.fins.clone(),
            motor: self.motor,
            backend: self.backend,
            max_iterations: self.max_iterations,
            drag_tolerance: self.drag_tolerance,
            warm_start: self.warm_start,
            seed_axisymmetric: self.seed_axisymmetric,
            wall_temperature_ratio: self.wall_temperature_ratio,
            estimate_uncertainty: self.estimate_uncertainty,
            keep_fields: self.keep_fields,
            grid_mach: self.grid_mach,
            engine: self.engine,
            fin_outline: self.fin_outline.clone(),
        })
    }

    /// An analysis from its description (without a progress callback: add one with [`Analysis::on_progress`]).
    pub fn from_spec(spec: &AnalysisSpec) -> Result<Analysis, Error> {
        let mut a = Analysis::new(&spec.body)?;
        a.d_ref = spec.reference_diameter;
        a.roughness_m = spec.roughness_m;
        a.resolution = spec.resolution;
        a.wake = spec.wake;
        a.flight = spec.flight;
        a.fins = spec.fins.clone();
        a.motor = spec.motor;
        a.backend = spec.backend;
        a.max_iterations = spec.max_iterations;
        a.drag_tolerance = spec.drag_tolerance;
        a.warm_start = spec.warm_start;
        a.seed_axisymmetric = spec.seed_axisymmetric;
        a.wall_temperature_ratio = spec.wall_temperature_ratio;
        a.estimate_uncertainty = spec.estimate_uncertainty;
        a.keep_fields = spec.keep_fields;
        a.grid_mach = spec.grid_mach;
        a.engine = spec.engine;
        a.fin_outline = spec.fin_outline.clone();
        Ok(a)
    }

    /// The outline of the fins of [`Analysis::fins`] when it is not the trapezoid of their four numbers (which are then those of the equivalent trapezoid): the 3D
    /// engine follows it, the legacy engine ignores it. Hidden with the engine.
    #[doc(hidden)]
    pub fn fin_outline(mut self, outline: FinOutline) -> Self {
        self.fin_outline = outline;
        self
    }

    /// The engine that solves the conditions (default [`Engine::DEFAULT`], or the one `BOWSHOCK_ENGINE` names). Hidden: tests and the app's switch use it.
    #[doc(hidden)]
    pub fn engine(mut self, engine: Engine) -> Self {
        self.engine = engine;
        self
    }

    /// Reference diameter \[m\] of the drag coefficients (internal units for [`Analysis::from_internal`]).
    pub fn reference_diameter(mut self, d_m: f64) -> Self {
        self.d_ref = d_m;
        self
    }

    /// Grid resolution (default [`Resolution::Medium`]).
    pub fn resolution(mut self, r: Resolution) -> Self {
        self.resolution = r;
        self
    }

    /// Mach number a viscous analysis sizes its grid for instead of the highest of each [`Analysis::run`]: runs with the same `grid_mach` share one grid shape (and its
    /// compiled GPU kernels). Mach numbers above it get a first cell taller than `y+ = 1`. No effect on the Euler equations; must lie in `[0.1, 3.0]`.
    pub fn grid_mach(mut self, mach: f64) -> Self {
        self.grid_mach = Some(mach);
        self
    }

    /// Wake treatment (default: sting for the Euler equations, base wake for a viscous analysis).
    pub fn wake(mut self, w: Wake) -> Self {
        self.wake = Some(w);
        self
    }

    /// Solve the RANS equations (k-omega SST, wall-resolved grid) at the free stream `flight` instead of the Euler equations: [`Drag::friction`] is reported and,
    /// with a base wake, the base drag comes from the solution. Needs an analysis built with [`Analysis::new`].
    pub fn viscous(mut self, flight: FlightConditions) -> Self {
        self.flight = Some(flight);
        self
    }

    /// Backend to run on (default [`Backend::Auto`]).
    pub fn backend(mut self, b: Backend) -> Self {
        self.backend = b;
        self
    }

    /// Fixed numerics for every Mach number instead of [`Numerics::auto`].
    #[doc(hidden)]
    pub fn numerics(mut self, n: Numerics) -> Self {
        self.numerics = Some(n);
        self
    }

    /// Edits every 3D case after it is built (tests shrink the grid with it). The type of the hook is the engine's own case: it changes
    /// with the engine.
    #[doc(hidden)]
    pub fn case3_hook(mut self, hook: fn(&mut Case3)) -> Self {
        self.case3_hook = Some(hook);
        self
    }

    /// Caps `max_iter` of whichever numerics is used (the 3D iteration cap of a condition with an angle of attack too).
    pub fn max_iterations(mut self, cap: usize) -> Self {
        self.max_iterations = Some(cap);
        self
    }

    /// Calls `f` about every [`SAMPLE_INTERVAL`](bowshock_cfd::progress::SAMPLE_INTERVAL) iterations on the solving thread (see [`bowshock_cfd::progress`]); returning
    /// [`ControlFlow::Break`] ends the analysis with [`Error::Cancelled`]. Reporting changes no result; the monitor is reported as a coefficient on the reference area.
    pub fn on_progress(mut self, f: impl Fn(&Progress) -> ControlFlow<()> + Send + Sync + 'static) -> Self {
        self.progress = Some(ProgressSink::new(f));
        self
    }

    /// Keep the final flow field of every point in [`PolarPoint::field`] (zero incidence) or [`PolarPoint::field3`] (angle of attack); default off (see [`bowshock_cfd::field`]).
    /// It is the state the reported coefficients were integrated from, on the grid of the requested resolution.
    pub fn keep_fields(mut self, on: bool) -> Self {
        self.keep_fields = on;
        self
    }

    /// Calls `f` with a snapshot of the running field every `every` iterations (rounded up to a multiple of [`SAMPLE_INTERVAL`](bowshock_cfd::progress::SAMPLE_INTERVAL);
    /// [`SNAPSHOT_INTERVAL`](bowshock_cfd::field::SNAPSHOT_INTERVAL) suits a live picture) on the solving thread. Conditions at an angle of attack take [`Analysis::on_field3`] instead.
    pub fn on_field(mut self, every: usize, f: impl Fn(Field) + Send + Sync + 'static) -> Self {
        self.field_sink = Some(FieldSink::new(every, f));
        self
    }

    /// Calls `f` with a [`Field3`] snapshot (lengths in metres) of every 3D run in flight, every `every` iterations (rounded up to a multiple of
    /// [`SAMPLE_INTERVAL`](bowshock_cfd::progress::SAMPLE_INTERVAL)); the final state is not a snapshot: [`Analysis::keep_fields`] keeps it.
    pub fn on_field3(mut self, every: usize, f: impl Fn(Field3) + Send + Sync + 'static) -> Self {
        self.field3_sink = Some(Snapshots3::new(every, self.field_scale(), f));
        self
    }

    /// Stops each point once its total drag varies by less than `rel` (relative to its mean) over the last 500 iterations, instead of the default rule; needs
    /// [`Analysis::viscous`], `rel` in `(0, 0.1]`. On the app's example rocket (coarse grid) `0.002` lands within 0.4 % of a 12 000-iteration solution.
    pub fn drag_tolerance(mut self, rel: f64) -> Self {
        self.drag_tolerance = Some(rel);
        self
    }

    /// Start each Mach number from the converged field of a neighbouring one (default off); a warm point that ends `Failed` or `Stalled` is re-run cold. The legacy engine
    /// uses the previous point of the ascending sweep; [`Engine::Solver3`] follows `engine::three_d::warm::warm_plan` and rescales the neighbour's field to the new free stream.
    pub fn warm_start(mut self, on: bool) -> Self {
        self.warm_start = on;
        self
    }

    /// Seed every cold run of a finned sector ([`Engine::Solver3`], zero incidence) with the axisymmetric wedge solution of the same body, Mach number and wall tier (default on);
    /// a seeded point that ends `Failed` or `Stalled` is re-run from the free stream. The half domain at incidence and finless bodies are not seeded.
    pub fn seed_axisymmetric(mut self, on: bool) -> Self {
        self.seed_axisymmetric = on;
        self
    }

    /// Isothermal no-slip walls at `T_w = ratio T_inf` in the 3D engine ([`Engine::Solver3`], viscous terms only); `None` (default): adiabatic walls. A cold wall raises the
    /// friction drag (van Driest factor). Needs [`Analysis::viscous`]; `ratio` must be finite and positive.
    #[doc(hidden)]
    pub fn wall_temperature_ratio(mut self, ratio: Option<f64>) -> Self {
        self.wall_temperature_ratio = ratio;
        self
    }

    /// Also run the sweep one grid level away (`level - 1`, or `level + 1` on the coarsest level) and report the difference of the
    /// total drag in [`PolarPoint::cd_uncertainty`]. Costs a second sweep. The legacy engine only: the 3D engine always reports the bands of [`bowshock_cfd::uncertainty`].
    pub fn estimate_uncertainty(mut self, on: bool) -> Self {
        self.estimate_uncertainty = on;
        self
    }

    /// Equivalent sand-grain roughness of the body surface in metres (default 0 = smooth). Needs [`Analysis::viscous`] and a
    /// dimensional [`BodySpec`]; must be finite, `>= 0` and below 1 % of the nose diameter.
    pub fn roughness(mut self, ks_m: f64) -> Self {
        self.roughness_m = ks_m;
        self
    }

    /// Add a set of fins to the drag. Needs [`Analysis::viscous`] flight conditions, which give the Reynolds number.
    pub fn fins(mut self, f: FinSpec) -> Self {
        self.fins = Some(f);
        self
    }

    /// Add a rocket motor exhausting through the centre of the base: the base flow contains an air jet at the nozzle exit (see [`MotorSpec`]). Needs [`Analysis::viscous`]
    /// and the base wake. The jet's thrust is not drag: [`Drag::base`] covers only the annulus around the nozzle exit.
    pub fn motor(mut self, m: MotorSpec) -> Self {
        self.motor = Some(m);
        self
    }
}
