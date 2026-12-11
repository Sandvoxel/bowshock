//! The Analyze screen's physics: which analyses exist, the inputs they take, and the pure function that runs one off the
//! UI thread. Everything here is SI (metres, radians, m/s); the screen formats at the view.
//!
//! # Methods
//!
//! * **Barrowman** is the true Barrowman (1967) method, for comparison only: `bowshock_sim::barrowman`, a self-contained
//!   function of the vehicle that no flight uses. Its normal force and CP are Barrowman's equations; its drag is Niskanen's
//!   (2009, section 3.4 and appendix B) transcription of the Barrowman-lineage build-up, because the thesis' own drag method is not available.
//!   Zero angle of attack; the angle field is ignored.
//! * **Extended** is Bowshock's full build-up at the set angle of attack (published component methods checked against
//!   wind-tunnel and flight data, `docs/validation.md`): the margin, CP, `CNα` and drag follow the angle the Conditions set.
//! * **CFD table** is the drag at zero incidence solved by `bowshock-core` (the `analyze::cfd` module) on a table of Mach numbers and,
//!   unless left out, the margin, CP and `CNα` from its 3D solve at an angle of attack; Extended's change of drag with the angle
//!   is added to the solved drag, and Extended gives whatever the solve did not (what the screens say about it is [`crate::cfd_wording`]).
//!
//! # References
//!
//! Barrowman, J. S., *The Practical Calculation of the Aerodynamic Characteristics of Slender Finned Vehicles*, M.S. thesis (1967), and the 1966 NARAM-8 CP report; Niskanen, *Development of an Open Source model rocket simulation software* (2009); NACA TN 4197 (Martin, 1958) for the fin flutter
//! velocity.

use std::sync::Arc;
use std::time::Duration;

use crate::flutter::{FinStock, FlutterAnalysis};
#[cfg(feature = "cfd")]
use bowshock_model::{CfdGrid, CfdTable};
use bowshock_model::{ConfigId, Finish, Rocket, StabilityBands};
use bowshock_motors::MotorDb;
use bowshock_sim::from_model::{self, Phase};
#[cfg(feature = "cfd")]
use bowshock_sim::DragTable;
use bowshock_sim::{
    mach_point, monte_carlo, simulate, vs_alpha, Aero, AlphaPoint, Atmosphere, Dispersion, DragBreakdown, FlightResult, Launch, MachPoint, MonteCarloStats,
    SimInput, Vehicle,
};
use bowshock_ui::units::{Quantity, UnitSystem};

/// The Mach number of the static balance the status strip shows (kept in step with `app::physics`).
pub const BALANCE_MACH: f64 = crate::physics::BALANCE_MACH;
/// Most configurations drawn at once: the four categorical series colours (never cycled).
pub const MAX_CONFIGS: usize = 4;

/// One of the five analyses of the left list.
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
    pub const ALL: [Analysis; 6] = [Analysis::Aerodynamics, Analysis::Stability, Analysis::Drag, Analysis::Altitude, Analysis::Flutter, Analysis::Dispersion];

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
            Analysis::Optimize => "design",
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
    /// A solved CFD table (drag from `bowshock-core`, with its 3D angles when it has them; Extended gives the rest). Only with the `cfd` feature.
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

    /// What `Custom…` selects: 60 µm, OpenRocket's regular paint, to be edited in the roughness field.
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
    /// The launch site the Altitude analysis adds to its family of curves: `(altitude above sea level m, ground temperature K)`. The screen fills it from
    /// the selected flight; `None` (every other analysis, a rocket with no flight) draws the standard altitudes only.
    pub site: Option<(f64, f64)>,
    /// Whether the margin uses the burned-out CG instead of the liftoff one.
    pub burnout: bool,
    /// The surface finish.
    pub finish: FinishChoice,
    /// Monte Carlo runs.
    pub runs: usize,
    /// Mean wind of the Monte Carlo (m/s).
    pub wind: f64,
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
            wind: 3.0,
        }
    }
}

/// The one-sigma dispersions of the Monte Carlo: wind speed 1 m/s, wind direction 10°, rail tilt 1°, thrust 3 % about a delivered
/// impulse 2.7 % below the certified one ([`bowshock_sim::DELIVERED_IMPULSE_BIAS`], published repeat tests), dry mass 2 %,
/// each canopy's drag area 20 % ([`bowshock_sim::CANOPY_CDA_SIGMA`]: the published spread of flown canopies against their stated Cd, derived
/// there and in `docs/aero-calibration.md`) and the altitude of an altitude deployment 10 m, plus the aerodynamic model-form uncertainty
/// (drag, normal force and centre of pressure per Mach band, `docs/aero-calibration.md`), which replaces a scalar drag spread.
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

/// The configurations [`jobs`] did not turn into jobs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Left {
    /// Configurations past [`MAX_CONFIGS`].
    pub over_limit: usize,
    /// Configurations that could not be built, as `(name, why)` (`("G64W → H128W", "motor not found")`).
    pub skipped: Vec<(String, String)>,
}

impl Left {
    /// The muted note for the Analyze method area, `1 configuration skipped: G64W → H128W (motor not found)`; `None` when
    /// nothing was skipped.
    pub fn skipped_note(&self) -> Option<String> {
        if self.skipped.is_empty() {
            return None;
        }
        let list = self.skipped.iter().map(|(n, why)| format!("{n} ({why})")).collect::<Vec<_>>().join(", ");
        let n = self.skipped.len();
        Some(format!("{n} configuration{} skipped: {list}", if n == 1 { "" } else { "s" }))
    }
}

