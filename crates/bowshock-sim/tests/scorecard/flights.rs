//! Flight validation: public rockets with a measured apogee, flown through the flight simulator on the build-up (`Extended`) drag, no CFD table.
//!
//! The fixtures are the JSON files of `crates/bowshock/assets/validation/flights/` (format and sources: the `README.md` there; inches, pounds, feet, degrees
//! Fahrenheit and mph as the RASAero II files give them). The CFD harness `bowshock-analyze/.../cfd/tests/flights.rs` reads the same files; the fixture-to-vehicle code
//! below follows it line by line (it cannot be shared without making `bowshock-sim` depend on serde derive and the cfd-gated crate depend on a test module).
//!
//! Optional `measured` keys, used when a fixture has them: `max_velocity_ft_s`, `max_mach`, `time_to_apogee_s`, each with `<key>_uncertainty`. A barometric
//! instrument (`measured.data` contains "barometric") reads pressure altitude above the pad, so the model's apogee is converted the way such an altimeter reads it
//! before the comparison (`indicated_above_pad` of the harness).
//!
//! The split of a flight is its listing in `tests/data/validation/flights.toml`: `training = [...]` are the ids already used while the build-up was developed
//! (the six first fixtures, DESIGN3D items 56-75); `sealed = [...]` are the flights kept out of every normal output (`run`, `level3`, the docs, the baseline) and flown
//! only by `scorecard --sealed` (`run_sealed`); every other fixture is `holdout`.

use std::path::{Path, PathBuf};

use bowshock_motors::{Motor, MotorDb};
use bowshock_sim::{
    simulate, Atmosphere, BodyKind, BodySegment, FinCrossSection, FinPlanform, FinSet, Labels, Launch, MassProps, NoseShape, Protuberance, SimInput, StageMass,
    StageMotor, ThrustCurve, Timing, Vehicle,
};
use serde_json::Value;

use super::registry::Split;
use super::stats::Band;

const IN: f64 = 0.0254;
const FT: f64 = 0.3048;
const LB: f64 = 0.453_592_37;
const MPH: f64 = 0.447_04;

/// `mass_provenance` of a fixture: where the mass the flight is flown at comes from.
/// * `launch_weight`: the launch weight of this flight as its flyer gave it (the RASAero II comparison flights);
/// * `dry_weighed`: the mass without motor weighed by the source, the launch weight being that plus the catalogue motor's loaded mass (the HMC course rockets);
/// * `design_file`: the mass of a design or simulation file; what the rocket weighed on the pad is not recorded (the `.ork` flights, Wildhorn).
pub const MASS_PROVENANCES: [&str; 3] = [LAUNCH_WEIGHT, "dry_weighed", "design_file"];
/// The provenance of the flights the second flight headline is computed on ([`FlightRow::recorded_launch_weight`]).
pub const LAUNCH_WEIGHT: &str = "launch_weight";

/// The names of the optional measured values in [`FlightRow::extras`].
const MAX_VELOCITY: &str = "max velocity";
const TIME_TO_APOGEE: &str = "time to apogee";

pub fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../bowshock/assets/validation/flights")
}

/// One flight's result.
#[derive(Clone, Debug)]
pub struct FlightRow {
    pub id: String,
    pub name: String,
    pub split: Split,
    pub motor: String,
    pub instrument: String,
    /// Measured apogee above the pad (ft) and the model's, as the instrument would read it (`predicted_ft`) and geometric.
    pub measured_ft: f64,
    pub predicted_ft: f64,
    /// The same flight at the design program's own setting, read like `predicted_ft`: every roughness at RASAero II's `Surface` setting of the fixture (`roughness_in`), or an
    /// `.ork` fixture's own per-part finishes; equal to it when the fixture has none or it equals the headline's. `None` in a stored local row from before this field.
    pub design_setting_ft: Option<f64>,
    pub geometric_ft: f64,
    pub peak_mach: f64,
    pub rasaero_ft: Option<f64>,
    /// Flown from a motor curve that exists only on the owner's machine (`BOWSHOCK_RASP_ENG`), or read from `flights-local.json`, the numbers of the last such run.
    pub local: bool,
    /// The fixture's own confidence in its geometry and weights (`confidence`), when it states one.
    pub confidence: String,
    /// `(name, unit, measured, predicted)` of the optional measured values.
    pub extras: Vec<(String, String, f64, f64)>,
    /// The fixture's `mass_provenance` (one of [`MASS_PROVENANCES`]; empty in a stored local row from before this field).
    pub mass_provenance: String,
    /// `(name, unit, logged, predicted, reason)` of the logged values that are shown for reference and not scored (`measured.peak_velocity_unscored`).
    pub reference: Vec<(String, String, f64, f64, String)>,
    /// The recovery phase against the log's (`measured.descent`, see `descent.rs`), for the fixtures that have one; separate from every apogee number above.
    pub descent: Option<super::descent::DescentRow>,
    /// Why `measured.descent` could not be evaluated (the fixture contradicts its own design); the apogee row is unaffected.
    pub descent_error: Option<String>,
}

impl FlightRow {
    /// Model against the measured apogee, percent.
    pub fn error_pct(&self) -> f64 {
        100.0 * (self.predicted_ft / self.measured_ft - 1.0)
    }

    /// The flight at the design program's setting against the measured apogee, percent.
    pub fn design_setting_error_pct(&self) -> Option<f64> {
        self.design_setting_ft.map(|p| 100.0 * (p / self.measured_ft - 1.0))
    }

    fn extra_error_pct(&self, name: &str) -> Option<f64> {
        self.extras.iter().find(|e| e.0 == name).map(|e| 100.0 * (e.3 / e.2 - 1.0))
    }

    /// Model against the measured peak speed (`max velocity`), percent, when the fixture has one.
    pub fn peak_speed_error_pct(&self) -> Option<f64> {
        self.extra_error_pct(MAX_VELOCITY)
    }

