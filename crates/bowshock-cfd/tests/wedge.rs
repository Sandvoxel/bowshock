//! Gates of the 3D topology and of the fins on the base-wake grid: the revolved single-cell wedge, the fin sector and the half domain agree with each other (the comparison with the 2D solver and Taylor-Maccoll is `wedge_gates.rs`).
//! The Euler equations on the CPU; the slow comparisons are `#[ignore]`d (run with `--ignored --nocapture`).

#[path = "wedge/base_wedge.rs"]
mod base_wedge;
#[path = "wedge/fin_placement.rs"]
mod fin_placement;
#[path = "wedge/jets.rs"]
mod jets;
#[path = "wedge/sectors.rs"]
mod sectors;

use bowshock_cfd::engine::axisymmetric::body_grid::{BaseBody, Body, Nose};
use bowshock_cfd::engine::planform::Planform;
use bowshock_cfd::engine::three_d::case::{Case3, Tier, WallFlow};
use bowshock_cfd::engine::three_d::grid::{Domain3, FinPhase, Fins3};
use bowshock_cfd::engine::three_d::run::{drag_parts, run3_on, wall_forces, wall_samples, DragParts, Wall};
use bowshock_cfd::solver::three_d::gas::freestream3;
use bowshock_cfd::solver::three_d::grid::Symmetry;
use bowshock_cfd::solver::three_d::solver::Solver3;

use base_wedge::*;
use sectors::*;