/// Every configuration of `rocket` as a [`ConfigJob`], in the document's order: at most [`MAX_CONFIGS`] of them, the active one
/// always among them (and not necessarily first; see `readout::active_run`). Returns the jobs
/// and how many configurations were left out; the error is why nothing could be built (an empty rocket).
pub fn jobs(rocket: &Rocket, motors: &MotorDb, phase: Phase) -> Result<(Vec<ConfigJob>, Left), String> {
    let active = rocket.active_config_id();
    let mut ids: Vec<ConfigId> = rocket.configurations().iter().map(|c| c.id).collect();
    let mut left = Left { over_limit: ids.len().saturating_sub(MAX_CONFIGS), skipped: Vec::new() };
    if ids.len() > MAX_CONFIGS {
        if let Some(at) = ids.iter().position(|&i| i == active).filter(|&at| at >= MAX_CONFIGS) {
            ids.swap(MAX_CONFIGS - 1, at);
        }
        ids.truncate(MAX_CONFIGS);
    }
    let mut out = Vec::new();
    let mut first_error = None;
    // The configuration's name says which one failed only when there are several to tell apart.
    let several = ids.len() > 1;
    for id in ids {
        let mut copy = rocket.clone();
        copy.select_configuration(id);
        let name = rocket.configuration_name(id).unwrap_or_default();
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
    /// The nominal flight's branch of that name, `(t, east, north, altitude)` from its separation; empty when the nominal flight
    /// has none.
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
pub const ALTITUDES: [f64; 5] = [0.0, 3000.0, 6000.0, 9000.0, 12_000.0];
/// A launch site closer than this to one of [`ALTITUDES`] (m), in air within [`SITE_TEMPERATURE_TOLERANCE`] of the standard day, is that curve already.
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
    /// Total Cd with the motor burning at its average thrust at each of `points`' Mach numbers ([`power_on_cd`]); `None` when the configuration's first stage has no motor.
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
    /// The table's first Mach node when the plotted range starts below it (the drag there is the first point scaled by Extended's trend).
    pub scaled_below: Option<f64>,
    /// What was not solved as the document has it, and what the plots do not cover.
    pub notes: Vec<String>,
}

/// Spacing of the Mach sweep's samples, and the finer spacing through the transonic range where the drag and CP change fastest.
const MACH_STEP: f64 = 0.025;
const MACH_STEP_TRANSONIC: f64 = 0.01;
/// The transonic range sampled finely.
const TRANSONIC: (f64, f64) = (0.8, 1.3);
/// Samples of the angle-of-attack sweep.
const ALPHA_POINTS: usize = 31;

/// The Mach numbers of a sweep over `range`: every 0.025, and every 0.01 between 0.8 and 1.3 (about 150 for 0.1 to 3.0), in
/// ascending order with the end points included.
pub fn mach_grid(range: (f64, f64)) -> Vec<f64> {
    let (lo, hi) = (range.0.min(range.1), range.0.max(range.1));
    let steps = |from: f64, to: f64, step: f64| -> Vec<f64> {
        let n = ((to - from) / step + 1e-9).floor() as usize;
        (0..=n).map(|k| from + step * k as f64).collect()
    };
    let mut grid = steps(lo, hi, MACH_STEP);
    grid.push(hi);
    let (a, b) = (TRANSONIC.0.max(lo), TRANSONIC.1.min(hi));
    if b > a {
        grid.extend(steps(a, b, MACH_STEP_TRANSONIC));
    }
    grid.sort_by(f64::total_cmp);
    grid.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    grid
}

fn lerp_drag(a: &DragBreakdown, b: &DragBreakdown, t: f64) -> DragBreakdown {
    let l = |x: f64, y: f64| x + (y - x) * t;
    DragBreakdown {
        friction: l(a.friction, b.friction),
        pressure: l(a.pressure, b.pressure),
        base: l(a.base, b.base),
        fins: l(a.fins, b.fins),
        protuberances: l(a.protuberances, b.protuberances),
        total: l(a.total, b.total),
    }
}

/// The Mach sweep interpolated at `mach` (clamped to the sweep's ends).
pub fn mach_at(points: &[MachPoint], mach: f64) -> Option<MachPoint> {
    let (first, last) = (points.first()?, points.last()?);
    if mach <= first.mach {
        return Some(first.clone());
    }
    if mach >= last.mach {
        return Some(last.clone());
    }
    let i = points.partition_point(|p| p.mach <= mach);
    let (a, b) = (&points[i - 1], &points[i]);
    let t = if b.mach > a.mach { (mach - a.mach) / (b.mach - a.mach) } else { 0.0 };
    let l = |x: f64, y: f64| x + (y - x) * t;
    Some(MachPoint {
        mach,
        margin_cal: l(a.margin_cal, b.margin_cal),
        cp: l(a.cp, b.cp),
        cn_alpha: l(a.cn_alpha, b.cn_alpha),
        drag: lerp_drag(&a.drag, &b.drag, t),
    })
}

/// The angle sweep interpolated at `alpha` (rad).
pub fn alpha_at(points: &[AlphaPoint], alpha: f64) -> Option<AlphaPoint> {
    let (first, last) = (points.first()?, points.last()?);
    if alpha <= first.alpha {
        return Some(first.clone());
    }
    if alpha >= last.alpha {
        return Some(last.clone());
    }
    let i = points.partition_point(|p| p.alpha <= alpha);
    let (a, b) = (&points[i - 1], &points[i]);
    let t = if b.alpha > a.alpha { (alpha - a.alpha) / (b.alpha - a.alpha) } else { 0.0 };
    let l = |x: f64, y: f64| x + (y - x) * t;
    Some(AlphaPoint {
        alpha,
        margin_cal: l(a.margin_cal, b.margin_cal),
        cp: l(a.cp, b.cp),
        cn_alpha: l(a.cn_alpha, b.cn_alpha),
        cn: l(a.cn, b.cn),
        drag: lerp_drag(&a.drag, &b.drag, t),
    })
}

fn apply_finish(vehicle: &mut Vehicle, finish: FinishChoice) {
    if let FinishChoice::All(f) = finish {
        let r = f.roughness();
        vehicle.body.iter_mut().for_each(|b| b.roughness = r);
        vehicle.fin_sets.iter_mut().for_each(|s| s.roughness = r);
    }
}

fn run_of(job: &ConfigJob, vehicle: &Vehicle, data: Data) -> Run {
    Run {
        id: job.id,
        name: job.name.clone(),
        cg_liftoff: job.cg_liftoff,
        cg_burnout: job.cg_burnout,
        reference_diameter: vehicle.reference_diameter,
        max_mach: None,
        data,
    }
}

/// Barrowman's numbers at each angle of the sweep (his theory is linear): `points` supplies the angles.
fn barrowman_alpha(points: Vec<AlphaPoint>, vehicle: &Vehicle, cg: f64, mach: f64) -> Vec<AlphaPoint> {
    let air = Atmosphere::standard().at_agl(0.0);
    let b = bowshock_sim::barrowman::point(vehicle, cg, mach, mach * air.speed_of_sound / air.kinematic_viscosity());
    points.into_iter().map(|p| AlphaPoint { margin_cal: b.margin_cal, cp: b.cp, cn_alpha: b.cn_alpha, cn: b.cn_alpha * p.alpha, drag: b.drag, ..p }).collect()
}

/// The flights [`flown`] kept, newest last.
static FLOWN: std::sync::Mutex<Vec<(SimInput, Arc<FlightResult>)>> = std::sync::Mutex::new(Vec::new());
/// How many flights [`flown`] keeps: the active configuration's and the other two of a typical design, with one to spare.
const FLOWN_KEPT: usize = 4;

/// [`simulate`] of `input`, remembering the last few flights: an analysis only reads a flight's summary or track (the top speed
/// that bounds the Mach plots, the flutter trace, the Monte Carlo's nominal) and is asked again with a new angle of attack or Mach
/// range, which change nothing the flight depends on. The flight is a pure function of the input, so a remembered one is the
/// one `simulate` would give.
fn flown(input: &SimInput) -> Arc<FlightResult> {
    let lock = || FLOWN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, hit)) = lock().iter().find(|(known, _)| known == input) {
        return hit.clone();
    }
    let result = Arc::new(simulate(input));
    let mut kept = lock();
    if kept.len() >= FLOWN_KEPT {
        kept.remove(0);
    }
    kept.push((input.clone(), result.clone()));
    result
}

/// The average thrust of the first stage's motor over its burn (N): the thrust the power-on drag of the Altitude analysis is for. `None` without a motor.
fn average_thrust(vehicle: &Vehicle) -> Option<f64> {
    let curve = &vehicle.stages.first()?.motor.as_ref()?.curve;
    let burn = curve.burn_time();
    (burn > 0.0).then(|| curve.total_impulse() / burn).filter(|f| *f > 0.0)
}

/// Total Cd at `mach` in `air` with the motor burning at `thrust` (N): [`Aero::drag_at_alpha`] with the exhaust of that thrust into the local static pressure.
pub fn power_on_cd(aero: &Aero, air: &bowshock_sim::AirState, mach: f64, alpha: f64, thrust: f64) -> f64 {
    let re = mach * air.speed_of_sound / air.kinematic_viscosity();
    aero.drag_at_alpha(mach, re, Some(bowshock_sim::Exhaust { thrust, pressure: air.pressure }), alpha).total
}