    /// Model against the measured time to apogee, percent, when the fixture has one.
    pub fn time_to_apogee_error_pct(&self) -> Option<f64> {
        self.extra_error_pct(TIME_TO_APOGEE)
    }

    pub fn band(&self) -> Band {
        Band::of(self.peak_mach)
    }

    /// Whether the launch weight of this flight was recorded for the flight (`mass_provenance: launch_weight`): the flights of the second headline.
    pub fn recorded_launch_weight(&self) -> bool {
        self.mass_provenance == LAUNCH_WEIGHT
    }
}

/// A fixture that could not be flown, with the reason.
#[derive(Clone, Debug)]
pub struct Skipped {
    pub id: String,
    pub reason: String,
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

fn need(v: &Value, key: &str, what: &str) -> Result<f64, String> {
    num(v, key).ok_or_else(|| format!("{what}: missing number `{key}`"))
}

fn nose_shape(s: &str) -> Result<NoseShape, String> {
    Ok(match s {
        "tangent-ogive" | "ogive" => NoseShape::TangentOgive,
        "conical" | "cone" => NoseShape::Conical,
        "von-karman" | "haack" => NoseShape::VonKarman,
        "elliptical" | "ellipsoid" => NoseShape::Elliptical,
        "parabolic" => NoseShape::Parabolic,
        s => return Err(format!("nose shape `{s}`")),
    })
}

fn find_motor<'a>(db: &'a MotorDb, designation: &str, manufacturer: &str) -> Result<&'a Motor, String> {
    let want = manufacturer.to_lowercase();
    db.motors
        .iter()
        .find(|x| x.common_name.to_lowercase().starts_with(&designation.to_lowercase()) && x.manufacturer.to_lowercase().contains(&want))
        .ok_or_else(|| format!("no motor {manufacturer} {designation} in the catalogue"))
}

/// The roughness of the headline flight, metres: the default finish, or the rocket's real skin when the fixture's source states it (`skin_roughness_in`, a
/// `Finish::Custom`). One rule for every fixture kind, `ork` ones included (their design program's own finishes are the extra flight, [`Setting::Design`]).
fn headline_roughness(f: &Value) -> f64 {
    match num(f, "skin_roughness_in") {
        Some(r) => bowshock_model::Finish::custom(r * IN).roughness(),
        None => bowshock_model::Finish::default().roughness(),
    }
}

/// Which finish a flight flies: the headline rule ([`headline_roughness`]) or the design program's own setting (RASAero II's `Surface` setting `roughness_in`, a
/// program setting, 0 for "Smooth (Zero Roughness)"; an `ork` fixture's own per-part finishes), which is the extra column only.
#[derive(Clone, Copy, PartialEq)]
enum Setting {
    Headline,
    Design,
}

/// RASAero II's setting of a fixture, metres; `None` when it has none (an `ork` fixture's setting is its parts' finishes, not one number).
fn design_roughness(f: &Value) -> Option<f64> {
    if f["kind"] == "ork" {
        return None;
    }
    Some(bowshock_model::Finish::custom(num(f, "roughness_in")? * IN).roughness())
}

