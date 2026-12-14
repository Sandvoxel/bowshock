//! The Analyze screen's physics: the analyses, their inputs, and the pure function that runs one off the UI thread (SI throughout).
//! Methods: Barrowman (1967, comparison only, zero angle), Extended (the full build-up at the set angle) and, with `cfd`, a solved CFD table.

mod compute;
mod sweep;
mod table;
#[cfg(test)]
mod tests;

pub use compute::compute;
pub use sweep::{alpha_at, mach_at};
pub use table::{altitude_label, Table};

#[cfg(feature = "cfd")]
use std::sync::Arc;
use std::time::Duration;

use crate::flutter::{FinStock, FlutterAnalysis};
#[cfg(feature = "cfd")]
use bowshock_model::{CfdGrid, CfdTable};
use bowshock_model::{ConfigId, Finish, FlightDef, Rocket, StabilityBands};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{self, Phase};
#[cfg(feature = "cfd")]
use bowshock_sim::DragTable;
use bowshock_sim::{AlphaPoint, Dispersion, Launch, MachPoint, MonteCarloStats, SimInput, Vehicle};

/// The Mach number of the static balance the status strip shows.
pub const BALANCE_MACH: f64 = crate::physics::BALANCE_MACH;
/// Most configurations drawn at once: the four categorical series colours (never cycled).
const MAX_CONFIGS: usize = 4;

/// One of the analyses of the left list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Analysis {
    /// Static margin, CP/CG and drag against Mach.
    Aerodynamics,
    /// Static margin, CP/CG and normal force against angle of attack.
    Stability,
    /// Drag by source against Mach.
    Drag,
    /// Cd (power-off and power-on), `CNα` and the CP against Mach at several altitudes: what Reynolds number does to them.
    Altitude,
    /// Fin flutter margin along the flight.
    Flutter,
    /// Landing scatter and apogee spread of a Monte Carlo of flights.
    Dispersion,
    /// A search for the dimensions that reach a goal (its own state and worker; see [`crate::optimize`]).
    Optimize,
}

impl Analysis {
    /// Every analysis, in list order.
    pub const ALL: [Analysis; 7] =
        [Analysis::Aerodynamics, Analysis::Stability, Analysis::Drag, Analysis::Altitude, Analysis::Flutter, Analysis::Dispersion, Analysis::Optimize];

    /// The list row's name.
    pub fn name(self) -> &'static str {
        match self {
            Analysis::Aerodynamics => "Aerodynamics",
            Analysis::Stability => "Stability",
            Analysis::Drag => "Drag breakdown",
            Analysis::Altitude => "Altitude",
            Analysis::Flutter => "Fin flutter",
            Analysis::Dispersion => "Dispersion",
            Analysis::Optimize => "Optimize",
        }
    }

    /// The small mono note at the right of the row.
    pub fn hint(self) -> &'static str {
        match self {
            Analysis::Aerodynamics | Analysis::Drag => "vs Mach",
            Analysis::Altitude => "Mach × alt.",
            Analysis::Stability => "vs AoA",
            Analysis::Flutter => "margin",
            Analysis::Dispersion => "Monte Carlo",
            Analysis::Optimize => "CMA · NSGA",
        }
    }
}

/// How the coefficients are obtained; see the module docs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// True Barrowman (1967), for comparison; never flown.
    Barrowman,
    /// Bowshock's full build-up at the set angle.
    Extended,
    /// A solved CFD table (drag from `bowshock-cfd`, with its 3D angles when it has them; Extended gives the rest).
    #[cfg(feature = "cfd")]
    CfdTable,
}

impl Method {
    /// Segment label.
    pub fn name(self) -> &'static str {
        match self {
            Method::Extended => "Extended",
            Method::Barrowman => "Barrowman",
            #[cfg(feature = "cfd")]
            Method::CfdTable => "CFD table",
        }
    }

    /// What the method means, for its tooltip.
    pub fn tip(self) -> &'static str {
        match self {
            Method::Extended => {
                "Bowshock's full build-up at the set angle of attack: published component methods checked against wind-tunnel and flight data (docs/validation.md)"
            }
            Method::Barrowman => "Barrowman (1967) as published, for comparison: his normal force and CP, Niskanen's Barrowman-lineage drag; the angle is ignored",
            #[cfg(feature = "cfd")]
            Method::CfdTable => crate::cfd_wording::method_tip(),
        }
    }
}