/// The Mach sweep of `cond.mach` at each of [`ALTITUDES`] and at `cond.site`, with one [`Aero`] for all of them. Only the Reynolds number per metre changes between them
/// (it falls with the air's density faster than the speed of sound and the viscosity do), so at a given Mach number the skin friction coefficient, and with it Cd, is
/// higher aloft; the wave drag, the base drag at power-off and the Mach-only normal force do not move.
fn altitude_curves(job: &ConfigJob, vehicle: &Vehicle, cond: &Conditions) -> Vec<AltitudeCurve> {
    let aero = Aero::new(vehicle);
    let cg = if cond.burnout { job.cg_burnout } else { job.cg_liftoff };
    let machs = mach_grid(cond.mach);
    let thrust = average_thrust(vehicle);
    let standard = Atmosphere::standard();
    let mut days: Vec<(f64, bool, Atmosphere)> = ALTITUDES.iter().map(|&h| (h, false, standard)).collect();
    if let Some((altitude, temperature)) = cond.site {
        let day = Atmosphere::new(altitude, temperature);
        let same = ALTITUDES.iter().any(|h| (h - altitude).abs() < SITE_ALTITUDE_TOLERANCE) && day.temperature_offset.abs() < SITE_TEMPERATURE_TOLERANCE;
        if !same {
            days.push((altitude, true, day));
        }
    }
    days.sort_by(|a, b| a.0.total_cmp(&b.0));
    days.into_iter()
        .map(|(altitude, site, day)| {
            // The standard curves are measured from sea level, the site's from its own ground.
            let agl = if site { 0.0 } else { altitude };
            let points: Vec<MachPoint> = machs.iter().map(|&m| mach_point(&aero, cg, m, cond.alpha, &day, agl)).collect();
            let air = day.at_agl(agl);
            let cd_power_on = thrust.map(|f| machs.iter().map(|&m| power_on_cd(&aero, &air, m, cond.alpha, f)).collect());
            AltitudeCurve { altitude, site, points, cd_power_on }
        })
        .collect()
}

fn flutter(job: &ConfigJob) -> Option<FlutterAnalysis> {
    let input = SimInput { vehicle: job.vehicle.clone(), ..job.input.clone()? };
    FlutterAnalysis::of_flight(job.stocks.clone(), &input.launch, &flown(&input))
}

fn scatter(job: &ConfigJob, vehicle: &Vehicle, cond: &Conditions, #[cfg(feature = "cfd")] drag_tables: &[Option<DragTable>]) -> Option<Scatter> {
    let input = job.input.as_ref()?;
    let mut input = SimInput { vehicle: vehicle.clone(), ..input.clone() };
    input.launch.wind_speed = cond.wind;
    #[cfg(feature = "cfd")]
    if !drag_tables.is_empty() {
        input.drag_tables = drag_tables.to_vec();
    }
    let nominal = flown(&input);
    let mc = monte_carlo(&input, cond.runs.max(2), &dispersion());
    let track =
        |samples: &[bowshock_sim::Sample]| -> Vec<(f64, f64, f64, f64)> { samples.iter().map(|s| (s.t, s.position[0], s.position[1], s.altitude)).collect() };
    // Each other piece, grouped by name in the order the runs first name it.
    let mut bodies: Vec<BodyScatter> = Vec::new();
    for (name, landing) in mc.runs.iter().flat_map(|r| &r.bodies) {
        match bodies.iter_mut().find(|b| &b.name == name) {
            Some(b) => b.landings.push(*landing),
            None => bodies.push(BodyScatter {
                name: name.clone(),
                nominal: nominal.branches.iter().find(|b| &b.name == name).map_or_else(Vec::new, |b| track(&b.trajectory.samples)),
                landings: vec![*landing],
                spread: Spread::default(),
            }),
        }
    }
    for b in &mut bodies {
        b.spread = Spread::of(&b.landings);
    }
    Some(Scatter {
        nominal: track(&nominal.trajectory.samples),
        nominal_landing: nominal.summary.landing_position,
        landings: mc.runs.iter().map(|r| r.landing).collect(),
        apogees: mc.runs.iter().map(|r| r.apogee).collect(),
        stats: mc.stats,
        bodies,
    })
}

/// Runs the analysis of `request`: pure, CPU-bound, meant for a worker thread.
pub fn compute(request: &Request) -> Output {
    let started = std::time::Instant::now();
    let cond = request.conditions;
    // The CFD table method needs a table; without one the request is the Extended method (the caller says which it wanted).
    #[cfg(feature = "cfd")]
    let table = request.cfd.as_deref().filter(|_| request.method == Method::CfdTable);
    let runs = request
        .jobs
        .iter()
        .map(|job| {
            let mut vehicle = job.vehicle.clone();
            apply_finish(&mut vehicle, cond.finish);
            let data = match request.analysis {
                Analysis::Aerodynamics | Analysis::Drag => {
                    let alpha = if request.method == Method::Barrowman { 0.0 } else { cond.alpha };
                    let cg = if cond.burnout { job.cg_burnout } else { job.cg_liftoff };
                    let barrowman = request.method == Method::Barrowman;
                    // One model for the whole grid (and for the angle-0 sweep the CFD table's drag is corrected with).
                    let aero = (!barrowman).then(|| Aero::new(&vehicle));
                    let sweep = |alpha: f64| -> Vec<MachPoint> {
                        let machs = mach_grid(cond.mach);
                        let air = Atmosphere::standard().at_agl(cond.altitude);
                        match &aero {
                            None => {
                                let at: Vec<(f64, f64)> = machs.iter().map(|&m| (m, m * air.speed_of_sound / air.kinematic_viscosity())).collect();
                                bowshock_sim::barrowman::points(&vehicle, cg, &at)
                            }
                            Some(aero) => machs.iter().map(|&m| mach_point(aero, cg, m, alpha, &Atmosphere::standard(), cond.altitude)).collect(),
                        }
                    };
                    #[cfg(feature = "cfd")]
                    let points = match table {
                        // Stability from the build-up method (or the 3D solve), drag from the table plus the build-up's change with the angle.
                        Some(t) => {
                            let zero = (alpha != 0.0).then(|| sweep(0.0));
                            let points = crate::cfd_interp::mach_points(t, sweep(alpha), zero.as_deref());
                            match t.lift.as_ref().filter(|l| crate::cfd_interp::lift_usable(l)) {
                                Some(l) => {
                                    crate::cfd_interp::lift_mach_points(l, points, cg, vehicle.reference_diameter, &extended_at_2(&vehicle, cg, cond.altitude))
                                }
                                None => points,
                            }
                        }
                        None => sweep(alpha),
                    };
                    #[cfg(not(feature = "cfd"))]
                    let points = sweep(alpha);
                    Data::Mach(points)
                }
                Analysis::Altitude => Data::Altitude(altitude_curves(job, &vehicle, &cond)),
                Analysis::Stability => {
                    let cg = if cond.burnout { job.cg_burnout } else { job.cg_liftoff };
                    let points = vs_alpha(&vehicle, cg, cond.mach_fixed, (0.0, cond.alpha_max), ALPHA_POINTS);
                    #[cfg(feature = "cfd")]
                    let points = match table {
                        Some(t) => {
                            let points = crate::cfd_interp::alpha_points(t, cond.mach_fixed, points);
                            match t.lift.as_ref().filter(|l| crate::cfd_interp::lift_usable(l)) {
                                Some(l) => crate::cfd_interp::lift_alpha_points(
                                    l,
                                    cond.mach_fixed,
                                    points,
                                    cg,
                                    vehicle.reference_diameter,
                                    &extended_at_2(&vehicle, cg, 0.0),
                                ),
                                None => points,
                            }
                        }
                        None if request.method == Method::Barrowman => barrowman_alpha(points, &vehicle, cg, cond.mach_fixed),
                        None => points,
                    };
                    #[cfg(not(feature = "cfd"))]
                    let points = match request.method {
                        Method::Barrowman => barrowman_alpha(points, &vehicle, cg, cond.mach_fixed),
                        _ => points,
                    };
                    Data::Alpha(points)
                }
                Analysis::Flutter => Data::Flutter(flutter(job)),
                Analysis::Dispersion => {
                    #[cfg(feature = "cfd")]
                    let tables: &[Option<DragTable>] = if request.method == Method::CfdTable { &request.drag_tables } else { &[] };
                    Data::Dispersion(scatter(
                        job,
                        &vehicle,
                        &cond,
                        #[cfg(feature = "cfd")]
                        tables,
                    ))
                }
                // The optimiser has its own worker and never asks for a computation.
                Analysis::Optimize => Data::Mach(Vec::new()),
            };
            let mut run = run_of(job, &vehicle, data);
            if matches!(request.analysis, Analysis::Aerodynamics | Analysis::Drag | Analysis::Altitude) {
                run.max_mach =
                    job.input.as_ref().map(|input| flown(&SimInput { vehicle: vehicle.clone(), ..input.clone() }).summary.max_mach).filter(|m| *m > 0.0);
            }
            run
        })
        .collect();
    Output {
        analysis: request.analysis,
        method: request.method,
        conditions: cond,
        runs,
        elapsed: started.elapsed(),
        bands: request.bands,
        #[cfg(feature = "cfd")]
        cfd: table.map(|t| cfd_info(t, request.analysis, &cond)),
    }
}

