//! Like-for-like flight comparison: measured apogees against OpenRocket, RASAero II and Bowshock flown with the same inputs, and the terms that
//! make up what is left between them.
//!
//! ```text
//! tools/flight-comparison/run.sh [workdir]       # everything below; Markdown to <workdir>/flight-comparison.md
//! cargo run --release -p bowshock-sim --example flight_comparison -- ids
//! cargo run --release -p bowshock-sim --example flight_comparison -- harness-site <id>    # the HARNESS_SITE line of the OpenRocket harness for a flight
//! cargo run --release -p bowshock-sim --example flight_comparison -- table     <harness-dir>   # inputs, apogees, walk from the fixture to the like-for-like run
//! cargo run --release -p bowshock-sim --example flight_comparison -- decompose <harness-dir>   # Cd against Mach and the apogee carried by each drag term
//! cargo run --release -p bowshock-sim --example flight_comparison -- implied   <harness-dir>   # the dry mass or Cd factor that reproduces the measured apogee, and what it does to the peak speed
//! cargo run --release -p bowshock-sim --example flight_comparison -- rasaero                   # the RASAero II fixtures (BOWSHOCK_RASP_ENG for the local supersonic ones)
//! cargo run --release -p bowshock-sim --example flight_comparison -- rasaero-export <workdir>  # the seven .ork flights as RASAero II files, <workdir>/cdx1/ and manifest.tsv
//! cargo run --release -p bowshock-sim --example flight_comparison -- rasaero-ork <csv> [harness-dir]  # measured / Bowshock / OpenRocket / RASAero II on those flights
//! cargo run --release -p bowshock-sim --example flight_comparison -- gap <harness-dir> <aero-csv> <csv>  # Cd by term of the three programs, and the apogee each term carries
//! cargo run --release -p bowshock-sim --example flight_comparison -- gap-data <aero-csv>               # RASAero II and Bowshock against measured fin increments and coast Cd
//! ```
//!
//! **The seven `.ork` flights** (`crates/bowshock/assets/validation/flights/ork/`). Each is flown by OpenRocket 23.09 (the harness of `tools/openrocket-harness`, whose
//! output is `<harness-dir>/<ork stem>.json`) and by Bowshock from the imported `.ork`, in the stored simulation the fixture names (`SIMULATIONS`):
//!
//! * the same rod length and angle, site altitude, temperature, pressure (a pressure other than the standard one at the site is flown as the site altitude that has it,
//!   so the density at every height matches), latitude, and the stored simulation's mean wind (OpenRocket's own gusts are random, so its `wind` variant, the same
//!   wind without gusts, is the deterministic reference; the stored run with gusts is shown beside it);
//! * the thrust curve OpenRocket flew (`<harness-dir>/motors/*.eng`), the mass and CG overrides of the file (the importer maps them), and the finish of each component
//!   in OpenRocket's own roughness: rough 500, unfinished 150, regular paint 60, smooth paint 20, polished 2 um. The importer keeps these exactly (a preset where Bowshock has
//!   one with the same value, else a custom finish), so the imported rocket already is OpenRocket's (`Surface::OpenRocket`). Until it did, it mapped the names to Bowshock's finish
//!   table (regular paint 20 um since the 2026-12 revision, smooth 5, polished 0.5), which flew less friction than the OpenRocket design: that mapping is the `imported` variant.
//!
//! Variants of the Bowshock run: `LfL` (all of the above), `finish table` (Bowshock's finish table for the same names, `Surface::BowshockTable`), every finish forced to `60` and to `20` um,
//! and the `fixture` (the scorecard's run of the fixture: the logged site, 1.5 m rail when none was recorded, catalogue motor). The `walk` table moves from the fixture
//! to the like-for-like run one input at a time (the importer keeps OpenRocket's roughness, so the fixture already has the `.ork`'s finishes). Apogees are compared as the altimeter reads them: a barometric altimeter reads a pressure altitude, so each model's
//! geometric apogee is converted in the atmosphere that model flew (the scorecard's `indicated_above_pad`); the geometric heights are shown too.
//!
//! **`decompose`** compares Cd against Mach (the static power-off Cd of OpenRocket's own calculator and Bowshock's build-up at OpenRocket's finish, ISA sea level, alpha 0;
//! then the Cd each program used in the flight, binned by Mach, burning and coasting) and flies Bowshock on a drag table that takes one term of OpenRocket's static
//! Cd instead of its own (`DragTable`): the apogee each term carries. OpenRocket's rocket-level Cd is split in friction (body and fins), pressure and base; Bowshock's
//! fin and lug terms are added to its friction for the comparison.
//!
//! **`rasaero`**: the RASAero II fixtures. RASAero II's own outputs exist only as the stored apogee (and peak speed); the table gives Bowshock's apogee against them, and for
//! the flights that differ by more than 5 % the apogee carried by each Bowshock drag term and the factor on each term that would reach RASAero II's apogee.
//!
//! **`gap`**: the drag of the three programs term by term on the seven `.ork` flights. OpenRocket's terms are its calculator's per-component forces (the harness's
//! `aero_components`; a fin set's row is one fin). RASAero II has no drag by component: `<aero-csv>` (`tools/flight-comparison/rasaero-aero.csv`, made by
//! `tools/flight-comparison/rasaero_aero.py` from the tables `tools/compare-rasaero/vm/drive.py --aero` exports) holds its Aero Plots table of each headline file `<id>` and of
//! variants of it: `<id>-noprot` (no lugs or rail guides; absent when the file has none), `<id>-thin` (also fins 0.1 mm thick), `<id>-bare` (also no fins) and
//! `<id>-barefullnozzle` (the bare body with a nozzle exit as wide as the base, whose power-on Cd is the body without base drag). Their differences are its terms; only the
//! sum of the two fin terms is its fin drag (its 0.1 mm fins of a square or rounded section cost nothing, those of its NACA section about twice a flat plate's friction).
//! Each term of the other program is then put in Bowshock's drag table in turn and the flight flown: the apogee the term carries. With `GAP_DUMP=<dir>` the coast Cd
//! of Bowshock's flights is written there for `tools/flight-comparison/coast-logs/coast_from_state.py`.
//!
//! **`gap-data`**: the same two programs against measured drag where the training data have it (the `reg-*` and `adv-*` tables of `<aero-csv>`): the fin increment of
//! Hart's free-flight body and of the Arcas tunnel models, the coast Cd of Violent Agreement and of the weighed HMC Adventurer.
//!
//! **`rasaero-export`** and **`rasaero-ork`**: RASAero II's own prediction of the seven `.ork` flights. `rasaero-export` writes each flight as a `.CDX1` ([`bowshock_model::cdx1`])
//! that holds the scorecard's flight of the fixture: the imported airframe, the fixture's site, rail and wind, and one simulation with RASAero II's own motor of the same name
//! (`RASAERO_MOTORS`), the launch mass and the CG Bowshock flies. RASAero II has one finish for the whole rocket, out of eight: the headline's 20 um lies between its
//! `Rough Camouflage Paint` (30.5 um, the nearest, the `headline` variant) and `Camouflage Paint` (10.2 um, the `smoother` variant); the `design` variant is the `.ork`'s own
//! finish and mass. Whoever flies them in RASAero II (each file's one simulation, run as it is; a saved file holds the results in the simulation's `MaxAltitude`, ft, and
//! `MaxVelocity`, ft/s) writes `tools/flight-comparison/rasaero-on-ork.csv`: the manifest's rows with the header
//! `flight,variant,motor,finish,roughness_um,launch_wt_lb,cg_in,rasaero_apogee_ft,rasaero_max_velocity_fps,screenshot`. `rasaero-ork` tabulates it beside Bowshock's own
//! flights of the same inputs and, when the harness directory is given, OpenRocket's flight of the fixture's day.

#[path = "../tests/scorecard/mod.rs"]
mod scorecard;

use std::path::{Path, PathBuf};

use bowshock_model::{cdx1, ork};
use bowshock_motors::MotorDb;
use bowshock_sim::atmosphere::Atmosphere;
use bowshock_sim::from_model::{balance, sim_input, Phase};
use bowshock_sim::{simulate, Aero, DragTable, DragTablePoint, Launch, SimInput, Turbulence, Vehicle};
use scorecard::flights;
use serde_json::Value;

const FT: f64 = 0.3048;

/// The fixture, and the stored simulation its `design_sim.note` names (the sim whose conditions the team assumed for the flight).
const SIMULATIONS: [(&str, &str); 7] = [
    ("hyperion-ii", "LC M2505 2024-08-29-0900"),
    ("itzamna-lonestar-2026", "ITZAMANA ACCURATE"),
    ("und-2023-03-05", "L1420-FRR"),
    ("und-2023-04-02", "L1420"),
    ("und-2024-fullscale", "Full-Scale Launch Conditions (3/2/24)"),
    ("und-2024-scale", "5 foot rail, H182R"),
    ("wert-prometheus-2022", "Blue Streak"),
];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str);
    let result = match (arg(0), arg(1)) {
        (Some("ids"), _) => {
            SIMULATIONS.iter().for_each(|(id, _)| println!("{id}"));
            Ok(())
        }
        (Some("harness-site"), Some(id)) => harness_site(id),
        (Some("table"), Some(dir)) => load_all(Path::new(dir), &args[2..]).map(|cases| table(&cases)),
        (Some("decompose"), Some(dir)) => load_all(Path::new(dir), &args[2..]).map(|cases| decompose(&cases)),
        (Some("implied"), Some(dir)) => load_all(Path::new(dir), &args[2..]).map(|cases| implied(&cases)),
        (Some("rasaero"), _) => rasaero(),
        (Some("rasaero-export"), Some(dir)) => rasaero_export(Path::new(dir)),
        (Some("rasaero-ork"), Some(csv)) => rasaero_ork(Path::new(csv), arg(2).map(Path::new)),
        (Some("gap-data"), Some(dir)) => gap_data(Path::new(dir)),
        (Some("gap"), Some(dir)) => match (arg(2), arg(3)) {
            (Some(aero), Some(csv)) => gap(Path::new(dir), Path::new(aero), Path::new(csv), &args[4..]),
            _ => Err("usage: flight_comparison gap <harness-dir> <rasaero-aero.csv> <rasaero-on-ork.csv> [id ...]".to_string()),
        },
        _ => Err("usage: flight_comparison (ids | harness-site <id> | table <harness-dir> | decompose <harness-dir> | implied <harness-dir> | rasaero | \
                      rasaero-export <workdir> | rasaero-ork <csv> [harness-dir] | gap <harness-dir> <rasaero-aero.csv> <csv> | gap-data <rasaero-aero.csv>)"
            .to_string()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(2);
    }
}

// ---- helpers -----------------------------------------------------------------------------------------------------------------

fn f(v: &Value, key: &str) -> f64 {
    v.get(key).and_then(Value::as_f64).unwrap_or(f64::NAN)
}

fn pct(x: f64, reference: f64) -> f64 {
    100.0 * (x / reference - 1.0)
}

