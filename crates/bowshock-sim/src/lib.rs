//! Rocket aerodynamics (Barrowman build-up) and flight simulation (point mass or rigid body); SI units, axial stations from the nose tip increasing aft.
//! [`from_model`] is the one bridge from `bowshock-model` and `bowshock-motors` into [`Vehicle`] and [`SimInput`].

pub mod aero;
pub mod analysis;
pub mod atmosphere;
mod attitude;
pub mod barrowman;
pub mod bay_pressure;
pub mod drag_table;
pub mod flight;
pub mod flutter;
pub mod from_model;
pub mod joint_load;
pub mod loads;
pub mod rng;
pub mod roll;
pub mod staging;
pub mod terrain;
pub mod tube_fins;
pub mod vehicle;

pub use aero::{Aero, AeroDraw, AeroUncertainty, ComponentAero, DragBreakdown, Exhaust, NormalForce, RollAero, Stability};
pub use analysis::{
    canopy_scale, mach_point, monte_carlo, vs_alpha, vs_mach, vs_machs, AlphaPoint, DispersedFlights, Dispersion, MachPoint, MonteCarlo, MonteCarloRun,
    MonteCarloStats, WindProfileGp, CANOPY_CDA_SIGMA, DELIVERED_IMPULSE_BIAS, WIND_CORRELATION_LENGTH,
};
pub use atmosphere::{AirState, Atmosphere};
pub use drag_table::{DragTable, DragTablePoint, PowerRatio};
pub use flight::{
    airframe_tumble_cda, normal_gravity, parse_sounding_table, simulate, simulate_summary, surface_layer_speed, Branch, BranchKind, BranchSummary, Deploy,
    Descent, DescentJoint, DescentSection, Event, EventKind, FlightModel, FlightResult, Launch, RecoveryDevice, Sample, SimInput, Summary, SurfaceLayer,
    Trajectory, Turbulence, WindPoint, EARTH_RATE, HANGING_CD, POWER_LAW_EXPONENT, ROUGHNESS_GRASS, ROUGHNESS_OPEN, ROUGHNESS_SUBURBAN, WIND_REF_HEIGHT,
};
pub use flutter::{flutter_velocity, FlutterFin, FlutterGeometry, FlutterInputs, FlutterPoint, FlutterTrace, FlutterWarning};
pub use loads::{rocket_loads, section_loads, sp8007_critical_stresses, LoadEnvelope, MassSpan, ShellCheck, StationEnvelope, StationLoad};
pub use roll::{pitch_frequency, roll_resonance, RollResonance};
pub use staging::{has_altitude_trigger, staging_times, Timeline};
pub use vehicle::{
    BodyKind, BodySegment, FinCrossSection, FinPlanform, FinSet, Label, Labels, MassProps, NoseShape, Protuberance, StageMass, StageMotor, ThrustCurve, Timing,
    Trigger, TubeFinSet, Vehicle, NOZZLE_EXIT_FRACTION, NOZZLE_EXIT_MACH,
};

/// Standard gravity (m/s^2).
pub const G0: f64 = 9.806_65;
