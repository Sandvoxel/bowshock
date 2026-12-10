//! Rocket aerodynamics (Barrowman build-up) and flight simulation (point mass or rigid body).
//!
//! * [`atmosphere`]: ISA 1976 with site altitude and ground-temperature offset.
//! * [`aero`]: Barrowman centre of pressure / normal force and a component drag build-up (Niskanen 2009, section 3.4).
//! * [`flight`]: flight simulation (rail, thrust, staging, recovery): a 3-DOF point mass or, by default, a rigid body with
//!   pitch/yaw/roll dynamics.
//! * [`analysis`]: sweeps vs Mach and angle of attack, Monte Carlo dispersion.
//! * [`flutter`]: fin flutter along a flight (Martin, NACA TN 4197, 1958, in the form of Bennett 2023).
//! * [`tube_fins`]: tube fin aerodynamics (open tubes on the outside of the body).
//! * [`roll`]: the pitch natural frequency and the check of the spin rate of canted fins against it (roll-pitch resonance).
//! * [`terrain`]: the ground round the pad (a polar heightfield) that a flight lands on when [`SimInput::terrain`] has one.
//!
//! Everything is SI (metres, kilograms, seconds, radians, pascals). Axial stations are measured
//! from the nose tip, increasing aft. The core modules do not know about the application's
//! document model; [`from_model`] is the one bridge that maps a `bowshock-model` rocket and a
//! `bowshock-motors` database into [`Vehicle`] and [`SimInput`].
//!
//! References: Barrowman, J. S. (1967) "The Practical Calculation of the Aerodynamic
//! Characteristics of Slender Finned Vehicles"; Niskanen, S. (2009) "Development of an Open Source
//! model rocket simulation software", Helsinki University of Technology; Martin, NACA TN 4197 (1958) and Bennett (2023) "Fin
//! Flutter Analysis Revisited (Again)" for fin flutter; Zipfel (2014) "Modeling and Simulation of Aerospace Vehicle Dynamics"
//! for the rigid-body equations.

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
pub mod rng;
pub mod roll;
pub mod staging;
pub mod terrain;
pub mod tube_fins;
pub mod vehicle;

pub use aero::{Aero, AeroDraw, AeroUncertainty, ComponentAero, DragBreakdown, Exhaust, NormalForce, RollAero, Stability};
pub use analysis::{
    canopy_scale, mach_point, monte_carlo, vs_alpha, vs_mach, vs_machs, AlphaPoint, Dispersion, MachPoint, MonteCarlo, MonteCarloRun, MonteCarloStats,
    CANOPY_CDA_SIGMA, DELIVERED_IMPULSE_BIAS,
};
pub use atmosphere::{AirState, Atmosphere};
pub use drag_table::{DragTable, DragTablePoint, PowerRatio};
pub use flight::{
    airframe_tumble_cda, normal_gravity, simulate, simulate_summary, Branch, BranchKind, BranchSummary, Deploy, Descent, DescentJoint, DescentSection, Event,
    EventKind, FlightModel, FlightResult, Launch, RecoveryDevice, Sample, SimInput, Summary, Trajectory, Turbulence, WindPoint, EARTH_RATE, HANGING_CD,
};
pub use flutter::{flutter_velocity, FlutterFin, FlutterGeometry, FlutterInputs, FlutterPoint, FlutterTrace, FlutterWarning};
pub use roll::{pitch_frequency, roll_resonance, RollResonance};
pub use staging::{has_altitude_trigger, staging_times, Timeline};
pub use vehicle::{
    BodyKind, BodySegment, FinCrossSection, FinPlanform, FinSet, Label, Labels, MassProps, NoseShape, Protuberance, StageMass, StageMotor, ThrustCurve, Timing,
    Trigger, TubeFinSet, Vehicle, NOZZLE_EXIT_FRACTION, NOZZLE_EXIT_MACH,
};

/// Standard gravity (m/s^2).
pub const G0: f64 = 9.806_65;
