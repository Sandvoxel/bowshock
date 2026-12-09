//! Compares Bowshock's aerodynamics with RASAero II's on the same rockets (the `.ork` set of the OpenRocket comparison).
//!
//! ```text
//! tools/compare-rasaero/run.sh [workdir]          # everything below, including driving RASAero II
//! cargo run --release -p bowshock-sim --example compare_rasaero -- export  <workdir> <label>=<file.ork> ...
//! cargo run --release -p bowshock-sim --example compare_rasaero -- compare <workdir> <label>=<file.ork> ...
//! ```
//!
//! `export` imports each `.ork` ([`bowshock_model::ork`]) and writes `<workdir>/cdx1/<label>.CDX1` ([`bowshock_model::cdx1`]); a rocket RASAero II cannot represent
//! (pods, tube fins) is skipped and said so. `manifest.tsv` lists `label`, stage count and whether the CSV is the sustainer plus its boosters. RASAero II is then driven
//! to write `<workdir>/csv/<label>.csv` (Aero Plots, *File > Export > To CSV File*, the whole vehicle).
//!
//! `compare` reads those CSVs and prints Markdown: Bowshock's drag (power-off and power-on), CNalpha and CP at RASAero's own conditions. Conditions: ISA sea level and
//! RASAero's Reynolds number column (Mach-dependent, from its rocket length) fed to Bowshock as `Re / length`, so both start from the same skin friction; the
//! finish is the roughness RASAero II was told (the nearest of its eight to the rocket's own, [`bowshock_model::cdx1::Export::roughness`]) on every surface, and the
//! flow is fully turbulent in both (RASAero's `Turbulence` True, Bowshock's default). RASAero II's numbers come from the 0 / 2 / 4 degree tables of the CSV. Its
//! "CNalpha (0 to 4 deg)" is the Barrowman slope (its CN is linear in alpha subsonically; the Rogers viscous term is off), so Bowshock's is its slope at alpha = 0
//! (its slope at 4 degrees, with the Jorgensen viscous crossflow body lift, is shown beside it); the CP is compared at alpha = 0.
//! OpenRocket's numbers (`<workdir>/ref/<label>.json`, from `tools/openrocket-harness`) join the rows of the Mach numbers they tabulate (0.05 steps to 3.95) when present.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bowshock_model::cdx1;
use bowshock_model::{ork, Rocket};
use bowshock_motors::MotorDb;
use bowshock_sim::atmosphere::Atmosphere;
use bowshock_sim::from_model::{vehicle, Phase};
use bowshock_sim::{Aero, Vehicle};
use serde_json::Value;

const IN: f64 = 1.0 / 0.0254;
/// The Mach numbers of the static tables.
const TABLE: [f64; 6] = [0.3, 0.8, 1.2, 2.0, 3.0, 4.0];
/// The sweep the worst cases are taken over (RASAero II's CSV goes to Mach 25; the OpenRocket comparison's table to Mach 3.95).
const SWEEP: (f64, f64) = (0.1, 4.0);

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap_or_default();
    let dir = PathBuf::from(args.next().unwrap_or_default());
    let specs: Vec<(String, PathBuf)> = args
        .map(|s| {
            let (label, path) = s.split_once('=').map_or((s.clone(), s.clone()), |(a, b)| (a.to_string(), b.to_string()));
            (label, PathBuf::from(path))
        })
        .collect();
    if dir.as_os_str().is_empty() || specs.is_empty() || !["export", "compare"].contains(&mode.as_str()) {
        eprintln!("usage: compare_rasaero (export|compare) <workdir> <label>=<file.ork> ...");
        std::process::exit(2);
    }
    match mode.as_str() {
        "export" => export_all(&dir, &specs),
        _ => compare_all(&dir, &specs),
    }
}

/// One rocket as both programs see it: the imported document with the configuration OpenRocket flew first, its motors, and the export.
struct Case {
    rocket: Rocket,
    db: MotorDb,
    reference: Option<Value>,
    import_warnings: usize,
}

