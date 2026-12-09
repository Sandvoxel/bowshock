//! The RASAero II comparison flights flown in OpenRocket: each fixture is built as a Bowshock document, exported with the `.ork` exporter, flown by the real OpenRocket
//! (`tools/openrocket-harness`) and set beside the measured apogee, RASAero II's prediction and Bowshock's own. Driven by
//! `tools/flight-comparison/openrocket-on-rasaero.sh`.
//!
//! ```text
//! cargo run --release -p bowshock-sim --example ork_on_rasaero -- export <dir>   # <dir>/<id>.ork, <dir>/motors/<id>.eng, <dir>/meta.json
//! cargo run --release -p bowshock-sim --example ork_on_rasaero -- table <dir>    # reads <dir>/out/<id>.json (the harness), prints the CSV
//! ```
//!
//! The fixtures are the ones with a RASAero II prediction (`rasaero.table_ft` above 0) of `crates/bowshock/assets/validation/flights` (and its `pending/` folder when
//! `BOWSHOCK_RASP_ENG` names RASAero II's `rasp.eng`, which holds their motors). A fixture is a nose, tube and transition sections, one fin set, a rail guide, a launch
//! weight and CG, a motor and a site: the document built from it has the airframe, the fin set, two rail buttons (RASAero II's convention for one guide, at 55 % and
//! 85 % of the length), a motor mount with the motor, one mass component that is the whole dry mass (everything else weighs nothing, so OpenRocket's launch mass and CG are
//! the fixture's), and one stored simulation at the fixture's site with no gusts. The motor is the curve Bowshock flies (`flown_points`), written as a RASP file that the harness
//! adds to OpenRocket's database, so both programs burn the same thrust curve.
//!
//! Not carried to OpenRocket (it has no such input): the nose tip radius, the nozzle exit diameter, and a fin's sharp-edged (hexagonal) section, written as an airfoil.

#[path = "../tests/scorecard/mod.rs"]
mod scorecard;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use bowshock_model::ork::{self, ExportOptions, MotorInfo};
use bowshock_model::{FinSection, Finish, FlightDef, FlightMotor, InternalKind, MassRole, MotorRef, NoseShape, PartKind, RadialKind, Rocket, Turbulence};
use bowshock_motors::MotorDb;
use bowshock_sim::simulate;
use scorecard::flights;
use serde_json::{json, Value};

const IN: f64 = 0.0254;
const FT: f64 = 0.3048;
const LB: f64 = 0.453_592_37;
const MPH: f64 = 0.447_04;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match (args.first().map(String::as_str), args.get(1)) {
        (Some("export"), Some(dir)) => export(Path::new(dir)),
        (Some("table"), Some(dir)) => table(Path::new(dir)),
        _ => Err("usage: ork_on_rasaero (export <dir> | table <dir>)".to_string()),
    };
    if let Err(e) = result {
        eprintln!("ork_on_rasaero: {e}");
        std::process::exit(1);
    }
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

