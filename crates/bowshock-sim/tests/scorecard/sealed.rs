//! The sealed split: configurations (`split = "sealed"` in `geometry.toml`, `**Split:** sealed` in `source.md`) and flights (`sealed = [...]` in `flights.toml`) that no
//! normal scorecard output shows (headline, groups, `docs/validation.md`, `baseline.json`, `--calibrate`, `--level3`, `target/scorecard.json`).
//!
//! `scorecard --sealed` is the only way to see their errors. It evaluates the set, prints it, saves `target/sealed.json` and records the evaluation in
//! `tests/data/validation/sealed-log.json` (date, git sha, members, a hash of the set). A second evaluation of the same set (same members, same data and geometry files)
//! is refused unless `BOWSHOCK_SEALED_RERUN=1`, and a rerun is logged as one. `--check-geometry DIR` loads sealed configurations too: it shows geometry, never errors.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::calibrate::sha256;
use super::registry::{Config, Quantity, Split};
use super::report::{self, row, STAT_HEAD};
use super::stats::{Band, HEADLINES};
use super::Run;

pub fn log_path() -> PathBuf {
    super::registry::root().join("sealed-log.json")
}

pub fn json_path() -> PathBuf {
    report::target_dir().join("sealed.json")
}

/// The set a log entry refers to: its members and the hash of their files, so a changed or extended set is a different set.
pub fn set_id(root: &std::path::Path, configs: &[Config], flight_ids: &[String]) -> String {
    let mut lines = BTreeSet::new();
    for c in configs {
        let dir = root.join(&c.name);
        let file = |f: &str| sha256(&std::fs::read(dir.join(f)).unwrap_or_default());
        lines.insert(format!("config {} {} {}", c.name, file("data.csv"), file("geometry.toml")));
    }
    for id in flight_ids {
        lines.insert(format!("flight {id}"));
    }
    sha256(lines.into_iter().collect::<Vec<_>>().join("\n").as_bytes())
}

/// Reads the log (a missing file is an empty log).
pub fn read_log(path: &std::path::Path) -> Result<Value, String> {
    match std::fs::read_to_string(path) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", path.display())),
        Err(_) => Ok(json!({ "evaluations": [] })),
    }
}

/// `Ok(true)` when `set` has been evaluated before and `rerun` allows it again, `Ok(false)` when it is new, `Err` when it is refused.
pub fn gate(log: &Value, log_file: &std::path::Path, set: &str, rerun: bool) -> Result<bool, String> {
    let earlier = log["evaluations"].as_array().into_iter().flatten().find(|e| e["set"].as_str() == Some(set));
    match (earlier, rerun) {
        (None, _) => Ok(false),
        (Some(_), true) => Ok(true),
        (Some(e), false) => Err(format!(
            "this sealed set was already evaluated on {} at {} ({}); a second look is refused. Set BOWSHOCK_SEALED_RERUN=1 to evaluate it again (the rerun is logged)",
            e["date"].as_str().unwrap_or("?"),
            e["git_sha"].as_str().unwrap_or("?"),
            log_file.display()
        )),
    }
}