#[cfg(feature = "cfd")]
/// Extended's `CNα` and CP at 2° at any Mach number: what the 3D solve is scaled by below its first node. The model is built on first use.
fn extended_at_2<'a>(vehicle: &'a Vehicle, cg: f64, altitude: f64) -> impl Fn(f64) -> Option<crate::cfd_interp::ExtStab> + 'a {
    let aero = std::cell::OnceCell::new();
    move |m| {
        let aero = aero.get_or_init(|| Aero::new(vehicle));
        let p = mach_point(aero, cg, m, crate::cfd_plan::LIFT_ALPHAS[0].to_radians(), &Atmosphere::standard(), altitude);
        Some(crate::cfd_interp::ExtStab { cn_alpha: p.cn_alpha, cp: p.cp })
    }
}

/// What the screen says about the table an output was made with.
#[cfg(feature = "cfd")]
fn cfd_info(table: &CfdTable, analysis: Analysis, cond: &Conditions) -> CfdInfo {
    let (first, last) = (table.points[0].mach, table.points[table.points.len() - 1].mach);
    let mut notes = table.notes.clone();
    let mut scaled_below = None;
    let nodes = match analysis {
        Analysis::Stability => {
            if cond.mach_fixed < first - 1e-9 || cond.mach_fixed > last + 1e-9 {
                notes.push(format!("Mach {:.2} is outside the solved range ({first:.2} to {last:.2}); the drag is held at the nearest end.", cond.mach_fixed));
            }
            table.points.len()
        }
        Analysis::Dispersion => table.points.len(),
        _ => {
            let (lo, hi) = (cond.mach.0.min(cond.mach.1), cond.mach.0.max(cond.mach.1));
            let high = hi > last + 1e-9;
            if lo < first - 1e-9 {
                scaled_below = Some(first);
                notes.push(format!("Below Mach {first:.2} the drag is the table's first point scaled by Extended's Mach trend (shaded)."));
            }
            if high {
                notes.push(format!("The table covers up to Mach {last:.2}; the plots stop there."));
            }
            table.points.iter().filter(|p| p.mach >= lo - 1e-9 && p.mach <= hi + 1e-9).count()
        }
    };
    CfdInfo {
        nodes,
        backend: table.backend.clone(),
        fallback: table.fallback.clone(),
        solved_at: table.solved_at,
        solve_seconds: table.solve_seconds,
        grid: table.grid,
        bands: table.bands,
        boattail: table.boattail,
        lift: table.lift.as_ref().filter(|l| crate::cfd_interp::lift_usable(l)).map(|l| LiftInfo {
            points: l.points.len(),
            backend: l.backend.clone(),
            solved_at: l.solved_at,
            bands: l.bands,
        }),
        scaled_below,
        notes,
    }
}

/// A table of the output's numbers: the table view and the CSV share it.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    /// Column headings (with units).
    pub headers: Vec<String>,
    /// Rows of preformatted cells.
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// The table as CSV (comma-separated, headings first, cells quoted when they contain a comma).
    pub fn csv(&self) -> String {
        let cell = |s: &String| if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.clone() };
        let line = |cells: &[String]| cells.iter().map(cell).collect::<Vec<_>>().join(",");
        let mut out = line(&self.headers);
        for row in &self.rows {
            out.push('\n');
            out.push_str(&line(row));
        }
        out.push('\n');
        out
    }
}

fn s(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}")
}

impl Output {
    /// Whether the margin, CP and `CNα` come from the 3D Euler solve (the labels then say `· CFD (3D)`).
    #[cfg(feature = "cfd")]
    pub fn lift_3d(&self) -> bool {
        self.cfd.as_ref().is_some_and(|c| c.lift.is_some())
    }

    /// What the output has to say in the method line: the samples it holds.
    pub fn points_text(&self) -> String {
        let n = self.runs.first().map_or(0, |r| match &r.data {
            #[cfg(feature = "cfd")]
            Data::Mach(p) => self.cfd.as_ref().map_or(p.len(), |c| c.nodes),
            #[cfg(not(feature = "cfd"))]
            Data::Mach(p) => p.len(),
            Data::Altitude(c) => c.first().map_or(0, |c| c.points.len()),
            Data::Alpha(p) => p.len(),
            Data::Flutter(f) => f.as_ref().map_or(0, |f| f.trace.points.len()),
            Data::Dispersion(d) => d.as_ref().map_or(0, |d| d.landings.len()),
        });
        match self.analysis {
            Analysis::Aerodynamics | Analysis::Drag => {
                let aoa = if self.method == Method::Barrowman { 0.0 } else { self.conditions.alpha.to_degrees() };
                format!("{n} Mach points at α {aoa:.1}°")
            }
            Analysis::Altitude => {
                let curves = self.runs.first().map_or(0, |r| if let Data::Altitude(c) = &r.data { c.len() } else { 0 });
                let aoa = self.conditions.alpha.to_degrees();
                format!("{n} Mach points × {curves} altitudes at α {aoa:.1}°")
            }
            Analysis::Stability => format!("{n} AoA points at Mach {:.2}", self.conditions.mach_fixed),
            Analysis::Flutter => format!("{n} flight samples"),
            Analysis::Dispersion => format!("{n} runs per configuration"),
            Analysis::Optimize => String::new(),
        }
    }