fn need(v: &Value, key: &str, what: &str) -> Result<f64, String> {
    num(v, key).ok_or_else(|| format!("{what}: missing number `{key}`"))
}

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// The RASAero II fixtures: every non-`ork` fixture with a prediction, `pending/` ones only with the local RASP file.
fn fixtures(rasp: bool) -> Result<Vec<(PathBuf, Value)>, String> {
    let mut out = Vec::new();
    for dir in [flights::dir(), flights::dir().join("pending")] {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        paths.sort();
        for p in paths {
            let f = read_json(&p)?;
            let table = num(&f["rasaero"], "table_ft").unwrap_or(0.0);
            let pending = dir.ends_with("pending");
            if f["kind"] == "ork" || table <= 0.0 || (pending && !rasp) {
                continue;
            }
            out.push((p, f));
        }
    }
    Ok(out)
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

/// The index of the airframe part holding `station` and the station of its fore face.
fn part_at(r: &Rocket, station: f64) -> (usize, f64) {
    let stations = r.stations();
    let i = (0..r.parts().len()).find(|&i| station < stations[i + 1] - 1e-9).unwrap_or(r.parts().len() - 1);
    (i, stations[i])
}

/// The document of fixture `f` flown with `input` (see the module docs).
#[allow(clippy::field_reassign_with_default)]
fn build(f: &Value, input: &bowshock_sim::SimInput) -> Result<Rocket, String> {
    // (a `Rocket` has private fields: no struct update syntax from here)
    let mut r = Rocket::default();
    r.name = f["name"].as_str().or_else(|| f["id"].as_str()).unwrap_or("fixture").to_string();
    r.designer = "RASAero II comparison fixture".to_string();
    let finish = match num(f, "skin_roughness_in") {
        Some(v) => Finish::custom(v * IN),
        None => Finish::default(),
    };
    let nose = &f["nose"];
    let nose_len = need(nose, "length", "nose")? * IN;
    r.insert(
        0,
        PartKind::NoseCone {
            shape: nose_shape(nose["shape"].as_str().unwrap_or(""))?,
            length: nose_len,
            diameter: need(nose, "diameter", "nose")? * IN,
            tip_radius: num(nose, "blunt_radius").unwrap_or(0.0) * IN,
        },
    )
    .map_err(|e| e.to_string())?;
    for (i, s) in f["body"].as_array().ok_or("missing `body`")?.iter().enumerate() {
        let what = format!("body[{i}]");
        let (fore, aft) = (need(s, "fore_diameter", &what)? * IN, need(s, "aft_diameter", &what)? * IN);
        let length = need(s, "length", &what)? * IN;
        let kind = if (fore - aft).abs() < 1e-9 {
            PartKind::BodyTube { length, diameter: fore }
        } else {
            PartKind::Transition { length, fore_diameter: fore, aft_diameter: aft }
        };
        let at = r.parts().len();
        r.insert(at, kind).map_err(|e| e.to_string())?;
    }
    let ids: Vec<_> = r.parts().iter().map(|p| p.id).collect();
    for id in &ids {
        r.set_finish(*id, finish);
    }
    let length = r.length();

    // The fin set: its root's fore end is `te_to_base + root` ahead of the base.
    let fin = &f["fins"];
    let (root, te_to_base) = (need(fin, "root_chord", "fins")? * IN, need(fin, "te_to_base", "fins")? * IN);
    let le = length - te_to_base - root;
    let (fi, fstation) = part_at(&r, le + 0.5 * root);
    let parent = r.parts()[fi].id;
    let fin_id = r
        .attach_radial(
            parent,
            le - fstation,
            0.0,
            need(fin, "count", "fins")? as u8,
            RadialKind::FinSet {
                root_chord: root,
                tip_chord: need(fin, "tip_chord", "fins")? * IN,
                span: need(fin, "span", "fins")? * IN,
                sweep: need(fin, "sweep", "fins")? * IN,
                thickness: need(fin, "thickness", "fins")? * IN,
            },
        )
        .map_err(|e| format!("fins: {e:?}"))?;
    let wedge = num(fin, "wedge_fraction").unwrap_or(0.0);
    r.set_fin_section(
        fin_id,
        match fin["section"].as_str().unwrap_or("") {
            "rounded" => FinSection::Rounded,
            "square" => FinSection::Square,
            "airfoil" => FinSection::Airfoil,
            "hexagonal" => FinSection::Hexagonal(FinSection::clamp_wedge_fraction(wedge)),
            s => return Err(format!("fin section `{s}`")),
        },
    );
    r.set_finish(fin_id, finish);

    // The rail guide of the file is flown as two buttons (RASAero II's convention).
    if let Some(guide) = f.get("rail_guide").filter(|g| g.is_object()) {
        let (height, diameter) = (num(guide, "height").unwrap_or(0.0) * IN, num(guide, "diameter").unwrap_or(0.0) * IN);
        for s in [0.55, 0.85] {
            let (i, st) = part_at(&r, s * length);
            let parent = r.parts()[i].id;
            let id = r
                .attach_radial(parent, s * length - st - 0.5 * diameter, 0.0, 1, RadialKind::RailButton { height, diameter })
                .map_err(|e| format!("rail guide: {e:?}"))?;
            r.set_finish(id, finish);
        }
    }

    // The motor in a mount at the base; the thrust curve is the one Bowshock flies.
    let stage = input.vehicle.stages.first().ok_or("no stage")?;
    let motor = &stage.motor.as_ref().ok_or("no motor")?.curve;
    let last = r.parts().len() - 1;
    let (last_id, last_station) = (r.parts()[last].id, r.stations()[last]);
    let bore = r.parts()[last].inner_diameter_at(r.parts()[last].kind.length());
    let outer = if motor.diameter + 0.002 <= bore { motor.diameter + 0.002 } else { bore.max(motor.diameter) };
    let mount = r
        .attach_internal(
            last_id,
            0.0,
            InternalKind::InnerTube { outer_diameter: outer, thickness: 0.001, length: motor.length, motor_mount: true, overhang: 0.0 },
        )
        .map_err(|e| format!("motor mount: {e:?}"))?;
    // A motor longer than the last part runs up into the part ahead: its tube starts before its parent.
    r.move_internal(mount, last_id, length - motor.length - last_station).map_err(|e| format!("motor mount: {e:?}"))?;
    let m = &f["motor"];
    let (designation, manufacturer) = (m["designation"].as_str().unwrap_or("").to_string(), m["manufacturer"].as_str().unwrap_or("").to_string());
    let config = r.active_config_id();
    r.set_motor(config, mount, Some(MotorRef::new(designation, manufacturer))).map_err(|e| format!("{e:?}"))?;
    // No ejection charge: the flight is flown to apogee.
    r.set_motor_delay(config, mount, f64::INFINITY).map_err(|e| format!("{e:?}"))?;

    // The mass: everything weighs nothing but one component carrying the dry mass at the dry CG.
    let (launch_mass, cg) = (need(f, "launch_weight_lb", "fixture")? * LB, need(f, "cg_in", "fixture")? * IN);
    let dry = launch_mass - motor.total_mass;
    let dry_cg = (launch_mass * cg - motor.total_mass * (length - 0.5 * motor.length)) / dry;
    for id in r.ids() {
        r.set_mass_override(id, Some(0.0));
    }
    let (di, dstation) = part_at(&r, dry_cg);
    let dry_parent = r.parts()[di].id;
    let lump = 0.01;
    let dry_id = r
        .attach_internal(
            dry_parent,
            dry_cg - dstation - 0.5 * lump,
            InternalKind::MassComponent { mass: dry, length: lump, diameter: Some(0.01), role: MassRole::Generic },
        )
        .map_err(|e| format!("dry mass: {e:?}"))?;
    r.set_mass_override(dry_id, None);

    // The launch: the fixture's site, no gusts.
    let l = &input.launch;
    let mut flight = FlightDef::nominal(1);
    flight.name = f["id"].as_str().unwrap_or("flight").to_string();
    flight.motor = FlightMotor::Active;
    flight.conditions.rail_length = l.rail_length;
    flight.conditions.launch_angle = l.angle_from_vertical;
    flight.conditions.wind_speed = l.wind_speed;
    flight.conditions.turbulence = Turbulence::Off;
    flight.conditions.site_altitude = l.site_altitude;
    flight.conditions.temperature = l.ground_temperature;
    r.set_flights(vec![flight]);
    let _ = (FT, MPH);
    Ok(r)
}

/// The thrust curve as a RASP file (one motor, no delay, the manufacturer last).
fn rasp(designation: &str, manufacturer: &str, c: &bowshock_sim::ThrustCurve) -> String {
    let mut s = String::new();
    let maker = manufacturer.split_whitespace().collect::<Vec<_>>().join("_");
    let _ = writeln!(s, "; the thrust curve Bowshock flies, written by the ork_on_rasaero example");
    let _ = writeln!(
        s,
        "{designation} {:.3} {:.3} P {:.6} {:.6} {}",
        c.diameter * 1e3,
        c.length * 1e3,
        c.propellant_mass,
        c.total_mass,
        if maker.is_empty() { "Bowshock" } else { &maker }
    );
    for (t, thrust) in c.points.iter().filter(|(t, th)| *t > 0.0 || *th > 0.0) {
        let _ = writeln!(s, "   {t:.6} {thrust:.6}");
    }
    s
}

fn export(dir: &Path) -> Result<(), String> {
    let rasp_text = std::env::var_os("BOWSHOCK_RASP_ENG").and_then(|p| std::fs::read_to_string(p).ok());
    if rasp_text.is_none() {
        eprintln!("BOWSHOCK_RASP_ENG is not set: the pending (supersonic) fixtures are skipped");
    }
    std::fs::create_dir_all(dir.join("motors")).map_err(|e| e.to_string())?;
    let db = MotorDb::bundled();
    let mut meta: Vec<Value> = Vec::new();
    for (path, f) in fixtures(rasp_text.is_some())? {
        let id = f["id"].as_str().unwrap_or("?").to_string();
        let pending = path.parent().is_some_and(|d| d.ends_with("pending"));
        let input = match flights::input_for(&f, &db, if pending { rasp_text.as_deref() } else { None }) {
            Ok(i) => i,
            Err(e) => {
                eprintln!("{id}: skipped: {e}");
                continue;
            }
        };
        let rocket = match build(&f, &input) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{id}: skipped: {e}");
                continue;
            }
        };
        let curve = input.vehicle.stages[0].motor.as_ref().map(|m| m.curve.clone()).ok_or("no motor")?;
        let m = &f["motor"];
        let (designation, manufacturer) = (m["designation"].as_str().unwrap_or(""), m["manufacturer"].as_str().unwrap_or(""));
        let info = |_: &MotorRef| Some(MotorInfo { diameter: curve.diameter, length: curve.length, digest: None });
        let out = ork::export(&rocket, &ExportOptions { motor_info: Some(&info), creator: "Bowshock ork_on_rasaero".to_string(), ..ExportOptions::default() });
        std::fs::write(dir.join(format!("{id}.ork")), &out.bytes).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("motors").join(format!("{id}.eng")), rasp(designation, manufacturer, &curve)).map_err(|e| e.to_string())?;
        // Bowshock's own flight and balance of the same fixture.
        let baro = f["measured"]["instrument"].as_str().or_else(|| f["measured"]["data"].as_str()).unwrap_or("").to_lowercase().contains("barometric");
        let summary = simulate(&input).summary;
        let indicated = if baro { flights::indicated_above_pad(&input.launch, summary.apogee) } else { summary.apogee };
        let balance = bowshock_sim::from_model::balance(&rocket, &motor_db_with(&rocket, &curve), bowshock_sim::from_model::Phase::Full, 0.3, 0.0, true).ok();
        meta.push(json!({
            "id": id,
            "name": f["name"],
            "motor": format!("{manufacturer} {designation}").trim(),
            "measured_ft": num(&f["measured"], "apogee_ft"),
            "rasaero_ft": num(&f["rasaero"], "table_ft"),
            "rasaero_peak_ft_s": num(&f["rasaero"], "max_velocity_ft_s"),
            "barometric": baro,
            "roughness_um": rocket.parts()[0].finish.roughness() * 1e6,
            "site": f["site"],
            "fixture_mass_kg": need(&f, "launch_weight_lb", "fixture")? * LB,
            "fixture_cg_m": need(&f, "cg_in", "fixture")? * IN,
            "bowshock_geometric_m": summary.apogee,
            "bowshock_as_read_m": indicated,
            "bowshock_peak_mach": summary.max_mach,
            "bowshock_peak_m_s": summary.max_velocity,
            "bowshock_mass_kg": balance.as_ref().map(|b| b.mass),
            "bowshock_cg_m": balance.as_ref().map(|b| b.cg),
            "bowshock_cp_m": balance.as_ref().map(|b| b.cp),
            "reference_diameter_m": rocket.reference_diameter(),
            "site_altitude_m": input.launch.site_altitude,
            "ground_temperature_k": input.launch.ground_temperature,
            "warnings": out.warnings,
        }));
        eprintln!("{id}: exported ({} things OpenRocket cannot hold)", out.warnings.len());
    }
    std::fs::write(dir.join("meta.json"), serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    println!("{} fixtures exported to {}", meta.len(), dir.display());
    Ok(())
}