/// The vehicle of a fixture: nose, sections in order, one fin set, the motor at the base, dry mass and balance from the launch weight and CG, the rail guide as two
/// buttons at 55 % and 85 % of the length (RASAero II's convention). It flies at the headline finish, or at every roughness RASAero II's setting (when the fixture has one) for [`Setting::Design`].
fn vehicle(f: &Value, db: &MotorDb, rasp: Option<&str>, setting: Setting) -> Result<Vehicle, String> {
    let rough = match setting {
        Setting::Design => design_roughness(f).unwrap_or_else(|| headline_roughness(f)),
        Setting::Headline => headline_roughness(f),
    };
    let nose = &f["nose"];
    let nose_len = need(nose, "length", "nose")? * IN;
    let mut body = vec![BodySegment {
        station: 0.0,
        length: nose_len,
        fore_radius: 0.0,
        aft_radius: 0.5 * need(nose, "diameter", "nose")? * IN,
        kind: BodyKind::Nose(nose_shape(nose["shape"].as_str().unwrap_or(""))?),
        tip_radius: num(nose, "blunt_radius").unwrap_or(0.0) * IN,
        roughness: rough,
        aft_bore_radius: 0.0,
    }];
    let mut x = nose_len;
    for (i, s) in f["body"].as_array().ok_or("missing `body`")?.iter().enumerate() {
        let what = format!("body[{i}]");
        let (fore, aft) = (0.5 * need(s, "fore_diameter", &what)? * IN, 0.5 * need(s, "aft_diameter", &what)? * IN);
        let length = need(s, "length", &what)? * IN;
        let kind = if (fore - aft).abs() < 1e-9 { BodyKind::Tube } else { BodyKind::Transition };
        body.push(BodySegment { station: x, length, fore_radius: fore, aft_radius: aft, kind, tip_radius: 0.0, roughness: rough, aft_bore_radius: 0.0 });
        x += length;
    }
    let length = x;
    let radius_at = |station: f64| body.iter().find(|s| station < s.aft_station() + 1e-9).map_or(0.0, |s| s.radius_at(station - s.station));
    let fin = &f["fins"];
    let (root, te_to_base) = (need(fin, "root_chord", "fins")? * IN, need(fin, "te_to_base", "fins")? * IN);
    let (te, le) = (length - te_to_base, length - te_to_base - root);
    let wedge = num(fin, "wedge_fraction").unwrap_or(0.0);
    let fin_set = FinSet {
        count: need(fin, "count", "fins")? as u32,
        station: le,
        body_radius: radius_at(0.5 * (le + te)),
        root_chord: root,
        tip_chord: need(fin, "tip_chord", "fins")? * IN,
        span: need(fin, "span", "fins")? * IN,
        sweep: need(fin, "sweep", "fins")? * IN,
        thickness: need(fin, "thickness", "fins")? * IN,
        cross_section: match fin["section"].as_str().unwrap_or("") {
            "rounded" => FinCrossSection::Rounded,
            "square" => FinCrossSection::Square,
            "airfoil" => FinCrossSection::Airfoil,
            "hexagonal" => FinCrossSection::Hexagonal(wedge.clamp(0.01, 0.5)),
            s => return Err(format!("fin section `{s}`")),
        },
        cant: 0.0,
        roughness: rough,
        planform: FinPlanform::Trapezoidal,
        mid_chord_cos: None,
        root_extent: None,
        angles: Vec::new(),
        parent: 0,
        bodies: 1,
    };

    let m = &f["motor"];
    let (designation, manufacturer) = (m["designation"].as_str().unwrap_or(""), m["manufacturer"].as_str().unwrap_or(""));
    let own;
    let motor = match m["file"].as_str() {
        // the fixture's own curve where the repository has it (a `pending/` fixture too: `qu8k` flies the thrust reduced from its flight's accelerometer record)
        Some(file) if own_motor_file(f).is_some() => {
            let mut one = MotorDb::default();
            let text = std::fs::read_to_string(dir().join(file)).map_err(|e| format!("{file}: {e}"))?;
            one.add_eng_str(&text).map_err(|e| format!("{file}: {e:?}"))?;
            own = one;
            own.motors.first().ok_or_else(|| format!("{file}: no motor"))?
        }
        // a `pending/` fixture flown from the local RASP file: the motor by designation
        _ if rasp.is_some() => {
            own = rasp_motor(rasp.expect("checked"), designation, f["notes"].as_str().unwrap_or(""))?;
            own.motors.first().ok_or_else(|| format!("no motor {designation} in the local RASP file"))?
        }
        Some(file) => return Err(format!("{file}: not in the repository")),
        None => find_motor(db, designation, manufacturer)?,
    };
    // the file's shape at the certified total impulse, as the app flies it (`Motor::flown_points`; the file as it is for a motor from a fixture's own file or the local RASP file)
    let points = motor.flown_points();
    let nozzle_diameter = num(f, "nozzle_diameter_in").filter(|&d| d > 0.0).map(|d| d * IN);
    let curve = ThrustCurve {
        points,
        propellant_mass: motor.propellant_mass,
        total_mass: motor.total_mass,
        length: motor.length,
        diameter: motor.diameter,
        nozzle_diameter,
    };
    let (launch_mass, cg) = (need(f, "launch_weight_lb", "fixture")? * LB, need(f, "cg_in", "fixture")? * IN);
    let dry = launch_mass - motor.total_mass;
    if dry <= 0.0 {
        return Err(format!("the launch weight {launch_mass:.2} kg is below the motor's {:.2} kg", motor.total_mass));
    }
    let dry_cg = (launch_mass * cg - motor.total_mass * (length - 0.5 * motor.length)) / dry;
    let reference_diameter = body.iter().map(|s| 2.0 * s.fore_radius.max(s.aft_radius)).fold(0.0, f64::max);
    let protuberances = f
        .get("rail_guide")
        .filter(|r| r.is_object())
        .map(|r| {
            let (height, diameter) = (num(r, "height").unwrap_or(0.0) * IN, num(r, "diameter").unwrap_or(0.0) * IN);
            [0.55, 0.85].map(|s| Protuberance::RailButton { station: s * length, height, diameter }).to_vec()
        })
        .unwrap_or_default();
    Ok(Vehicle {
        reference_diameter,
        body,
        fin_sets: vec![fin_set],
        tube_fins: Vec::new(),
        protuberances,
        stages: vec![StageMass {
            dry: MassProps { mass: dry, cg: dry_cg, i_long: 0.0, i_rot: 0.0 },
            fore_station: 0.0,
            aft_station: length,
            motor: Some(StageMotor { curve, mount_aft_station: length, ignition: Timing::LAUNCH, ejection_delay: None, tilt_lockout: None, lateral_r2: 0.0 }),
            separation: Timing::BURNOUT,
        }],
        labels: Labels::default(),
    })
}

/// The path of the fixture's own motor file (`motor.file`, relative to the flights folder) when the repository has it.
pub fn own_motor_file(f: &Value) -> Option<PathBuf> {
    f["motor"]["file"].as_str().map(|file| dir().join(file)).filter(|p| p.is_file())
}

fn launch(f: &Value) -> Result<Launch, String> {
    let s = &f["site"];
    // an `ork` fixture may not have recorded some of them (null): the standard day at sea level, a 1.5 m rail
    let ork = f["kind"] == "ork";
    let get = |key: &str, default: f64| if ork { Ok(num(s, key).unwrap_or(default)) } else { need(s, key, "site") };
    Ok(Launch {
        rail_length: get("rod_length_ft", 1.5 / FT)? * FT,
        angle_from_vertical: num(s, "rod_angle_deg").unwrap_or(0.0).to_radians(),
        site_altitude: get("altitude_ft", 0.0)? * FT,
        ground_temperature: (get("temperature_f", 59.0)? - 32.0) / 1.8 + 273.15,
        wind_speed: num(s, "wind_mph").unwrap_or(0.0) * MPH,
        ..Launch::default()
    })
}