fn sgn(x: f64) -> String {
    if x.is_nan() {
        "–".to_string()
    } else {
        format!("{x:+.1}")
    }
}

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// The altitude whose ISA pressure is `p` (m): the site altitude Bowshock flies a launch pressure that is not the standard one at the site.
fn pressure_altitude(p: f64) -> f64 {
    let atm = Atmosphere::standard();
    let (mut lo, mut hi) = (-500.0, 11_000.0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if atm.at_msl(mid).pressure > p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// OpenRocket's five surface roughnesses (m), each with the roughness of the Bowshock finish the importer gave its name before it kept OpenRocket's own values: rough 500,
/// unfinished 150, regular paint 60, smooth paint 20 and polished 2 um were Bowshock's Rough, Unfinished, Regular paint (20 um since the 2026-12 revision), Smooth paint (5 um)
/// and Polished (0.5 um).
const OPENROCKET_FINISHES: [(f64, f64); 5] = [(500e-6, 500e-6), (150e-6, 150e-6), (60e-6, 20e-6), (20e-6, 5e-6), (2e-6, 0.5e-6)];

/// The roughness each surface of the vehicle is flown at.
#[derive(Clone, Copy, Debug)]
enum Surface {
    /// As imported: the importer keeps OpenRocket's own roughness for each finish name, so this is OpenRocket's.
    OpenRocket,
    /// Bowshock's finish table for the same names (what the importer gave before it kept OpenRocket's roughness).
    BowshockTable,
    /// One roughness everywhere (um).
    Uniform(f64),
}

fn apply_surface(v: &mut Vehicle, s: Surface) {
    let in_table = |r: f64| OPENROCKET_FINISHES.iter().find(|(or, _)| (or - r).abs() < 1e-12).map(|&(_, bowshock)| bowshock);
    let map = |r: f64| match s {
        Surface::OpenRocket => {
            if in_table(r).is_none() {
                eprintln!("warning: roughness {r} is none of OpenRocket's five finishes");
            }
            r
        }
        Surface::BowshockTable => in_table(r).unwrap_or_else(|| {
            eprintln!("warning: roughness {r} is none of OpenRocket's five finishes; kept");
            r
        }),
        Surface::Uniform(um) => um * 1e-6,
    };
    v.body.iter_mut().for_each(|b| b.roughness = map(b.roughness));
    v.fin_sets.iter_mut().for_each(|x| x.roughness = map(x.roughness));
    v.tube_fins.iter_mut().for_each(|t| t.roughness = map(t.roughness));
}

/// One flight's headline numbers.
#[derive(Clone, Copy, Debug)]
struct Run {
    /// Geometric apogee above the pad (m).
    apogee: f64,
    /// As a barometric altimeter in the atmosphere of the flight reads it (m); the geometric one when `baro` is false.
    indicated: f64,
    max_velocity: f64,
    max_mach: f64,
}

fn run(input: &SimInput, baro: bool) -> Run {
    let s = simulate(input).summary;
    Run {
        apogee: s.apogee,
        indicated: if baro { flights::indicated_above_pad(&input.launch, s.apogee) } else { s.apogee },
        max_velocity: s.max_velocity,
        max_mach: s.max_mach,
    }
}

fn motor_db(dir: &Path, config: &Value) -> MotorDb {
    let mut db = MotorDb::default();
    for m in config["motors"].as_array().into_iter().flatten() {
        if let Some(file) = m["eng_file"].as_str() {
            if let Err(e) = db.load_eng_file(dir.join(file)) {
                eprintln!("warning: {file}: {e}");
            }
        }
    }
    db.motors.extend(MotorDb::bundled().motors);
    db
}

// ---- the seven .ork flights --------------------------------------------------------------------------------------------------

struct Case {
    id: &'static str,
    sim_name: &'static str,
    fixture: Value,
    rocket: bowshock_model::Rocket,
    warnings: usize,
    config: Value,
    db: MotorDb,
    /// The stored simulation (gusts), its mean-wind variant, and the flight's own day when the harness ran one.
    stored: Value,
    wind: Value,
    site: Option<Value>,
    baro: bool,
}

fn load_all(dir: &Path, only: &[String]) -> Result<Vec<Case>, String> {
    SIMULATIONS.iter().filter(|(id, _)| only.is_empty() || only.iter().any(|o| o == id)).map(|&(id, sim)| Case::load(dir, id, sim)).collect()
}

impl Case {
    fn load(dir: &Path, id: &'static str, sim_name: &'static str) -> Result<Case, String> {
        let base = flights::dir().join("ork");
        let fixture = read_json(&base.join(format!("{id}.json")))?;
        let file = fixture["ork"].as_str().ok_or("missing `ork`")?;
        let stem = Path::new(file).file_stem().and_then(|s| s.to_str()).ok_or("bad ork name")?;
        let imp = ork::import_file(base.join(file)).map_err(|e| format!("{file}: {e}"))?;
        let reference = read_json(&dir.join(format!("{stem}.json")))?;
        let sims = reference["simulations"].as_array().cloned().unwrap_or_default();
        let pick = |variant: &str| sims.iter().find(|s| s["name"] == sim_name && s["variant"] == variant).cloned();
        let stored = pick("stored").ok_or_else(|| format!("{id}: no stored simulation `{sim_name}` in {stem}.json"))?;
        let wind = pick("wind").ok_or_else(|| format!("{id}: no wind variant of `{sim_name}`"))?;
        let short = stored["config"].as_str().unwrap_or("").to_string();
        let index = imp.config_ids.iter().position(|c| c.starts_with(&short)).ok_or_else(|| format!("{id}: configuration {short} not imported"))?;
        if fixture["configuration"].as_u64() != Some(index as u64) {
            eprintln!("warning: {id}: the fixture's configuration is {}, the stored simulation flies {index}", fixture["configuration"]);
        }
        let mut rocket = imp.rocket.clone();
        let cid = rocket.configurations().get(index).map(|c| c.id).ok_or("configuration")?;
        rocket.select_configuration(cid);
        let config = reference["configs"].as_array().and_then(|c| c.iter().find(|c| c["id"] == short.as_str())).cloned().ok_or("config json")?;
        let db = motor_db(dir, &config);
        let baro = fixture["measured"]["instrument"].as_str().unwrap_or("").to_lowercase().contains("barometric");
        Ok(Case { id, sim_name, fixture, rocket, warnings: imp.warnings.len(), config, db, stored, wind, site: pick("fixture"), baro })
    }

    fn measured_ft(&self) -> f64 {
        f(&self.fixture["measured"], "apogee_ft")
    }

    /// OpenRocket's launch conditions of `sim` as a Bowshock launch (no gusts).
    fn or_launch(sim: &Value) -> Launch {
        let c = &sim["conditions"];
        let (altitude, temperature, pressure) = (f(c, "altitude_m"), f(c, "temperature_K"), f(c, "pressure_Pa"));
        let standard = Atmosphere::standard().at_msl(altitude).pressure;
        let site_altitude =
            if c["isa"].as_bool().unwrap_or(false) || (pressure / standard - 1.0).abs() < 1e-3 { altitude } else { pressure_altitude(pressure) };
        let from = f(c, "wind_direction_deg").to_radians();
        Launch {
            rail_length: f(c, "rod_length_m"),
            angle_from_vertical: f(c, "rod_angle_deg").to_radians(),
            direction: if c["launch_into_wind"].as_bool().unwrap_or(false) { from } else { f(c, "rod_direction_deg").to_radians() },
            site_altitude,
            ground_temperature: temperature,
            wind_speed: f(c, "wind_avg_ms"),
            wind_from: from,
            turbulence: Turbulence::Off,
            seed: 1,
            latitude: Some(f(c, "latitude_deg").to_radians()),
            ..Launch::default()
        }
    }

    /// The imported rocket flown with OpenRocket's motor curve, on `launch`, at `surface`.
    fn input(&self, launch: Launch, surface: Surface) -> SimInput {
        let mut input = sim_input(&self.rocket, &self.db, Phase::Full, launch).unwrap_or_else(|e| panic!("{}: {e}", self.id));
        apply_surface(&mut input.vehicle, surface);
        input
    }

    /// The scorecard's run of the fixture: its own site, the catalogue motor.
    fn fixture_input(&self) -> SimInput {
        flights::input_for(&self.fixture, &MotorDb::default(), None).unwrap_or_else(|e| panic!("{}: {e}", self.id))
    }

    fn or_run(sim: &Value, baro: bool, launch: &Launch) -> Run {
        let r = &sim["results"];
        let apogee = f(r, "apogee_m");
        Run {
            apogee,
            indicated: if baro { flights::indicated_above_pad(launch, apogee) } else { apogee },
            max_velocity: f(r, "max_velocity_ms"),
            max_mach: f(r, "max_mach"),
        }
    }
}

fn ft(m: f64) -> String {
    format!("{:.0}", m / FT)
}

fn table(cases: &[Case]) {
    println!("## Inputs\n");
    println!("Stored simulation of the fixture's `design_sim.note`, flown by OpenRocket 23.09 and by Bowshock with the same conditions. Mass and CG at liftoff, OpenRocket | Bowshock.\n");
    println!("| flight | simulation | site altitude m / T K / p kPa (× standard) | rod m, angle | wind m/s | motor curve (OpenRocket's export) | mass kg | CG m | finishes (parts) | import warnings |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for c in cases {
        let o = &c.stored["conditions"];
        let launch = Case::or_launch(&c.stored);
        let standard = Atmosphere::standard().at_msl(f(o, "altitude_m")).pressure;
        let b = balance(&c.rocket, &c.db, Phase::Full, 0.3, 0.0, true).unwrap_or_else(|e| panic!("{}: {e}", c.id));
        let mut by_finish: Vec<(bowshock_model::Finish, usize)> = Vec::new();
        for p in c.rocket.parts() {
            match by_finish.iter_mut().find(|(f, _)| *f == p.finish) {
                Some((_, n)) => *n += 1,
                None => by_finish.push((p.finish, 1)),
            }
        }
        by_finish.sort_by(|a, b| b.0.roughness().total_cmp(&a.0.roughness()));
        let finishes: Vec<String> = by_finish.iter().map(|(finish, n)| format!("{} ×{n}", finish.label())).collect();
        let motors: Vec<String> = c.config["motors"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|m| m["eng_file"].as_str().unwrap_or("?").trim_start_matches("motors/").to_string())
            .collect();
        println!(
            "| {} | {} ({}) | {:.0} / {:.1} / {:.2} (×{:.3}){} | {:.2}, {:.1}° | {:.2} | {} | {:.3} \\| {:.3} | {:.3} \\| {:.3} | {} | {} |",
            c.id,
            c.sim_name,
            if o["isa"].as_bool().unwrap_or(false) { "ISA" } else { "own temperature and pressure" },
            f(o, "altitude_m"),
            f(o, "temperature_K"),
            f(o, "pressure_Pa") / 1e3,
            f(o, "pressure_Pa") / standard,
            if launch.site_altitude != f(o, "altitude_m") { format!(", flown as {:.0} m", launch.site_altitude) } else { String::new() },
            f(o, "rod_length_m"),
            f(o, "rod_angle_deg"),
            f(o, "wind_avg_ms"),
            motors.join(", "),
            f(&c.config, "launch_mass_kg"),
            b.mass,
            f(&c.config, "launch_cg_x"),
            b.cg,
            finishes.join(", "),
            c.warnings,
        );
    }

    // ---- apogees ----
    struct Row {
        id: &'static str,
        measured: f64,
        stored: Run,
        wind: Run,
        lfl: Run,
        imported: Run,
        sixty: Run,
        twenty: Run,
        fixture: Run,
        fixture_or: Option<Run>,
    }
    let rows: Vec<Row> = cases
        .iter()
        .map(|c| {
            let launch = Case::or_launch(&c.wind);
            let fixture_input = c.fixture_input();
            Row {
                id: c.id,
                measured: c.measured_ft(),
                stored: Case::or_run(&c.stored, c.baro, &Case::or_launch(&c.stored)),
                wind: Case::or_run(&c.wind, c.baro, &launch),
                lfl: run(&c.input(launch.clone(), Surface::OpenRocket), c.baro),
                imported: run(&c.input(launch.clone(), Surface::BowshockTable), c.baro),
                sixty: run(&c.input(launch.clone(), Surface::Uniform(60.0)), c.baro),
                twenty: run(&c.input(launch, Surface::Uniform(20.0)), c.baro),
                fixture: run(&fixture_input, c.baro),
                fixture_or: c.site.as_ref().map(|s| Case::or_run(s, c.baro, &fixture_input.launch)),
            }
        })
        .collect();

    println!("\n## Apogee above the pad, geometric (ft)\n");
    println!("OpenRocket stored (with its random gusts) and wind (the same mean wind, no gusts); Bowshock like-for-like (OpenRocket's finishes) and with every finish forced to 60 and 20 um; Bowshock with its own finish table for the same names, which is what the importer gave before it kept OpenRocket's roughness (`finish table`); and the scorecard fixture.\n");
    println!("| flight | measured | OR stored | OR wind | BS like-for-like | BS finish table | BS 60 um | BS 20 um | BS fixture |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for r in &rows {
        println!(
            "| {} | {:.0} | {} | {} | {} | {} | {} | {} | {} |",
            r.id,
            r.measured,
            ft(r.stored.apogee),
            ft(r.wind.apogee),
            ft(r.lfl.apogee),
            ft(r.imported.apogee),
            ft(r.sixty.apogee),
            ft(r.twenty.apogee),
            ft(r.fixture.apogee)
        );
    }

    println!("\n## Error against the measured apogee (%), as the altimeter reads it\n");
    println!("Every flight here was measured by a barometric altimeter; each model's geometric apogee is converted in the atmosphere it flew. Last two rows: mean |error| and bias (mean signed error). `OR stored raw` is OpenRocket's geometric apogee against the pressure altitude, the comparison behind the first 6.2 % / +2.3 % figure.\n");
    println!("| flight | OR stored | OR wind | BS like-for-like | BS finish table | BS 60 um | BS 20 um | BS fixture | OR stored raw |");
    println!("|---|---|---|---|---|---|---|---|---|");
    let mut cols: Vec<Vec<f64>> = vec![Vec::new(); 8];
    for r in &rows {
        let e = [
            pct(r.stored.indicated / FT, r.measured),
            pct(r.wind.indicated / FT, r.measured),
            pct(r.lfl.indicated / FT, r.measured),
            pct(r.imported.indicated / FT, r.measured),
            pct(r.sixty.indicated / FT, r.measured),
            pct(r.twenty.indicated / FT, r.measured),
            pct(r.fixture.indicated / FT, r.measured),
            pct(r.stored.apogee / FT, r.measured),
        ];
        println!("| {} | {} |", r.id, e.iter().map(|x| sgn(*x)).collect::<Vec<_>>().join(" | "));
        e.iter().enumerate().for_each(|(i, x)| cols[i].push(*x));
    }
    let n = rows.len() as f64;
    println!("| **mean \\|e\\|** | {} |", cols.iter().map(|c| format!("{:.1}", c.iter().map(|x| x.abs()).sum::<f64>() / n)).collect::<Vec<_>>().join(" | "));
    println!("| **bias** | {} |", cols.iter().map(|c| sgn(c.iter().sum::<f64>() / n)).collect::<Vec<_>>().join(" | "));

    println!("\n## Bowshock against OpenRocket, same inputs (geometric apogee, %)\n");
    println!("| flight | like-for-like vs OR wind | like-for-like vs OR stored | 60 um vs OR wind | 20 um vs OR wind | finish table vs OR wind | peak speed, LfL vs OR (%) | peak Mach OR \\| BS | measured peak speed m/s |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for (r, c) in rows.iter().zip(cases) {
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {:.3} \\| {:.3} | {} |",
            r.id,
            sgn(pct(r.lfl.apogee, r.wind.apogee)),
            sgn(pct(r.lfl.apogee, r.stored.apogee)),
            sgn(pct(r.sixty.apogee, r.wind.apogee)),
            sgn(pct(r.twenty.apogee, r.wind.apogee)),
            sgn(pct(r.imported.apogee, r.wind.apogee)),
            sgn(pct(r.lfl.max_velocity, r.wind.max_velocity)),
            r.wind.max_mach,
            r.lfl.max_mach,
            c.fixture["measured"]["peak_velocity_fps"].as_f64().map_or("–".to_string(), |v| format!("{:.0}", v * FT)),
        );
    }
    let ratios: Vec<f64> = rows.iter().map(|r| pct(r.lfl.apogee, r.wind.apogee)).collect();
    println!(
        "\nLike-for-like Bowshock minus OpenRocket wind: mean {:+.1} %, mean |difference| {:.1} %, range {:+.1} .. {:+.1} %.",
        ratios.iter().sum::<f64>() / n,
        ratios.iter().map(|x| x.abs()).sum::<f64>() / n,
        ratios.iter().cloned().fold(f64::INFINITY, f64::min),
        ratios.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
    );

    // ---- walk from the fixture to the like-for-like run ----
    println!("\n## Walk from the scorecard fixture to the like-for-like run (geometric apogee, ft)\n");
    println!("Each column changes one input of the one before it: 1 the fixture; 2 OpenRocket's launch conditions (site, rod, wind, atmosphere, latitude), still the fixture's catalogue motor; 3 OpenRocket's exported thrust curve **and** the `.ork`'s own finishes (= like-for-like; the scorecard fixture flies the app's default finish, so this step changes the finish as well as the motor curve). The last column is the like-for-like run with Bowshock's finish table for the same names instead of the `.ork`'s own roughness.\n");
    println!("| flight | 1 fixture | 2 + OR conditions | 3 + OR motor curve | OR wind | step 1→2 | 2→3 | remaining vs OR | like-for-like with Bowshock's finish table | its effect |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for (r, c) in rows.iter().zip(cases) {
        let launch = Case::or_launch(&c.wind);
        let mut s2 = c.fixture_input();
        s2.launch = launch;
        let a2 = simulate(&s2).summary.apogee;
        let (a1, a3, table) = (r.fixture.apogee, r.lfl.apogee, r.imported.apogee);
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            r.id,
            ft(a1),
            ft(a2),
            ft(a3),
            ft(r.wind.apogee),
            sgn(pct(a2, a1)),
            sgn(pct(a3, a2)),
            sgn(pct(a3, r.wind.apogee)),
            ft(table),
            sgn(pct(table, a3))
        );
    }

    println!("\n## The flight's own day: OpenRocket and Bowshock in the fixture's site conditions\n");
    println!("OpenRocket re-run with the fixture's own altitude, temperature, wind, rod (the scorecard's `launch`, standard pressure at the site; no gusts) against the scorecard's Bowshock run. This is **not** like-for-like: OpenRocket flies the .ork's own finishes and mass; Bowshock flies the scorecard fixture (the app's 20 µm default finish, the sourced 20.65 kg dry mass for Prometheus, the fixture's catalogue motor at its certified impulse) where OpenRocket flies the exported curve. The like-for-like pair is the table above. Apogee as the altimeter reads it.\n");
    println!("| flight | measured | OR fixture-day | BS fixture | BS − OR (%) | OR error | BS error | OR peak v m/s | BS peak v m/s |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for r in &rows {
        match r.fixture_or {
            Some(o) => println!(
                "| {} | {:.0} | {} | {} | {} | {} | {} | {:.1} | {:.1} |",
                r.id,
                r.measured,
                ft(o.indicated),
                ft(r.fixture.indicated),
                sgn(pct(r.fixture.indicated, o.indicated)),
                sgn(pct(o.indicated / FT, r.measured)),
                sgn(pct(r.fixture.indicated / FT, r.measured)),
                o.max_velocity,
                r.fixture.max_velocity
            ),
            None => println!("| {} | {:.0} | (not run: set HARNESS_SITE, see `harness-site`) | {} | | | | | |", r.id, r.measured, ft(r.fixture.indicated)),
        }
    }
}