/// A motor database holding the motor of `rocket`'s configuration (the curve the fixture flies), for [`bowshock_sim::from_model::balance`].
fn motor_db_with(rocket: &Rocket, c: &bowshock_sim::ThrustCurve) -> MotorDb {
    let mut db = MotorDb::default();
    if let Some(slot) = rocket.active_configuration().motors.iter().find_map(|s| s.motor.as_ref()) {
        let text = rasp(&slot.designation, &slot.manufacturer, c);
        let _ = db.add_eng_str(&text);
    }
    db
}

// ---- the table ----------------------------------------------------------------------------------------------------------------

fn pct(a: f64, b: f64) -> f64 {
    100.0 * (a / b - 1.0)
}

/// What is known about a flight where OpenRocket is far from the others (see the module docs of `tools/flight-comparison/openrocket-on-rasaero.sh`).
fn note_for(id: &str, tumbled: bool) -> &'static str {
    match (id, tumbled) {
        (_, true) => "OpenRocket tumbled mid-burn at about Mach 2.3 (large angle of attack): its apogee is not a flight of the rocket and is left out of the aggregate",
        ("kinsel-a601", _) => {
            "mass, CG, motor impulse and stability match the fixture and OpenRocket does not tumble; its supersonic drag is lower (peak Mach 2.35 against Bowshock 2.08); fin section square instead of airfoil moves OpenRocket's apogee only from 18618 to 16977 m, Bowshock is 13993 m: the aerodynamic models differ, not the export"
        }
        _ => "",
    }
}