/// The altitude a barometric altimeter reads (above the pressure at the pad) when the rocket is `z` metres above the pad in the atmosphere of the site: the ISA
/// height of the pressure ratio of the site's own hydrostatic column, `ln(p/p_pad) = -integral g0/(R T) dz`. Read from a table of the site ([`Altimeter`], built
/// on the first call for a site and kept: the descents read thousands of points); [`indicated_above_pad_direct`] beyond it.
pub fn indicated_above_pad(launch: &Launch, z: f64) -> f64 {
    use std::collections::HashMap;
    use std::sync::{Arc, LazyLock, Mutex, PoisonError};
    static SITES: LazyLock<Mutex<HashMap<(u64, u64), Arc<Altimeter>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let key = (launch.site_altitude.to_bits(), launch.ground_temperature.to_bits());
    let cached = SITES.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
    let alt = cached.unwrap_or_else(|| {
        let a = Arc::new(Altimeter::new(launch));
        SITES.lock().unwrap_or_else(PoisonError::into_inner).insert(key, a.clone());
        a
    });
    alt.indicated(z).unwrap_or_else(|| indicated_above_pad_direct(launch, z))
}

/// The site's column every [`Altimeter::STEP`] metres up to [`Altimeter::TOP`] above the pad: the cumulative `ln(p/p_pad)` (midpoint rule, the temperature of the
/// site's atmosphere) and `ln p` of the ISA at the same heights above the pad's altitude.
struct Altimeter {
    ln_ratio: Vec<f64>,
    isa_ln_p: Vec<f64>,
}

impl Altimeter {
    const STEP: f64 = 5.0;
    const TOP: f64 = 120_000.0;

    fn new(launch: &Launch) -> Altimeter {
        let atm = Atmosphere::new(launch.site_altitude, launch.ground_temperature);
        let isa = Atmosphere::standard();
        let site = launch.site_altitude;
        let n = (Self::TOP / Self::STEP) as usize;
        let mut ln_ratio = Vec::with_capacity(n + 1);
        let mut sum = 0.0;
        ln_ratio.push(0.0);
        for i in 0..n {
            sum -= 9.806_65 / 287.052_87 * Self::STEP / atm.at_msl(site + (i as f64 + 0.5) * Self::STEP).temperature;
            ln_ratio.push(sum);
        }
        // the ISA heights may run above the rocket's in a cold atmosphere: three times the column, as the bisection of the direct form allowed
        let isa_ln_p = (0..=3 * n).map(|i| isa.at_msl(site + i as f64 * Self::STEP).pressure.ln()).collect();
        Altimeter { ln_ratio, isa_ln_p }
    }

    /// The reading at `z`, `None` outside the table.
    fn indicated(&self, z: f64) -> Option<f64> {
        let at = |v: &[f64], x: f64| {
            let k = (x as usize).min(v.len() - 2);
            v[k] + (v[k + 1] - v[k]) * (x - k as f64)
        };
        let x = z / Self::STEP;
        if !(0.0..(self.ln_ratio.len() - 1) as f64).contains(&x) {
            return None;
        }
        let target = self.isa_ln_p[0] + at(&self.ln_ratio, x);
        // the ISA's ln p falls with height: the last point still above the target
        let j = self.isa_ln_p.partition_point(|&lp| lp >= target);
        if j == 0 || j >= self.isa_ln_p.len() {
            return None;
        }
        let (hi, lo) = (self.isa_ln_p[j - 1], self.isa_ln_p[j]);
        Some(((j - 1) as f64 + (hi - target) / (hi - lo)) * Self::STEP)
    }
}

#[test]
fn the_altimeter_table_reads_as_the_direct_integral() {
    for (alt_ft, temp_f) in [(0.0, 59.0), (4300.0, 95.0), (1300.0, 20.0)] {
        let launch = Launch { site_altitude: alt_ft * FT, ground_temperature: (temp_f - 32.0) / 1.8 + 273.15, ..Launch::default() };
        for z in [0.0, 3.7, 450.0, 3000.0, 18_000.0, 95_000.0] {
            let (table, direct) = (indicated_above_pad(&launch, z), indicated_above_pad_direct(&launch, z));
            assert!((table - direct).abs() < 0.01, "{alt_ft} ft, {temp_f} F, z {z}: {table} vs {direct}");
        }
    }
}

/// [`indicated_above_pad`] by direct integration (2000 midpoint steps) and bisection.
pub fn indicated_above_pad_direct(launch: &Launch, z: f64) -> f64 {
    let atm = Atmosphere::new(launch.site_altitude, launch.ground_temperature);
    let site = launch.site_altitude;
    let n = 2000;
    let dz = z / f64::from(n);
    let mut ln_ratio = 0.0;
    for i in 0..n {
        let t = atm.at_msl(site + (f64::from(i) + 0.5) * dz).temperature;
        ln_ratio -= 9.806_65 / 287.052_87 * dz / t;
    }
    let isa = Atmosphere::standard();
    let p = isa.at_msl(site).pressure * ln_ratio.exp();
    let (mut lo, mut hi) = (site, site + 3.0 * z + 1000.0);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if isa.at_msl(mid).pressure > p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi) - site
}

/// The ids of the `training` and `sealed` lists of `flights.toml`; every other flight is holdout.
#[derive(Clone, Debug, Default)]
pub struct SplitLists {
    pub training: Vec<String>,
    pub sealed: Vec<String>,
}

