//! Flies the fixtures and stores the local-motor results.

use std::path::{Path, PathBuf};

use bowshock_motors::MotorDb;
use bowshock_sim::simulate;
use serde_json::Value;

use super::super::registry::Split;
use super::conditions::launch;
use super::fixture::{need, num, Setting};
use super::input::input_of;
use super::{dir, FT, MAX_VELOCITY, TIME_TO_APOGEE};
use super::{indicated_above_pad, own_motor_file, FlightRow, Skipped, SplitLists, MASS_PROVENANCES};

pub(super) fn fly(f: &Value, db: &MotorDb, rasp: Option<&str>, lists: &SplitLists) -> Result<FlightRow, String> {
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
    let (descent, descent_error) = match super::super::descent::evaluate(f, &id, split, &input, geometric, &descent_read) {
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
        extras,
        mass_provenance,
        reference,
        descent,
        descent_error,
    })
}

/// The text of the local RASP file (`BOWSHOCK_RASP_ENG`, a motor file in RASP `.eng` format that must not be redistributed), if the variable names a readable file.
pub(super) fn local_rasp() -> Option<String> {
    let path = std::env::var_os("BOWSHOCK_RASP_ENG")?;
    match std::fs::read_to_string(&path) {
        Ok(text) => Some(text),
        Err(e) => {
            eprintln!("BOWSHOCK_RASP_ENG {}: {e}", Path::new(&path).display());
            None
        }
    }
}

/// The motor `designation` of a RASP file's text, parsed alone; the RASP name may carry a suffix (`L1080BB` for `L1080`), so the block whose name the fixture's `notes` mention wins, else the first that parses.
pub(super) fn rasp_motor(text: &str, designation: &str, notes: &str) -> Result<MotorDb, String> {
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

pub(super) fn json_files(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect())
        .unwrap_or_default();
    paths.sort();
    paths
}

/// `tests/data/validation/flights-local.json`: our numbers of the last local run (`pending/` fixtures flown from the owner's RASP file), so that `docs/validation.md`
/// keeps them when the file is regenerated without one. Not the motor curves.
pub fn local_path() -> PathBuf {
    super::super::registry::root().join("flights-local.json")
}

/// The stored local rows (empty when the file is missing).
pub(super) fn stored_local() -> Vec<FlightRow> {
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
        "note": "Our numbers of the last local run of the `pending/` flight fixtures with the motors of a local RASP-format motor file that cannot be redistributed (BOWSHOCK_RASP_ENG), written by the scorecard example. The curves are not stored. Reproducing needs that file.",
        "flights": rows.iter().filter(|r| r.local).map(|r| serde_json::json!({
            "id": r.id, "name": r.name, "split": r.split.name(), "motor": r.motor, "instrument": r.instrument, "measured_ft": r.measured_ft, "predicted_ft": r.predicted_ft,
            "design_setting_ft": r.design_setting_ft,
            "geometric_ft": r.geometric_ft, "peak_mach": r.peak_mach, "confidence": r.confidence, "mass_provenance": r.mass_provenance,
            "extras": r.extras.iter().map(|(n, u, m, p)| serde_json::json!({ "name": n, "unit": u, "measured": m, "predicted": p })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

/// Flies every fixture of the flights folder; unbuildable ones are returned with the reason. `pending/` fixtures fly when `BOWSHOCK_RASP_ENG` names the owner's RASP file, else their stored numbers (`flights-local.json`) return, marked `local`.
/// Sealed flights are neither flown nor returned.
pub fn run() -> (Vec<FlightRow>, Vec<Skipped>) {
    run_for(false)
}

/// The sealed flights only (`scorecard --sealed`).
pub fn run_sealed() -> (Vec<FlightRow>, Vec<Skipped>) {
    run_for(true)
}

pub(super) fn run_for(sealed: bool) -> (Vec<FlightRow>, Vec<Skipped>) {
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
    for result in super::super::par_map(&jobs, |(p, with_rasp)| one(p, if *with_rasp { local.as_deref() } else { None })).into_iter().flatten() {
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
