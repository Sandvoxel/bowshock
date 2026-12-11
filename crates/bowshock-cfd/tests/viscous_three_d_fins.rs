//! Solver-level checks of the 3D viscous CPU solver on finned grids: does SST run stably at the body cases' CFL on the Coarse sector and a half domain; gates are in `fin_lift_gates.rs`; all `#[ignore]`d.
//! Knobs: `MACH`, `MACH_MAX`, `RE_C`, `N`, `LEVEL`, `ITERS`, `EVERY`, `CFL`, `GROWTH`, `LINES`, `PRECOND`, `NK`, `TIER` (`coarse` | `fine`), `BODY` (`anf` | `short`), `TUBE`, `CHORD_CELLS`, `SPAN_CELLS`, `ALPHA`, `LAW_I`, `THREADS`.

#[path = "viscous_three_d_fins/corner_geometry.rs"]
mod corner_geometry;
#[path = "viscous_three_d_fins/fin_runs.rs"]
mod fin_runs;
#[path = "viscous_three_d_fins/incidence.rs"]
mod incidence;
#[path = "viscous_three_d_fins/support.rs"]
mod support;

use bowshock_cfd::engine::axisymmetric::body_grid::{BaseBody, Body, Nose};
use bowshock_cfd::engine::three_d::case::{Case3, Tier, WallFlow};
use bowshock_cfd::engine::three_d::grid::{body_grid3, Fins3};
use bowshock_cfd::engine::three_d::run as run_3d;
use bowshock_cfd::solver::implicit_params::{DtMode, ImplicitParams, LineSolve3};
use bowshock_cfd::solver::sst::{Turbulence, Viscous};
use bowshock_cfd::solver::three_d::gas::cons_to_prim3;
use bowshock_cfd::solver::three_d::grid::{Grid3, Part};
use bowshock_cfd::solver::three_d::solver::{RansOpts3, Scheme3, Solver3};
use bowshock_cfd::FinProfile;
use std::time::Instant;

use incidence::*;
use support::*;