    /// The numbers as a table in `units`: stations in the length unit, altitudes and landing offsets in the altitude unit, speeds
    /// in the speed unit (each heading names its unit), angles in degrees. A column's decimals follow its unit.
    pub fn table(&self, units: UnitSystem) -> Table {
        let q = |quantity: Quantity, si: f64, extra: usize| {
            let unit = quantity.unit_for(units);
            format!("{:.*}", unit.decimals + extra, unit.from_si(si))
        };
        let sym = |quantity: Quantity| quantity.unit_for(units).symbol;
        let mut rows = Vec::new();
        let headers: Vec<String> = match self.analysis {
            Analysis::Aerodynamics | Analysis::Drag => {
                for run in &self.runs {
                    let Data::Mach(points) = &run.data else { continue };
                    let cg = run.cg(self.conditions.burnout);
                    for p in points {
                        let other = p.drag.protuberances;
                        rows.push(vec![
                            run.name.clone(),
                            s(p.mach, 3),
                            s(p.margin_cal, 3),
                            q(Quantity::Length, p.cp, 1),
                            q(Quantity::Length, cg, 1),
                            s(p.cn_alpha, 3),
                            s(p.drag.total, 3),
                            s(p.drag.friction, 3),
                            s(p.drag.pressure, 3),
                            s(p.drag.base, 3),
                            s(p.drag.fins, 3),
                            s(other, 3),
                        ]);
                    }
                }
                let length = sym(Quantity::Length);
                vec![
                    "Configuration".to_string(),
                    "Mach".to_string(),
                    "Margin (cal)".to_string(),
                    format!("CP ({length})"),
                    format!("CG ({length})"),
                    "CNa (/rad)".to_string(),
                    "Cd".to_string(),
                    "Cd skin".to_string(),
                    "Cd press".to_string(),
                    "Cd base".to_string(),
                    "Cd fins".to_string(),
                    "Cd other".to_string(),
                ]
            }
            Analysis::Altitude => return self.altitude_table(units),
            Analysis::Stability => {
                for run in &self.runs {
                    let Data::Alpha(points) = &run.data else { continue };
                    let cg = run.cg(self.conditions.burnout);
                    for p in points {
                        rows.push(vec![
                            run.name.clone(),
                            s(p.alpha.to_degrees(), 2),
                            s(p.margin_cal, 3),
                            q(Quantity::Length, p.cp, 1),
                            q(Quantity::Length, cg, 1),
                            s(p.cn_alpha, 3),
                            s(p.cn, 4),
                            s(p.drag.total, 4),
                        ]);
                    }
                }
                let length = sym(Quantity::Length);
                vec![
                    "Configuration".to_string(),
                    "AoA (deg)".to_string(),
                    "Margin (cal)".to_string(),
                    format!("CP ({length})"),
                    format!("CG ({length})"),
                    "CNa (/rad)".to_string(),
                    "CN".to_string(),
                    "Cd".to_string(),
                ]
            }
            Analysis::Flutter => {
                for run in &self.runs {
                    let Data::Flutter(Some(f)) = &run.data else { continue };
                    for p in &f.trace.points {
                        let m = p.margin();
                        rows.push(vec![
                            run.name.clone(),
                            s(p.t, 2),
                            q(Quantity::Altitude, p.altitude, 0),
                            q(Quantity::Velocity, p.speed, 0),
                            s(p.mach, 3),
                            q(Quantity::Velocity, p.flutter_velocity, 0),
                            if m.is_finite() { s(m, 2) } else { "-".to_string() },
                            f.stocks[p.governing.min(f.stocks.len() - 1)].name.clone(),
                        ]);
                    }
                }
                vec![
                    "Configuration".to_string(),
                    "Time (s)".to_string(),
                    format!("Altitude ({})", sym(Quantity::Altitude)),
                    format!("Velocity ({})", sym(Quantity::Velocity)),
                    "Mach".to_string(),
                    format!("Flutter velocity ({})", sym(Quantity::Velocity)),
                    "Flutter margin".to_string(),
                    "Governing fin set".to_string(),
                ]
            }
            Analysis::Dispersion => {
                for run in &self.runs {
                    let Data::Dispersion(Some(d)) = &run.data else { continue };
                    for (landing, apogee) in d.landings.iter().zip(&d.apogees) {
                        rows.push(vec![
                            run.name.clone(),
                            q(Quantity::Altitude, landing[0], 1),
                            q(Quantity::Altitude, landing[1], 1),
                            q(Quantity::Altitude, *apogee, 1),
                        ]);
                    }
                }
                vec![
                    "Configuration".to_string(),
                    format!("Landing east ({})", sym(Quantity::Altitude)),
                    format!("Landing north ({})", sym(Quantity::Altitude)),
                    format!("Apogee ({})", sym(Quantity::Altitude)),
                ]
            }
            Analysis::Optimize => Vec::new(),
        };
        Table { headers, rows }
    }
}

/// How an altitude reads in a heading or a legend: `3000 m` (`9843 ft`), the launch site as `site 1400 m`.
pub fn altitude_label(curve: &AltitudeCurve, units: UnitSystem) -> String {
    let unit = Quantity::Altitude.unit_for(units);
    let at = format!("{:.0} {}", unit.from_si(curve.altitude), unit.symbol);
    if curve.site {
        format!("site {at}")
    } else {
        at
    }
}

impl Output {
    /// The Altitude analysis as the Mach × altitude table the export writes: one row per configuration and Mach number, then a column per altitude for each of Cd
    /// power-off, Cd power-on (only when a configuration has a motor in its first stage; blank for one that has none), `CNα` and the CP station. A configuration without
    /// a launch site leaves that altitude's cells blank.
    fn altitude_table(&self, units: UnitSystem) -> Table {
        let unit = Quantity::Length.unit_for(units);
        fn curves(run: &Run) -> &[AltitudeCurve] {
            match &run.data {
                Data::Altitude(c) => c.as_slice(),
                _ => &[],
            }
        }
        // The altitudes of every run, lowest first, the launch site after a standard altitude it equals.
        let mut columns: Vec<AltitudeCurve> = Vec::new();
        for c in self.runs.iter().flat_map(curves) {
            if !columns.iter().any(|k| k.site == c.site && (k.altitude - c.altitude).abs() < 1e-6) {
                columns.push(AltitudeCurve { points: Vec::new(), cd_power_on: None, ..c.clone() });
            }
        }
        columns.sort_by(|a, b| a.altitude.total_cmp(&b.altitude).then(a.site.cmp(&b.site)));
        let any_power_on = self.runs.iter().flat_map(curves).any(|c| c.cd_power_on.is_some());
        let mut headers = vec!["Configuration".to_string(), "Mach".to_string()];
        let mut group = |name: String| headers.extend(columns.iter().map(|c| format!("{name} @ {}", altitude_label(c, units))));
        group("Cd power-off".to_string());
        if any_power_on {
            group("Cd power-on".to_string());
        }
        group("CNa (/rad)".to_string());
        group(format!("Xcp ({})", unit.symbol));
        let mut rows = Vec::new();
        for run in &self.runs {
            let mine = curves(run);
            let at = |c: &AltitudeCurve| mine.iter().find(|m| m.site == c.site && (m.altitude - c.altitude).abs() < 1e-6);
            let Some(first) = mine.first() else { continue };
            for i in 0..first.points.len() {
                let mut row = vec![run.name.clone(), s(first.points[i].mach, 3)];
                let mut cells = |f: &dyn Fn(&AltitudeCurve) -> Option<String>| row.extend(columns.iter().map(|c| at(c).and_then(f).unwrap_or_default()));
                cells(&|c| Some(s(c.points[i].drag.total, 4)));
                if any_power_on {
                    cells(&|c| c.cd_power_on.as_ref().map(|v| s(v[i], 4)));
                }
                cells(&|c| Some(s(c.points[i].cn_alpha, 3)));
                cells(&|c| Some(format!("{:.*}", unit.decimals + 1, unit.from_si(c.points[i].cp))));
                rows.push(row);
            }
        }
        Table { headers, rows }
    }
}