/// The surface finish a run overrides the document's finishes with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinishChoice {
    /// Each part keeps its own finish.
    AsBuilt,
    /// Every part gets this finish.
    All(Finish),
}

impl FinishChoice {
    /// Every choice, in select order.
    pub const ALL: [FinishChoice; 6] = [
        FinishChoice::AsBuilt,
        FinishChoice::All(Finish::Rough),
        FinishChoice::All(Finish::Unfinished),
        FinishChoice::All(Finish::RegularPaint),
        FinishChoice::All(Finish::SmoothPaint),
        FinishChoice::All(Finish::Polished),
    ];
}

impl FinishChoice {
    /// The custom roughness this choice holds, in whole nanometres.
    pub fn custom(self) -> Option<u32> {
        match self {
            FinishChoice::All(Finish::Custom(nm)) => Some(nm),
            _ => None,
        }
    }

    /// What `Custom…` selects: 60 µm, the `.ork` regular paint, to be edited in the roughness field.
    pub const CUSTOM_START: FinishChoice = FinishChoice::All(Finish::Custom(60_000));
}

impl std::fmt::Display for FinishChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FinishChoice::AsBuilt => f.write_str("As built"),
            FinishChoice::All(finish @ Finish::Custom(_)) => f.write_str(&finish.label()),
            FinishChoice::All(finish) => write!(f, "{} · {:.0} µm", finish.name(), finish.roughness() * 1e6),
        }
    }
}

/// The Conditions block of the left panel (SI; angles in radians).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Conditions {
    /// Mach range of the Mach sweeps.
    pub mach: (f64, f64),
    /// The single Mach of the angle-of-attack sweep.
    pub mach_fixed: f64,
    /// Angle of attack of the Mach sweeps (rad).
    pub alpha: f64,
    /// Largest angle of the angle-of-attack sweep (rad).
    pub alpha_max: f64,
    /// Altitude above the site that sets the Reynolds number (m).
    pub altitude: f64,
    /// Launch site added to the Altitude curves: `(altitude above sea level m, ground temperature K)`; `None` draws the standard altitudes only.
    pub site: Option<(f64, f64)>,
    /// Whether the margin uses the burned-out CG instead of the liftoff one.
    pub burnout: bool,
    /// The surface finish.
    pub finish: FinishChoice,
    /// Monte Carlo runs.
    pub runs: usize,
}

impl Default for Conditions {
    fn default() -> Self {
        #[cfg(feature = "cfd")]
        let mach = restricted_range().unwrap_or((0.1, 3.0));
        #[cfg(not(feature = "cfd"))]
        let mach = (0.1, 3.0);
        Conditions {
            mach,
            mach_fixed: BALANCE_MACH,
            alpha: 0.0,
            alpha_max: 15f64.to_radians(),
            altitude: 120.0,
            site: None,
            burnout: false,
            finish: FinishChoice::AsBuilt,
            runs: 100,
        }
    }
}

/// The one-sigma dispersions of the Monte Carlo; the aerodynamic model-form term (`docs/aero-calibration.md`) replaces a scalar drag spread.
/// Impulse bias and canopy spread: [`bowshock_sim::DELIVERED_IMPULSE_BIAS`], [`bowshock_sim::CANOPY_CDA_SIGMA`].
pub fn dispersion() -> Dispersion {
    Dispersion {
        wind_speed: 1.0,
        wind_dir: 10f64.to_radians(),
        launch_angle: 1f64.to_radians(),
        thrust_scale: 0.03,
        thrust_bias: bowshock_sim::DELIVERED_IMPULSE_BIAS,
        cd_scale: 0.0,
        mass: 0.02,
        canopy_cda: bowshock_sim::CANOPY_CDA_SIGMA,
        deploy_altitude: 10.0,
        aero_model_form: 1.0,
        cluster_ignition_jitter: 0.0,
    }
}