fn table(dir: &Path) -> Result<(), String> {
    let meta = read_json(&dir.join("meta.json"))?;
    let launch_for = |m: &Value| {
        let s = &m["site"];
        bowshock_sim::Launch {
            site_altitude: num(m, "site_altitude_m").unwrap_or(0.0),
            ground_temperature: num(m, "ground_temperature_k").unwrap_or(288.15),
            rail_length: num(s, "rod_length_ft").unwrap_or(0.0) * FT,
            ..bowshock_sim::Launch::default()
        }
    };
    println!(
        "id,motor,measured_ft,rasaero_ft,bowshock_ft,openrocket_ft,bowshock_as_read_ft,openrocket_as_read_ft,openrocket_vs_rasaero_pct,bowshock_vs_rasaero_pct,openrocket_vs_bowshock_pct,\
         openrocket_vs_measured_pct,bowshock_vs_measured_pct,rasaero_vs_measured_pct,peak_mach_bowshock,peak_mach_openrocket,peak_ft_s_rasaero,peak_ft_s_bowshock,peak_ft_s_openrocket,\
         launch_mass_kg_fixture,launch_mass_kg_openrocket,cg_m_fixture,cg_m_openrocket,cp_m_bowshock,cp_m_openrocket,openrocket_load_warnings,openrocket_tumbled,note"
    );
    let mut rows = 0;
    let mut diffs: Vec<(f64, f64)> = Vec::new();
    for m in meta.as_array().into_iter().flatten() {
        let id = m["id"].as_str().unwrap_or("?");
        let harness = match read_json(&dir.join("out").join(format!("{id}.json"))) {
            Ok(h) => h,
            Err(e) => {
                eprintln!("{id}: no OpenRocket result: {e}");
                continue;
            }
        };
        let sim = harness["simulations"].as_array().and_then(|s| s.iter().find(|s| s["variant"] == "stored")).cloned().unwrap_or(Value::Null);
        let config = harness["configs"].get(0).cloned().unwrap_or(Value::Null);
        let apogee = num(&sim["results"], "apogee_m");
        let Some(or) = apogee else {
            eprintln!("{id}: OpenRocket produced no apogee");
            continue;
        };
        let (measured, rasaero) = (num(m, "measured_ft").unwrap_or(f64::NAN), num(m, "rasaero_ft").unwrap_or(f64::NAN));
        let (bs, bs_read) = (num(m, "bowshock_geometric_m").unwrap_or(f64::NAN), num(m, "bowshock_as_read_m").unwrap_or(f64::NAN));
        let or_read = if m["barometric"].as_bool().unwrap_or(false) { flights::indicated_above_pad(&launch_for(m), or) } else { or };
        // the cp of OpenRocket's table at Mach 0.3 and no angle of attack (the builder's readout of Bowshock)
        let or_cp = config["aero"]
            .as_array()
            .and_then(|a| a.iter().find(|r| (num(r, "mach").unwrap_or(0.0) - 0.3).abs() < 1e-6 && num(r, "alpha_deg").unwrap_or(1.0) == 0.0))
            .and_then(|r| num(r, "cp_x"));
        let fmt = |v: Option<f64>, digits: usize| v.map_or(String::new(), |v| format!("{v:.digits$}"));
        let warnings = harness["load_warnings"].as_array().map_or(0, Vec::len);
        // OpenRocket's flight warning for a rocket that turned over (its Barrowman model is unreliable at supersonic speeds)
        let tumbled = sim["results"]["warnings"].as_str().is_some_and(|w| w.contains("Large angle of attack"));
        let note = note_for(id, tumbled);
        if !tumbled {
            diffs.push((pct(or / FT, rasaero), pct(bs / FT, rasaero)));
        }
        println!(
            "{id},{},{:.0},{:.0},{:.0},{:.0},{:.0},{:.0},{:+.1},{:+.1},{:+.1},{:+.1},{:+.1},{:+.1},{},{},{},{},{},{},{},{},{},{},{},{warnings},{tumbled},\"{note}\"",
            m["motor"].as_str().unwrap_or("").replace(',', " "),
            measured,
            rasaero,
            bs / FT,
            or / FT,
            bs_read / FT,
            or_read / FT,
            pct(or / FT, rasaero),
            pct(bs / FT, rasaero),
            pct(or, bs),
            pct(or_read / FT, measured),
            pct(bs_read / FT, measured),
            pct(rasaero, measured),
            fmt(num(m, "bowshock_peak_mach"), 2),
            fmt(num(&sim["results"], "max_mach"), 2),
            fmt(num(m, "rasaero_peak_ft_s"), 0),
            fmt(num(m, "bowshock_peak_m_s").map(|v| v / FT), 0),
            fmt(num(&sim["results"], "max_velocity_ms").map(|v| v / FT), 0),
            fmt(num(m, "fixture_mass_kg"), 3),
            fmt(num(&config, "launch_mass_kg"), 3),
            fmt(num(m, "fixture_cg_m"), 4),
            fmt(num(&config, "launch_cg_x"), 4),
            fmt(num(m, "bowshock_cp_m"), 4),
            fmt(or_cp, 4),
        );
        rows += 1;
    }
    if rows == 0 {
        return Err("no flights in the table".to_string());
    }
    // the aggregate leaves out a flight OpenRocket tumbled in: its apogee is not a flight of the rocket
    let n = diffs.len() as f64;
    let mean = |f: fn(&(f64, f64)) -> f64| diffs.iter().map(f).sum::<f64>() / n;
    eprintln!(
        "{} of {rows} flights (those OpenRocket did not tumble in): against RASAero II, OpenRocket mean {:+.1} % and mean |difference| {:.1} %, Bowshock mean {:+.1} % and mean |difference| {:.1} %",
        diffs.len(),
        mean(|d| d.0),
        mean(|d| d.0.abs()),
        mean(|d| d.1),
        mean(|d| d.1.abs())
    );
    Ok(())
}
