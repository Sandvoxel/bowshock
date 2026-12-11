//! `bowshock-gasdynamics`: independent reference solutions the solver is validated against (Taylor-Maccoll cone flow,
//! tangent-cone / shock-expansion theory, axisymmetric potential flow) and the published wind-tunnel data used for total-drag
//! validation ([`arcas`]: NASA TN D-4013/D-4014 sounding-rocket axial force; [`tp2005`]: NASA TP-2005 base pressure with cold air jets).

/// Ratio of specific heats of the ideal gas (air). The same value as the solver's (`bowshock_cfd::solver::gas3::GAMMA`), kept here so
/// the reference solutions (and the build-up aero in the model and sim crates that use them) do not depend on the solver.
pub const GAMMA: f64 = 1.4;

pub mod anf;
pub mod arcas;
pub mod arcas_stab;
pub mod base_drag;
pub mod blunt_nose;
pub mod blunt_trailing_edge;
pub mod fin_wave;
pub mod grm;
pub mod potential;
pub mod shock_expansion;
pub mod taylor_maccoll;
pub mod tp2005;
pub mod yuska;