/// A configuration of the document made ready for the worker thread.
#[derive(Debug, Clone)]
pub struct ConfigJob {
    /// The configuration's id.
    pub id: ConfigId,
    /// Display name.
    pub name: String,
    /// The vehicle flown in this configuration.
    pub vehicle: Vehicle,
    /// CG at liftoff, motors loaded (m from the tip).
    pub cg_liftoff: f64,
    /// CG with the motors burned out (m from the tip).
    pub cg_burnout: f64,
    /// Each fin set's panel and shear modulus, in the order of `vehicle.fin_sets`.
    pub stocks: Vec<FinStock>,
    /// The flight input (default launch site), `None` when the configuration has no usable motor set-up.
    pub input: Option<SimInput>,
}

impl ConfigJob {
    /// The CG the margin uses: burned-out or at liftoff (m from the tip).
    fn cg(&self, burnout: bool) -> f64 {
        if burnout {
            self.cg_burnout
        } else {
            self.cg_liftoff
        }
    }
}

/// The configurations [`jobs`] did not turn into jobs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Left {
    /// Configurations past [`MAX_CONFIGS`].
    pub over_limit: usize,
    /// Configurations that could not be built, as `(name, why)` (`("G64W → H128W", "motor not found")`).
    pub skipped: Vec<(String, String)>,
}

impl Left {
    /// The note `1 configuration skipped: G64W → H128W (motor not found)`; `None` when nothing was skipped.
    pub fn skipped_note(&self) -> Option<String> {
        if self.skipped.is_empty() {
            return None;
        }
        let list = self.skipped.iter().map(|(n, why)| format!("{n} ({why})")).collect::<Vec<_>>().join(", ");
        let n = self.skipped.len();
        Some(format!("{n} configuration{} skipped: {list}", if n == 1 { "" } else { "s" }))
    }
}

/// Every configuration of `rocket` as a [`ConfigJob`] in document order, at most [`MAX_CONFIGS`], the active one always among them.
/// The error is why nothing could be built (an empty rocket).
pub fn jobs(rocket: &Rocket, motors: &MotorDb, phase: Phase) -> Result<(Vec<ConfigJob>, Left), String> {
    let active = rocket.active_config_id();
    let mut configs: Vec<(usize, ConfigId)> = rocket.configurations().iter().enumerate().map(|(i, c)| (i + 1, c.id)).collect();
    let mut left = Left { over_limit: configs.len().saturating_sub(MAX_CONFIGS), skipped: Vec::new() };
    if configs.len() > MAX_CONFIGS {
        if let Some(at) = configs.iter().position(|&(_, id)| id == active).filter(|&at| at >= MAX_CONFIGS) {
            configs.swap(MAX_CONFIGS - 1, at);
        }
        configs.truncate(MAX_CONFIGS);
    }
    let mut out = Vec::new();
    let mut first_error = None;
    // The configuration's name says which one failed only when there are several to tell apart.
    let several = configs.len() > 1;
    let names: Vec<_> = configs.iter().map(|&(_, id)| rocket.configuration_name(id).unwrap_or_default()).collect();
    for ((number, id), name) in configs.into_iter().zip(&names) {
        let mut copy = rocket.clone();
        copy.select_configuration(id);
        let name = if names.iter().filter(|n| *n == name).count() > 1 { format!("{name} · Config {number}") } else { name.clone() };
        let built = from_model::vehicle(&copy, motors, phase).and_then(|vehicle| {
            let cg = |with_motor| from_model::balance(&copy, motors, phase, BALANCE_MACH, 0.0, with_motor).map(|b| b.cg);
            Ok((vehicle, cg(true)?, cg(false)?))
        });
        match built {
            Ok((vehicle, cg_liftoff, cg_burnout)) => {
                let stocks = crate::flutter::stocks(&copy, &vehicle);
                let input = from_model::sim_input(&copy, motors, phase, Launch::default()).ok();
                out.push(ConfigJob { id, name, vehicle, cg_liftoff, cg_burnout, stocks, input });
            }
            Err(e) => {
                first_error.get_or_insert(if several { format!("{name}: {e}") } else { e.to_string() });
                let why = match e {
                    bowshock_sim::from_model::BridgeError::UnknownMotor(_) => "motor not found".to_string(),
                    other => other.to_string(),
                };
                left.skipped.push((name, why));
            }
        }
    }
    if out.is_empty() {
        Err(first_error.unwrap_or_else(|| "the rocket has no parts".to_string()))
    } else {
        Ok((out, left))
    }
}