fn load(dir: &Path, path: &Path) -> Result<Case, String> {
    let imp = ork::import_file(path).map_err(|e| e.to_string())?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let reference: Option<Value> = std::fs::read_to_string(dir.join("ref").join(format!("{stem}.json"))).ok().and_then(|t| serde_json::from_str(&t).ok());
    let mut rocket = imp.rocket.clone();
    let mut db = MotorDb::default();
    if let Some(r) = &reference {
        let sims = r["simulations"].as_array().cloned().unwrap_or_default();
        let first = sims.first().and_then(|s| s["config"].as_str().map(str::to_string)).or_else(|| r["configs"][0]["id"].as_str().map(str::to_string));
        if let Some(short) = first {
            if let Some(i) = imp.config_ids.iter().position(|id| id.starts_with(&short)) {
                if let Some(id) = rocket.configurations().get(i).map(|c| c.id) {
                    rocket.select_configuration(id);
                }
            }
            if let Some(cfg) = r["configs"].as_array().and_then(|a| a.iter().find(|c| c["id"] == short.as_str())) {
                for m in cfg["motors"].as_array().into_iter().flatten() {
                    if let Some(file) = m["eng_file"].as_str() {
                        let _ = db.load_eng_file(dir.join("ref").join(file));
                    }
                }
            }
        }
    }
    db.motors.extend(MotorDb::bundled().motors);
    Ok(Case { rocket, db, reference, import_warnings: imp.warnings.len() })
}

/// The nozzle exit diameters the vehicle's motors give, top stage first (m).
fn nozzles(v: &Vehicle) -> Vec<f64> {
    v.stages.iter().rev().map(|s| s.motor.as_ref().map_or(0.0, |m| m.curve.nozzle_exit_diameter())).collect()
}

fn cdx1_of(case: &Case) -> Result<(cdx1::Export, Vehicle), String> {
    let v = vehicle(&case.rocket, &case.db, Phase::Full).map_err(|e| e.to_string())?;
    let export = cdx1::export(&case.rocket, &cdx1::Options { nozzle_exit: nozzles(&v), ..cdx1::Options::default() })?;
    Ok((export, v))
}

/// The rockets that get the diagnostic variants below.
const DIAGNOSED: [&str; 2] = ["simple_model_rocket", "dual_parachute"];

/// The diagnostic variants of a rocket with fins and launch lugs: lugs half as long, then each removing more: no lugs, then fins as thin as a sheet (0.1 mm), then no fins. They show
/// where a drag difference lives (the lugs, the fins' thickness, the body).
fn diag_variants(rocket: &Rocket) -> Vec<(&'static str, Rocket)> {
    // half-length launch lugs first: how the lug drag scales with the lug
    let mut half = rocket.clone();
    let lugs: Vec<_> = half
        .radials()
        .iter()
        .filter_map(|x| if let bowshock_model::RadialKind::LaunchLug { length, diameter } = x.kind { Some((x.id, length, diameter, x.count)) } else { None })
        .collect();
    for (id, length, diameter, count) in lugs {
        half.set_radial(id, bowshock_model::RadialKind::LaunchLug { length: length / 2.0, diameter }, count);
    }
    let mut r = rocket.clone();
    let lugs: Vec<_> = r
        .radials()
        .iter()
        .filter(|x| matches!(x.kind, bowshock_model::RadialKind::LaunchLug { .. } | bowshock_model::RadialKind::RailButton { .. }))
        .map(|x| x.id)
        .collect();
    for id in lugs {
        r.remove_radial(id);
    }
    let nolugs = r.clone();
    let fins: Vec<_> = r.radials().iter().filter(|x| x.kind.is_fin()).map(|x| (x.id, x.kind.clone(), x.count)).collect();
    for (id, kind, count) in &fins {
        if let bowshock_model::RadialKind::FinSet { root_chord, tip_chord, span, sweep, .. } = *kind {
            r.set_radial(*id, bowshock_model::RadialKind::FinSet { root_chord, tip_chord, span, sweep, thickness: 1e-4 }, *count);
        }
    }
    let thin = r.clone();
    for (id, ..) in &fins {
        r.remove_radial(*id);
    }
    vec![("diag_halflug", half), ("diag_nolugs", nolugs), ("diag_thinfins", thin), ("diag_bare", r)]
}

/// Pods and tube fins have no RASAero II equivalent at all (the rest is approximated and warned): those rockets are not run.
fn unrepresentable(e: &cdx1::Export) -> Option<&str> {
    e.warnings.iter().find(|w| w.contains("pods, strap-on boosters")).map(String::as_str)
}