impl SplitLists {
    /// Reads `flights.toml` (no file: every flight is holdout).
    pub fn load() -> SplitLists {
        let path = super::registry::root().join("flights.toml");
        let Ok(text) = std::fs::read_to_string(&path) else { return SplitLists::default() };
        SplitLists::parse(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    pub fn parse(text: &str) -> Result<SplitLists, String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
        let list = |key: &str| -> Vec<String> {
            table.get(key).and_then(toml::Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
        };
        Ok(SplitLists { training: list("training"), sealed: list("sealed") })
    }

    /// The split of flight `id`; a flight listed in both lists is sealed (sealed wins, so a sealed flight cannot leak through the training list).
    pub fn split_of(&self, id: &str) -> Split {
        if self.sealed.iter().any(|s| s == id) {
            Split::Sealed
        } else if self.training.iter().any(|s| s == id) {
            Split::Training
        } else {
            Split::Holdout
        }
    }
}

/// The flight input of an `ork` fixture (`ork/README.md`): the OpenRocket design imported, the flight's motor configuration selected, the motors of the catalogue plus
/// the `.eng` files the fixture names.
fn ork_input(f: &Value, launch: &Launch, setting: Setting) -> Result<SimInput, String> {
    use bowshock_sim::from_model::{sim_input, Phase};
    let base = dir().join("ork");
    let file = f["ork"].as_str().ok_or("missing `ork`")?;
    let imp = bowshock_model::ork::import_file(base.join(file)).map_err(|e| format!("{file}: {e}"))?;
    let mut rocket = imp.rocket;
    let index = f["configuration"].as_u64().unwrap_or(0) as usize;
    let id = rocket.configurations().get(index).map(|c| c.id).ok_or_else(|| format!("{file}: no configuration {index}"))?;
    rocket.select_configuration(id);
    let mut db = MotorDb::default();
    for m in f["motors"].as_array().into_iter().flatten() {
        if let Some(eng) = m["file"].as_str() {
            db.load_eng_file(base.join(eng)).map_err(|e| format!("{eng}: {e:?}"))?;
        }
    }
    db.motors.extend(MotorDb::bundled().motors);
    let mut input = sim_input(&rocket, &db, Phase::Full, launch.clone()).map_err(|e| format!("{file}: {e}"))?;
    if setting == Setting::Headline {
        // the mass the rocket flew at, when a source states it (`flown.dry_mass_kg`: everything but the motor); the design's own mass stays in the design-setting flight
        if let Some(dry) = num(&f["flown"], "dry_mass_kg") {
            match input.vehicle.stages.as_mut_slice() {
                [stage] => stage.dry.mass = dry,
                _ => return Err(format!("{file}: `flown.dry_mass_kg` needs a single-stage rocket")),
            }
        }
        // every surface at the headline finish: body segments, fins and tube fins carry one; launch-lug bores keep the model's own constant (not a finish of the part)
        let r = headline_roughness(f);
        input.vehicle.body.iter_mut().for_each(|b| b.roughness = r);
        input.vehicle.fin_sets.iter_mut().for_each(|x| x.roughness = r);
        input.vehicle.tube_fins.iter_mut().for_each(|x| x.roughness = r);
    }
    Ok(input)
}

/// The flight input of a fixture at `setting` (see [`vehicle`], [`ork_input`]).
fn input_of(f: &Value, launch: &Launch, db: &MotorDb, rasp: Option<&str>, setting: Setting) -> Result<SimInput, String> {
    if f["kind"] == "ork" {
        ork_input(f, launch, setting)
    } else {
        Ok(SimInput::new(vehicle(f, db, rasp, setting)?, launch.clone(), Vec::new()))
    }
}

/// The flight input of a fixture as the scorecard flies it, its launch in `SimInput::launch` (`examples/flight_comparison.rs` flies fixtures with its own
/// variations of both). `rasp` is the text of the local RASP file for a `pending/` fixture.
pub fn input_for(f: &Value, db: &MotorDb, rasp: Option<&str>) -> Result<SimInput, String> {
    let launch = launch(f)?;
    input_of(f, &launch, db, rasp, Setting::Headline)
}

fn fly(f: &Value, db: &MotorDb, rasp: Option<&str>, lists: &SplitLists) -> Result<FlightRow, String> {
    let id = f["id"].as_str().ok_or("missing `id`")?.to_string();
    let launch = launch(f)?;
    let input = input_of(f, &launch, db, rasp, Setting::Headline)?;
    let summary = simulate(&input).summary;
    let geometric = summary.apogee;
    let measured = &f["measured"];
    let instrument = measured["instrument"].as_str().or_else(|| measured["data"].as_str()).unwrap_or("").to_string();
    let barometric = instrument.to_lowercase().contains("barometric");
    let read = |z: f64| if barometric { indicated_above_pad(&launch, z) } else { z };
    let indicated = read(geometric);
    // a fixture whose design program setting gives the same vehicle is the same flight: not flown twice
    let design_input = input_of(f, &launch, db, rasp, Setting::Design)?;
    let design_indicated = if design_input == input { indicated } else { read(simulate(&design_input).summary.apogee) };
    let mass_provenance = f["mass_provenance"]
        .as_str()
        .filter(|p| MASS_PROVENANCES.contains(p))
        .ok_or_else(|| format!("missing or unknown `mass_provenance` (one of {})", MASS_PROVENANCES.join(", ")))?
        .to_string();
    let (mut extras, mut reference) = (Vec::new(), Vec::new());
    // a logged peak speed that is not a measurement of the peak (`peak_velocity_unscored`: the reason) is kept for reference, with its Mach number, and not scored
    let unscored = measured["peak_velocity_unscored"].as_str().filter(|r| !r.is_empty());
    let mut speed = |name: &str, unit: &str, logged: f64, predicted: f64| match unscored {
        Some(reason) => reference.push((name.to_string(), unit.to_string(), logged, predicted, reason.to_string())),
        None => extras.push((name.to_string(), unit.to_string(), logged, predicted)),
    };
    if let Some(m) = num(measured, "max_velocity_ft_s").or_else(|| num(measured, "peak_velocity_fps")) {
        speed(MAX_VELOCITY, "ft/s", m, summary.max_velocity / FT);
    }
    if let Some(m) = num(measured, "max_mach").or_else(|| num(measured, "peak_mach")) {
        speed("max Mach", "", m, summary.max_mach);
    }
    if let Some(m) = num(measured, "time_to_apogee_s") {
        extras.push((TIME_TO_APOGEE.to_string(), "s".to_string(), m, summary.time_to_apogee));
    }
    let split = lists.split_of(&id);
    // the recovery phase: flown separately (the headline input is untouched), read the way the log's instrument reads
    let descent_read = |z: f64| {
        if f["measured"]["descent"]["datum"].as_str() == Some("barometric") {
            indicated_above_pad(&launch, z)
        } else {
            z
        }
    };
    let (descent, descent_error) = match super::descent::evaluate(f, &id, split, &input, geometric, &descent_read) {
        Ok(d) => (d, None),
        Err(e) => (None, Some(e)),
    };
    Ok(FlightRow {
        name: f["name"].as_str().unwrap_or(&id).to_string(),
        split,
        id,
        motor: match f["motors"].as_array().and_then(|m| m.first()) {
            Some(m) => format!("{} {}", m["manufacturer"].as_str().unwrap_or(""), m["designation"].as_str().unwrap_or("")),
            None => format!("{} {}", f["motor"]["manufacturer"].as_str().unwrap_or(""), f["motor"]["designation"].as_str().unwrap_or("")),
        },
        instrument,
        measured_ft: need(measured, "apogee_ft", "measured")?,
        predicted_ft: indicated / FT,
        design_setting_ft: Some(design_indicated / FT),
        geometric_ft: geometric / FT,
        peak_mach: summary.max_mach,
        local: rasp.is_some(),
        confidence: f["confidence"].as_str().unwrap_or("").to_string(),
        // `table_ft: 0` is the fixtures' placeholder for "RASAero II made no prediction"
        rasaero_ft: f.get("rasaero").and_then(|r| num(r, "table_ft")).filter(|&t| t > 0.0),
        extras,
        mass_provenance,
        reference,
        descent,
        descent_error,
    })
}

/// The text of the local RASP file (`BOWSHOCK_RASP_ENG`, RASAero II's own `rasp.eng`, which must not be redistributed), if the variable names a readable file.
fn local_rasp() -> Option<String> {
    let path = std::env::var_os("BOWSHOCK_RASP_ENG")?;
    match std::fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) => {
            eprintln!("BOWSHOCK_RASP_ENG {}: {e}", Path::new(&path).display());
            None
        }
    }
}