/// Every Simulate flight of `rocket` as a [`ConfigJob`] in document order, at most [`MAX_CONFIGS`],
/// carrying each flight's own bound motor/configuration and full launch conditions (weather, site, rail, wind profile).
pub fn flight_jobs(rocket: &Rocket, motors: &MotorDb, phase: Phase) -> Result<(Vec<ConfigJob>, Left), String> {
    let fallback;
    let slice: &[FlightDef] = if rocket.flights().is_empty() {
        fallback = [FlightDef::nominal(0)];
        &fallback
    } else {
        rocket.flights()
    };
    let mut flights: Vec<(usize, &FlightDef)> = slice.iter().enumerate().map(|(i, f)| (i + 1, f)).collect();
    let mut left = Left { over_limit: flights.len().saturating_sub(MAX_CONFIGS), skipped: Vec::new() };
    flights.truncate(MAX_CONFIGS);
    let mut out = Vec::new();
    let mut first_error = None;
    let several = flights.len() > 1;
    let names: Vec<&str> = flights.iter().map(|(_, f)| f.name.as_str()).collect();
    for (number, flight) in flights {
        let name = if names.iter().filter(|&&n| n == flight.name).count() > 1 {
            format!("{} · Flight {number}", flight.name)
        } else {
            flight.name.clone()
        };
        let spec = crate::flight::Spec::of(flight);
        match crate::flight::prepare_rocket_for(rocket.clone(), motors, &spec, phase) {
            Ok((input, _)) => {
                let vehicle = input.vehicle.clone();
                out.push(ConfigJob { id: flight.id, name, vehicle, cg_liftoff: 0.0, cg_burnout: 0.0, stocks: Vec::new(), input: Some(input) });
            }
            Err(e) => {
                if e.contains("no motor") {
                    if let Ok(vehicle) = from_model::vehicle(rocket, motors, phase) {
                        out.push(ConfigJob { id: flight.id, name, vehicle, cg_liftoff: 0.0, cg_burnout: 0.0, stocks: Vec::new(), input: None });
                        continue;
                    }
                }
                first_error.get_or_insert(if several { format!("{name}: {e}") } else { e.clone() });
                left.skipped.push((name, e));
            }
        }
    }
    if out.is_empty() {
        Err(first_error.unwrap_or_else(|| "the rocket has no parts".to_string()))
    } else {
        Ok((out, left))
    }
}

/// Everything one run needs, owned so it can move to a worker thread.
#[derive(Debug, Clone)]
pub struct Request {
    /// Which analysis.
    pub analysis: Analysis,
    /// Which method.
    pub method: Method,
    /// The conditions.
    pub conditions: Conditions,
    /// One job per configuration shown.
    pub jobs: Vec<ConfigJob>,
    /// The document's stability thresholds, for the margin plots' lines and the severities.
    pub bands: StabilityBands,
    /// The solved CFD table the [`Method::CfdTable`] drag comes from. Without one that method is computed as Extended.
    #[cfg(feature = "cfd")]
    pub cfd: Option<Arc<CfdTable>>,
    /// The per-stage drag tables the Dispersion flights use under [`Method::CfdTable`] (empty: Extended drag).
    #[cfg(feature = "cfd")]
    pub drag_tables: Vec<Option<DragTable>>,
}

/// A Monte Carlo of one configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct Scatter {
    /// The nominal flight: `(t, east, north, altitude)` samples.
    pub nominal: Vec<(f64, f64, f64, f64)>,
    /// Landing points `[east, north]` (m).
    pub landings: Vec<[f64; 2]>,
    /// Apogee of each run (m).
    pub apogees: Vec<f64>,
    /// Statistics over the runs.
    pub stats: MonteCarloStats,
    /// The nominal flight's landing (m).
    pub nominal_landing: [f64; 2],
    /// Every other piece's dispersion (dropped stages, bodies released under recovery), in the order the runs first name them.
    pub bodies: Vec<BodyScatter>,
}