// ---- the OpenRocket harness's site line --------------------------------------------------------------------------------------

/// `HARNESS_SITE` for flight `id`: the scorecard's launch of the fixture (`flights::launch`: 1.5 m rail and a standard day at sea level where the fixture has none),
/// with the standard pressure at the site, in the form `tools/openrocket-harness` reads.
fn harness_site(id: &str) -> Result<(), String> {
    let (id, sim) = SIMULATIONS.iter().find(|(i, _)| *i == id).ok_or_else(|| format!("unknown flight {id}"))?;
    let fixture = read_json(&flights::dir().join("ork").join(format!("{id}.json")))?;
    let launch = flights::input_for(&fixture, &MotorDb::default(), None)?.launch;
    println!(
        "sim={sim};altitude_m={};temperature_K={};pressure_Pa={};wind_ms={};rod_length_m={};rod_angle_deg={}",
        launch.site_altitude,
        launch.ground_temperature,
        Atmosphere::standard().at_msl(launch.site_altitude).pressure,
        launch.wind_speed,
        launch.rail_length,
        launch.angle_from_vertical.to_degrees()
    );
    Ok(())
}

// ---- RASAero II on the seven .ork flights -------------------------------------------------------------------------------------

/// The motor of each `.ork` flight as RASAero II's motor list names it (the name in its own motor file, two spaces, the maker's code). RASAero II flies its own curve of
/// that name: the M1520 as `M1520-BS`, the HP-H182R as `H182`, and its own M2500T where the Itzamna fixture flies the curve the team supplied.
const RASAERO_MOTORS: [(&str, &str); 7] = [
    ("hyperion-ii", "M2505  (CTI)"),
    ("itzamna-lonestar-2026", "M2500T  (AT)"),
    ("und-2023-03-05", "L1420R  (AT)"),
    ("und-2023-04-02", "L1420R  (AT)"),
    ("und-2024-fullscale", "L1420R  (AT)"),
    ("und-2024-scale", "H182  (AT)"),
    ("wert-prometheus-2022", "M1520-BS  (CTI)"),
];

const LB: f64 = 0.453_592_37;
const MPH: f64 = 0.447_04;

/// Mass (kg) and centre of gravity (m from the nose tip) of the vehicle on the pad, loaded motors included.
fn liftoff(v: &Vehicle) -> (f64, f64) {
    let items: Vec<(f64, f64)> =
        v.stages.iter().flat_map(|s| std::iter::once((s.dry.mass, s.dry.cg)).chain(s.motor.iter().map(|m| (m.curve.total_mass, m.cg_station())))).collect();
    let mass: f64 = items.iter().map(|i| i.0).sum();
    (mass, items.iter().map(|i| i.0 * i.1).sum::<f64>() / mass)
}

/// One `.ork` flight as RASAero II gets it.
struct RasFlight {
    /// RASAero II's name of the motor.
    motor: &'static str,
    fixture: Value,
    /// The imported design, the flight's configuration selected.
    rocket: bowshock_model::Rocket,
    /// The scorecard's flight of the fixture (20 um everywhere, the flown mass where a source states it).
    headline: SimInput,
    /// The same launch with the `.ork`'s own finishes and mass.
    design: SimInput,
}

impl RasFlight {
    fn load(id: &str, motor: &'static str) -> Result<RasFlight, String> {
        let base = flights::dir().join("ork");
        let fixture = read_json(&base.join(format!("{id}.json")))?;
        let file = fixture["ork"].as_str().ok_or("missing `ork`")?;
        let mut rocket = ork::import_file(base.join(file)).map_err(|e| format!("{file}: {e}"))?.rocket;
        let index = fixture["configuration"].as_u64().unwrap_or(0) as usize;
        let cid = rocket.configurations().get(index).map(|c| c.id).ok_or_else(|| format!("{file}: no configuration {index}"))?;
        rocket.select_configuration(cid);
        let headline = flights::input_for(&fixture, &MotorDb::default(), None)?;
        let mut db = MotorDb::default();
        for m in fixture["motors"].as_array().into_iter().flatten() {
            if let Some(eng) = m["file"].as_str() {
                db.load_eng_file(base.join(eng)).map_err(|e| format!("{eng}: {e:?}"))?;
            }
        }
        db.motors.extend(MotorDb::bundled().motors);
        let design = sim_input(&rocket, &db, Phase::Full, headline.launch.clone()).map_err(|e| format!("{file}: {e}"))?;
        Ok(RasFlight { motor, fixture, rocket, headline, design })
    }

    /// The variants written: its name, the finish every part gets (`None`: the design's own), and the flight whose mass, CG and launch it carries.
    fn variants(&self) -> [(&'static str, Option<bowshock_model::Finish>, &SimInput); 3] {
        [
            ("headline", Some(bowshock_model::Finish::default()), &self.headline),
            ("smoother", Some(bowshock_model::Finish::custom(10e-6)), &self.headline),
            ("design", None, &self.design),
        ]
    }

    fn export(&self, finish: Option<bowshock_model::Finish>, input: &SimInput) -> Result<cdx1::Export, String> {
        let mut rocket = self.rocket.clone();
        if let Some(finish) = finish {
            let ids: Vec<_> = rocket.parts().iter().map(|p| p.id).chain(rocket.radials().iter().map(|r| r.id)).collect();
            for id in ids {
                rocket.set_finish(id, finish);
            }
        }
        let (launch_mass, cg) = liftoff(&input.vehicle);
        let l = &input.launch;
        cdx1::export(
            &rocket,
            &cdx1::Options {
                nozzle_exit: input.vehicle.stages.iter().rev().map(|s| s.motor.as_ref().map_or(0.0, |m| m.curve.nozzle_exit_diameter())).collect(),
                launch_site: Some(cdx1::LaunchSite {
                    altitude: l.site_altitude,
                    temperature: l.ground_temperature,
                    rod_length: l.rail_length,
                    rod_angle: l.angle_from_vertical,
                    wind_speed: l.wind_speed,
                }),
                simulation: Some(cdx1::Simulation { motor: self.motor.to_string(), launch_mass, cg }),
            },
        )
    }
}

/// Writes `<dir>/cdx1/<label>.CDX1` for every variant of every flight and `<dir>/manifest.tsv` (one row per variant, the header row names the columns). A `design`
/// variant that is the headline's file (same RASAero II finish, mass and CG) has the headline's label and no file of its own.
fn rasaero_export(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir.join("cdx1")).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut manifest =
        String::from("label\tflight\tvariant\tmotor\tsurface\troughness_um\tlaunch_wt_lb\tcg_in\taltitude_ft\ttemperature_f\trod_ft\trod_deg\twind_mph\n");
    println!("| flight | variant | RASAero II file | motor | surface | launch wt lb | CG in | site ft / F | rail ft, angle | wind mph | not carried over |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    for (id, motor) in RASAERO_MOTORS {
        let flight = RasFlight::load(id, motor)?;
        let mut headline: Option<(&'static str, f64, f64)> = None;
        for (variant, finish, input) in flight.variants() {
            let export = flight.export(finish, input).map_err(|e| format!("{id}: {e}"))?;
            let (mass, cg) = liftoff(&input.vehicle);
            let key = (export.surface, mass, cg);
            let label = if variant == "design" && headline == Some(key) {
                id.to_string()
            } else {
                format!("{id}{}", if variant == "headline" { String::new() } else { format!("_{variant}") })
            };
            if variant == "headline" {
                headline = Some(key);
            }
            if label != id || variant == "headline" {
                let path = dir.join("cdx1").join(format!("{label}.CDX1"));
                std::fs::write(&path, &export.xml).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            let l = &input.launch;
            let (alt, temp, rod, angle, wind) = (
                l.site_altitude / FT,
                (l.ground_temperature - 273.15) * 1.8 + 32.0,
                l.rail_length / FT,
                l.angle_from_vertical.to_degrees(),
                l.wind_speed / MPH,
            );
            manifest.push_str(&format!(
                "{label}\t{id}\t{variant}\t{motor}\t{}\t{:.1}\t{:.3}\t{:.3}\t{alt:.0}\t{temp:.1}\t{rod:.2}\t{angle:.1}\t{wind:.1}\n",
                export.surface,
                export.roughness * 1e6,
                mass / LB,
                cg / 0.0254
            ));
            println!(
                "| {id} | {variant} | `{label}.CDX1` | {motor} | {} ({:.1} um) | {:.2} | {:.2} | {alt:.0} / {temp:.1} | {rod:.2}, {angle:.1}° | {wind:.1} | {} |",
                export.surface,
                export.roughness * 1e6,
                mass / LB,
                cg / 0.0254,
                if export.warnings.is_empty() { "nothing".to_string() } else { export.warnings.join("; ") }
            );
        }
    }
    let path = dir.join("manifest.tsv");
    std::fs::write(&path, manifest).map_err(|e| format!("{}: {e}", path.display()))
}

/// RASAero II's flights of the `.ork` fixtures (`csv`, see the module docs for its columns) beside the measurement, Bowshock's flights of the same inputs and OpenRocket's
/// flight of the fixture's day (`harness`, the directory of `table`).
fn rasaero_ork(csv: &Path, harness: Option<&Path>) -> Result<(), String> {
    let text = std::fs::read_to_string(csv).map_err(|e| format!("{}: {e}", csv.display()))?;
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap_or("").split(',').collect();
    let col = |name: &str| header.iter().position(|h| *h == name).ok_or_else(|| format!("{}: no column `{name}`", csv.display()));
    let (c_flight, c_variant, c_finish, c_rough, c_apogee, c_velocity) =
        (col("flight")?, col("variant")?, col("finish")?, col("roughness_um")?, col("rasaero_apogee_ft")?, col("rasaero_max_velocity_fps")?);
    let rows: Vec<Vec<&str>> = lines.map(|l| l.split(',').collect()).collect();
    /// RASAero II's finish, its roughness (um), apogee (m) and peak speed (m/s) of one variant.
    struct Ras<'a> {
        finish: &'a str,
        roughness: f64,
        apogee: f64,
        velocity: f64,
    }
    let ras = |id: &str, variant: &str| -> Option<Ras> {
        let r = rows.iter().find(|r| r.get(c_flight) == Some(&id) && r.get(c_variant) == Some(&variant))?;
        let num = |c: usize| r.get(c).and_then(|s| s.parse::<f64>().ok());
        Some(Ras { finish: r.get(c_finish)?, roughness: num(c_rough)?, apogee: num(c_apogee)? * FT, velocity: num(c_velocity)? * FT })
    };
    struct Row<'a> {
        id: &'static str,
        measured: f64,
        measured_velocity: f64,
        baro: bool,
        launch: Launch,
        /// Bowshock: the headline, at the roughness RASAero II's headline finish has, and the design setting.
        bowshock: Run,
        bowshock_same: Option<Run>,
        bowshock_design: Run,
        openrocket: Option<Run>,
        headline: Option<Ras<'a>>,
        smoother: Option<Ras<'a>>,
        design: Option<Ras<'a>>,
    }
    let mut out: Vec<Row> = Vec::new();
    for (id, motor) in RASAERO_MOTORS {
        let flight = RasFlight::load(id, motor)?;
        let baro = flight.fixture["measured"]["instrument"].as_str().unwrap_or("").to_lowercase().contains("barometric");
        let launch = flight.headline.launch.clone();
        let headline = ras(id, "headline");
        let bowshock_same = headline.as_ref().map(|h| {
            let mut input = flight.headline.clone();
            apply_surface(&mut input.vehicle, Surface::Uniform(h.roughness));
            run(&input, baro)
        });
        let openrocket = match harness {
            Some(dir) => {
                let stem = Path::new(flight.fixture["ork"].as_str().unwrap_or("")).file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                let reference = read_json(&dir.join(format!("{stem}.json")))?;
                let name = SIMULATIONS.iter().find(|(i, _)| *i == id).map_or("", |s| s.1);
                reference["simulations"]
                    .as_array()
                    .and_then(|s| s.iter().find(|s| s["name"] == name && s["variant"] == "fixture"))
                    .map(|s| Case::or_run(s, baro, &launch))
            }
            None => None,
        };
        out.push(Row {
            id,
            measured: f(&flight.fixture["measured"], "apogee_ft"),
            measured_velocity: f(&flight.fixture["measured"], "peak_velocity_fps"),
            baro,
            bowshock: run(&flight.headline, baro),
            bowshock_same,
            bowshock_design: run(&flight.design, baro),
            openrocket,
            headline,
            smoother: ras(id, "smoother"),
            design: ras(id, "design"),
            launch,
        });
    }
    let read = |r: &Row, z: f64| if r.baro { flights::indicated_above_pad(&r.launch, z) } else { z };
    let cell = |x: Option<f64>| x.map_or("–".to_string(), ft);
    let err = |x: Option<f64>, measured: f64| x.map_or("–".to_string(), |x| sgn(pct(x / FT, measured)));