/// The motor `designation` of a RASP file's text, parsed alone (the whole file has entries the parser rejects). The RASP name may carry a suffix the fixture's
/// designation leaves out (`L1080BB` for `L1080`): the candidates are the blocks (header line to the next blank line) whose name starts with the designation; the
/// one whose full name the fixture's `notes` mention wins, else the first that parses.
fn rasp_motor(text: &str, designation: &str, notes: &str) -> Result<MotorDb, String> {
    let mut blocks: Vec<(String, String)> = Vec::new();
    let mut current: Option<(String, String)> = None;
    for line in text.lines() {
        let first = line.split_whitespace().next().unwrap_or("");
        let named =
            first.len() >= designation.len() && first.is_char_boundary(designation.len()) && first[..designation.len()].eq_ignore_ascii_case(designation);
        if current.is_none() && !line.starts_with(';') && named && line.split_whitespace().count() >= 7 {
            current = Some((first.to_string(), String::new()));
        }
        if let Some((_, block)) = current.as_mut() {
            if line.trim().is_empty() && !block.is_empty() {
                blocks.extend(current.take());
                continue;
            }
            block.push_str(line);
            block.push('\n');
        }
    }
    blocks.extend(current);
    let mut parsed = blocks.iter().filter_map(|(name, block)| {
        let mut db = MotorDb::default();
        db.add_eng_str(block).ok().map(|_| (name, db))
    });
    let all: Vec<_> = parsed.by_ref().collect();
    let pick = all.iter().position(|(name, _)| notes.contains(name.as_str())).unwrap_or(0);
    all.into_iter().nth(pick).map(|(_, db)| db).ok_or_else(|| format!("no motor {designation} in the local RASP file"))
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    paths.sort();
    paths
}

/// `tests/data/validation/flights-local.json`: our numbers of the last local run (`pending/` fixtures flown from the owner's RASP file), so that `docs/validation.md`
/// keeps them when the file is regenerated without one. Not the motor curves.
pub fn local_path() -> PathBuf {
    super::registry::root().join("flights-local.json")
}

/// The stored local rows (empty when the file is missing).
fn stored_local() -> Vec<FlightRow> {
    let Ok(text) = std::fs::read_to_string(local_path()) else { return Vec::new() };
    let v: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", local_path().display()));
    v["flights"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| FlightRow {
            id: r["id"].as_str().unwrap_or("").to_string(),
            name: r["name"].as_str().unwrap_or("").to_string(),
            split: r["split"].as_str().and_then(Split::parse).unwrap_or(Split::Holdout),
            motor: r["motor"].as_str().unwrap_or("").to_string(),
            instrument: r["instrument"].as_str().unwrap_or("").to_string(),
            measured_ft: r["measured_ft"].as_f64().unwrap_or(f64::NAN),
            predicted_ft: r["predicted_ft"].as_f64().unwrap_or(f64::NAN),
            design_setting_ft: r["design_setting_ft"].as_f64(),
            geometric_ft: r["geometric_ft"].as_f64().unwrap_or(f64::NAN),
            peak_mach: r["peak_mach"].as_f64().unwrap_or(f64::NAN),
            rasaero_ft: r["rasaero_ft"].as_f64().filter(|&t| t > 0.0),
            local: true,
            confidence: r["confidence"].as_str().unwrap_or("").to_string(),
            extras: r["extras"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|e| {
                    (
                        e["name"].as_str().unwrap_or("").to_string(),
                        e["unit"].as_str().unwrap_or("").to_string(),
                        e["measured"].as_f64().unwrap_or(f64::NAN),
                        e["predicted"].as_f64().unwrap_or(f64::NAN),
                    )
                })
                .collect(),
            mass_provenance: r["mass_provenance"].as_str().unwrap_or("").to_string(),
            reference: Vec::new(),
            descent: None,
            descent_error: None,
        })
        .collect()
}