/// The Monte Carlo of one piece that lands on its own: a dropped stage (`Booster`) or a body released under recovery.
#[derive(Debug, Clone, PartialEq)]
pub struct BodyScatter {
    /// The piece's name, as the flight names its branch.
    pub name: String,
    /// The nominal flight's branch of that name, `(t, east, north, altitude)` from its separation; empty when it has none.
    pub nominal: Vec<(f64, f64, f64, f64)>,
    /// Landing points `[east, north]` (m) of the runs that flew the piece.
    pub landings: Vec<[f64; 2]>,
    /// The landings' spread.
    pub spread: Spread,
}

/// The spread of landing points, computed the way `bowshock_sim::monte_carlo` computes [`MonteCarloStats`]' landing fields.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Spread {
    /// Mean landing point `[east, north]` (m).
    pub mean: [f64; 2],
    /// Standard deviations `[east, north]` (m).
    pub std: [f64; 2],
    /// 1-sigma ellipse semi-major axis (m).
    pub ellipse_major: f64,
    /// 1-sigma ellipse semi-minor axis (m).
    pub ellipse_minor: f64,
    /// Median distance of the landings from their mean (m), the circular error probable.
    pub cep50: f64,
}

impl Spread {
    /// The spread of `landings` (`[east, north]`, m); all zero for none.
    pub fn of(landings: &[[f64; 2]]) -> Self {
        if landings.is_empty() {
            return Spread::default();
        }
        let n = landings.len() as f64;
        let mean = |f: &dyn Fn(&[f64; 2]) -> f64| landings.iter().map(f).sum::<f64>() / n;
        let mx = mean(&|l| l[0]);
        let my = mean(&|l| l[1]);
        let sxx = mean(&|l| (l[0] - mx).powi(2));
        let syy = mean(&|l| (l[1] - my).powi(2));
        let sxy = mean(&|l| (l[0] - mx) * (l[1] - my));
        let half = 0.5 * (sxx + syy);
        let rad = (0.25 * (sxx - syy).powi(2) + sxy * sxy).sqrt();
        let mut dists: Vec<f64> = landings.iter().map(|l| (l[0] - mx).hypot(l[1] - my)).collect();
        dists.sort_by(f64::total_cmp);
        Spread {
            mean: [mx, my],
            std: [sxx.sqrt(), syy.sqrt()],
            ellipse_major: (half + rad).max(0.0).sqrt(),
            ellipse_minor: (half - rad).max(0.0).sqrt(),
            cep50: dists[dists.len() / 2],
        }
    }
}

impl From<&MonteCarloStats> for Spread {
    fn from(s: &MonteCarloStats) -> Self {
        Spread { mean: s.landing_mean, std: s.landing_std, ellipse_major: s.ellipse_major, ellipse_minor: s.ellipse_minor, cep50: s.cep50 }
    }
}

/// Altitudes (m above sea level, standard atmosphere) of the Altitude analysis, besides the launch site.
const ALTITUDES: [f64; 5] = [0.0, 3000.0, 6000.0, 9000.0, 12_000.0];
/// A launch site within this of an [`ALTITUDES`] entry (m) and of the standard day ([`SITE_TEMPERATURE_TOLERANCE`]) is that curve already.
const SITE_ALTITUDE_TOLERANCE: f64 = 100.0;
/// See [`SITE_ALTITUDE_TOLERANCE`] (K).
const SITE_TEMPERATURE_TOLERANCE: f64 = 1.0;

/// One altitude's Mach sweep.
#[derive(Debug, Clone, PartialEq)]
pub struct AltitudeCurve {
    /// Altitude above sea level (m).
    pub altitude: f64,
    /// Whether this is the launch site (its air is the site's day, not the standard one).
    pub site: bool,
    /// The sweep, motor off.
    pub points: Vec<MachPoint>,
    /// Total Cd with the motor burning at its average thrust at each of `points`' Mach numbers; `None` without a first-stage motor.
    pub cd_power_on: Option<Vec<f64>>,
}

