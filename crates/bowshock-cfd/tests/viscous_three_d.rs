//! The 3D viscous (RANS) solver on the single-cell wedge of an axisymmetric body (`Case3::wedge_of`) against the 2D solver: the laminar wedge body and the G3 ogive-cylinder at Mach 0.5; all `#[ignore]`d, minutes of CPU each.
//! Environment knobs: `RE_C` (laminar test), `ITERS`, `CFL`, `LEVEL`, `DTHETA` (degrees), `LINES` (`block` | `diag`), `PRECOND` (`0` | `1`).

#[path = "viscous_three_d/cost_study.rs"]
mod cost_study;
#[path = "viscous_three_d/rocket_cases.rs"]
mod rocket_cases;
#[path = "viscous_three_d/state_match.rs"]
mod state_match;
#[path = "viscous_three_d/support.rs"]
mod support;

use bowshock_cfd::engine::axisymmetric::body_grid::{BaseBody, Body, Nose};
use bowshock_cfd::engine::axisymmetric::case::Case;
use bowshock_cfd::engine::axisymmetric::run;
use bowshock_cfd::engine::result::PointResult;
use bowshock_cfd::engine::three_d::case::Case3;
use bowshock_cfd::engine::three_d::grid::Domain3;
use bowshock_cfd::engine::three_d::run as run_3d;
use bowshock_cfd::solver::axisymmetric::solver::{Scheme, Solver};
use bowshock_cfd::solver::implicit_params::{ImplicitParams, LineSolve3};
use bowshock_cfd::solver::sst::Turbulence;
use bowshock_cfd::solver::three_d::gas::Cons3;
use bowshock_cfd::solver::three_d::grid::Grid3;
use bowshock_cfd::solver::three_d::solver::{RansOpts3, Scheme3, Solver3};
use bowshock_cfd::{Atmosphere, StopReason, Wake};
use std::time::Instant;

use rocket_cases::*;
use support::*;
