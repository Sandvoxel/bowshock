//! Independent reference solutions the solver is validated against (Taylor-Maccoll cone flow, tangent-cone / shock-expansion theory,
//! axisymmetric potential flow) and published wind-tunnel data for total-drag validation ([`arcas`], [`tp2005`]).

/// Ratio of specific heats of air; equal to `bowshock_cfd::solver::three_d::gas::GAMMA`, duplicated so these references do not depend on the solver.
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
