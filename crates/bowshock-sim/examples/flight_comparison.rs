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
        _ => Err("usage: flight_comparison (ids | harness-site <id> | table <harness-dir> | decompose <harness-dir> | implied <harness-dir> | rasaero | \
                      rasaero-export <workdir> | rasaero-ork <csv> [harness-dir])"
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
        println!("| Mach | OR total | BS total | Δ | OR friction | BS friction+fins+lugs | Δ | OR pressure | BS pressure | OR base | BS base | Δ | BS power-on total | BS friction \\| fins \\| lugs | OR fin sets (components) |");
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
            let or_fins: f64 =
                comps.iter().filter(|r| (f(r, "mach") - m).abs() < 1e-9 && r["type"].as_str().is_some_and(|t| t.contains("Fin"))).map(|r| f(r, "cd")).sum();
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