/// The `.CDX1` with a simulation that only carries the nozzle exit diameters of the stages (m, top stage first): RASAero II takes its power-on drag from the
/// nozzle of the simulation it holds, which needs a motor of its own database. It is the placeholder motors of its own example file; no flight is run. The
/// app's export leaves the simulation list empty (the user chooses motors in RASAero II); only this harness fills it in.
fn with_nozzles(xml: &str, nozzles: &[f64]) -> String {
    let n = |i: usize| format!("{:.5}", nozzles.get(i).copied().unwrap_or(0.0) * IN);
    let boosters = xml.matches("<Booster>").count();
    let mut sim = String::from("<SimulationList>\r\n    <Simulation>\r\n");
    let mut add = |k: &str, v: &str| sim.push_str(&format!("      <{k}>{v}</{k}>\r\n"));
    add("SustainerEngine", "M685W-Proto  (AT)");
    add("SustainerLaunchWt", "22.79");
    add("SustainerNozzleDiameter", &n(0));
    add("SustainerCG", "37.9");
    add("SustainerIgnitionDelay", "6");
    if boosters >= 1 {
        add("Booster1Engine", "N1048  (AT)");
        add("Booster1LaunchWt", "61");
        add("Booster1SeparationDelay", "0");
        add("Booster1IgnitionDelay", "0");
        add("Booster1CG", "77.5");
        add("Booster1NozzleDiameter", &n(1));
        add("IncludeBooster1", "True");
    }
    for (k, v) in [("Booster2LaunchWt", "0"), ("Booster2Delay", "0"), ("Booster2CG", "0"), ("Booster2NozzleDiameter", "0"), ("IncludeBooster2", "False")] {
        add(k, v);
    }
    for k in ["FlightTime", "TimetoApogee", "MaxAltitude", "MaxVelocity", "OptimumWt", "OptimumMaxAlt"] {
        add(k, "0");
    }
    sim.push_str("    </Simulation>\r\n  </SimulationList>");
    xml.replace("<SimulationList />", &sim)
}

fn export_all(dir: &Path, specs: &[(String, PathBuf)]) {
    std::fs::create_dir_all(dir.join("cdx1")).expect("create the output folder");
    let mut manifest = String::new();
    println!("## Rockets exported to RASAero II (`.CDX1`)\n");
    println!("| rocket | RASAero II file | stages | surface | not carried over |");
    println!("|---|---|---|---|---|");
    for (label, path) in specs {
        let case = match load(dir, path) {
            Ok(c) => c,
            Err(e) => {
                println!("| {label} | skipped: {e} | | | |");
                continue;
            }
        };
        let (export, v) = match cdx1_of(&case) {
            Ok(x) => x,
            Err(e) => {
                println!("| {label} | skipped: {e} | | | |");
                continue;
            }
        };
        if let Some(why) = unrepresentable(&export) {
            println!("| {label} | **skipped** | | | {why} |");
            continue;
        }
        let xml = with_nozzles(&export.xml, &nozzles(&v));
        let stages = case.rocket.stages().len().min(3);
        let file = dir.join("cdx1").join(format!("{label}.CDX1"));
        std::fs::write(&file, &xml).expect("write the CDX1");
        manifest.push_str(&format!("{label}\t{stages}\n"));
        if DIAGNOSED.contains(&label.as_str()) {
            for (suffix, variant) in diag_variants(&case.rocket) {
                let v = Case { rocket: variant, db: case.db.clone(), reference: None, import_warnings: 0 };
                if let Ok((e, vv)) = cdx1_of(&v) {
                    std::fs::write(dir.join("cdx1").join(format!("{label}_{suffix}.CDX1")), with_nozzles(&e.xml, &nozzles(&vv))).expect("write the CDX1");
                    manifest.push_str(&format!("{label}_{suffix}\t1\n"));
                    if suffix == "diag_bare" {
                        // the same bare body as RASAero II's default: smooth surface, laminar flow turning turbulent
                        let smooth = with_nozzles(&e.xml, &nozzles(&vv))
                            .replace("<Surface>Rough Camouflage Paint</Surface>", "<Surface>Smooth (Zero Roughness)</Surface>")
                            .replace("<Turbulence>True</Turbulence>", "<Turbulence>False</Turbulence>");
                        std::fs::write(dir.join("cdx1").join(format!("{label}_diag_baresmooth.CDX1")), smooth).expect("write the CDX1");
                        manifest.push_str(&format!("{label}_diag_baresmooth\t1\n"));
                    }
                }
            }
        }
        let notes = if export.warnings.is_empty() { "nothing".to_string() } else { export.warnings.join("; ") };
        println!("| {label} | `{}` | {stages} | {} | {notes} |", file.file_name().and_then(|n| n.to_str()).unwrap_or(""), export.surface);
    }
    std::fs::write(dir.join("manifest.tsv"), manifest).expect("write the manifest");
}