    println!("## RASAero II on the `.ork` flights: apogee as the altimeter reads it (ft above the pad)\n");
    println!(
        "The scorecard's flight of each fixture (its site, rail, wind; launch mass and CG as Bowshock flies them), flown by RASAero II 1.0.2.0 with its own curve of the \
         same motor. Bowshock flies 20 um; RASAero II's two nearest finishes are Rough Camouflage Paint (30.5 um) and Camouflage Paint (10.2 um). OpenRocket is its flight \
         of the fixture's day with the `.ork`'s own finishes and mass. Each geometric apogee is converted to the altimeter's reading in the fixture's atmosphere.\n"
    );
    println!("| flight | measured | Bowshock 20 um | OpenRocket | RASAero II 30.5 um | RASAero II 10.2 um | Bowshock error | OpenRocket error | RASAero II error (30.5 um) | (10.2 um) |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for r in &out {
        let (h, s) = (r.headline.as_ref().map(|x| read(r, x.apogee)), r.smoother.as_ref().map(|x| read(r, x.apogee)));
        let o = r.openrocket.map(|o| o.indicated);
        println!(
            "| {} | {:.0} | {} | {} | {} | {} | {} | {} | {} | {} |",
            r.id,
            r.measured,
            ft(r.bowshock.indicated),
            cell(o),
            cell(h),
            cell(s),
            sgn(pct(r.bowshock.indicated / FT, r.measured)),
            err(o, r.measured),
            err(h, r.measured),
            err(s, r.measured)
        );
    }

    println!("\n## The same flights: geometric apogee (ft) and peak speed (ft/s), program against program\n");
    println!(
        "`BS at 30.5 um` is Bowshock at the roughness of RASAero II's headline finish, the like-for-like pair. `design` is the `.ork`'s own finish and mass in both \
         (RASAero II's nearest finish to the one covering most of the airframe; the headline's file when that is the same).\n"
    );
    println!("| flight | BS 20 um | BS at 30.5 um | RASAero II 30.5 um | BS − RASAero II (%) | RASAero II 10.2 um | BS design | RASAero II design (finish) | peak speed: measured | BS | OpenRocket | RASAero II | BS − RASAero II (%) |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for r in &out {
        let same = r.bowshock_same.map(|s| s.apogee);
        let h = r.headline.as_ref().map(|x| x.apogee);
        let gap = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(a), Some(b)) => sgn(pct(a, b)),
            _ => "–".to_string(),
        };
        println!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.0} | {} | {} | {} |",
            r.id,
            ft(r.bowshock.apogee),
            cell(same),
            cell(h),
            gap(same, h),
            cell(r.smoother.as_ref().map(|x| x.apogee)),
            ft(r.bowshock_design.apogee),
            r.design.as_ref().map_or("–".to_string(), |d| format!("{} ({})", ft(d.apogee), d.finish)),
            if r.measured_velocity.is_nan() { "–".to_string() } else { format!("{:.0}", r.measured_velocity) },
            r.bowshock.max_velocity / FT,
            cell(r.openrocket.map(|o| o.max_velocity)),
            cell(r.headline.as_ref().map(|x| x.velocity)),
            gap(r.bowshock_same.map(|s| s.max_velocity), r.headline.as_ref().map(|x| x.velocity))
        );
    }
    Ok(())
}

// ---- drag tables ---------------------------------------------------------------------------------------------------------------

/// OpenRocket's static drag (alpha 0, ISA sea level) by Mach: `(mach, cd, base)`; friction + pressure = `cd - base`.
fn or_static(config: &Value) -> Vec<(f64, f64, f64)> {
    config["aero"].as_array().into_iter().flatten().filter(|r| f(r, "alpha_deg") == 0.0).map(|r| (f(r, "mach"), f(r, "cd"), f(r, "cd_base"))).collect()
}

/// What a drag table takes from OpenRocket.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Take {
    /// Its base drag.
    Base,
    /// Everything but its base drag (friction, pressure, fins, lugs).
    Rest,
    /// Both: the whole static Cd.
    All,
}

/// Bowshock's build-up at ISA sea level on the nodes of `mach`, each term multiplied by `k` = `[friction, pressure, base, fins, protuberances]`, with the terms of `take` replaced
/// by OpenRocket's static drag `or` (`(mach, cd, base)` on the same nodes). Flown with `Aero::with_table`, the flight corrects the table for the actual Reynolds number
/// and motor exhaust, so only the level of the terms changes.
fn table_from(aero: &Aero, mach: &[f64], k: [f64; 5], or: Option<(&[(f64, f64, f64)], Take)>) -> DragTable {
    let air = Atmosphere::standard().at_msl(0.0);
    let points = mach
        .iter()
        .enumerate()
        .map(|(i, &m)| {
            let b = aero.drag(m, m * air.speed_of_sound / air.kinematic_viscosity(), None);
            let mut p = DragTablePoint {
                mach: m,
                friction: b.friction * k[0],
                pressure: b.pressure * k[1],
                base: b.base * k[2],
                fins: b.fins * k[3],
                other: b.protuberances * k[4],
            };
            if let Some((or, take)) = or {
                let (_, cd, base) = or[i];
                if matches!(take, Take::Base | Take::All) {
                    p.base = base;
                }
                if matches!(take, Take::Rest | Take::All) {
                    p = DragTablePoint { friction: cd - base, pressure: 0.0, fins: 0.0, other: 0.0, ..p };
                }
            }
            p
        })
        .collect();
    DragTable { points, altitude: 0.0, power_on: Vec::new() }
}

fn with_table(input: &SimInput, table: DragTable) -> SimInput {
    let mut i = input.clone();
    i.drag_tables = vec![Some(table)];
    i
}

/// The jet model's base-drag credit off; the thrust, including its rise with altitude (`ThrustCurve::pressure_thrust`), is unchanged.
fn without_exhaust_credit(input: &SimInput) -> SimInput {
    let mut i = input.clone();
    i.jet_base_drag = false;
    i
}

// ---- decomposition -------------------------------------------------------------------------------------------------------------

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

fn decompose(cases: &[Case]) {
    // (flight, OpenRocket wind variant, Bowshock like-for-like, OR base taken, OR base and rest taken, OR static Cd taken and no exhaust credit), geometric apogees (m)
    let mut sequence: Vec<(&str, f64, f64, f64, f64, f64)> = Vec::new();
    for c in cases {
        println!("\n# {}\n", c.id);
        let launch = Case::or_launch(&c.wind);
        let input = c.input(launch.clone(), Surface::OpenRocket);
        let aero = Aero::new(&input.vehicle);
        let or = or_static(&c.config);
        let air = Atmosphere::standard().at_msl(0.0);
        let machs: Vec<f64> = or.iter().map(|r| r.0).collect();

        // ---- static Cd ----
        println!("## Static Cd against Mach (alpha 0, ISA sea level, OpenRocket's finishes)\n");
        println!("OpenRocket: its calculator's rocket-level friction (body and fins), pressure and base. Bowshock: friction | pressure | base | fins | lugs, then friction + fins + lugs (the friction-type terms) for the comparison, and the power-on total at the matched exhaust of this site (thrust = the nozzle's ambient pressure force at Mach 2.5 flow).\n");
        println!("| Mach | OR total | BS total | Δ | OR friction | BS friction+fins+lugs | Δ | OR pressure | BS pressure | OR base | BS base | Δ | BS power-on total | BS friction \\| fins \\| lugs | OR fins (every fin of the sets) |");
        println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
        let comps = c.config["aero_components"].as_array().cloned().unwrap_or_default();
        for m in [0.1, 0.3, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.5, 2.0, 3.0] {
            let Some(i) = machs.iter().position(|x| (x - m).abs() < 1e-9) else { continue };
            let re = m * air.speed_of_sound / air.kinematic_viscosity();
            let b = aero.drag(m, re, None);
            let on = aero.drag(m, re, Some(aero.matched_exhaust(air.pressure)));
            // OpenRocket's rocket-level split at the Mach numbers of its component table, otherwise only its total and base
            let row = comps.iter().find(|r| (f(r, "mach") - m).abs() < 1e-9 && r["type"] == "Rocket");
            let (fr, pr) = row.map_or((f64::NAN, f64::NAN), |r| (f(r, "cd_friction"), f(r, "cd_pressure")));
            // a fin set's row is one fin: `instances` of them
            let or_fins: f64 = comps
                .iter()
                .filter(|r| (f(r, "mach") - m).abs() < 1e-9 && r["type"].as_str().is_some_and(|t| t.contains("Fin")))
                .map(|r| f(r, "instances") * f(r, "cd"))
                .sum();
            let (cd, base) = (or[i].1, or[i].2);
            println!(
                "| {m:.1} | {cd:.4} | {:.4} | {} | {} | {:.4} | {} | {} | {:.4} | {base:.4} | {:.4} | {} | {:.4} | {:.4} \\| {:.4} \\| {:.4} | {} |",
                b.total,
                sgn(pct(b.total, cd)),
                if fr.is_nan() { "–".to_string() } else { format!("{fr:.4}") },
                b.friction + b.fins + b.protuberances,
                if fr.is_nan() { "–".to_string() } else { sgn(pct(b.friction + b.fins + b.protuberances, fr)) },
                if pr.is_nan() { "–".to_string() } else { format!("{pr:.4}") },
                b.pressure,
                b.base,
                sgn(pct(b.base, base)),
                on.total,
                b.friction,
                b.fins,
                b.protuberances,
                if row.is_some() { format!("{or_fins:.4}") } else { "–".to_string() }
            );
        }

        // ---- Cd in flight ----
        let bs = simulate(&input);
        let samples = &bs.trajectory.samples;
        let series = c.wind["results"]["series"].as_array().cloned().unwrap_or_default();
        println!("\n## Cd used in the flight, by Mach (mean of the samples of each bin; ascent only)\n");
        println!("Bowshock samples (its `cd`, alpha and altitude included) and OpenRocket's decimated series (`cd`), wind variant. Burning = thrust above zero; coasting = after burnout, before apogee.\n");
        println!("| Mach | OR burn | BS burn | Δ | OR coast | BS coast | Δ | samples OR \\| BS coast |");
        println!("|---|---|---|---|---|---|---|---|");
        let t_apo_or = f(&c.wind["results"], "time_to_apogee_s");
        for k in 1..40 {
            let (lo, hi) = (0.05 * f64::from(k), 0.05 * f64::from(k + 1));
            let or_bin = |burn: bool| -> Vec<f64> {
                series
                    .iter()
                    .filter(|s| f(s, "t") < t_apo_or && (f(s, "thrust") > 0.0) == burn && f(s, "mach") >= lo && f(s, "mach") < hi)
                    .map(|s| f(s, "cd"))
                    .collect()
            };
            let bs_bin = |burn: bool| -> Vec<f64> {
                samples.iter().filter(|s| s.t < bs.summary.time_to_apogee && (s.thrust > 0.0) == burn && s.mach >= lo && s.mach < hi).map(|s| s.cd).collect()
            };
            let (ob, bb, oc, bc) = (or_bin(true), bs_bin(true), or_bin(false), bs_bin(false));
            if oc.len() + ob.len() < 2 && bc.len() + bb.len() < 2 {
                continue;
            }
            let cell = |o: &[f64], b: &[f64]| -> String {
                if o.is_empty() || b.is_empty() {
                    format!(
                        "{} | {} | –",
                        if o.is_empty() { "–".to_string() } else { format!("{:.3}", mean(o)) },
                        if b.is_empty() { "–".to_string() } else { format!("{:.3}", mean(b)) }
                    )
                } else {
                    format!("{:.3} | {:.3} | {}", mean(o), mean(b), sgn(pct(mean(b), mean(o))))
                }
            };
            println!("| {:.2}–{:.2} | {} | {} | {}/{} |", lo, hi, cell(&ob, &bb), cell(&oc, &bc), oc.len(), bc.len());
        }

        // ---- apogee carried by each term ----
        println!("\n## Apogee carried by each drag term (geometric, m)\n");
        println!("Bowshock like-for-like flown on a drag table in which one term is OpenRocket's static one (rest of the Cd Bowshock's own). `no credit` = the motor's exhaust area is not taken out of the base drag while burning (OpenRocket has no such credit). Reference: OpenRocket's wind variant {:.1} m.\n", f(&c.wind["results"], "apogee_m"));
        let or_apogee = f(&c.wind["results"], "apogee_m");
        let base_apogee = bs.summary.apogee;
        println!("| flight run | apogee m | vs BS like-for-like (m) | vs OR (%) |");
        println!("|---|---|---|---|");
        let show = |name: &str, a: f64| println!("| {name} | {a:.1} | {:+.1} | {} |", a - base_apogee, sgn(pct(a, or_apogee)));
        show("Bowshock like-for-like", base_apogee);
        let no_credit = without_exhaust_credit(&input);
        show("Bowshock, no exhaust credit", simulate(&no_credit).summary.apogee);
        let table = |take| table_from(&aero, &machs, [1.0; 5], Some((&or, take)));
        let a_base = simulate(&with_table(&input, table(Take::Base))).summary.apogee;
        let a_rest = simulate(&with_table(&input, table(Take::Rest))).summary.apogee;
        let a_all = simulate(&with_table(&input, table(Take::All))).summary.apogee;
        let a_closure = simulate(&with_table(&no_credit, table(Take::All))).summary.apogee;
        show("OR base drag", a_base);
        show("OR everything but base (friction, pressure, fins, lugs)", a_rest);
        show("OR whole static Cd", a_all);
        show("OR whole static Cd, no exhaust credit (the closure: what is not drag)", a_closure);
        sequence.push((c.id, or_apogee, base_apogee, a_base, a_all, a_closure));
        for (name, k) in [
            ("BS friction ×0.9", [0.9, 1.0, 1.0, 1.0, 1.0]),
            ("BS pressure ×0.9", [1.0, 0.9, 1.0, 1.0, 1.0]),
            ("BS base ×0.9", [1.0, 1.0, 0.9, 1.0, 1.0]),
            ("BS fins ×0.9", [1.0, 1.0, 1.0, 0.9, 1.0]),
            ("BS lugs ×0.9", [1.0, 1.0, 1.0, 1.0, 0.9]),
            ("BS every term ×0.9", [0.9; 5]),
        ] {
            show(name, simulate(&with_table(&input, table_from(&aero, &machs, k, None))).summary.apogee);
        }
        for um in [20.0, 60.0] {
            show(&format!("BS every finish {um:.0} um"), simulate(&c.input(launch.clone(), Surface::Uniform(um))).summary.apogee);
        }
    }

    println!("\n# Where Bowshock's apogee differs from OpenRocket's\n");
    println!("Telescoping, in this order, from Bowshock like-for-like to OpenRocket (wind variant): take OpenRocket's base drag; then the rest of its static Cd (friction, pressure, fins, lugs); then remove Bowshock's exhaust-area credit (OpenRocket has none); what is left is not drag (mass, thrust, atmosphere, integration, attitude; Bowshock's rise of thrust with altitude is in it, OpenRocket has none). Percent of OpenRocket's apogee, the sign is Bowshock's excess carried by the term.\n");
    println!("| flight | BS − OR (%) | base drag | friction, pressure, fins, lugs | exhaust credit | not drag |");
    println!("|---|---|---|---|---|---|");
    for (id, or, bs, a_base, a_all, a_closure) in sequence {
        let p = |x: f64| sgn(100.0 * x / or);
        println!("| {id} | {} | {} | {} | {} | {} |", sgn(pct(bs, or)), p(bs - a_base), p(a_base - a_all), p(a_all - a_closure), p(a_closure - or));
    }
}