#[cfg(feature = "cfd")]
/// `BOWSHOCK_CFD_RESTRICT=1.0,1.7` (a diagnostic, for measuring a part of the table through the app): the Mach range a new analysis starts with, and the 3D angles
/// start off (see [`restricted_range`] users). Unset or malformed: `None`.
pub fn restricted_range() -> Option<(f64, f64)> {
    let v = std::env::var("BOWSHOCK_CFD_RESTRICT").ok()?;
    let (a, b) = v.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &[u8] = include_bytes!("../../bowshock/assets/examples/hpr_l1_cert.bowshock");

    fn example_jobs() -> Vec<ConfigJob> {
        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap().0
    }

    fn run(analysis: Analysis, method: Method, conditions: Conditions) -> Output {
        compute(&Request {
            analysis,
            method,
            conditions,
            jobs: example_jobs(),
            bands: Default::default(),
            #[cfg(feature = "cfd")]
            cfd: None,
            #[cfg(feature = "cfd")]
            drag_tables: Vec::new(),
        })
    }

    #[test]
    fn flutter_covers_each_fin_copy_with_its_overrides() {
        let mut rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let motors = MotorDb::bundled();
        let n = |r: &Rocket| jobs(r, &motors, Phase::Full).unwrap().0[0].clone();
        let before = n(&rocket);
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin() && r.count > 1).unwrap().id;
        assert!(rocket.unlink_field(fins, 1, bowshock_model::RadialField::Span));
        let span = rocket.instance_dim(fins, 1, bowshock_model::Dim::Span).unwrap();
        rocket.set_instance_dim(fins, 1, bowshock_model::Dim::Span, span * 2.0).unwrap();
        let after = n(&rocket);
        assert_eq!(after.vehicle.fin_sets.len(), before.vehicle.fin_sets.len() + 1);
        assert_eq!(after.stocks.len(), after.vehicle.fin_sets.len());
        let worst = |j: &ConfigJob| flutter(j).unwrap().min_margin();
        assert!(worst(&after) < worst(&before), "{} vs {}", worst(&after), worst(&before));
    }

    #[cfg(feature = "cfd")]
    #[test]
    fn the_cfd_info_says_when_the_range_starts_below_the_first_node() {
        use bowshock_model::{CfdPoint, CfdQuality};
        let point = |mach: f64| CfdPoint {
            mach,
            cd: 0.5,
            friction: 0.1,
            pressure: 0.1,
            base: 0.1,
            fins: 0.1,
            other: 0.1,
            interference: 0.0,
            quality: CfdQuality::Converged,
            restart: None,
        };
        let table = CfdTable {
            key: 1,
            geometry: 1,
            stage: 1,
            solved_at: 0,
            solve_seconds: 1.0,
            bands: false,
            backend: "CPU".into(),
            fallback: None,
            altitude: 0.0,
            notes: Vec::new(),
            points: vec![point(0.3), point(1.0), point(2.0)],
            grid: CfdGrid::Coarse,
            lift: None,
            boattail: false,
            power_on: None,
        };
        let info = |mach: (f64, f64)| cfd_info(&table, Analysis::Drag, &Conditions { mach, ..Conditions::default() });
        let low = info((0.1, 2.0));
        assert_eq!(low.scaled_below, Some(0.3));
        assert!(low.notes.iter().any(|n| n.starts_with("Below Mach 0.30")) && !low.notes.iter().any(|n| n.contains("plots stop")));
        assert_eq!(info((0.3, 2.0)).scaled_below, None);
        let both = info((0.1, 3.0));
        assert_eq!(both.notes.len(), 2);
    }

    #[test]
    fn mach_sweep_matches_the_balance_and_has_a_transonic_drag_rise() {
        let out = run(Analysis::Aerodynamics, Method::Extended, Conditions::default());
        let Data::Mach(points) = &out.runs[0].data else { panic!() };
        assert_eq!(points.len(), mach_grid((0.1, 3.0)).len());
        assert!(points.len() >= 120, "dense enough for smooth curves: {}", points.len());
        assert!((points[0].mach - 0.1).abs() < 1e-12 && (points.last().unwrap().mach - 3.0).abs() < 1e-9);
        // The margin at Mach 0.3 equals the status strip's (same CP, same CG).
        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let balance = from_model::balance(&rocket, &MotorDb::bundled(), Phase::Full, BALANCE_MACH, 0.0, true).unwrap();
        let at = mach_at(points, BALANCE_MACH).unwrap();
        assert!((at.margin_cal - balance.margin_cal).abs() < 0.05, "{} vs {}", at.margin_cal, balance.margin_cal);
        // Drag rises through the transonic range (Niskanen 2009, section 3.4) and the parts sum to the total.
        let peak = points.iter().max_by(|a, b| a.drag.total.total_cmp(&b.drag.total)).unwrap();
        assert!(peak.mach > 0.8 && peak.mach < 1.6, "peak Cd at Mach {}", peak.mach);
        assert!(peak.drag.total > 1.3 * points[0].drag.total);
        let d = peak.drag;
        assert!((d.friction + d.pressure + d.base + d.fins + d.protuberances - d.total).abs() < 1e-9);
    }

    #[test]
    fn true_barrowman_is_its_own_method_at_zero_angle() {
        let cond = Conditions { alpha: 8f64.to_radians(), mach: (0.3, 0.3), ..Conditions::default() };
        let at = |m: Method, c: Conditions| match &run(Analysis::Aerodynamics, m, c).runs[0].data {
            Data::Mach(p) => p[0].clone(),
            _ => panic!(),
        };
        let (b, ext) = (at(Method::Barrowman, cond), at(Method::Extended, Conditions { alpha: 0.0, ..cond }));
        assert_eq!(b, at(Method::Barrowman, Conditions { alpha: 0.0, ..cond }), "the angle is ignored");
        assert_ne!(b.cn_alpha, ext.cn_alpha);
        assert!(b.cn_alpha > 0.0 && b.drag.total > 0.0);
        eprintln!(
            "M0.3 example: Barrowman CNa {:.3} CP {:.4} CD {:.4}; Extended CNa {:.3} CP {:.4} CD {:.4}",
            b.cn_alpha, b.cp, b.drag.total, ext.cn_alpha, ext.cp, ext.drag.total
        );
    }

    #[test]
    fn rougher_finish_has_more_skin_friction() {
        let at = |finish| {
            let out = run(Analysis::Aerodynamics, Method::Extended, Conditions { finish, mach: (0.5, 0.5), ..Conditions::default() });
            match &out.runs[0].data {
                Data::Mach(p) => p[0].drag.friction,
                _ => panic!(),
            }
        };
        assert!(at(FinishChoice::All(Finish::Rough)) > at(FinishChoice::All(Finish::Polished)));
        // A custom roughness is flown as the roughness it says: 500 µm custom is the Rough preset, and the custom ones are ordered.
        assert_eq!(at(FinishChoice::All(Finish::Custom(500_000))), at(FinishChoice::All(Finish::Rough)));
        assert!(at(FinishChoice::All(Finish::Custom(60_000))) > at(FinishChoice::All(Finish::Custom(2_000))));
        assert_eq!(FinishChoice::All(Finish::Custom(60_000)).to_string(), "Custom (60 µm)");
        assert_eq!(FinishChoice::All(Finish::RegularPaint).to_string(), "Regular paint · 20 µm");
    }

    #[test]
    fn flutter_velocity_is_positive_and_the_margin_follows_it() {
        let out = run(Analysis::Flutter, Method::Extended, Conditions::default());
        let Data::Flutter(Some(f)) = &out.runs[0].data else { panic!("the example has fins") };
        assert!(f.trace.points.iter().all(|p| p.flutter_velocity > 50.0 && p.flutter_velocity.is_finite()));
        assert!(f.trace.points.iter().map(|p| p.speed).fold(0.0, f64::max) > 100.0, "the example flies fast");
        assert!((f.min_margin() - f.trace.worst().flutter_velocity / f.trace.worst().speed).abs() < 1e-12);
        // Hand check of the example's G10 fins (root 120 mm, tip 50 mm, 76 mm span, 3.18 mm; G 4.14 GPa): plywood of the same size
        // (G 0.85 GPa) flutters at about 169 m/s at Mach 0.53 against the rocket's 181 m/s; V_f scales with sqrt(G), so G10 gives
        // about 373 m/s there, a margin of about 2.1.
        assert!((1.9..2.4).contains(&f.min_margin()), "{}", f.min_margin());
    }

    #[test]
    fn monte_carlo_lands_near_the_nominal_flight() {
        let out = run(Analysis::Dispersion, Method::Extended, Conditions { runs: 20, ..Conditions::default() });
        let Data::Dispersion(Some(d)) = &out.runs[0].data else { panic!("the example flies") };
        assert_eq!(d.landings.len(), 20);
        assert!(d.stats.apogee_mean > 500.0, "{}", d.stats.apogee_mean);
        // The aerodynamic model-form draw spreads the apogee by about 13 % (one sigma): every run within 4 sigma of the mean.
        assert!(d.apogees.iter().all(|a| (*a - d.stats.apogee_mean).abs() < 0.55 * d.stats.apogee_mean));
        assert!(!d.nominal.is_empty());
        assert!(d.bodies.is_empty(), "the single-stage example releases no body: {:?}", d.bodies.iter().map(|b| &b.name).collect::<Vec<_>>());
        // The spread of the main landings computed here is the simulator's.
        let (ours, sim) = (Spread::of(&d.landings), Spread::from(&d.stats));
        for (a, b) in [(ours.mean[0], sim.mean[0]), (ours.std[1], sim.std[1]), (ours.ellipse_major, sim.ellipse_major), (ours.cep50, sim.cep50)] {
            assert!((a - b).abs() < 1e-9, "{a} vs {b}");
        }
    }

    #[test]
    fn monte_carlo_of_a_two_stage_rocket_scatters_the_booster() {
        let rocket = Rocket::from_bytes(include_bytes!("../../bowshock/assets/examples/two_stage.bowshock")).unwrap();
        let jobs = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap().0;
        let conditions = Conditions { runs: 12, ..Conditions::default() };
        let out = compute(&Request {
            analysis: Analysis::Dispersion,
            method: Method::Extended,
            conditions,
            jobs,
            bands: Default::default(),
            #[cfg(feature = "cfd")]
            cfd: None,
            #[cfg(feature = "cfd")]
            drag_tables: Vec::new(),
        });
        let Data::Dispersion(Some(d)) = &out.runs[0].data else { panic!("the two-stage example flies") };
        let booster = d.bodies.iter().find(|b| b.name == "Booster").unwrap_or_else(|| panic!("{:?}", d.bodies.iter().map(|b| &b.name).collect::<Vec<_>>()));
        assert_eq!(booster.landings.len(), 12);
        assert!(!booster.nominal.is_empty(), "the nominal flight drops the booster too");
        let s = booster.spread;
        assert!([s.mean[0], s.mean[1], s.std[0], s.std[1], s.ellipse_major, s.ellipse_minor, s.cep50].iter().all(|v| v.is_finite()), "{s:?}");
        assert!(s.ellipse_major >= s.ellipse_minor && s.cep50 > 0.0, "{s:?}");
    }

    #[cfg(feature = "cfd")]
    #[test]
    fn dispersion_uses_cfd_drag_table() {
        use bowshock_model::{CfdGrid, CfdPoint, CfdQuality};
        let point = |mach| CfdPoint {
            mach,
            cd: 1.8,
            friction: 0.4,
            pressure: 0.8,
            base: 0.4,
            fins: 0.2,
            other: 0.0,
            interference: 0.0,
            quality: CfdQuality::Converged,
            restart: None,
        };
        let cfd_table = CfdTable {
            key: 1,
            geometry: 1,
            stage: 1,
            solved_at: 0,
            solve_seconds: 0.0,
            bands: false,
            backend: "CPU".to_string(),
            fallback: None,
            altitude: 0.0,
            notes: Vec::new(),
            points: [0.1, 0.5, 1.0, 2.0, 3.0].into_iter().map(point).collect(),
            grid: CfdGrid::Coarse,
            lift: None,
            boattail: false,
            power_on: None,
        };
        let drag_table = DragTable::from_cfd(&cfd_table, None);
        let conditions = Conditions { runs: 16, ..Conditions::default() };
        let request = |method, cfd: Option<Arc<CfdTable>>, drag_tables| Request {
            analysis: Analysis::Dispersion,
            method,
            conditions,
            jobs: example_jobs(),
            bands: Default::default(),
            cfd,
            drag_tables,
        };
        let scatter_of = |out: Output| match out.runs[0].data.clone() {
            Data::Dispersion(Some(d)) => d,
            _ => panic!("the example flies"),
        };
        let ext = scatter_of(compute(&request(Method::Extended, None, Vec::new())));
        let cfd = scatter_of(compute(&request(Method::CfdTable, Some(Arc::new(cfd_table)), vec![Some(drag_table)])));
        let apogee = |s: &Scatter| s.nominal.iter().map(|p| p.3).fold(0.0, f64::max);
        assert!(apogee(&cfd) < apogee(&ext), "{} vs {}", apogee(&cfd), apogee(&ext));
        assert!(cfd.stats.apogee_mean < ext.stats.apogee_mean, "{} vs {}", cfd.stats.apogee_mean, ext.stats.apogee_mean);
    }

    #[test]
    fn every_configuration_is_a_run_and_the_table_matches() {
        let mut rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let before = rocket.configurations().len();
        let copy = rocket.duplicate_configuration(rocket.active_config_id()).unwrap();
        assert!(rocket.configuration(copy).is_some());
        let (jobs, left) = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
        assert_eq!((jobs.len(), left), (before + 1, Left::default()));
        let out = compute(&Request {
            analysis: Analysis::Aerodynamics,
            method: Method::Extended,
            conditions: Conditions::default(),
            jobs,
            bands: Default::default(),
            #[cfg(feature = "cfd")]
            cfd: None,
            #[cfg(feature = "cfd")]
            drag_tables: Vec::new(),
        });
        let table = out.table(UnitSystem::MM_G_S);
        assert_eq!(table.rows.len(), out.runs.len() * mach_grid((0.1, 3.0)).len());
        assert!(table.rows.iter().all(|r| r.len() == table.headers.len()));
        assert!(table.csv().lines().count() == table.rows.len() + 1);
        // The CSV follows the unit set: stations in inches, the headings say so.
        let inch = out.table(UnitSystem::MM_G_S.with(bowshock_ui::units::Family::Length, "in"));
        assert_eq!(&inch.headers[3..5], ["CP (in)", "CG (in)"]);
        assert_eq!(&table.headers[3..5], ["CP (mm)", "CG (mm)"]);
        let (mm, ins): (f64, f64) = (table.rows[0][3].parse().unwrap(), inch.rows[0][3].parse().unwrap());
        assert!((mm / 25.4 - ins).abs() < 0.01, "{mm} mm vs {ins} in");
    }

    #[test]
    fn a_configuration_whose_motor_is_unknown_is_skipped_with_a_note() {
        let mut rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let copy = rocket.duplicate_configuration(rocket.active_config_id()).unwrap();
        let slots: Vec<_> = rocket.configuration(copy).unwrap().motors.clone();
        for slot in slots {
            if let Some(mut m) = slot.motor {
                m.designation = "ZZZ999".to_string();
                rocket.set_motor(copy, slot.mount, Some(m)).unwrap();
            }
        }
        let (_, left) = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
        assert_eq!(left.skipped.len(), 1);
        let note = left.skipped_note().unwrap();
        assert!(note.starts_with("1 configuration skipped: ") && note.ends_with("(motor not found)"), "{note}");
    }

    #[test]
    fn jobs_are_named_like_the_status_strip() {
        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let (jobs, _) = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
        for job in &jobs {
            assert_eq!(Some(&job.name), rocket.configuration_name(job.id).as_ref());
        }
    }

    #[test]
    fn an_empty_rocket_has_no_jobs() {
        assert!(jobs(&Rocket::default(), &MotorDb::bundled(), Phase::Full).is_err());
    }

    #[test]
    fn csv_quotes_cells_with_commas() {
        let t = Table { headers: vec!["a".into(), "b".into()], rows: vec![vec!["x, y".into(), "z".into()]] };
        assert_eq!(t.csv(), "a,b\n\"x, y\",z\n");
    }

    fn altitude_run(conditions: Conditions) -> Output {
        run(Analysis::Altitude, Method::Extended, conditions)
    }

    fn curves(out: &Output) -> &[AltitudeCurve] {
        match &out.runs[0].data {
            Data::Altitude(c) => c,
            _ => panic!("not an altitude run"),
        }
    }

    #[test]
    fn skin_friction_follows_the_reynolds_number_down_with_altitude() {
        let finish = FinishChoice::All(Finish::Polished);
        let out = altitude_run(Conditions { mach: (0.5, 0.5), finish, ..Conditions::default() });
        let curves = curves(&out);
        assert_eq!(curves.iter().map(|c| c.altitude).collect::<Vec<_>>(), ALTITUDES.to_vec(), "the standard altitudes, lowest first");
        let std = Atmosphere::standard();
        let re = |h: f64| {
            let air = std.at_agl(h);
            0.5 * air.speed_of_sound / air.kinematic_viscosity()
        };
        let (low, high) = (&curves[0].points[0], &curves[4].points[0]);
        // Thinner air is a lower Reynolds number, and a turbulent flat plate's friction coefficient grows as Re falls: Cf ~ Re^-0.2 (Prandtl's power law) with the
        // log laws (Schoenherr, Prandtl-Schlichting) a little flatter over these Re. So the same body at the same Mach number has more friction (and more Cd) aloft.
        let exponent = (high.drag.friction / low.drag.friction).ln() / (re(12_000.0) / re(0.0)).ln();
        assert!(re(12_000.0) < 0.4 * re(0.0), "the air is much thinner at 12 km");
        assert!(
            (-0.25..=-0.12).contains(&exponent),
            "friction scales as Re^{exponent:.3}: turbulent plates run from -0.2 (power law) to about -0.15 (log laws) at these Reynolds numbers"
        );
        assert!(high.drag.total > low.drag.total, "Cd {} at 12 km against {} at the ground", high.drag.total, low.drag.total);
        // The part of Cd that moves is the friction: the pressure and base terms are Mach-only subsonically.
        let moved = high.drag.total - low.drag.total;
        let friction = high.drag.friction - low.drag.friction;
        assert!((moved - friction).abs() < 0.35 * friction.abs(), "Cd moved {moved:.5}, friction {friction:.5}");
        // Cd rises monotonically with altitude at this Mach number.
        assert!(curves.windows(2).all(|w| w[1].points[0].drag.total > w[0].points[0].drag.total));
        // The normal force slope is a Mach-number matter, not an altitude one.
        assert!((high.cn_alpha - low.cn_alpha).abs() < 0.05 * low.cn_alpha, "{} vs {}", high.cn_alpha, low.cn_alpha);
    }

    #[test]
    fn the_export_is_a_mach_by_altitude_table_with_a_power_on_group_when_the_motor_is_known() {
        let cond = Conditions { mach: (0.3, 1.5), site: Some((1400.0, 295.0)), ..Conditions::default() };
        let out = altitude_run(cond);
        let curves = curves(&out);
        assert_eq!(curves.len(), ALTITUDES.len() + 1, "the launch site is one more curve");
        assert_eq!(curves.iter().filter(|c| c.site).count(), 1);
        assert!(curves.windows(2).all(|w| w[0].altitude <= w[1].altitude));
        assert!(curves.iter().all(|c| c.cd_power_on.as_ref().is_some_and(|v| v.len() == c.points.len())), "the example flies on a motor");
        let table = out.table(UnitSystem::M_KG_S);
        let n = curves.len();
        assert_eq!(table.headers.len(), 2 + 4 * n);
        assert_eq!(&table.headers[..3], ["Configuration", "Mach", "Cd power-off @ 0 m"]);
        for header in ["Cd power-off @ 12000 m", "Cd power-on @ site 1400 m", "CNa (/rad) @ 6000 m", "Xcp (m) @ 3000 m"] {
            assert!(table.headers.iter().any(|h| h == header), "{header} in {:?}", table.headers);
        }
        assert_eq!(table.rows.len(), mach_grid((0.3, 1.5)).len());
        assert!(table.rows.iter().all(|r| r.len() == table.headers.len() && r.iter().all(|c| !c.is_empty())));
        let csv = table.csv();
        assert_eq!(csv.lines().count(), table.rows.len() + 1);
        assert!(csv.lines().next().unwrap().starts_with("Configuration,Mach,Cd power-off @ 0 m,"));
    }

    #[test]
    fn a_site_on_a_standard_altitude_adds_no_curve_and_a_motorless_rocket_has_no_power_on() {
        let out = altitude_run(Conditions { mach: (0.3, 0.6), site: Some((20.0, 288.15)), ..Conditions::default() });
        assert_eq!(curves(&out).len(), ALTITUDES.len(), "a standard-day site at sea level is the 0 m curve");
        let mut job = example_jobs().remove(0);
        job.vehicle.stages.iter_mut().for_each(|s| s.motor = None);
        let out = compute(&Request {
            analysis: Analysis::Altitude,
            method: Method::Extended,
            conditions: Conditions { mach: (0.3, 0.6), ..Conditions::default() },
            jobs: vec![job],
            bands: Default::default(),
            #[cfg(feature = "cfd")]
            cfd: None,
            #[cfg(feature = "cfd")]
            drag_tables: Vec::new(),
        });
        assert!(curves(&out).iter().all(|c| c.cd_power_on.is_none()));
        let table = out.table(UnitSystem::M_KG_S);
        assert_eq!(table.headers.len(), 2 + 3 * ALTITUDES.len());
        assert!(!table.headers.iter().any(|h| h.contains("power-on")));
    }
}