/// The result of one configuration.
#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    /// A Mach sweep.
    Mach(Vec<MachPoint>),
    /// Mach sweeps at several altitudes, lowest first.
    Altitude(Vec<AltitudeCurve>),
    /// An angle-of-attack sweep.
    Alpha(Vec<AlphaPoint>),
    /// Fin flutter; `None` for a rocket without fins.
    Flutter(Option<FlutterAnalysis>),
    /// A Monte Carlo; `None` when the configuration cannot fly (no motor).
    Dispersion(Option<Scatter>),
}

/// One configuration's result with what the plots and readouts need of its vehicle.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    /// The configuration's id.
    pub id: ConfigId,
    /// Display name.
    pub name: String,
    /// CG at liftoff (m from the tip).
    pub cg_liftoff: f64,
    /// CG at burnout (m from the tip).
    pub cg_burnout: f64,
    /// Reference diameter (m): the length of a caliber.
    pub reference_diameter: f64,
    /// The maximum Mach number of the configuration's nominal flight, for the Mach analyses (where the cursor starts).
    pub max_mach: Option<f64>,
    /// The data.
    pub data: Data,
}

impl Run {
    /// The CG the margin uses.
    pub fn cg(&self, burnout: bool) -> f64 {
        if burnout {
            self.cg_burnout
        } else {
            self.cg_liftoff
        }
    }
}

/// The finished analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    /// Which analysis.
    pub analysis: Analysis,
    /// Which method.
    pub method: Method,
    /// The conditions it ran with.
    pub conditions: Conditions,
    /// One run per configuration.
    pub runs: Vec<Run>,
    /// How long the computation took.
    pub elapsed: Duration,
    /// The stability thresholds the request carried.
    pub bands: StabilityBands,
    /// The CFD table the drag comes from, when the method is [`Method::CfdTable`].
    #[cfg(feature = "cfd")]
    pub cfd: Option<CfdInfo>,
}

/// What the screen says about the 3D stability solve an output was made with.
#[cfg(feature = "cfd")]
#[derive(Debug, Clone, PartialEq)]
pub struct LiftInfo {
    /// Solved (Mach, angle) points.
    pub points: usize,
    /// `GPU (Luma)` or `CPU`.
    pub backend: String,
    /// When the solve finished (seconds since the Unix epoch).
    pub solved_at: u64,
    /// Whether it is the 3D engine's, so that the centre-of-pressure and margin bands apply (`CfdLiftTable::bands`).
    pub bands: bool,
}

/// Where a CFD table came from and what it left out: the provenance line's content.
#[cfg(feature = "cfd")]
#[derive(Debug, Clone, PartialEq)]
pub struct CfdInfo {
    /// Solved Mach numbers inside the plotted range.
    pub nodes: usize,
    /// `GPU (Luma)` or `CPU`.
    pub backend: String,
    /// Why the GPU was not used, when it was not.
    pub fallback: Option<String>,
    /// When the solve finished (seconds since the Unix epoch).
    pub solved_at: u64,
    /// How long it took (s).
    pub solve_seconds: f64,
    /// The grid it was solved on.
    pub grid: CfdGrid,
    /// Whether the drag is the 3D engine's, so that the drag band applies (`CfdTable::bands`).
    pub bands: bool,
    /// Whether the body has a boattail (`CfdTable::boattail`): the subsonic drag band is wider for it and says so.
    pub boattail: bool,
    /// The 3D stability solve the margin, CP and `CNα` come from, when the table has a usable one.
    pub lift: Option<LiftInfo>,
    /// The table's first Mach node when the plotted range starts below it (drag there is scaled by Extended's trend).
    pub scaled_below: Option<f64>,
    /// What was not solved as the document has it, and what the plots do not cover.
    pub notes: Vec<String>,
}

#[cfg(feature = "cfd")]
/// `BOWSHOCK_CFD_RESTRICT=1.0,1.7` (diagnostic): the Mach range a new analysis starts with, and the 3D angles start off. Unset or malformed: `None`.
pub fn restricted_range() -> Option<(f64, f64)> {
    let v = std::env::var("BOWSHOCK_CFD_RESTRICT").ok()?;
    let (a, b) = v.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}