/// One row of RASAero II's CSV.
#[derive(Clone, Copy, Debug)]
struct Row {
    mach: f64,
    alpha: f64,
    cd_off: f64,
    cd_on: f64,
    cna: f64,
    cp: f64,
    re: f64,
}

fn read_csv(path: &Path) -> Result<Vec<Row>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rows = Vec::new();
    for line in text.lines().skip(1) {
        let c: Vec<f64> = line.split(',').map(|x| x.trim().parse().unwrap_or(f64::NAN)).collect();
        if c.len() < 15 {
            continue;
        }
        rows.push(Row { mach: c[0], alpha: c[1], cd_off: c[3], cd_on: c[4], cna: c[11], cp: c[12], re: c[14] });
    }
    if rows.is_empty() {
        return Err(format!("{}: no rows", path.display()));
    }
    Ok(rows)
}

fn pct(bs: f64, other: f64) -> f64 {
    if other.abs() < 1e-12 {
        f64::NAN
    } else {
        100.0 * (bs - other) / other
    }
}

fn signed(x: f64) -> String {
    if x.is_nan() {
        "–".to_string()
    } else {
        format!("{x:+.1}%")
    }
}

fn cell(x: f64, digits: usize) -> String {
    if x.is_nan() {
        "–".to_string()
    } else {
        format!("{x:.digits$}")
    }
}

#[derive(Default, Clone, Copy)]
struct Worst {
    value: f64,
    mach: f64,
}

impl Worst {
    fn upd(&mut self, v: f64, mach: f64) {
        if v.is_finite() && v.abs() > self.value.abs() {
            *self = Worst { value: v, mach };
        }
    }
}

/// Bowshock's numbers at `mach`, on RASAero's Reynolds number `re` (on the rocket's length).
struct Bs {
    cd_off: f64,
    cd_on: f64,
    cna4: f64,
    cna0: f64,
    cp0: f64,
    parts: [f64; 5],
}

fn bowshock(aero: &Aero, length: f64, mach: f64, re: f64) -> Bs {
    let re_per_m = re / length;
    let off = aero.drag(mach, re_per_m, None);
    let on = aero.drag(mach, re_per_m, Some(aero.matched_exhaust(101_325.0)) /* sea level */);
    let a4 = 4.0_f64.to_radians();
    let (s0, s4) = (aero.stability(mach, re_per_m, 0.0), aero.stability(mach, re_per_m, a4));
    Bs {
        cd_off: off.total,
        cd_on: on.total,
        cna4: s4.cn_alpha,
        cna0: s0.cn_alpha,
        cp0: s0.cp,
        parts: [off.friction, off.pressure, off.base, off.fins, off.protuberances],
    }
}

