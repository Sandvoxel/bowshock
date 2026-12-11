//! The runner interface: the numbers, the case descriptions and the [`WedgeRunner`] trait the wedge has to provide.

use bowshock_cfd::{Atmosphere, BodySpec, MotorSpec, Resolution};
use serde_json::Value;

/// The numbers of one 2D facade case or one wedge run of it (coefficients on the nose-base area).
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    /// Nose + aft pressure + friction + solved base (`cd_solver_total`): the number the wedge has to reproduce.
    pub cd_total: f64,
    pub cd_nose: f64,
    /// Pressure drag of each aft segment, body order.
    pub cd_aft: Vec<f64>,
    /// Skin friction; `None` for Euler.
    pub cd_friction: Option<f64>,
    /// Base drag integrated from the solution; `None` without a base wake.
    pub cd_base: Option<f64>,
    pub cp_base: Option<f64>,
    pub y_plus_max: Option<f64>,
    pub iterations: usize,
    pub stop_reason: String,
}

/// One facade case of the fixture with everything needed to rebuild it on the wedge.
#[derive(Clone, Debug)]
pub struct FacadeCase {
    pub id: String,
    pub group: String,
    pub mach: f64,
    /// RANS (k-omega SST) or Euler.
    pub rans: bool,
    pub resolution: Resolution,
    /// The base-wake grid (`base_domain_grid`) rather than the sting grid.
    pub wake_base: bool,
    pub body: BodySpec,
    pub atmosphere: Option<Atmosphere>,
    pub roughness_m: f64,
    pub drag_tolerance: Option<f64>,
    pub motor: Option<MotorSpec>,
    pub reference: Numbers,
    /// Wall time of the 2D case (the timing baseline), seconds.
    pub wall_s: f64,
}

/// A plate case of the fixture (G1, G2, G2r in the annulus formulation, Mach 0.2).
#[derive(Clone, Debug)]
pub struct PlateCase {
    pub id: String,
    /// `"G1"`, `"G2"`, `"G2r"`.
    pub name: String,
    pub stations: Vec<PlateStation>,
}

#[derive(Clone, Debug)]
pub struct PlateStation {
    pub x: f64,
    /// 2D result.
    pub cf: f64,
    /// Correlation (Blasius, `0.37 / log10(5e6 x)^2.584`, Mills-Hang).
    pub reference: f64,
    pub y_plus: Option<f64>,
    /// The station of the 2D gate (G2 and G2r: `x = 0.97`; the other stations are reported only).
    pub gated: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ConeNumbers {
    pub cp: f64,
    pub beta_deg: f64,
}

/// A smoke case of the 2D engine (`kind: "case2d"` in the fixture) as the runner gets it.
#[derive(Clone, Debug)]
pub struct Case2d {
    pub id: String,
    /// How the 2D `bowshock_cfd::engine::axisymmetric::case::Case` was built (`builder`, `mach`, `nose`, `wake`, `grid_sting` / `grid_base`, `first_order_iters`, `max_iter`).
    pub inputs: Value,
    /// The 2D result (the keys a runner returns).
    pub numbers: Value,
}

/// `max |dU| / (1 + |U|)` of the state (conservative, five components) and of `k`, `omega` between a GPU and a CPU run from the same start.
#[derive(Clone, Copy, Debug)]
pub struct StateDiff {
    pub state: f64,
    pub k: f64,
    pub omega: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TinyDomain {
    Wedge,
    Sector,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prec {
    F32,
    Df32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Explicit,
    Implicit,
}

/// What the performance gate measures.
#[derive(Clone, Copy, Debug)]
pub struct TablePerf {
    /// Wall time of the finned 10-Mach table, seconds (shared grid, coarse tier, GPU alone).
    pub table_wall_s: f64,
    /// Peak device memory of that table, MiB (`nvidia-smi`).
    pub peak_device_mib: f64,
    /// Wall time of the finless wedge table, seconds.
    pub wedge_table_wall_s: f64,
}

pub fn unimplemented_gate(what: &str) -> Result<(), String> {
    Err(format!("{what}: not implemented by the runner"))
}

/// The 3D side of the gates. Every method has a default that reports "not implemented" so a runner can be filled in stage by stage.
pub trait WedgeRunner {
    /// Runs a fixture case without fins on the wedge (the base-wake grid revolved by `dtheta`, same Mach, atmosphere, equations, tier,
    /// backend and numerics policy as the 2D case) and returns its numbers.
    fn facade_case(&self, _case: &FacadeCase) -> Result<Numbers, String> {
        unimplemented_gate("facade_case").map(|()| Numbers::default())
    }

    /// Cone of half-angle `theta_deg` in a Mach `mach` stream on the wedge (`ni` x `nj` cells of the 2D case's grid): mean cone-surface Cp over
    /// `0.4 <= x/L <= 0.9` and the shock angle fitted as in `bowshock_cfd::cases::cone`.
    fn cone(&self, _mach: f64, _theta_deg: f64, _ni: usize, _nj: usize) -> Result<ConeNumbers, String> {
        unimplemented_gate("cone").map(|()| ConeNumbers { cp: 0.0, beta_deg: 0.0 })
    }

    /// Forebody pressure drag (base-area reference) of the fineness-3 tangent ogive + 6 d cylinder of `bowshock_cfd::cases::ogive` at grid `level`.
    fn ogive_forebody_cd(&self, _mach: f64, _level: u32) -> Result<f64, String> {
        unimplemented_gate("ogive_forebody_cd").map(|()| 0.0)
    }

    /// A smoke case of `bowshock_cfd::cases` (`Case2d::inputs` says how the 2D case was built) on the wedge: return an object with the keys of `Case2d::numbers`
    /// (`iterations`, `residual_finite`, `drop_orders`, `stop_reason`, `min_rho`, `min_p`, `cd_nose`, `cp_tip`, `cp_min`, `cp_base`, `cd_base`, `cd_base_plus_cp_base`; those the case's `checks` name).
    fn case2d(&self, _case: &Case2d) -> Result<Value, String> {
        unimplemented_gate("case2d").map(|()| Value::Null)
    }

    /// The plate of `case` (a box plate in 3D, same Reynolds number, wall spacing and stations) to its stopping rule: `(x, cf)` at the
    /// stations in `case.stations`, and the first-cell y+ of each.
    fn plate(&self, _case: &PlateCase) -> Result<Vec<(f64, f64, Option<f64>)>, String> {
        unimplemented_gate("plate").map(|()| Vec::new())
    }

    /// GPU against CPU state after 30 iterations from the free stream on a tiny wedge / sector.
    fn gpu_vs_cpu(&self, _domain: TinyDomain, _precision: Prec, _scheme: Scheme) -> Result<StateDiff, String> {
        unimplemented_gate("gpu_vs_cpu").map(|()| StateDiff { state: 0.0, k: 0.0, omega: 0.0 })
    }

    /// Finned (sector) and finless (wedge) 10-Mach tables of the example rocket as the app solves them.
    fn table_perf(&self) -> Result<TablePerf, String> {
        unimplemented_gate("table_perf").map(|()| TablePerf { table_wall_s: 0.0, peak_device_mib: 0.0, wedge_table_wall_s: 0.0 })
    }
}