/// The JSON of `flights-local.json` for `rows` (the local ones).
pub fn local_json(rows: &[FlightRow]) -> Value {
    serde_json::json!({
        "note": "Our numbers of the last local run of the `pending/` flight fixtures with the motors of RASAero II's rasp.eng (BOWSHOCK_RASP_ENG), written by the scorecard example. The curves are not stored. Reproducing needs a local RASAero II install.",
        "flights": rows.iter().filter(|r| r.local).map(|r| serde_json::json!({
            "id": r.id, "name": r.name, "split": r.split.name(), "motor": r.motor, "instrument": r.instrument, "measured_ft": r.measured_ft, "predicted_ft": r.predicted_ft,
            "design_setting_ft": r.design_setting_ft,
            "geometric_ft": r.geometric_ft, "peak_mach": r.peak_mach, "rasaero_ft": r.rasaero_ft, "confidence": r.confidence, "mass_provenance": r.mass_provenance,
            "extras": r.extras.iter().map(|(n, u, m, p)| serde_json::json!({ "name": n, "unit": u, "measured": m, "predicted": p })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

/// Flies every fixture of the flights folder; fixtures that cannot be built are returned with the reason. The `pending/` fixtures (motors only in the owner's RASP
/// file) are flown when `BOWSHOCK_RASP_ENG` names it, and otherwise their stored numbers (`flights-local.json`) are returned, marked `local`.
/// Sealed flights are neither flown nor returned.
pub fn run() -> (Vec<FlightRow>, Vec<Skipped>) {
    run_for(false)
}

/// The sealed flights only (`scorecard --sealed`).
pub fn run_sealed() -> (Vec<FlightRow>, Vec<Skipped>) {
    run_for(true)
}

fn run_for(sealed: bool) -> (Vec<FlightRow>, Vec<Skipped>) {
    let db = MotorDb::bundled();
    let lists = SplitLists::load();
    let (mut rows, mut skipped) = (Vec::new(), Vec::new());
    let local = local_rasp();
    // one fixture: `None` when it belongs to the other side of the sealed split
    let one = |p: &Path, rasp: Option<&str>| -> Option<Result<FlightRow, Skipped>> {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
        let parsed: Result<Value, String> = std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()));
        // the fixture's id is the one the lists name; a fixture that does not parse has none and is reported on the normal side only
        let id = parsed.as_ref().ok().and_then(|f| f["id"].as_str()).unwrap_or(&stem);
        if (lists.split_of(id) == Split::Sealed) != sealed {
            return None;
        }
        let mut result = parsed.clone().and_then(|f| fly(&f, &db, rasp, &lists));
        // a fixture whose motor the catalogue lacks is flown from the local RASP file when there is one
        if let (Err(reason), None, Some(text)) = (&result, rasp, local.as_deref()) {
            if reason.starts_with("no motor") {
                result = parsed.and_then(|f| fly(&f, &db, Some(text), &lists));
            }
        }
        Some(result.map_err(|reason| Skipped { id: stem, reason }))
    };
    // a `pending/` fixture whose motor curve is in the repository is flown like any other; the rest need the local RASP file
    let (own, needs_rasp): (Vec<PathBuf>, Vec<PathBuf>) = json_files(&dir().join("pending"))
        .into_iter()
        .partition(|p| std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).is_some_and(|f| own_motor_file(&f).is_some()));
    let mut jobs: Vec<(PathBuf, bool)> = json_files(&dir()).into_iter().chain(json_files(&dir().join("ork"))).chain(own).map(|p| (p, false)).collect();
    if local.is_some() {
        jobs.extend(needs_rasp.into_iter().map(|p| (p, true)));
    }
    for result in super::par_map(&jobs, |(p, with_rasp)| one(p, if *with_rasp { local.as_deref() } else { None })).into_iter().flatten() {
        match result {
            Ok(r) => rows.push(r),
            Err(s) => skipped.push(s),
        }
    }
    if local.is_none() {
        let flown: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
        rows.extend(
            stored_local()
                .into_iter()
                .filter(|r| !flown.contains(&r.id))
                .map(|r| if lists.split_of(&r.id) == Split::Sealed { FlightRow { split: Split::Sealed, ..r } } else { r })
                .filter(|r| (r.split == Split::Sealed) == sealed),
        )
    }
    // a flight whose stored local numbers are in the rows is not "unflown"
    skipped.retain(|s| !rows.iter().any(|r| r.local && r.id == s.id));
    (rows, skipped)
}

// ---------------------------------------------------------------------------------------------
// Level 3: the apogee interval of the dispersion Monte Carlo against the measured apogee.
// ---------------------------------------------------------------------------------------------

/// The dispersions compared: what the app's Monte Carlo already varies for the apogee (thrust 3 %, dry mass 2 %), then with the old scalar drag dispersion (5 %),
/// with the estimated aerodynamic model-form uncertainty instead of it (`Dispersion::aero_model_form = 1`), and with the thrust draw centred on the published
/// delivered impulse as well (`bowshock_sim::DELIVERED_IMPULSE_BIAS`: the app's Monte Carlo). Wind, rail, canopy and deployment draws do not change the apogee of
/// a vertical flight appreciably and are left at 0.
pub fn level3_variants() -> Vec<(&'static str, bowshock_sim::Dispersion)> {
    use bowshock_sim::Dispersion;
    let base = Dispersion { thrust_scale: 0.03, mass: 0.02, ..Dispersion::default() };
    vec![
        ("thrust + mass", base),
        ("+ scalar drag 5 %", Dispersion { cd_scale: 0.05, ..base }),
        ("+ aero model form", Dispersion { aero_model_form: 1.0, ..base }),
        ("+ aero model form, delivered impulse -2.7 %", Dispersion { aero_model_form: 1.0, thrust_bias: bowshock_sim::DELIVERED_IMPULSE_BIAS, ..base }),
    ]
}

/// One flight's predicted apogee distribution, as the instrument reads it (ft above the pad): the 5, 16, 50, 84 and 95 % points, per dispersion variant.
#[derive(Clone, Debug)]
pub struct Level3Row {
    pub id: String,
    pub name: String,
    pub split: Split,
    pub measured_ft: f64,
    pub nominal_ft: f64,
    pub peak_mach: f64,
    pub variants: Vec<(String, [f64; 5])>,
}

impl Level3Row {
    /// Whether the measured apogee lies inside the central 68 % and 90 % interval of `variant`.
    pub fn inside(&self, variant: usize) -> (bool, bool) {
        let q = self.variants[variant].1;
        ((q[1]..=q[3]).contains(&self.measured_ft), (q[0]..=q[4]).contains(&self.measured_ft))
    }
}

/// Flies the Monte Carlo of every fixture that does not need the owner's local RASP file, `runs` flights per variant.
pub fn level3(runs: usize) -> Vec<Level3Row> {
    let db = MotorDb::bundled();
    let lists = SplitLists::load();
    let variants = level3_variants();
    let files: Vec<PathBuf> = json_files(&dir()).into_iter().chain(json_files(&dir().join("ork"))).collect();
    let one = |p: &PathBuf| -> Option<Level3Row> {
        let f = std::fs::read(p).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string())).ok()?;
        let id = f["id"].as_str().map(str::to_string)?;
        if lists.split_of(&id) == Split::Sealed {
            return None;
        }
        let launch = launch(&f).ok()?;
        let input = input_of(&f, &launch, &db, None, Setting::Headline).ok()?;
        let measured = need(&f["measured"], "apogee_ft", "measured").ok()?;
        let barometric = f["measured"]["instrument"].as_str().or_else(|| f["measured"]["data"].as_str()).unwrap_or("").to_lowercase().contains("barometric");
        let read = |z: f64| (if barometric { indicated_above_pad(&launch, z) } else { z }) / FT;
        let nominal = simulate(&input).summary;
        let mut out = Vec::new();
        for (name, sigma) in &variants {
            let mut apogees: Vec<f64> = bowshock_sim::monte_carlo(&input, runs, sigma).runs.iter().map(|r| read(r.apogee)).collect();
            apogees.sort_by(f64::total_cmp);
            let at = |q: f64| apogees[((apogees.len() - 1) as f64 * q).round() as usize];
            out.push((name.to_string(), [at(0.05), at(0.16), at(0.5), at(0.84), at(0.95)]));
        }
        Some(Level3Row {
            name: f["name"].as_str().unwrap_or(&id).to_string(),
            split: lists.split_of(&id),
            id,
            measured_ft: measured,
            nominal_ft: read(nominal.apogee),
            peak_mach: nominal.max_mach,
            variants: out,
        })
    };
    // `monte_carlo` already spreads its runs over the cores: the flights go one after another
    files.iter().filter_map(one).collect()
}

/// The fraction of flights of `split` (all when `None`) with the measured apogee inside the 68 % and 90 % interval of variant `v`, and the number of flights.
pub fn level3_coverage(rows: &[Level3Row], split: Option<Split>, v: usize) -> (usize, f64, f64) {
    let sel: Vec<&Level3Row> = rows.iter().filter(|r| split.is_none_or(|s| r.split == s)).collect();
    let n = sel.len().max(1) as f64;
    (sel.len(), sel.iter().filter(|r| r.inside(v).0).count() as f64 / n, sel.iter().filter(|r| r.inside(v).1).count() as f64 / n)
}

/// The fraction of flights of `split` (all when `None`) whose measured apogee lies below the median of variant `v`: 0.5 for a prediction centred on the flights.
pub fn level3_below_median(rows: &[Level3Row], split: Option<Split>, v: usize) -> f64 {
    let sel: Vec<&Level3Row> = rows.iter().filter(|r| split.is_none_or(|s| r.split == s)).collect();
    sel.iter().filter(|r| r.measured_ft < r.variants[v].1[2]).count() as f64 / sel.len().max(1) as f64
}

/// `tests/data/validation/level3.json`: the stored intervals (the table of `docs/aero-calibration.md`).
pub fn level3_path() -> PathBuf {
    super::registry::root().join("level3.json")
}

pub fn level3_json(rows: &[Level3Row], runs: usize) -> Value {
    let variants = level3_variants();
    let cov = |split: Option<Split>| -> Vec<Value> {
        (0..variants.len())
            .map(|v| {
                let (n, c68, c90) = level3_coverage(rows, split, v);
                serde_json::json!({ "variant": variants[v].0, "flights": n, "inside_68": c68, "inside_90": c90, "below_median": level3_below_median(rows, split, v) })
            })
            .collect()
    };
    serde_json::json!({
        "note": "Level 3 of the calibration (docs/aero-calibration.md): the central 68 % and 90 % apogee intervals of the dispersion Monte Carlo (thrust 3 %, dry mass 2 %, and the drag dispersion of each variant; the last variant centres the thrust draw on the published delivered impulse, 2.7 % below the certified one) against the measured apogee of each flight fixture, written by `scorecard --level3`; `below_median` is the fraction of flights whose measured apogee is below the predicted median (0.5 for a centred prediction). Evaluation only.",
        "runs_per_variant": runs,
        "coverage": { "all": cov(None), "training": cov(Some(Split::Training)), "holdout": cov(Some(Split::Holdout)) },
        "flights": rows.iter().map(|r| serde_json::json!({
            "id": r.id, "name": r.name, "split": r.split.name(), "measured_ft": r.measured_ft, "nominal_ft": r.nominal_ft, "peak_mach": r.peak_mach,
            "intervals": r.variants.iter().map(|(n, q)| serde_json::json!({ "variant": n, "p05": q[0], "p16": q[1], "p50": q[2], "p84": q[3], "p95": q[4] })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}