fn compare_all(dir: &Path, specs: &[(String, PathBuf)]) {
    let air = Atmosphere::standard().at_msl(0.0);
    let mut summary: Vec<String> = Vec::new();
    let mut three: Vec<String> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();
    for (label, path) in specs {
        let case = match load(dir, path) {
            Ok(c) => c,
            Err(e) => {
                skipped.push(format!("{label}: {e}"));
                continue;
            }
        };
        let (export, mut v) = match cdx1_of(&case) {
            Ok(x) => x,
            Err(e) => {
                skipped.push(format!("{label}: {e}"));
                continue;
            }
        };
        if let Some(why) = unrepresentable(&export) {
            skipped.push(format!("{label}: {why}"));
            continue;
        }
        let rows = match read_csv(&dir.join("csv").join(format!("{label}.csv"))) {
            Ok(r) => r,
            Err(e) => {
                skipped.push(format!("{label}: no RASAero II output ({e})"));
                continue;
            }
        };
        // RASAero II's roughness on every Bowshock surface.
        for b in &mut v.body {
            b.roughness = export.roughness;
        }
        for f in &mut v.fin_sets {
            f.roughness = export.roughness;
        }
        let aero = Aero::new(&v);
        let (length, d_ref) = (v.length(), aero.reference_diameter());
        let at = |mach: f64, alpha: f64| rows.iter().find(|r| (r.mach - mach).abs() < 1e-6 && (r.alpha - alpha).abs() < 1e-9);
        println!("\n# {label}\n");
        println!(
            "Bowshock import warnings: {}. Written to the `.CDX1` as: surface **{}** ({:.1} µm), {} stage(s). Not carried over to RASAero II: {}.\n",
            case.import_warnings,
            export.surface,
            export.roughness * 1e6,
            case.rocket.stages().len(),
            if export.warnings.is_empty() { "nothing".to_string() } else { export.warnings.join("; ") }
        );
        // Reynolds number: RASAero's against ISA sea level and the rocket length.
        if let Some(r) = at(0.3, 0.0) {
            let own = 0.3 * air.speed_of_sound / air.kinematic_viscosity() * length;
            println!(
                "Reynolds number at Mach 0.3: RASAero II {:.4e}, ISA sea level on the {:.2} in the rocket measures here {:.4e} ({:+.2} %); Bowshock is run on RASAero II's.\n",
                r.re,
                length * IN,
                own,
                pct(own, r.re)
            );
        }
        let (mut cd, mut cd_sub, mut cd_sup, mut cp0, mut cna, mut cd_on) =
            (Worst::default(), Worst::default(), Worst::default(), Worst::default(), Worst::default(), Worst::default());
        let (mut cna_sub, mut cna_sup, mut cp_sub, mut cp_sup) = (Worst::default(), Worst::default(), Worst::default(), Worst::default());
        let mut abs_cd = (0.0, 0usize);
        for r in rows.iter().filter(|r| r.alpha == 0.0 && r.mach >= SWEEP.0 - 1e-9 && r.mach <= SWEEP.1 + 1e-9) {
            let b = bowshock(&aero, length, r.mach, r.re);
            let d = pct(b.cd_off, r.cd_off);
            cd.upd(d, r.mach);
            if r.mach <= 0.8 {
                cd_sub.upd(d, r.mach);
            }
            if r.mach >= 1.2 {
                cd_sup.upd(d, r.mach);
            }
            if r.cd_on > 0.0 {
                cd_on.upd(pct(b.cd_on, r.cd_on), r.mach);
            }
            let (dcp, dcna) = ((b.cp0 - r.cp / IN) / d_ref, pct(b.cna0, r.cna));
            cp0.upd(dcp, r.mach);
            cna.upd(dcna, r.mach);
            if r.mach <= 0.8 {
                cna_sub.upd(dcna, r.mach);
                cp_sub.upd(dcp, r.mach);
            }
            if r.mach >= 1.2 {
                cna_sup.upd(dcna, r.mach);
                cp_sup.upd(dcp, r.mach);
            }
            if d.is_finite() {
                abs_cd.0 += d.abs();
                abs_cd.1 += 1;
            }
        }
        println!("Worst case over Mach {}-{} (steps of 0.01):\n", SWEEP.0, SWEEP.1);
        println!("| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |");
        println!("|---|---|---|");
        let at_m = |w: Worst| format!("{:.2}", w.mach);
        println!("| Cd power-off | {} | {} |", signed(cd.value), at_m(cd));
        println!("| Cd power-off, Mach ≤ 0.8 | {} | {} |", signed(cd_sub.value), at_m(cd_sub));
        println!("| Cd power-off, Mach ≥ 1.2 | {} | {} |", signed(cd_sup.value), at_m(cd_sup));
        println!("| Cd power-off, mean \\|Δ\\| | {:.1} % | |", abs_cd.0 / abs_cd.1.max(1) as f64);
        println!("| Cd power-on | {} | {} |", signed(cd_on.value), at_m(cd_on));
        println!("| CNα, α = 0 | {} | {} |", signed(cna.value), at_m(cna));
        println!("| CNα, α = 0, Mach ≤ 0.8 | {} | {} |", signed(cna_sub.value), at_m(cna_sub));
        println!("| CNα, α = 0, Mach ≥ 1.2 | {} | {} |", signed(cna_sup.value), at_m(cna_sup));
        println!("| CP, α = 0 (cal) | {:+.3} | {} |", cp0.value, at_m(cp0));
        println!("| CP, α = 0, Mach ≤ 0.8 (cal) | {:+.3} | {} |", cp_sub.value, at_m(cp_sub));
        println!("| CP, α = 0, Mach ≥ 1.2 (cal) | {:+.3} | {} |", cp_sup.value, at_m(cp_sup));
        println!("\nStatic aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, {:.3} in diameter):\n", d_ref * IN);
        println!("| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |");
        println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
        let mut row_for_summary: Vec<(f64, Row, Bs)> = Vec::new();
        for m in TABLE {
            let Some(r) = at(m, 0.0) else { continue };
            let b = bowshock(&aero, length, m, r.re);
            println!(
                "| {m} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:+.3} | {} |",
                cell(r.cd_off, 4),
                cell(b.cd_off, 4),
                signed(pct(b.cd_off, r.cd_off)),
                cell(r.cd_on, 4),
                cell(b.cd_on, 4),
                signed(pct(b.cd_on, r.cd_on)),
                cell(r.cna, 3),
                cell(b.cna0, 3),
                signed(pct(b.cna0, r.cna)),
                cell(b.cna4, 3),
                cell(r.cp, 2),
                cell(b.cp0 * IN, 2),
                (b.cp0 - r.cp / IN) / d_ref,
                b.parts.map(|x| format!("{x:.3}")).join("/")
            );
            row_for_summary.push((m, *r, b));
        }
        if DIAGNOSED.contains(&label.as_str()) {
            println!("\nWhere the drag difference lives: the same rocket with the launch lugs half as long, with no lugs, then also with fins 0.1 mm thick, then with no fins (Cd power-off, RASAero II | Bowshock):\n");
            let header: Vec<String> = TABLE.iter().map(|m| format!("Mach {m:.1}")).collect();
            println!("| variant | {} |", header.join(" | "));
            println!("|---|{}", "---|".repeat(TABLE.len()));
            let mut bare_note = String::new();
            let mut variants = vec![("the rocket", case.rocket.clone())];
            variants.extend(diag_variants(&case.rocket));
            for (name, rocket) in variants {
                let csv = if name == "the rocket" { rows.clone() } else { read_csv(&dir.join("csv").join(format!("{label}_{name}.csv"))).unwrap_or_default() };
                let Ok(vv) = vehicle(&rocket, &case.db, Phase::Full) else { continue };
                let mut vv = vv;
                for b in &mut vv.body {
                    b.roughness = export.roughness;
                }
                for f in &mut vv.fin_sets {
                    f.roughness = export.roughness;
                }
                let aero_v = Aero::new(&vv);
                let mut cells = Vec::new();
                for m in TABLE {
                    let Some(r) = csv.iter().find(|r| (r.mach - m).abs() < 1e-6 && r.alpha == 0.0) else {
                        cells.push("–".to_string());
                        continue;
                    };
                    let b = bowshock(&aero_v, vv.length(), m, r.re);
                    cells.push(format!("{:.4} \\| {:.4} ({})", r.cd_off, b.cd_off, signed(pct(b.cd_off, r.cd_off))));
                }
                println!("| {} | {} |", name.replace("diag_", "").replace('_', " "), cells.join(" | "));
                if name == "diag_bare" {
                    for m in [0.3, 1.2, 2.0] {
                        if let Some(r) = csv.iter().find(|r| (r.mach - m).abs() < 1e-6 && r.alpha == 0.0) {
                            let b = bowshock(&aero_v, vv.length(), m, r.re);
                            bare_note.push_str(&format!(
                                "- Mach {m}: friction {:.4}, pressure {:.4}, base {:.4} (total {:.4}; RASAero II {:.4})\n",
                                b.parts[0], b.parts[1], b.parts[2], b.cd_off, r.cd_off
                            ));
                        }
                    }
                }
            }
            // the bare body on smooth, laminar-to-turbulent skin (RASAero II's default surface and flow; Bowshock's `perfect_finish`)
            if let Some(bare) = diag_variants(&case.rocket).into_iter().find(|(n, _)| *n == "diag_bare").map(|(_, r)| r) {
                if let (Ok(csv), Ok(vv)) = (read_csv(&dir.join("csv").join(format!("{label}_diag_baresmooth.csv"))), vehicle(&bare, &case.db, Phase::Full)) {
                    let mut vv0 = vv.clone();
                    for b in &mut vv0.body {
                        b.roughness = 0.0;
                    }
                    let aero_s = Aero::new(&vv0).perfect_finish(true);
                    let cells: Vec<String> = TABLE
                        .iter()
                        .map(|&m| {
                            csv.iter().find(|r| (r.mach - m).abs() < 1e-6 && r.alpha == 0.0).map_or("–".to_string(), |r| {
                                let b = bowshock(&aero_s, vv0.length(), m, r.re);
                                format!("{:.4} \\| {:.4} ({})", r.cd_off, b.cd_off, signed(pct(b.cd_off, r.cd_off)))
                            })
                        })
                        .collect();
                    println!("| bare, smooth surface, laminar to turbulent | {} |", cells.join(" | "));
                }
            }
            println!("\nBowshock's drag of the bare body by source:\n\n{bare_note}");
        }
        // The three-way table (OpenRocket's numbers at alpha 0, first flown configuration).
        if let Some(reference) = &case.reference {
            let sims = reference["simulations"].as_array().cloned().unwrap_or_default();
            let short = sims.first().and_then(|s| s["config"].as_str().map(str::to_string));
            let cfg = reference["configs"].as_array().and_then(|a| a.iter().find(|c| short.as_deref().is_none_or(|s| c["id"] == s)));
            let table: BTreeMap<u32, &Value> = cfg
                .and_then(|c| c["aero"].as_array())
                .map(|a| {
                    a.iter()
                        .filter(|r| r["alpha_deg"].as_f64().unwrap_or(1.0) == 0.0)
                        .map(|r| ((r["mach"].as_f64().unwrap_or(0.0) * 1000.0).round() as u32, r))
                        .collect()
                })
                .unwrap_or_default();
            for (m, r, b) in &row_for_summary {
                let Some(o) = table.get(&((m * 1000.0).round() as u32)) else { continue };
                let f = |k: &str| o[k].as_f64().unwrap_or(f64::NAN);
                let (or_cd, or_cna, or_cp) = (f("cd"), f("cna"), f("cp_x"));
                three.push(format!(
                    "| {label} | {m} | {} \\| {} \\| {} | {} \\| {} \\| {} | {} \\| {} \\| {} | {} | {} | {} |",
                    cell(or_cd, 4),
                    cell(b.cd_off, 4),
                    cell(r.cd_off, 4),
                    cell(or_cna, 2),
                    cell(b.cna0, 2),
                    cell(r.cna, 2),
                    cell(or_cp, 4),
                    cell(b.cp0, 4),
                    cell(r.cp / IN, 4),
                    signed(pct(b.cd_off, or_cd)),
                    signed(pct(b.cd_off, r.cd_off)),
                    signed(pct(r.cd_off, or_cd)),
                ));
            }
        }
        summary.push(format!(
            "| {label} | {:+.3} / {:+.3} | {} / {} | {} | {} (Mach ≤ 0.8: {}; ≥ 1.2: {}) | {:.1} % | {} |",
            cp_sub.value,
            cp_sup.value,
            signed(cna_sub.value),
            signed(cna_sup.value),
            signed(cd_on.value),
            signed(cd.value),
            signed(cd_sub.value),
            signed(cd_sup.value),
            abs_cd.0 / abs_cd.1.max(1) as f64,
            at_m(cd)
        ));
    }
    println!("\n## Summary\n");
    println!("| rocket | worst CP Δ (cal), Mach ≤ 0.8 / ≥ 1.2 | worst CNα Δ, Mach ≤ 0.8 / ≥ 1.2 | worst Cd power-on Δ | worst Cd power-off Δ | mean \\|Cd Δ\\| | at Mach |");
    println!("|---|---|---|---|---|---|---|");
    for s in &summary {
        println!("{s}");
    }
    if !three.is_empty() {
        println!("\n## Three-way: OpenRocket | Bowshock | RASAero II (alpha 0, power-off)\n");
        println!(
            "| rocket | Mach | Cd (OR \\| BS \\| RAS) | CNα (OR \\| BS \\| RAS) | CP m (OR \\| BS \\| RAS) | BS vs OR (Cd) | BS vs RAS (Cd) | RAS vs OR (Cd) |"
        );
        println!("|---|---|---|---|---|---|---|---|");
        for t in &three {
            println!("{t}");
        }
    }
    if !skipped.is_empty() {
        println!("\n## Not compared\n");
        for s in &skipped {
            println!("- {s}");
        }
    }
}