// ---- the three programs term by term -------------------------------------------------------------------------------------------

/// A zero-lift drag coefficient by term (reference area of the rocket).
#[derive(Clone, Copy, Debug, Default)]
struct Terms {
    /// Friction of the nose and body tubes.
    body_friction: f64,
    /// Pressure drag of the nose, shoulders and boat-tail.
    body_pressure: f64,
    base: f64,
    /// Friction of the fins (for RASAero II: the increment of fins 0.1 mm thick over the bare body, so its interference is in it).
    fin_friction: f64,
    /// Leading and trailing edges and thickness of the fins.
    fin_edges: f64,
    lugs: f64,
}

/// The terms in the order of the tables.
const TERM_NAMES: [&str; 6] = ["body friction", "body pressure", "base", "fin friction", "fin edges", "lugs"];

impl Terms {
    fn list(&self) -> [f64; 6] {
        [self.body_friction, self.body_pressure, self.base, self.fin_friction, self.fin_edges, self.lugs]
    }

    fn total(&self) -> f64 {
        self.list().iter().sum()
    }

    /// `self` with term `i` (of [`TERM_NAMES`]) taken from `other`.
    fn with(mut self, i: usize, other: &Terms) -> Terms {
        match i {
            0 => self.body_friction = other.body_friction,
            1 => self.body_pressure = other.body_pressure,
            2 => self.base = other.base,
            3 => self.fin_friction = other.fin_friction,
            4 => self.fin_edges = other.fin_edges,
            _ => self.lugs = other.lugs,
        }
        self
    }

    fn point(&self, mach: f64) -> DragTablePoint {
        DragTablePoint {
            mach,
            friction: self.body_friction,
            pressure: self.body_pressure,
            base: self.base,
            fins: self.fin_friction + self.fin_edges,
            other: self.lugs,
        }
    }

    /// Bowshock's build-up at ISA sea level.
    fn bowshock(aero: &Aero, mach: f64) -> Terms {
        let air = Atmosphere::standard().at_msl(0.0);
        let re = mach * air.speed_of_sound / air.kinematic_viscosity();
        let b = aero.drag(mach, re, None);
        let fin_friction = aero.fin_drag_parts(mach, re)[0];
        Terms { body_friction: b.friction, body_pressure: b.pressure, base: b.base, fin_friction, fin_edges: b.fins - fin_friction, lugs: b.protuberances }
    }

    /// OpenRocket's per-component forces at `mach` (a node of the harness's `aero_components`). A component's row is one instance of it (one fin of a fin set, one lug):
    /// `instances` is how many the rocket has, and the sum over all of them is the rocket's row.
    fn openrocket(config: &Value, mach: f64) -> Option<Terms> {
        let rows: Vec<&Value> = config["aero_components"].as_array()?.iter().filter(|r| (f(r, "mach") - mach).abs() < 1e-9).collect();
        let rocket = rows.iter().find(|r| r["type"] == "Rocket")?;
        let is = |r: &Value, names: &[&str]| r["type"].as_str().is_some_and(|t| names.iter().any(|n| t.contains(n)));
        let sum = |names: &[&str], key: &str| rows.iter().filter(|r| is(r, names)).map(|r| f(r, "instances") * f(r, key)).sum::<f64>();
        let body = ["Nose Cone", "Body Tube", "Transition"];
        let t = Terms {
            body_friction: sum(&body, "cd_friction"),
            body_pressure: sum(&body, "cd_pressure"),
            base: f(rocket, "cd_base"),
            fin_friction: sum(&["Fin"], "cd_friction"),
            fin_edges: sum(&["Fin"], "cd_pressure"),
            lugs: sum(&["Launch Lug", "Rail Button"], "cd"),
        };
        ((t.total() - f(rocket, "cd")).abs() < 1e-6).then_some(t)
    }
}

/// RASAero II's Aero Plots tables (`tools/flight-comparison/rasaero-aero.csv`: label, Mach, Cd power-off, Cd power-on at alpha 0), by label.
struct RasaeroTables(std::collections::BTreeMap<String, Vec<(f64, f64, f64)>>);

impl RasaeroTables {
    fn load(path: &Path) -> Result<RasaeroTables, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut tables = std::collections::BTreeMap::<String, Vec<(f64, f64, f64)>>::new();
        for line in text.lines().skip(1) {
            let c: Vec<&str> = line.split(',').collect();
            if let (Some(label), [Ok(mach), Ok(off), Ok(on)]) =
                (c.first(), [1, 2, 3].map(|i| c.get(i).map_or(Err(()), |x| x.trim().parse::<f64>().map_err(|_| ()))))
            {
                tables.entry((*label).to_string()).or_default().push((mach, off, on));
            }
        }
        if tables.is_empty() {
            return Err(format!("{}: no rows", path.display()));
        }
        Ok(RasaeroTables(tables))
    }

    fn get(&self, label: &str) -> Result<&[(f64, f64, f64)], String> {
        self.0.get(label).map(Vec::as_slice).ok_or_else(|| format!("no RASAero II table `{label}`"))
    }
}