fn git_sha() -> String {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(super::report::repo_root())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let sha = git(&["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".to_string());
    match git(&["status", "--porcelain", "--", "crates"]) {
        Some(s) if !s.is_empty() => format!("{sha}+dirty"),
        _ => sha,
    }
}

/// Today's UTC date, `YYYY-MM-DD` (proleptic Gregorian, from the days since the epoch).
pub fn utc_date(unix_seconds: u64) -> String {
    let z = (unix_seconds / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

fn today() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    utc_date(now)
}

/// The text printed by `--sealed`: headline, groups, configurations, flights.
pub fn text(run: &Run) -> String {
    let mut s = String::from("=== SEALED SET: evaluated once; do not tune the model on these numbers ===\n\nheadline: rms of the error / stated uncertainty\n");
    for (name, qs) in HEADLINES {
        match run.card.headline(Split::Sealed, qs) {
            Some(h) => {
                let _ = writeln!(s, "  {name:<8} {:>7.2} (n {}, mean |e| {:.4}, bias {:+.4})", h.rms_z, h.n, h.mean_abs, h.bias);
            }
            None => {
                let _ = writeln!(s, "  {name:<8}       -");
            }
        }
    }
    let _ = writeln!(s, "\n| quantity | band (Mach) {STAT_HEAD}\n|---|---|---|---|---|---|---|---|---|---|");
    for q in Quantity::ALL {
        for band in Band::ALL {
            if let Some(st) = run.card.group(Split::Sealed, q, Some(band)) {
                let _ = writeln!(s, "{}", row(&[q.name().to_string(), format!("{} ({})", band.name(), band.range())], &st));
            }
        }
        if let Some(st) = run.card.group(Split::Sealed, q, None) {
            let _ = writeln!(s, "{}", row(&[format!("**{}**", q.name()), "all".to_string()], &st));
        }
    }
    let _ = writeln!(s, "\n| configuration | quantity {STAT_HEAD}\n|---|---|---|---|---|---|---|---|---|---|");
    for c in &run.configs {
        for q in Quantity::ALL {
            if let Some(st) = run.card.config(&c.name, q) {
                let _ = writeln!(s, "{}", row(&[format!("`{}`", c.name), q.name().to_string()], &st));
            }
        }
    }
    if !run.flights.is_empty() {
        let _ = writeln!(s, "\nflights (apogee, percent of the measured apogee):");
        for f in &run.flights {
            let _ = writeln!(
                s,
                "  {:<28} {:<22} measured {:>8.0} ft  Bowshock {:>8.0} ft  error {:+6.1} %  peak Mach {:.2}{}",
                f.id,
                f.motor,
                f.measured_ft,
                f.predicted_ft,
                f.error_pct(),
                f.peak_mach,
                if f.local { "  (local)" } else { "" }
            );
        }
        if let Some((n, mean, bias, worst)) = super::flight_stats(&run.flights, Split::Sealed, None, true) {
            let _ = writeln!(s, "  {n} flights: mean |e| {mean:.1} %, bias {bias:+.1} %, worst {worst:.1} %");
        }
    }
    for k in &run.skipped {
        let _ = writeln!(s, "skipped sealed flight {}: {}", k.id, k.reason);
    }
    s
}

/// Where `--sealed` reads the registry and writes its log and JSON (the tests point it at a temporary registry).
pub struct Paths {
    pub root: PathBuf,
    pub log: PathBuf,
    pub json: PathBuf,
    /// Whether the sealed flights of `flights.toml` are flown too.
    pub flights: bool,
}

impl Paths {
    pub fn real() -> Paths {
        Paths { root: super::registry::root(), log: log_path(), json: json_path(), flights: true }
    }
}

/// `scorecard --sealed`: the whole flow. Returns the text to print.
pub fn evaluate() -> Result<String, String> {
    let rerun = std::env::var_os("BOWSHOCK_SEALED_RERUN").is_some_and(|v| v == "1");
    evaluate_in(&Paths::real(), rerun)
}

pub fn evaluate_in(paths: &Paths, rerun: bool) -> Result<String, String> {
    let configs = super::registry::load_sealed_in(&paths.root)?;
    let lists = if paths.flights { super::flights::SplitLists::load() } else { super::flights::SplitLists::default() };
    if configs.is_empty() && lists.sealed.is_empty() {
        return Ok("nothing is sealed: no configuration with `split = \"sealed\"` and an empty `sealed` list in flights.toml\n".to_string());
    }
    let set = set_id(&paths.root, &configs, &lists.sealed);
    let mut log = read_log(&paths.log)?;
    let repeated = gate(&log, &paths.log, &set, rerun)?;

    let run = Run::new_sealed_in(&paths.root, paths.flights)?;
    let json = report::to_json_for(&run, &[Split::Sealed]);
    let entry = json!({
        "set": set,
        "date": today(),
        "git_sha": git_sha(),
        "rerun": repeated,
        "configs": run.configs.iter().map(|c| c.name.clone()).collect::<Vec<_>>(),
        "flights": run.flights.iter().map(|f| f.id.clone()).collect::<Vec<_>>(),
        "scored_points": run.card.scored().count(),
    });
    if !log["evaluations"].is_array() {
        log = json!({ "evaluations": [] });
    }
    log["evaluations"].as_array_mut().expect("array").push(entry);
    log["note"] = json!("Written by `scorecard --sealed`: one entry per evaluation of the sealed set (configurations with split = \"sealed\", flights in the `sealed` list of flights.toml). The set is identified by a hash of its members and their data and geometry files; a second evaluation of the same set is refused unless BOWSHOCK_SEALED_RERUN=1, and then logged with rerun = true.");
    let write = |path: &PathBuf, text: String| {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    };
    // the log first: an evaluation that was looked at is on record even if the rest fails
    write(&paths.log, serde_json::to_string_pretty(&log).expect("json") + "\n")?;
    write(&paths.json, serde_json::to_string_pretty(&json).expect("json") + "\n")?;
    Ok(format!("{}\nwrote {}\nrecorded in {}\n", text(&run), paths.json.display(), paths.log.display()))
}