/// `(Cd power-off, Cd power-on)` of a table at `mach`, linear between its rows.
fn rasaero_at(rows: &[(f64, f64, f64)], mach: f64) -> (f64, f64) {
    let i = rows.partition_point(|r| r.0 < mach - 1e-9).min(rows.len() - 1);
    if i == 0 || (rows[i].0 - mach).abs() < 1e-9 {
        return (rows[i].1, rows[i].2);
    }
    let (a, b) = (rows[i - 1], rows[i]);
    let t = (mach - a.0) / (b.0 - a.0);
    (a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

/// RASAero II's drag by term from the variants of a flight's file (module docs), a function of the Mach number.
struct RasaeroTerms<'a> {
    full: &'a [(f64, f64, f64)],
    noprot: &'a [(f64, f64, f64)],
    thin: &'a [(f64, f64, f64)],
    bare: &'a [(f64, f64, f64)],
    nozzle: &'a [(f64, f64, f64)],
}

impl<'a> RasaeroTerms<'a> {
    fn load(tables: &'a RasaeroTables, id: &str) -> Result<RasaeroTerms<'a>, String> {
        let get = |suffix: &str| tables.get(&format!("{id}{suffix}"));
        let full = get("")?;
        Ok(RasaeroTerms { full, noprot: get("-noprot").unwrap_or(full), thin: get("-thin")?, bare: get("-bare")?, nozzle: get("-barefullnozzle")? })
    }

    fn at(&self, mach: f64) -> Terms {
        let off = |rows: &[(f64, f64, f64)]| rasaero_at(rows, mach).0;
        let (full, noprot, thin, bare) = (off(self.full), off(self.noprot), off(self.thin), off(self.bare));
        let nozzle = rasaero_at(self.nozzle, mach);
        let base = nozzle.0 - nozzle.1;
        Terms { body_friction: bare - base, body_pressure: 0.0, base, fin_friction: thin - bare, fin_edges: noprot - thin, lugs: full - noprot }
    }
}

/// The measured coast `Cd_eff` of `tools/flight-comparison/coast-logs/coast_<id>.csv`: `(mach_lo, mach_hi, samples, Cd_eff)` of the bins that have one.
fn coast_log(id: &str) -> Vec<(f64, f64, f64, f64)> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/flight-comparison/coast-logs").join(format!("coast_{id}.csv"));
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .skip(1)
        .filter_map(|l| {
            let c: Vec<f64> = l.split(',').map(|x| x.trim().parse().unwrap_or(f64::NAN)).collect();
            (c.len() >= 4 && c[2] > 0.0 && c[3].is_finite()).then(|| (c[0], c[1], c[2], c[3]))
        })
        .collect()
}

/// A flight of `input` on the table `terms(mach)` gives at `nodes`.
fn fly_terms(input: &SimInput, nodes: &[f64], terms: &dyn Fn(f64) -> Terms) -> bowshock_sim::Summary {
    simulate(&with_table(input, DragTable { points: nodes.iter().map(|&m| terms(m).point(m)).collect(), altitude: 0.0, power_on: Vec::new() })).summary
}

/// The walk from Bowshock's drag to `other`'s, one group of terms at a time (`groups`: a name and its indices of [`TERM_NAMES`]), and the drag work of each group's
/// difference along Bowshock's own flight. Prints one table; returns `(apogee on Bowshock's terms, apogee on the other program's, the apogee each group carries)`.
fn walk(
    input: &SimInput,
    nodes: &[f64],
    bowshock: &dyn Fn(f64) -> Terms,
    other: &dyn Fn(f64) -> Terms,
    groups: &[(&str, &[usize])],
    name: &str,
) -> (f64, f64, Vec<f64>) {
    let res = simulate(input);
    let a_ref = input.vehicle.reference_area();
    // drag work of (other - Bowshock) per term, burning | coasting, as the height it is worth at the mass and gravity of the moment (J / (m g) = m)
    let mut work = [[0.0_f64; 2]; 6];
    for w in res.trajectory.samples.windows(2) {
        let (s, dt) = (&w[0], w[1].t - w[0].t);
        if s.t >= res.summary.time_to_apogee {
            break;
        }
        let phase = usize::from(s.thrust <= 0.0);
        let (b, o) = (bowshock(s.mach).list(), other(s.mach).list());
        for i in 0..6 {
            work[i][phase] += (o[i] - b[i]) * s.dynamic_pressure * a_ref * s.air_speed * dt / (s.mass * 9.80665);
        }
    }
    let start = fly_terms(input, nodes, bowshock);
    let mut carried = Vec::new();
    let mut taken: Vec<usize> = Vec::new();
    let mut last = start.apogee;
    println!("| step ({name}'s term taken, cumulative) | apogee m | step m | step % | drag work of the difference, burning \\| coasting (m of height) | peak speed m/s |");
    println!("|---|---|---|---|---|---|");
    println!("| Bowshock's own terms | {:.1} | | | | {:.1} |", start.apogee, start.max_velocity);
    for (group, indices) in groups {
        taken.extend_from_slice(indices);
        let run = fly_terms(input, nodes, &|m| taken.iter().fold(bowshock(m), |t, &k| t.with(k, &other(m))));
        carried.push(last - run.apogee);
        let (burn, coast) = indices.iter().fold((0.0, 0.0), |a, &i| (a.0 + work[i][0], a.1 + work[i][1]));
        println!(
            "| + {group} | {:.1} | {:+.1} | {} | {:+.1} \\| {:+.1} | {:.1} |",
            run.apogee,
            run.apogee - last,
            sgn(pct(run.apogee, last)),
            -burn,
            -coast,
            run.max_velocity
        );
        last = run.apogee;
    }
    (start.apogee, last, carried)
}

/// The groups of the walk to OpenRocket (its components give every term) and to RASAero II (whose variants give the body, the base, the fins and the lugs).
const OR_GROUPS: [(&str, &[usize]); 6] =
    [("base", &[2]), ("body pressure", &[1]), ("fin edges", &[4]), ("fin friction", &[3]), ("body friction", &[0]), ("lugs", &[5])];
const RAS_GROUPS: [(&str, &[usize]); 4] = [("lugs", &[5]), ("fins", &[3, 4]), ("base", &[2]), ("body (friction and pressure)", &[0, 1])];

fn gap(harness: &Path, aero: &Path, csv: &Path, only: &[String]) -> Result<(), String> {
    let tables = RasaeroTables::load(aero)?;
    const MACH: [f64; 4] = [0.3, 0.5, 0.7, 0.9];
    let text = std::fs::read_to_string(csv).map_err(|e| format!("{}: {e}", csv.display()))?;
    let rasaero_flight = |id: &str| -> Option<(f64, f64)> {
        let r: Vec<&str> = text.lines().find(|l| l.starts_with(&format!("{id},headline,")))?.split(',').collect();
        Some((r.get(7)?.parse::<f64>().ok()? * FT, r.get(8)?.parse::<f64>().ok()? * FT))
    };
    let cell = |t: &Terms| t.list().iter().map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(" | ");
    let stale = "the harness output has no per-component forces with `instances` at every 0.1 of Mach: run tools/openrocket-harness again";
    // (id, BS - OR %, carried by term; BS - RASAero %, carried by term, not drag)
    let mut summary: Vec<(&str, f64, Vec<f64>, f64, Vec<f64>, f64)> = Vec::new();
    for c in load_all(harness, only)? {
        let id = c.id;
        let motor = RASAERO_MOTORS.iter().find(|m| m.0 == id).map_or("", |m| m.1);
        let flight = RasFlight::load(id, motor)?;
        let ras = RasaeroTerms::load(&tables, id)?;
        println!("\n# {id}\n");

        // ---- static Cd by term ----
        let lfl = c.input(Case::or_launch(&c.wind), Surface::OpenRocket);
        let mut same = flight.headline.clone();
        apply_surface(&mut same.vehicle, Surface::Uniform(30.5));
        let (aero_or, aero_ras, aero_head) = (Aero::new(&lfl.vehicle), Aero::new(&same.vehicle), Aero::new(&flight.headline.vehicle));
        println!("## Static power-off Cd by term (alpha 0, ISA sea level)\n");
        println!("OpenRocket and `Bowshock (file)` at the `.ork`'s own finishes; RASAero II and `Bowshock (30.5 um)` at RASAero II's Rough Camouflage Paint; `Bowshock (20 um)` is the scorecard's headline. RASAero II's body friction holds its body pressure drag; its `fin friction` is the increment of 0.1 mm fins over the bare body and its `fin edges` the rest of the fins: only their sum is its fin drag.\n");
        println!("| Mach | program | {} | total |", TERM_NAMES.join(" | "));
        println!("|---|---|---|---|---|---|---|---|---|");
        for m in MACH {
            let o = Terms::openrocket(&c.config, m).ok_or(stale)?;
            println!("| {m:.1} | OpenRocket | {} | {:.4} |", cell(&o), o.total());
            for (name, t) in [
                ("Bowshock (file)", Terms::bowshock(&aero_or, m)),
                ("RASAero II", ras.at(m)),
                ("Bowshock (30.5 um)", Terms::bowshock(&aero_ras, m)),
                ("Bowshock (20 um)", Terms::bowshock(&aero_head, m)),
            ] {
                println!("| {m:.1} | {name} | {} | {:.4} |", cell(&t), t.total());
            }
        }
        let parts = |aero: &Aero, m: f64| {
            let air = Atmosphere::standard().at_msl(0.0);
            aero.fin_drag_parts(m, m * air.speed_of_sound / air.kinematic_viscosity())
        };
        println!(
            "\nBowshock's fin term at 30.5 um: friction \\| leading edge \\| trailing edge \\| wave: {}.",
            MACH.map(|m| {
                let p = parts(&aero_ras, m);
                format!("Mach {m:.1}: {:.4} \\| {:.4} \\| {:.4} \\| {:.4}", p[0], p[1], p[2], p[3])
            })
            .join("; ")
        );

        // ---- the apogee each term carries ----
        let nodes: Vec<f64> = (1..=40).map(|i| 0.05 * f64::from(i)).collect();
        println!("\n## Bowshock to OpenRocket (like-for-like inputs): the apogee each term carries\n");
        let or_nodes: Vec<(f64, Terms)> = c.config["aero_components"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| r["type"] == "Rocket")
            .map(|r| f(r, "mach"))
            .map(|m| Terms::openrocket(&c.config, m).map(|t| (m, t)).ok_or_else(|| stale.to_string()))
            .collect::<Result<_, _>>()?;
        if or_nodes.len() < 2 {
            return Err(stale.to_string());
        }
        let or_at = |m: f64| -> Terms {
            // linear between the harness's component nodes
            let i = or_nodes.partition_point(|x| x.0 < m - 1e-9).clamp(1, or_nodes.len() - 1);
            let ((a, ta), (b, tb)) = (or_nodes[i - 1], or_nodes[i]);
            let t = ((m - a) / (b - a)).clamp(0.0, 1.0);
            let (la, lb) = (ta.list(), tb.list());
            let l = |k: usize| la[k] + (lb[k] - la[k]) * t;
            Terms { body_friction: l(0), body_pressure: l(1), base: l(2), fin_friction: l(3), fin_edges: l(4), lugs: l(5) }
        };
        let or_apogee = f(&c.wind["results"], "apogee_m");
        let lfl_own = simulate(&lfl).summary.apogee;
        let (bs_or, end_or, carried_or) = walk(&lfl, &nodes, &|m| Terms::bowshock(&aero_or, m), &or_at, &OR_GROUPS, "OpenRocket");
        let closure_or = simulate(&with_table(
            &without_exhaust_credit(&lfl),
            DragTable { points: nodes.iter().map(|&m| or_at(m).point(m)).collect(), altitude: 0.0, power_on: Vec::new() },
        ))
        .summary
        .apogee;
        println!("\nBowshock's own flight {lfl_own:.1} m (on its table {bs_or:.1} m); on OpenRocket's terms {end_or:.1} m; without the exhaust credit {closure_or:.1} m; OpenRocket {or_apogee:.1} m.");

        println!("\n## Bowshock to RASAero II (the fixture's flight at 30.5 um): the apogee each term carries\n");
        let same_own = simulate(&same).summary;
        let (bs_ras, end_ras, carried_ras) = walk(&same, &nodes, &|m| Terms::bowshock(&aero_ras, m), &|m| ras.at(m), &RAS_GROUPS, "RASAero II");
        let (ras_apogee, ras_peak) = rasaero_flight(id).unwrap_or((f64::NAN, f64::NAN));
        println!("\nBowshock's own flight {:.1} m, peak {:.1} m/s (on its table {bs_ras:.1} m); on RASAero II's terms {end_ras:.1} m; RASAero II's flight {ras_apogee:.1} m, peak {ras_peak:.1} m/s.", same_own.apogee, same_own.max_velocity);
        summary.push((
            id,
            pct(lfl_own, or_apogee),
            carried_or.iter().map(|x| 100.0 * x / or_apogee).collect(),
            pct(same_own.apogee, ras_apogee),
            carried_ras.iter().map(|x| 100.0 * x / ras_apogee).collect(),
            100.0 * (end_ras - ras_apogee + same_own.apogee - bs_ras) / ras_apogee,
        ));

        // ---- the coast against the log ----
        let log = coast_log(id);
        if !log.is_empty() {
            println!("\n## Coast Cd against the flight log\n");
            let burnout_or = f(&c.config, "burnout_mass_kg");
            let coast = |input: &SimInput| -> (Vec<(f64, f64)>, f64) {
                let r = simulate(input);
                let s: Vec<(f64, f64)> =
                    r.trajectory.samples.iter().filter(|s| s.thrust <= 0.0 && s.t > 0.5 && s.t < r.summary.time_to_apogee).map(|s| (s.mach, s.cd)).collect();
                let mass = r.trajectory.samples.iter().find(|s| s.thrust <= 0.0 && s.t > 0.5).map_or(f64::NAN, |s| s.mass);
                (s, mass)
            };
            let (bs_lfl, m_lfl) = coast(&lfl);
            let (bs_head, m_head) = coast(&flight.headline);
            let (bs_same, _) = coast(&same);
            if let Ok(dump) = std::env::var("GAP_DUMP") {
                // the coast Cd of each Bowshock flight in Mach bins of 0.02 (for scripts that coast from a logged state): mach, file finishes, 30.5 um, 20 um
                let bin = |v: &[(f64, f64)], lo: f64| mean(&v.iter().filter(|s| s.0 >= lo && s.0 < lo + 0.02).map(|s| s.1).collect::<Vec<_>>());
                let mut text = format!("# burnout mass kg: openrocket {burnout_or} bowshock_file {m_lfl} headline {m_head}\nmach\tbs_file\tbs_30\tbs_20\n");
                for k in 0..60 {
                    let lo = 0.02 * f64::from(k);
                    text.push_str(&format!("{:.2}\t{:.5}\t{:.5}\t{:.5}\n", lo + 0.01, bin(&bs_lfl, lo), bin(&bs_same, lo), bin(&bs_head, lo)));
                }
                std::fs::write(Path::new(&dump).join(format!("{id}.tsv")), text).map_err(|e| format!("{dump}: {e}"))?;
                // the ascent of the like-for-like and the headline flights: t, altitude above the pad, speed, vertical speed
                for (name, input) in [("file", &lfl), ("head", &flight.headline)] {
                    let r = simulate(input);
                    let rows: String = r
                        .trajectory
                        .samples
                        .iter()
                        .filter(|s| s.t <= r.summary.time_to_apogee)
                        .map(|s| format!("{:.3}\t{:.2}\t{:.3}\t{:.3}\t{:.4}\n", s.t, s.altitude, s.speed, s.vertical_velocity, s.thrust))
                        .collect();
                    std::fs::write(Path::new(&dump).join(format!("{id}.{name}.traj.tsv")), format!("t\th\tv\tvz\tthrust\n{rows}"))
                        .map_err(|e| format!("{dump}: {e}"))?;
                }
            }
            let series = c.wind["results"]["series"].as_array().cloned().unwrap_or_default();
            let t_apo = f(&c.wind["results"], "time_to_apogee_s");
            let or_coast: Vec<(f64, f64)> =
                series.iter().filter(|s| f(s, "t") < t_apo && f(s, "thrust") <= 0.0 && f(s, "t") > 0.5).map(|s| (f(s, "mach"), f(s, "cd"))).collect();
            println!("`measured` is the log's `Cd_eff` at OpenRocket's burnout mass ({burnout_or:.2} kg; coast-logs/coast_{id}.md); every ratio is the measured coast deceleration by drag over the model's at the same speed and density, `Cd_eff / Cd_model × m_model / m_OR` (Bowshock like-for-like {m_lfl:.2} kg, the headline and RASAero II {m_head:.2} kg). RASAero II's Cd is its sea-level table at the bin's Mach number. Bins of 0.1 from Mach 0.3; bins with fewer than 20 samples are left out.\n");
            println!("| Mach | measured Cd_eff | OpenRocket | Bowshock (file finishes) | RASAero II 30.5 um | Bowshock 30.5 um | Bowshock 20 um | measured / OR | / BS file | / RASAero II | / BS 30.5 | / BS 20 |");
            println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
            for k in 3..10 {
                let (lo, hi) = (0.1 * f64::from(k), 0.1 * f64::from(k + 1));
                let bins: Vec<&(f64, f64, f64, f64)> = log.iter().filter(|b| b.0 >= lo - 1e-9 && b.1 <= hi + 1e-9).collect();
                let n: f64 = bins.iter().map(|b| b.2).sum();
                if n < 20.0 {
                    continue;
                }
                let measured = bins.iter().map(|b| b.2 * b.3).sum::<f64>() / n;
                let bin = |v: &[(f64, f64)]| mean(&v.iter().filter(|s| s.0 >= lo && s.0 < hi).map(|s| s.1).collect::<Vec<_>>());
                let ras_cd = 0.5 * (ras.at(lo + 0.025).total() + ras.at(lo + 0.075).total());
                let (o, bl, bsame, bh) = (bin(&or_coast), bin(&bs_lfl), bin(&bs_same), bin(&bs_head));
                let k_head = m_head / burnout_or;
                println!(
                    "| {lo:.1}-{hi:.1} | {measured:.3} | {o:.3} | {bl:.3} | {ras_cd:.3} | {bsame:.3} | {bh:.3} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
                    measured / o,
                    measured / bl * m_lfl / burnout_or,
                    measured / ras_cd * k_head,
                    measured / bsame * k_head,
                    measured / bh * k_head
                );
            }
        }
    }

    println!("\n# Summary: the apogee each term carries (percent of the other program's apogee; + = Bowshock higher because of the term)\n");
    let names = |g: &[(&str, &[usize])]| g.iter().map(|x| x.0).collect::<Vec<_>>().join(" | ");
    println!(
        "| flight | BS − OR | {} | not the static Cd (exhaust credit, thrust, atmosphere) | BS − RASAero II | {} | not the static Cd |",
        names(&OR_GROUPS),
        names(&RAS_GROUPS)
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let cells = |v: &[f64]| v.iter().map(|x| sgn(*x)).collect::<Vec<_>>().join(" | ");
    for (id, d_or, c_or, d_ras, c_ras, rest_ras) in &summary {
        println!(
            "| {id} | {} | {} | {} | {} | {} | {} |",
            sgn(*d_or),
            cells(c_or),
            sgn(d_or - c_or.iter().sum::<f64>()),
            sgn(*d_ras),
            cells(c_ras),
            sgn(*rest_ras)
        );
    }
    let n = summary.len() as f64;
    let avg = |get: &dyn Fn(&(&str, f64, Vec<f64>, f64, Vec<f64>, f64)) -> f64| summary.iter().map(get).sum::<f64>() / n;
    println!(
        "| **mean** | {} | {} | {} | {} | {} | {} |",
        sgn(avg(&|r| r.1)),
        cells(&(0..OR_GROUPS.len()).map(|i| avg(&|r| r.2[i])).collect::<Vec<_>>()),
        sgn(avg(&|r| r.1 - r.2.iter().sum::<f64>())),
        sgn(avg(&|r| r.3)),
        cells(&(0..RAS_GROUPS.len()).map(|i| avg(&|r| r.4[i])).collect::<Vec<_>>()),
        sgn(avg(&|r| r.5))
    );
    Ok(())
}

/// RASAero II and Bowshock against measured drag where the registry and the weighed airframe have it: the fin increment (fins on less fins off) of Hart's free-flight
/// body and of the Arcas tunnel models, the coast Cd of Violent Agreement, and the coast Cd of the weighed HMC Adventurer. `aero` holds RASAero II's Aero Plots tables of
/// those geometries (`reg-hart-*`, `reg-arcas-*`, `reg-va-*`, `adv-*`; all training data).
fn gap_data(aero: &Path) -> Result<(), String> {
    use scorecard::registry::{self, Quantity};
    let tables = RasaeroTables::load(aero)?;
    let ras = |name: &str| tables.get(name);
    let at = rasaero_at;
    let config = |name: &str| registry::load_config(&registry::root().join(name));
    // the mean of the scored points of `quantity` on `vehicle` within 0.026 of `mach`, and their Reynolds number per metre
    let measured = |c: &registry::Config, vehicle: &str, quantity: Quantity, mach: f64| -> Option<(f64, f64)> {
        let p: Vec<&registry::Point> =
            c.points.iter().filter(|p| p.quantity == quantity && p.vehicle == vehicle && !p.reference_only && (p.mach - mach).abs() < 0.026).collect();
        (!p.is_empty()).then(|| (mean(&p.iter().map(|p| p.value).collect::<Vec<_>>()), mean(&p.iter().filter_map(|p| p.reynolds).collect::<Vec<_>>())))
    };

    println!("## Hart, NACA RM L52E06: free-flight total CD0, finless and with four square-edged fins (training)\n");
    println!("Fin increment = fins on less fins off, on the body's frontal area. Bowshock at the flight's Reynolds number, RASAero II at sea level with its Polished finish; its fin section is `Square` as the registry's (`Rounded` beside it: the fins have a rounded leading edge and a square trailing edge).\n");
    println!("| Mach | measured finless | finned | increment | Bowshock finless | finned | increment | RASAero II finless | finned | increment (Square) | increment (Rounded) | increment (0.1 mm fins) |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    let hart = config("hart-rm-l52e06-finned-body")?;
    let (h0, h1, h2, h3) = (ras("reg-hart-finless")?, ras("reg-hart-finned")?, ras("reg-hart-finned-rounded")?, ras("reg-hart-finned-thin")?);
    for m in [0.70, 0.75, 0.80, 0.85, 0.90] {
        let (Some((a, re)), Some((e, _))) = (measured(&hart, "finless", Quantity::Cd0, m), measured(&hart, "finned", Quantity::Cd0, m)) else { continue };
        let b = |v: &str| Aero::new(&hart.vehicles[v]).drag(m, re, None).total;
        let r = |rows: &[(f64, f64, f64)]| at(rows, m).0;
        println!(
            "| {m:.2} | {a:.3} | {e:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} |",
            e - a,
            b("finless"),
            b("finned"),
            b("finned") - b("finless"),
            r(h0),
            r(h1),
            r(h1) - r(h0),
            r(h2) - r(h0),
            r(h3) - r(h0)
        );
    }

    {
        // the base drag of the finless body on its base area (= the reference area): the free-flight base pressures of this body are in docs/research/base-drag.md section 3
        let nozzle = ras("reg-hart-finless-fullnozzle")?;
        let aero = Aero::new(&hart.vehicles["finless"]);
        let cells: Vec<String> = [0.7, 0.8, 0.9, 0.95]
            .iter()
            .map(|&m| {
                let re = measured(&hart, "finless", Quantity::Cd0, m).map_or(f64::NAN, |x| x.1);
                let n = at(nozzle, m);
                format!("Mach {m}: Bowshock {:.3}, RASAero II {:.3}", aero.drag(m, re, None).base, n.0 - n.1)
            })
            .collect();
        println!("\nBase drag of that body on its base area: {}.", cells.join("; "));
    }

    println!("\n## Arcas half-scale tunnel models, NASA TN D-4013: axial force without the base, fins off and on (training)\n");
    println!("Four double-wedge fins. RASAero II at sea level, Polished, the fins at the end of the tube (it has none on a boat-tail); its base drag is the same with and without fins, so the increment needs no base correction.\n");
    println!("| model | Mach | measured fins off | on | increment | Bowshock off | on | increment | RASAero II increment |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for model in ["short", "long"] {
        let (on, off) = (config(&format!("arcas-{model}-fins"))?, config(&format!("arcas-{model}-nofins"))?);
        let (r_on, r_off) = (ras(&format!("reg-arcas-{model}-fins"))?, ras(&format!("reg-arcas-{model}-nofins"))?);
        for m in [0.6, 0.8, 0.9] {
            let (Some((a, re)), Some((e, _))) = (measured(&off, "", Quantity::CaNoBase, m), measured(&on, "", Quantity::CaNoBase, m)) else { continue };
            let b = |c: &registry::Config| {
                let d = Aero::new(&c.vehicles[""]).drag(m, re, None);
                d.total - d.base
            };
            println!(
                "| {model} | {m:.1} | {a:.3} | {e:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} |",
                e - a,
                b(&off),
                b(&on),
                b(&on) - b(&off),
                at(r_on, m).0 - at(r_off, m).0
            );
        }
    }

    println!("\n## Violent Agreement (I216), coast Cd measured in flight (training; the curve is on RASAero II's own comparison page)\n");
    println!("| Mach | measured CD0 | Bowshock | RASAero II (zero roughness) | Bowshock fins | RASAero II fins |");
    println!("|---|---|---|---|---|---|");
    let va = config("violent-agreement-i216-coast")?;
    let (v_on, v_off) = (ras("reg-va-fins")?, ras("reg-va-nofins")?);
    for m in [0.55, 0.65, 0.75, 0.85] {
        let Some((a, re)) = measured(&va, "i216", Quantity::Cd0, m) else { continue };
        let d = Aero::new(&va.vehicles["i216"]).drag(m, re, None);
        println!("| {m:.2} | {a:.3} | {:.3} | {:.3} | {:.3} | {:.3} |", d.total, at(v_on, m).0, d.fins, at(v_on, m).0 - at(v_off, m).0);
    }

    println!("\n## HMC Madcow Adventurer, the weighed airframe: coast Cd of two straight flights of June 2022 (training)\n");
    println!("Measured: `coast-logs/coast_hmc-adventurer-2022-*.csv` (axial accelerometer, the weighed mass). Bowshock: the scorecard's flight of the fixture (20 um), its Cd in the same Mach bins. RASAero II: its sea-level table at the middle of the bin, the same airframe at five of its finishes (roughness in um); at the flight's Reynolds number its friction is a few percent higher.\n");
    println!("| flight | Mach | measured | Bowshock 20 um | RASAero II 0 | 1.3 | 6.4 | 10.2 | 30.5 | measured / Bowshock | / RASAero II 0 | / 6.4 | / 10.2 | / 30.5 |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let finishes = [ras("adv-s0")?, ras("adv-pol")?, ras("adv-sp")?, ras("adv-cp")?, ras("adv-rcp")?];
    for id in ["hmc-adventurer-2022-j530-a", "hmc-adventurer-2022-j825r"] {
        let fixture = read_json(&flights::dir().join(format!("{id}.json")))?;
        let input = flights::input_for(&fixture, &MotorDb::bundled(), None)?;
        let res = simulate(&input);
        let log = coast_log(id);
        for k in 3..9 {
            let (lo, hi) = (0.1 * f64::from(k), 0.1 * f64::from(k + 1));
            let bins: Vec<&(f64, f64, f64, f64)> = log.iter().filter(|b| b.0 >= lo - 1e-9 && b.1 <= hi + 1e-9).collect();
            let n: f64 = bins.iter().map(|b| b.2).sum();
            if n < 20.0 {
                continue;
            }
            let meas = bins.iter().map(|b| b.2 * b.3).sum::<f64>() / n;
            let bs = mean(
                &res.trajectory
                    .samples
                    .iter()
                    .filter(|s| s.thrust <= 0.0 && s.t > 0.5 && s.t < res.summary.time_to_apogee && s.mach >= lo && s.mach < hi)
                    .map(|s| s.cd)
                    .collect::<Vec<_>>(),
            );
            let r: Vec<f64> = finishes.iter().map(|rows| 0.5 * (at(rows, lo + 0.025).0 + at(rows, lo + 0.075).0)).collect();
            println!(
                "| {} | {lo:.1}-{hi:.1} | {meas:.3} | {bs:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.3} | {:.2} | {:.2} | {:.2} | {:.2} | {:.2} |",
                id.trim_start_matches("hmc-adventurer-2022-"),
                r[0],
                r[1],
                r[2],
                r[3],
                r[4],
                meas / bs,
                meas / r[0],
                meas / r[2],
                meas / r[3],
                meas / r[4]
            );
        }
    }
    println!("\nRASAero II's Adventurer by term at Mach 0.5 (bare body \\| fins of 0.1 mm \\| fins): zero roughness {:.3} \\| {:.3} \\| {:.3}; 10.2 um {:.3} \\| {:.3} \\| {:.3}; 30.5 um {:.3} \\| {:.3} \\| {:.3}; its base drag {:.3}.",
        at(ras("adv-s0-bare")?, 0.5).0, at(ras("adv-s0-thin")?, 0.5).0 - at(ras("adv-s0-bare")?, 0.5).0, at(ras("adv-s0")?, 0.5).0 - at(ras("adv-s0-bare")?, 0.5).0,
        at(ras("adv-cp-bare")?, 0.5).0, at(ras("adv-cp-thin")?, 0.5).0 - at(ras("adv-cp-bare")?, 0.5).0, at(ras("adv-cp")?, 0.5).0 - at(ras("adv-cp-bare")?, 0.5).0,
        at(ras("adv-rcp-bare")?, 0.5).0, at(ras("adv-rcp-thin")?, 0.5).0 - at(ras("adv-rcp-bare")?, 0.5).0, at(ras("adv-rcp")?, 0.5).0 - at(ras("adv-rcp-bare")?, 0.5).0,
        { let n = at(ras("adv-rcp-bare-fullnozzle")?, 0.5); n.0 - n.1 });
    {
        let fixture = read_json(&flights::dir().join("hmc-adventurer-2022-j530-a.json"))?;
        let input = flights::input_for(&fixture, &MotorDb::bundled(), None)?;
        let t = Terms::bowshock(&Aero::new(&input.vehicle), 0.5);
        println!(
            "Bowshock's at Mach 0.5, sea level, 20 um: body {:.3}, base {:.3}, fins {:.3} (friction {:.3}).",
            t.body_friction + t.body_pressure,
            t.base,
            t.fin_friction + t.fin_edges,
            t.fin_friction
        );
    }
    Ok(())
}

// ---- what the measurements imply -----------------------------------------------------------------------------------------------

/// The factor that makes `value` equal `target` over `[lo, hi]`, `value` falling with the factor.
fn solve_decreasing(lo: f64, hi: f64, target: f64, value: &dyn Fn(f64) -> f64) -> Option<f64> {
    let (mut lo, mut hi) = (lo, hi);
    if value(lo) < target || value(hi) > target {
        return None;
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if value(mid) > target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi))
}

/// Bowshock like-for-like in the flight's own day (the fixture's site), against the measured apogee and peak speed: what the flown mass is not known to be, so two hypotheses
/// that each reproduce the apogee, one by the Cd (all terms scaled) and one by the dry mass, and the peak speed each predicts against the measured one.
fn implied(cases: &[Case]) {
    println!("## What the measured apogee and peak speed imply (Bowshock like-for-like in the flight's own day)\n");
    println!("OpenRocket's thrust curve and finishes, the fixture's site (the scorecard's `launch`), no gusts. `k Cd`: the factor on every drag term that gives the measured apogee (as the altimeter reads it); `m`: the factor on the dry mass that gives it. The peak speed (m/s) each predicts is beside the measured one, which is a GPS ground speed or the altimeter's own velocity (see the fixtures).\n");
    println!("| flight | measured apogee ft | BS apogee as read (k = 1, m = 1) | k Cd | peak v at k Cd | m | peak v at m | peak v at k = 1, m = 1 | measured peak v | OR fixture-day peak v |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    let machs: Vec<f64> = (1..=100).map(|i| 0.05 * f64::from(i)).collect();
    for c in cases {
        let launch = c.fixture_input().launch;
        let base = c.input(launch.clone(), Surface::OpenRocket);
        let aero = Aero::new(&base.vehicle);
        let fly = |mass: f64, cd: f64| {
            let mut i = base.clone();
            i.vehicle.stages.iter_mut().for_each(|s| s.dry.mass *= mass);
            if cd != 1.0 {
                i.drag_tables = vec![Some(table_from(&aero, &machs, [cd; 5], None))];
            }
            simulate(&i).summary
        };
        let target = {
            let (mut lo, mut hi) = (0.0, 4.0 * c.measured_ft() * FT);
            for _ in 0..50 {
                let mid = 0.5 * (lo + hi);
                if flights::indicated_above_pad(&launch, mid) < c.measured_ft() * FT {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        };
        let nominal = fly(1.0, 1.0);
        let k = solve_decreasing(0.3, 1.7, target, &|k| fly(1.0, k).apogee);
        let m = solve_decreasing(0.5, 2.0, target, &|m| fly(m, 1.0).apogee);
        let measured_v = c.fixture["measured"]["peak_velocity_fps"].as_f64().map(|v| v * FT);
        println!(
            "| {} | {:.0} | {} | {} | {} | {} | {} | {:.0} | {} | {} |",
            c.id,
            c.measured_ft(),
            ft(flights::indicated_above_pad(&launch, nominal.apogee)),
            k.map_or("–".to_string(), |k| format!("{k:.2}")),
            k.map_or("–".to_string(), |k| format!("{:.0}", fly(1.0, k).max_velocity)),
            m.map_or("–".to_string(), |m| format!("{m:.2}")),
            m.map_or("–".to_string(), |m| format!("{:.0}", fly(m, 1.0).max_velocity)),
            nominal.max_velocity,
            measured_v.map_or("–".to_string(), |v| format!("{v:.0}")),
            c.site.as_ref().map_or("–".to_string(), |s| format!("{:.0}", f(&s["results"], "max_velocity_ms")))
        );
    }
}

// ---- RASAero II fixtures ----------------------------------------------------------------------------------------------------------

fn rasaero() -> Result<(), String> {
    let rasp = std::env::var_os("BOWSHOCK_RASP_ENG").and_then(|p| std::fs::read_to_string(p).ok());
    if rasp.is_none() {
        eprintln!("BOWSHOCK_RASP_ENG is not set: the pending (supersonic) fixtures are skipped");
    }
    let db = MotorDb::bundled();
    let mut paths: Vec<PathBuf> = Vec::new();
    for dir in [flights::dir(), flights::dir().join("pending")] {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        v.sort();
        paths.extend(v);
    }
    struct Row {
        id: String,
        measured: f64,
        rasaero: f64,
        rasaero_velocity: Option<f64>,
        input: SimInput,
        baro: bool,
        run: Run,
        mach: Vec<f64>,
        /// Frontal area of the fin edges (count × thickness × span) over the reference area: RASAero II charges a fin's thickness about by this area.
        fin_edge: f64,
    }
    let mut rows: Vec<Row> = Vec::new();
    for p in paths {
        let fixture = read_json(&p)?;
        let rasaero = f(&fixture["rasaero"], "table_ft");
        if fixture["kind"] == "ork" || rasaero.is_nan() || rasaero <= 0.0 {
            continue;
        }
        let pending = p.parent().is_some_and(|d| d.ends_with("pending"));
        if pending && rasp.is_none() {
            continue;
        }
        let input = match flights::input_for(&fixture, &db, if pending { rasp.as_deref() } else { None }) {
            Ok(i) => i,
            Err(e) => {
                eprintln!("{}: {e}", p.display());
                continue;
            }
        };
        let baro =
            fixture["measured"]["instrument"].as_str().or_else(|| fixture["measured"]["data"].as_str()).unwrap_or("").to_lowercase().contains("barometric");
        let run = run(&input, baro);
        let fins = &fixture["fins"];
        let fin_edge = f(fins, "count") * f(fins, "thickness") * f(fins, "span") * 0.0254 * 0.0254 / input.vehicle.reference_area();
        rows.push(Row {
            id: fixture["id"].as_str().unwrap_or("?").to_string(),
            measured: f(&fixture["measured"], "apogee_ft"),
            rasaero,
            rasaero_velocity: fixture["rasaero"]["max_velocity_ft_s"].as_f64(),
            input,
            baro,
            run,
            mach: (1..=100).map(|i| 0.05 * f64::from(i)).collect(),
            fin_edge,
        });
    }

    println!("## RASAero II fixtures: measured, RASAero II, Bowshock\n");
    println!("Geometric apogee above the pad (ft; RASAero II's prediction is read as a geometric height, as the fixtures' README does). Bowshock flies the app's default finish (20 um) at the fixture's site and the same motor curve as RASAero II; `as read` is Bowshock's apogee as the altimeter of the flight reads it, the number the scorecard scores against `measured`. The last columns are the speeds: RASAero II's own simulated maximum (the example files) and Bowshock's.\n");
    println!("| fixture | peak Mach (BS) | measured | RASAero II | BS geometric | BS as read | BS − RASAero (%) | RASAero error vs measured | BS error vs measured | RASAero peak ft/s | BS peak ft/s | Δ | fin edges / A_ref |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for r in &rows {
        println!(
            "| {} | {:.2} | {:.0} | {:.0} | {} | {} | {} | {} | {} | {} | {:.0} | {} | {:.3} |",
            r.id,
            r.run.max_mach,
            r.measured,
            r.rasaero,
            ft(r.run.apogee),
            ft(r.run.indicated),
            sgn(pct(r.run.apogee / FT, r.rasaero)),
            sgn(pct(r.rasaero, r.measured)),
            sgn(pct(r.run.indicated / FT, r.measured)),
            r.rasaero_velocity.map_or("–".to_string(), |v| format!("{v:.0}")),
            r.run.max_velocity / FT,
            r.rasaero_velocity.map_or("–".to_string(), |v| sgn(pct(r.run.max_velocity / FT, v))),
            r.fin_edge
        );
    }
    let diffs: Vec<f64> = rows.iter().map(|r| pct(r.run.apogee / FT, r.rasaero)).collect();
    let (ras_err, bs_err): (Vec<f64>, Vec<f64>) = rows.iter().map(|r| (pct(r.rasaero, r.measured), pct(r.run.indicated / FT, r.measured))).unzip();
    println!(
        "\n{} flights: Bowshock − RASAero II (geometric) mean {:+.1} %, mean |difference| {:.1} %, {} of them beyond ±5 %. Against the measurement: RASAero II mean |error| {:.1} % (bias {:+.1} %), Bowshock {:.1} % (bias {:+.1} %).",
        rows.len(),
        mean(&diffs),
        mean(&diffs.iter().map(|d| d.abs()).collect::<Vec<_>>()),
        diffs.iter().filter(|d| d.abs() > 5.0).count(),
        mean(&ras_err.iter().map(|d| d.abs()).collect::<Vec<_>>()),
        mean(&ras_err),
        mean(&bs_err.iter().map(|d| d.abs()).collect::<Vec<_>>()),
        mean(&bs_err)
    );
    // RASAero II charges a fin's thickness about by the frontal area of its edges (docs/rasaero-comparison.md): does the gap to Bowshock follow it on the subsonic flights?
    let subsonic: Vec<&Row> = rows.iter().filter(|r| r.run.max_mach < 0.9).collect();
    let (xs, ys): (Vec<f64>, Vec<f64>) = subsonic.iter().map(|r| (r.fin_edge, pct(r.run.apogee / FT, r.rasaero))).unzip();
    let (mx, my) = (mean(&xs), mean(&ys));
    let cov: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let var = |v: &[f64], m: f64| v.iter().map(|x| (x - m) * (x - m)).sum::<f64>();
    println!(
        "\nOn the {} flights with a peak Mach below 0.9 the correlation of the Bowshock − RASAero II gap with the fin-edge area over the reference area is r = {:+.2}.",
        subsonic.len(),
        cov / (var(&xs, mx) * var(&ys, my)).sqrt()
    );

    println!("\n## Flights beyond ±5 % of RASAero II: the apogee each Bowshock drag term carries\n");
    println!("Bowshock's own drag terms are scaled on a drag table (all Mach numbers); the apogee change of 10 % less of one term is the share of the flight's loss that term carries. `k` is the factor on that term (alone) that gives RASAero II's apogee, or the whole Cd for `all` (and `no credit` the apogee without the exhaust-area credit on the base drag, whose factor on the other terms is not searched). A factor outside 0.3-1.7 is `–`: no plausible change of that term alone reaches it.\n");
    println!("| fixture | peak Mach | BS − RASAero | no credit | friction −10 % | pressure −10 % | base −10 % | fins −10 % | lugs −10 % | all −10 % | k friction | k pressure | k base | k fins | k all | k all to the measured (as read) |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for r in rows.iter().filter(|r| pct(r.run.apogee / FT, r.rasaero).abs() > 5.0) {
        let aero = Aero::new(&r.input.vehicle);
        let apogee = |k: [f64; 5]| simulate(&with_table(&r.input, table_from(&aero, &r.mach, k, None))).summary.apogee;
        let reference = r.run.apogee;
        let delta = |k: [f64; 5]| sgn(pct(apogee(k), reference));
        // the factor on one term that reaches `target` (geometric m); apogee falls as the factor grows
        let solve = |term: Option<usize>, target: f64| -> String {
            let k_of = |x: f64| {
                let mut k = [1.0; 5];
                match term {
                    Some(i) => k[i] = x,
                    None => k = [x; 5],
                }
                k
            };
            let (mut lo, mut hi) = (0.3, 1.7);
            if apogee(k_of(lo)) < target || apogee(k_of(hi)) > target {
                return "–".to_string();
            }
            for _ in 0..30 {
                let mid = 0.5 * (lo + hi);
                if apogee(k_of(mid)) > target {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            format!("{:.2}", 0.5 * (lo + hi))
        };
        let target = r.rasaero * FT;
        // the geometric height whose altimeter reading is the measured apogee (the model's atmosphere)
        let measured_geometric = if r.baro {
            let (mut lo, mut hi) = (0.0, 4.0 * r.measured * FT);
            for _ in 0..50 {
                let mid = 0.5 * (lo + hi);
                if flights::indicated_above_pad(&r.input.launch, mid) < r.measured * FT {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        } else {
            r.measured * FT
        };
        println!(
            "| {} | {:.2} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            r.id,
            r.run.max_mach,
            sgn(pct(r.run.apogee / FT, r.rasaero)),
            sgn(pct(simulate(&without_exhaust_credit(&r.input)).summary.apogee, reference)),
            delta([0.9, 1.0, 1.0, 1.0, 1.0]),
            delta([1.0, 0.9, 1.0, 1.0, 1.0]),
            delta([1.0, 1.0, 0.9, 1.0, 1.0]),
            delta([1.0, 1.0, 1.0, 0.9, 1.0]),
            delta([1.0, 1.0, 1.0, 1.0, 0.9]),
            delta([0.9; 5]),
            solve(Some(0), target),
            solve(Some(1), target),
            solve(Some(2), target),
            solve(Some(3), target),
            solve(None, target),
            solve(None, measured_geometric)
        );
    }

    println!("\n## The same flights: where Bowshock's drag energy goes, and the boost\n");
    println!("Energy the flight spends against drag over the ascent (`cd_term q A_ref v dt`) by term, burning | coasting, as a percentage of the ascent's total; `burn` is the share of the total spent while the motor burns. Peak speed (ft/s): Bowshock's, Bowshock with the whole Cd scaled by the factor that gives RASAero II's apogee (`k apogee`, the table above), RASAero II's stored one, and `k peak`, the whole-Cd factor that gives RASAero II's peak speed where it is stored.\n");
    println!("| fixture | burn | friction | pressure | base | fins | lugs | BS peak | BS peak at k apogee | RASAero II peak | k peak |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    for r in rows.iter().filter(|r| pct(r.run.apogee / FT, r.rasaero).abs() > 5.0) {
        let res = simulate(&r.input);
        let a_ref = r.input.vehicle.reference_area();
        let mut e = [[0.0_f64; 2]; 5];
        for w in res.trajectory.samples.windows(2) {
            let (s, dt) = (&w[0], w[1].t - w[0].t);
            if s.t >= res.summary.time_to_apogee {
                break;
            }
            let phase = usize::from(s.thrust <= 0.0);
            for (i, cd) in [s.cd_friction, s.cd_pressure, s.cd_base, s.cd_fins, s.cd_protuberances].into_iter().enumerate() {
                e[i][phase] += cd * s.dynamic_pressure * a_ref * s.air_speed * dt;
            }
        }
        let total: f64 = e.iter().flatten().sum();
        let burn: f64 = e.iter().map(|t| t[0]).sum();
        let aero = Aero::new(&r.input.vehicle);
        let flown = |k: f64| simulate(&with_table(&r.input, table_from(&aero, &r.mach, [k; 5], None))).summary;
        let solve = |target: f64, value: &dyn Fn(f64) -> f64| -> Option<f64> {
            let (mut lo, mut hi) = (0.3, 1.7);
            if value(lo) < target || value(hi) > target {
                return None;
            }
            for _ in 0..30 {
                let mid = 0.5 * (lo + hi);
                if value(mid) > target {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            Some(0.5 * (lo + hi))
        };
        let k_apogee = solve(r.rasaero * FT, &|k| flown(k).apogee);
        let k_peak = r.rasaero_velocity.and_then(|v| solve(v * FT, &|k| flown(k).max_velocity));
        let share = |i: usize| format!("{:.0} \\| {:.0}", 100.0 * e[i][0] / total, 100.0 * e[i][1] / total);
        println!(
            "| {} | {:.0} % | {} | {} | {} | {} | {} | {:.0} | {} | {} | {} |",
            r.id,
            100.0 * burn / total,
            share(0),
            share(1),
            share(2),
            share(3),
            share(4),
            res.summary.max_velocity / FT,
            k_apogee.map_or("–".to_string(), |k| format!("{:.0}", flown(k).max_velocity / FT)),
            r.rasaero_velocity.map_or("–".to_string(), |v| format!("{v:.0}")),
            k_peak.map_or("–".to_string(), |k| format!("{k:.2}"))
        );
    }
    Ok(())
}
