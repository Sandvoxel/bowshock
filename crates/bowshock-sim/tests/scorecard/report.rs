//! `docs/validation.md`, `target/scorecard.json`, the baseline of the regression test and `--compare`.

use std::fmt::Write as _;
use std::path::PathBuf;

use serde_json::{json, Value};

use super::descent;
use super::registry::{Quantity, Split};
use super::stats::{Band, Summary, HEADLINES};
use super::{design_setting_stats, flight_stats, peak_speed_stats, provenance_stats, recorded_weight_stats, time_to_apogee_stats, Run};

const TEMPLATE: &str = include_str!("validation_template.md");

pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn docs_path() -> PathBuf {
    repo_root().join("docs/validation.md")
}

pub fn target_dir() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| repo_root().join("target"), PathBuf::from)
}

pub fn json_path() -> PathBuf {
    target_dir().join("scorecard.json")
}

pub fn baseline_path() -> PathBuf {
    super::registry::root().join("baseline.json")
}

fn summary_json(s: &Summary) -> Value {
    json!({
        "n": s.n, "mean_abs": s.mean_abs, "worst_abs": s.worst_abs, "bias": s.bias, "mean_rel_pct": s.mean_rel_pct,
        "within_1": s.within_1, "within_2": s.within_2, "rms_z": s.rms_z,
    })
}

fn opt(s: Option<Summary>) -> Value {
    s.map_or(Value::Null, |s| summary_json(&s))
}

/// The machine-readable scorecard. Keys are stable so two files can be diffed (`--compare`).
pub fn to_json(run: &Run) -> Value {
    to_json_for(run, &[Split::Training, Split::Holdout])
}

/// [`to_json`] for the given splits. Only `--sealed` passes `Split::Sealed`; the normal scorecard never does.
pub fn to_json_for(run: &Run, splits: &[Split]) -> Value {
    let mut headline = serde_json::Map::new();
    let mut groups = Vec::new();
    let mut configs = Vec::new();
    for &split in splits {
        let mut h = serde_json::Map::new();
        for (name, qs) in HEADLINES {
            h.insert(name.to_string(), opt(run.card.headline(split, qs)));
        }
        headline.insert(split.name().to_string(), Value::Object(h));
        for q in Quantity::ALL {
            for band in Band::ALL {
                if let Some(s) = run.card.group(split, q, Some(band)) {
                    groups.push(json!({ "split": split.name(), "quantity": q.name(), "band": band.name(), "stats": summary_json(&s) }));
                }
            }
        }
    }
    for c in &run.configs {
        for q in Quantity::ALL {
            if let Some(s) = run.card.config(&c.name, q) {
                configs.push(json!({ "config": c.name, "split": c.split.name(), "quantity": q.name(), "stats": summary_json(&s) }));
            }
        }
    }
    let points: Vec<Value> = run
        .card
        .points
        .iter()
        .map(|p| {
            json!({
                "config": p.config, "split": p.split.name(), "vehicle": p.vehicle, "quantity": p.quantity.name(), "mach": p.mach, "alpha_deg": p.alpha_deg,
                "data": p.data, "model": p.model, "uncertainty": p.uncertainty, "z": p.z(), "band": p.band().name(), "reference_only": p.reference_only,
            })
        })
        .collect();
    let flights: Vec<Value> = run
        .flights
        .iter()
        .map(|f| {
            json!({
                "id": f.id, "split": f.split.name(), "measured_ft": f.measured_ft, "predicted_ft": f.predicted_ft, "design_setting_ft": f.design_setting_ft, "geometric_ft": f.geometric_ft,
                "error_pct": f.error_pct(), "design_setting_error_pct": f.design_setting_error_pct(), "peak_speed_error_pct": f.peak_speed_error_pct(), "time_to_apogee_error_pct": f.time_to_apogee_error_pct(), "peak_mach": f.peak_mach, "band": f.band().name(), "mass_provenance": f.mass_provenance,
                "extras": f.extras.iter().map(|(n, u, m, p)| json!({ "name": n, "unit": u, "measured": m, "predicted": p })).collect::<Vec<_>>(),
                "reference": f.reference.iter().map(|(n, u, m, p, why)| json!({ "name": n, "unit": u, "logged": m, "predicted": p, "reason": why })).collect::<Vec<_>>(),
                "descent": f.descent.as_ref().map(|d| json!({
                    "devices": d.devices.iter().map(|x| json!({ "role": x.role, "measured_ft_s": x.measured_ft_s, "predicted_ft_s": x.predicted_ft_s, "error_pct": x.error_pct(), "unscored": x.unscored, "deploy_flown_ft": x.deploy_flown_ft, "band_previous": x.band_previous.map(|b| json!([b.p05, b.p16, b.p84, b.p95])), "band": x.band.map(|b| json!([b.p05, b.p16, b.p84, b.p95])), "predicted_broadside_ft_s": x.predicted_tumble_ft_s, "broadside_error_pct": x.tumble_error_pct() })).collect::<Vec<_>>(),
                    "time_measured_s": d.time_measured_s, "time_predicted_s": d.time_predicted_s, "time_error_pct": d.time_error_pct(), "time_unscored": d.time_unscored,
                    "time_predicted_broadside_s": d.time_predicted_tumble_s, "time_broadside_error_pct": d.time_tumble_error_pct(),
                })),
            })
        })
        .collect();
    let mut flight_summary = serde_json::Map::new();
    for &split in splits {
        let one = |s: Option<(usize, f64, f64, f64)>| {
            s.map_or(Value::Null, |(n, mean, bias, worst)| json!({ "n": n, "mean_abs_pct": mean, "bias_pct": bias, "worst_abs_pct": worst }))
        };
        let mut by_band = serde_json::Map::new();
        for band in Band::ALL {
            by_band.insert(band.name().to_string(), one(flight_stats(&run.flights, split, Some(band), true)));
        }
        let mut speed_by_band = serde_json::Map::new();
        for band in Band::ALL {
            speed_by_band.insert(band.name().to_string(), one(peak_speed_stats(&run.flights, split, Some(band), true)));
        }
        flight_summary.insert(
            split.name().to_string(),
            json!({
                "all": one(flight_stats(&run.flights, split, None, true)),
                "live": one(flight_stats(&run.flights, split, None, false)),
                "recorded_launch_weight": {
                    "all": one(recorded_weight_stats(&run.flights, split, None, true)),
                    "live": one(recorded_weight_stats(&run.flights, split, None, false)),
                },
                "by_mass_provenance": super::flights::MASS_PROVENANCES.iter().map(|p| ((*p).to_string(), one(provenance_stats(&run.flights, split, p)))).collect::<serde_json::Map<_, _>>(),
                "by_band": by_band,
                "design_setting": one(design_setting_stats(&run.flights, split, None, true)),
                "peak_speed": {
                    "all": one(peak_speed_stats(&run.flights, split, None, true)),
                    "live": one(peak_speed_stats(&run.flights, split, None, false)),
                    "by_band": speed_by_band,
                },
                "time_to_apogee": one(time_to_apogee_stats(&run.flights, split, None, true)),
            }),
        );
    }
    json!({
        "version": 1,
        "headline": headline,
        "groups": groups,
        "configs": configs,
        "flight_summary": flight_summary,
        "flights": flights,
        "skipped_flights": run.skipped.iter().map(|s| json!({ "id": s.id, "reason": s.reason })).collect::<Vec<_>>(),
        "points": points,
    })
}

/// The baseline file: the headline RMS normalised errors and the flight mean apogee errors the regression test holds the model to, with their slack.
pub fn baseline_json(run: &Run) -> Value {
    let j = to_json(run);
    let mut flights = serde_json::Map::new();
    let mut peak_speed = serde_json::Map::new();
    for split in [Split::Training, Split::Holdout] {
        flights.insert(split.name().to_string(), j["flight_summary"][split.name()]["live"].clone());
        peak_speed.insert(split.name().to_string(), j["flight_summary"][split.name()]["peak_speed"]["live"].clone());
    }
    json!({
        "note": "Written by `cargo run --release -p bowshock-sim --example scorecard -- --write-baseline`. tests/scorecard_regression.rs fails when a headline rms_z exceeds \
                 its value here by more than `rms_z_slack_rel` (relative) + `rms_z_slack_abs`, or a flight mean_abs_pct by more than `flight_slack_pct` percentage points, or a peak-speed mean_abs_pct by more than `peak_speed_slack_pct` percentage points.",
        "rms_z_slack_rel": 0.03,
        "rms_z_slack_abs": 0.02,
        "flight_slack_pct": 0.75,
        "peak_speed_slack_pct": 1.5,
        "headline": j["headline"],
        "flights": flights,
        "peak_speed": peak_speed,
    })
}

fn f3(x: f64) -> String {
    if x.abs() >= 100.0 {
        format!("{x:.0}")
    } else if x.abs() >= 10.0 {
        format!("{x:.1}")
    } else {
        format!("{x:.3}")
    }
}

fn signed(x: f64) -> String {
    if x.abs() >= 10.0 {
        format!("{x:+.1}")
    } else {
        format!("{x:+.3}")
    }
}

pub fn row(label: &[String], s: &Summary) -> String {
    format!(
        "| {} | {} | {} | {} | {} | {:.1} | {:.0} % | {:.0} % | {} |",
        label.join(" | "),
        s.n,
        f3(s.mean_abs),
        f3(s.worst_abs),
        signed(s.bias),
        s.mean_rel_pct,
        100.0 * s.within_1,
        100.0 * s.within_2,
        f3(s.rms_z)
    )
}

pub const STAT_HEAD: &str = "| n | mean \\|e\\| | worst \\|e\\| | bias | mean % | <= 1 sigma | <= 2 sigma | rms z |";

fn headline_table(run: &Run) -> String {
    let mut s = String::from(
        "| headline | holdout n | **holdout rms z** | holdout mean \\|e\\| | holdout bias | training n | training rms z |\n|---|---|---|---|---|---|---|\n",
    );
    for (name, qs) in HEADLINES {
        let (h, t) = (run.card.headline(Split::Holdout, qs), run.card.headline(Split::Training, qs));
        let unit = if qs.len() == 1 { qs[0].unit() } else { "" };
        let cell = |x: Option<Summary>, f: fn(&Summary) -> String| x.map_or("-".to_string(), |x| f(&x));
        let _ = writeln!(
            s,
            "| {name}{} | {} | **{}** | {} | {} | {} | {} |",
            if unit.is_empty() { String::new() } else { format!(" ({unit})") },
            cell(h, |x| x.n.to_string()),
            cell(h, |x| f3(x.rms_z)),
            cell(h, |x| f3(x.mean_abs)),
            cell(h, |x| signed(x.bias)),
            cell(t, |x| x.n.to_string()),
            cell(t, |x| f3(x.rms_z)),
        );
    }
    let flights = |split| flight_stats(&run.flights, split, None, true);
    let fcell =
        |x: Option<(usize, f64, f64, f64)>| x.map_or("-".to_string(), |(n, mean, bias, _)| format!("{n} flights, mean |e| {mean:.1} %, bias {bias:+.1} %"));
    let _ = writeln!(
        s,
        "\nApogee of the flights (percent of the measured apogee): holdout {}; training {}.",
        fcell(flights(Split::Holdout)),
        fcell(flights(Split::Training))
    );
    let recorded = |split| recorded_weight_stats(&run.flights, split, None, true);
    let _ = writeln!(
        s,
        "Of them, the flights whose launch weight was recorded for the flight (`mass_provenance: launch_weight`; the others fly a design file's mass or a mass weighed without the motor): holdout {}; training {}.",
        fcell(recorded(Split::Holdout)),
        fcell(recorded(Split::Training))
    );
    let default_flights = |split| design_setting_stats(&run.flights, split, None, true);
    let _ = writeln!(
        s,
        "Same flights at the design program's own setting (RASAero II's `roughness_in`, an `.ork`'s own finishes): holdout {}; training {}.",
        fcell(default_flights(Split::Holdout)),
        fcell(default_flights(Split::Training))
    );
    s
}

fn registry_table(run: &Run) -> String {
    let geometry = run.geometry();
    let mut s = String::from("Registry (the split of every configuration):\n\n| configuration | split | finned | scored points | reference-only | Mach | quantities |\n|---|---|---|---|---|---|---|\n");
    for c in &run.configs {
        let scored: Vec<_> = c.points.iter().filter(|p| !p.reference_only).collect();
        let mut qs: Vec<&str> = scored.iter().map(|p| p.quantity.name()).collect();
        qs.sort_unstable();
        qs.dedup();
        let _ = writeln!(
            s,
            "| `{}` | {} | {} | {} | {} | {:.2}-{:.2} | {} |",
            c.name,
            c.split.name(),
            if c.finned { "yes" } else { "no" },
            scored.len(),
            c.points.len() - scored.len(),
            c.scored_mach.0,
            c.scored_mach.1,
            qs.join(", ")
        );
    }
    s.push_str("\nWhat each vehicle builds into (Mach 2, alpha 0; the centre of pressure of the body alone must lie between the nose tip and the base, the fins move it aft):\n\n| configuration | vehicle | length (cal) | fins (count, root, span in cal) | CP body alone (cal) | CP with fins (cal) | problems |\n|---|---|---|---|---|---|---|\n");
    for g in &geometry {
        let fins = g.fins.map_or("-".to_string(), |(n, root, span)| format!("{n}, {root:.2}, {span:.2}"));
        let _ = writeln!(
            s,
            "| `{}` | {} | {:.2} | {} | {:.2} | {:.2} | {} |",
            g.config,
            if g.vehicle.is_empty() { "(default)" } else { &g.vehicle },
            g.length_cal,
            fins,
            g.cp_body_cal,
            g.cp_full_cal,
            if g.problems.is_empty() { "none".to_string() } else { g.problems.join("; ") }
        );
    }
    s
}

fn tables(run: &Run) -> String {
    let mut s = String::new();
    for split in [Split::Holdout, Split::Training] {
        let _ = writeln!(s, "### {}\n", split.name());
        let _ = writeln!(s, "| quantity | band (Mach) {STAT_HEAD}");
        let _ = writeln!(s, "|---|---|---|---|---|---|---|---|---|---|");
        for q in Quantity::ALL {
            for band in Band::ALL {
                if let Some(st) = run.card.group(split, q, Some(band)) {
                    let _ = writeln!(
                        s,
                        "{}",
                        row(
                            &[
                                format!("{}{}", q.name(), if q.unit().is_empty() { String::new() } else { format!(" ({})", q.unit()) }),
                                format!("{} ({})", band.name(), band.range())
                            ],
                            &st
                        )
                    );
                }
            }
            if let Some(st) = run.card.group(split, q, None) {
                let _ = writeln!(s, "{}", row(&[format!("**{}**", q.name()), "all".to_string()], &st));
            }
        }
        s.push('\n');
    }
    s
}

fn configs_table(run: &Run) -> String {
    let mut s = format!("| configuration | split | quantity {STAT_HEAD}\n|---|---|---|---|---|---|---|---|---|---|---|\n");
    for c in &run.configs {
        for q in Quantity::ALL {
            if let Some(st) = run.card.config(&c.name, q) {
                let _ = writeln!(s, "{}", row(&[format!("`{}`", c.name), c.split.name().to_string(), q.name().to_string()], &st));
            }
        }
    }
    s
}

/// The peak speed (and time to apogee) of the flights against the measured values, per split and peak-Mach band.
fn peak_speed_section(run: &Run) -> String {
    let mut s = String::new();
    for (title, stats) in [("Peak speed", peak_speed_stats as StatsFn), ("Time to apogee (report only, no gate)", time_to_apogee_stats as StatsFn)] {
        let _ = write!(
            s,
            "{title}, error in percent of the measured value:\n\n| split | band | n | mean \\|e\\| % | bias % | worst \\|e\\| % |\n|---|---|---|---|---|---|\n"
        );
        let mut any = false;
        for split in [Split::Holdout, Split::Training] {
            for band in Band::ALL.into_iter().map(Some).chain([None]) {
                if let Some((n, mean, bias, worst)) = stats(&run.flights, split, band, true) {
                    any = true;
                    let _ = writeln!(s, "| {} | {} | {n} | {mean:.1} | {bias:+.1} | {worst:.1} |", split.name(), band.map_or("**all**", |b| b.name()));
                }
            }
        }
        if !any {
            s.push_str("| - | - | 0 | - | - | - |\n");
        }
        s.push('\n');
    }
    s
}

/// The recovery phase against the logs (`descent.rs`): per device, per flight, and the scored errors by device type.
fn descent_section(run: &Run) -> String {
    let rows: Vec<&descent::DescentRow> = run.flights.iter().filter_map(|f| f.descent.as_ref()).collect();
    let mut s = String::new();
    let flown = run.flights.iter().filter(|f| !f.local).count();
    if rows.is_empty() {
        s.push_str("No flight fixture carries a logged descent (`measured.descent`).\n");
        return s;
    }
    let _ = writeln!(
        s,
        "{} of the {flown} flown fixtures carry a logged descent (`measured.descent`; the other {} have none extracted: no log of the recovery phase, or no recovery hardware stated for the rocket, see the fixtures' README). The recovery phase is flown with \
         the fixture's own parachutes (an `.ork` fixture: its design's devices) at the apogee of the headline flight (asserted identical), and read the way the log's instrument reads: a barometric log \
         against the model's altitude converted to what the altimeter indicates, as the apogee is. The rate is the least-squares slope of altitude against time over the altitude window given in the \
         fixture, applied identically to the log and to the model's trajectory; the one input taken from the log is the altitude at which the main canopy begins to slow the rocket (a setting of the \
         altimeter and of the packing, not a result). A device is **unscored** when the fixture does not state its canopy fully, when two sources disagree on it, or when the recovery visibly did not work; \
         nothing is flown on a guessed canopy. The side of each descent is its flight's (`flights.toml`): a rocket is not split across the sides, and the descent logs were extracted before the model was run on them.\n",
        rows.len(),
        flown - rows.len()
    );
    s.push_str("\n| rocket | split | device | canopy (diameter, Cd) | main opened (ft above the pad: logged / flown / design) | measured ft/s | Bowshock ft/s | error | diagnostic: with the airframe's broadside drag on the drogue ft/s (error) | status |\n|---|---|---|---|---|---|---|---|---|---|\n");
    for r in &rows {
        for d in &r.devices {
            let opened = if d.role == "main" {
                let f = |v: Option<f64>| v.map_or("-".to_string(), |x| format!("{x:.0}"));
                format!("{} / {} / {}", f(d.deploy_logged_ft), f(d.deploy_flown_ft), f(d.deploy_design_ft))
            } else {
                "apogee".to_string()
            };
            let _ = writeln!(
                s,
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
                r.name,
                r.split.name(),
                d.role,
                d.canopy,
                opened,
                d.measured_ft_s.map_or("-".to_string(), |m| format!("{m:.1} +- {:.1}", d.uncertainty_ft_s)),
                d.predicted_ft_s.map_or("-".to_string(), |p| format!("{p:.1}")),
                d.error_pct().map_or("-".to_string(), |e| format!("{e:+.1} %")),
                match (d.predicted_tumble_ft_s, d.tumble_error_pct()) {
                    (Some(p), Some(e)) => format!("{p:.1} ({e:+.1} %)"),
                    (Some(p), None) => format!("{p:.1}"),
                    _ => "-".to_string(),
                },
                if d.unscored.is_some() { "unscored (see below)" } else { "scored" }
            );
        }
    }
    s.push_str("\nDescent time (apogee to landing), the model flown with the devices above:\n\n| rocket | split | measured s | Bowshock s | error | status |\n|---|---|---|---|---|---|\n");
    for r in &rows {
        let _ = writeln!(
            s,
            "| {} | {} | {:.1} +- {:.1} | {:.1} | {} | {} |",
            r.name,
            r.split.name(),
            r.time_measured_s,
            r.time_uncertainty_s,
            r.time_predicted_s,
            r.time_error_pct().map_or("-".to_string(), |e| format!("{e:+.1} %")),
            if r.time_unscored.is_some() { "unscored (see below)" } else { "scored" }
        );
    }
    s.push_str("\nDescent error by device type (percent of the measured value; the scored devices only):\n\n| quantity | split | n | mean \\|e\\| % | bias % | worst \\|e\\| % |\n|---|---|---|---|---|---|\n");
    for (label, what) in [
        ("drogue rate", "drogue"),
        ("main rate", "main"),
        ("descent time", "time"),
        ("drogue rate, diagnostic: airframe's broadside drag added (not the shipped model)", "drogue+tumble"),
        ("descent time, same diagnostic", "time+tumble"),
    ] {
        let mut any = false;
        for (name, split) in [("holdout", Some(Split::Holdout)), ("training", Some(Split::Training)), ("**all**", None)] {
            if let Some((n, mean, bias, worst)) = descent::stats(&rows.iter().map(|r| (*r).clone()).collect::<Vec<_>>(), split, what) {
                any = true;
                let _ = writeln!(s, "| {label} | {name} | {n} | {mean:.1} | {bias:+.1} | {worst:.1} |");
            }
        }
        if !any {
            let _ = writeln!(s, "| {label} | - | 0 | - | - | - |");
        }
    }
    s.push_str(&descent_coverage(&rows));
    s.push_str(
        "\nThe two diagnostic rows are **not scores of the shipped model**: they fly the same recovery with the airframe's broadside drag area (`0.56 A_profile + 1.42 A_fin`, the values the model already uses for a \
         tumbling body: OpenRocket's measured drop-test constants, Niskanen 2013) added to the drogue, because a rocket hangs under a small drogue broadside and the model counts only its end-on \
         cross-section there. They exist to test one explanation of the drogue error, `docs/research/descent.md`; whoever changes the model on them needs a fresh holdout (the holdout rows above have been looked at).\n",
    );
    let landings: Vec<_> = rows.iter().filter_map(|r| r.landing.as_ref().map(|l| (r, l))).collect();
    if !landings.is_empty() {
        s.push_str(
            "\nMeasured landing point from the pad, for reference. It is **not scored**: the wind aloft, the rail azimuth and the ascent's weathercocking are not logged, so the model's drift would be a function of \
             inputs nobody measured. (GPS tracks; `measured.descent.landing` in the fixture has the source and the horizontal drift from the apogee fix.)\n\n| rocket | landing distance from the pad ft | bearing deg | drift from the apogee fix ft |\n|---|---|---|---|\n",
        );
        for (r, l) in landings {
            let _ = writeln!(s, "| {} | {:.0} | {:.0} | {} |", r.name, l.distance_ft, l.bearing_deg, l.drift_ft.map_or("-".to_string(), |d| format!("{d:.0}")));
        }
    }
    s.push_str("\nWhy a device or a time is unscored:\n\n");
    let mut seen: Vec<String> = Vec::new();
    for r in &rows {
        let mut why: Vec<(String, String)> = r.devices.iter().filter_map(|d| d.unscored.clone().map(|u| (d.role.clone(), u))).collect();
        if let Some(t) = &r.time_unscored {
            why.push(("descent time".to_string(), t.clone()));
        }
        why.dedup_by(|a, b| a.1 == b.1);
        for (what, reason) in why {
            let line = format!("* {} ({what}): {}", r.name, reason.replace('|', "/"));
            if !seen.contains(&line) {
                seen.push(line);
            }
        }
    }
    for l in &seen {
        s.push_str(l);
        s.push('\n');
    }
    for f in &run.flights {
        if let Some(e) = &f.descent_error {
            let _ = writeln!(s, "* **{}: the descent could not be evaluated**: {e}", f.name);
        }
    }
    s
}

type StatsFn = fn(&[super::flights::FlightRow], Split, Option<Band>, bool) -> Option<(usize, f64, f64, f64)>;

fn flights_section(run: &Run) -> String {
    let mut s = String::new();
    if run.flights.is_empty() {
        s.push_str("No flight fixture could be flown.\n");
    } else {
        s.push_str("| rocket | split | motor | measured ft | instrument | Bowshock ft (as read) | geometric ft | error | at the design program's setting ft | error at the design program's setting | peak speed error | peak Mach | band | RASAero II ft | mass | fixture confidence |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
        for f in &run.flights {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {:.0} | {} | {:.0} | {:.0} | {:+.1} % | {} | {} | {} | {:.2} | {} | {} | {} | {} |",
                if f.local { format!("{} (local)", f.name) } else { f.name.clone() },
                f.split.name(),
                f.motor,
                f.measured_ft,
                f.instrument,
                f.predicted_ft,
                f.geometric_ft,
                f.error_pct(),
                f.design_setting_ft.map_or("-".to_string(), |d| format!("{d:.0}")),
                f.design_setting_error_pct().map_or("-".to_string(), |e| format!("{e:+.1} %")),
                f.peak_speed_error_pct().map_or("-".to_string(), |e| format!("{e:+.1} %")),
                f.peak_mach,
                f.band().name(),
                f.rasaero_ft.map_or("-".to_string(), |r| format!("{r:.0}")),
                if f.mass_provenance.is_empty() { "-".to_string() } else { f.mass_provenance.replace('_', " ") },
                if f.confidence.is_empty() { "-" } else { &f.confidence }
            );
        }
        if run.flights.iter().any(|f| f.local) {
            s.push_str("\n(local): the motor curve of this flight exists only in RASAero II's own `rasp.eng`, which is not redistributed. These rows are the numbers of the last local run (`BOWSHOCK_RASP_ENG=<path to rasp.eng>` with the scorecard example, stored in `tests/data/validation/flights-local.json`); reproducing them needs a local RASAero II install, CI skips the flights and the regression baseline leaves them out.\n");
        }
        s.push_str("\nApogee error by split and peak-Mach band (percent of the measured apogee):\n\n| split | band | n | mean \\|e\\| % | bias % | worst \\|e\\| % |\n|---|---|---|---|---|---|\n");
        for split in [Split::Holdout, Split::Training] {
            for band in Band::ALL.into_iter().map(Some).chain([None]) {
                if let Some((n, mean, bias, worst)) = flight_stats(&run.flights, split, band, true) {
                    let _ = writeln!(s, "| {} | {} | {n} | {mean:.1} | {bias:+.1} | {worst:.1} |", split.name(), band.map_or("**all**", |b| b.name()));
                }
                if band.is_none() {
                    if let Some((n, mean, bias, worst)) = design_setting_stats(&run.flights, split, None, true) {
                        let _ = writeln!(s, "| {} | **all, at the design program's setting** | {n} | {mean:.1} | {bias:+.1} | {worst:.1} |", split.name());
                    }
                }
            }
        }
        s.push_str(
            "\nApogee error by where the flown mass comes from (`mass_provenance`; percent of the measured apogee). `launch weight`: recorded for the flight by its flyer; \
             `dry weighed`: the source weighed the rocket without its motor and the catalogue motor's mass is added; `design file`: the mass of a design or simulation file, the mass on the pad is not recorded:\n\n\
             | split | mass | n | mean \\|e\\| % | bias % | worst \\|e\\| % |\n|---|---|---|---|---|---|\n",
        );
        for split in [Split::Holdout, Split::Training] {
            for p in super::flights::MASS_PROVENANCES {
                if let Some((n, mean, bias, worst)) = provenance_stats(&run.flights, split, p) {
                    let _ = writeln!(s, "| {} | {} | {n} | {mean:.1} | {bias:+.1} | {worst:.1} |", split.name(), p.replace('_', " "));
                }
            }
            if let Some((n, mean, bias, worst)) = flight_stats(&run.flights, split, None, true) {
                let _ = writeln!(s, "| {} | **all** | {n} | {mean:.1} | {bias:+.1} | {worst:.1} |", split.name());
            }
        }
        let extras: Vec<_> = run.flights.iter().flat_map(|f| f.extras.iter().map(move |e| (f, e))).collect();
        if !extras.is_empty() {
            s.push_str("\nOther logged values:\n\n| rocket | quantity | measured | Bowshock | error |\n|---|---|---|---|---|\n");
            for (f, (name, unit, m, p)) in extras {
                let _ = writeln!(s, "| {} | {name} {unit} | {m:.2} | {p:.2} | {:+.1} % |", f.name, 100.0 * (p / m - 1.0));
            }
        }
        let reference: Vec<_> = run.flights.iter().flat_map(|f| f.reference.iter().map(move |e| (f, e))).collect();
        if !reference.is_empty() {
            s.push_str("\nLogged values shown for reference and **not scored** (no aggregate, no gate; `measured.peak_velocity_unscored` in the fixture gives the reason):\n\n| rocket | quantity | logged | Bowshock | difference | why it is not scored |\n|---|---|---|---|---|---|\n");
            let mut last = None;
            for (f, (name, unit, m, p, why)) in reference {
                // the reason once per flight
                let reason = if last == Some((&f.id, why)) { "as above".to_string() } else { why.replace('|', "/") };
                last = Some((&f.id, why));
                let _ = writeln!(s, "| {} | {name} {unit} | {m:.2} | {p:.2} | {:+.1} % | {reason} |", f.name, 100.0 * (p / m - 1.0));
            }
        }
    }
    if !run.skipped.is_empty() {
        s.push_str("\nFixtures that could not be flown (the converter of `tests/scorecard/flights.rs` does not know them yet):\n\n");
        for k in &run.skipped {
            let _ = writeln!(s, "* `{}`: {}", k.id, k.reason);
        }
    }
    s
}

/// The text of `docs/validation.md`.
/// The calibration section: the result of the fit (`data/aero-calibration.json`), the model-form scale `tau` per band with the coverage of its intervals, and the apogee
/// intervals against the measured flights (`level3.json`). Method and evidence: `docs/aero-calibration.md`.
fn calibration_section() -> String {
    let read = |path: PathBuf| std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let Some(cal) = read(super::calibrate::json_path()) else { return "No calibration file (`crates/bowshock-sim/data/aero-calibration.json`).\n".to_string() };
    let mut s = String::new();
    let accepted: Vec<&str> =
        cal["factors"].as_array().into_iter().flatten().filter(|f| f["status"] == "accepted").filter_map(|f| f["name"].as_str()).collect();
    let _ = writeln!(
        s,
        "Layer 2 (calibration factors on the published terms) and layer 3 (model-form uncertainty), fitted on the training configurations only and evaluated once on the holdout; method, factor table and evidence \
         in `docs/aero-calibration.md`. **Factors accepted: {}.** The app's default aerodynamics are {}.\n",
        if accepted.is_empty() { "none (no factor passed the leave-one-configuration-out rule: the physics-only model ships)".to_string() } else { accepted.join(", ") },
        if cal["enabled_by_default"] == true { "calibrated" } else { "the physics-only build-up" },
    );
    s.push_str("`tau` is the one-sigma model-form error of a new configuration (zero-lift drag and normal-force slope as a fraction in log space, centre of pressure in calibres), per Mach band, before the extrapolation inflation; \
        coverage is the fraction of points inside the central 68 % / 90 % interval, configurations weighted equally.\n\n");
    s.push_str("| quantity | band | `tau` | source | training LOCO coverage 68 / 90 % | holdout coverage 68 / 90 % |\n|---|---|---|---|---|---|\n");
    let bands = ["M < 0.6", "0.6-0.9", "0.9-1.3", "1.3-2.5", "2.5-4", "> 4"];
    for (key, unit) in [("cd0", "CD0"), ("cna", "CNa"), ("cp", "Xcp (cal)")] {
        let u = &cal["uncertainty"]["quantities"][key];
        for b in 0..6 {
            let cov = |v: &Value| match (v["points"].as_u64(), v["c68"].as_f64(), v["c90"].as_f64()) {
                (Some(n), Some(a), Some(c)) if n >= 5 => format!("{:.0} / {:.0} (n {n})", 100.0 * a, 100.0 * c),
                _ => "-".to_string(),
            };
            let _ = writeln!(
                s,
                "| {unit} | {} | {:.3} | {} | {} | {} |",
                bands[b],
                u["tau"][b].as_f64().unwrap_or(f64::NAN),
                u["tau_source"][b].as_str().unwrap_or(""),
                cov(&cal["evidence"]["quantities"][key]["loco_coverage_final"]["bands"][b]),
                cov(&cal["evidence"]["holdout"]["coverage"][key]["bands"][b]),
            );
        }
    }
    if let Some(l3) = read(super::flights::level3_path()) {
        let _ = writeln!(
            s,
            "\n**Apogee intervals against the measured flights** (`scorecard --level3`, {} Monte Carlo flights per variant, thrust 3 % and dry mass 2 % in every row; evaluation only): the fraction of flights whose measured \
             apogee lies inside the central 68 % and 90 % interval of the predicted apogee, and the fraction whose measured apogee is below the predicted median (0.5 for a prediction centred on the \
             flights). The last row is the app's Monte Carlo: its thrust draw is centred 2.7 % below the certified impulse (`bowshock_sim::DELIVERED_IMPULSE_BIAS`, published repeat tests of \
             production motors; `docs/research/boost-speed.md`), the nominal flight is not.\n",
            l3["runs_per_variant"]
        );
        s.push_str("| dispersion | flights | inside 68 % | inside 90 % | training (68 / 90 %) | holdout (68 / 90 %) | measured below the median (all / training / holdout) |\n|---|---|---|---|---|---|---|\n");
        for (i, all) in l3["coverage"]["all"].as_array().into_iter().flatten().enumerate() {
            let pair = |k: &str| {
                format!(
                    "{:.2} / {:.2} (n {})",
                    l3["coverage"][k][i]["inside_68"].as_f64().unwrap_or(f64::NAN),
                    l3["coverage"][k][i]["inside_90"].as_f64().unwrap_or(f64::NAN),
                    l3["coverage"][k][i]["flights"]
                )
            };
            let _ = writeln!(
                s,
                "| {} | {} | {:.2} | {:.2} | {} | {} | {} |",
                all["variant"].as_str().unwrap_or(""),
                all["flights"],
                all["inside_68"].as_f64().unwrap_or(f64::NAN),
                all["inside_90"].as_f64().unwrap_or(f64::NAN),
                pair("training"),
                pair("holdout"),
                ["all", "training", "holdout"]
                    .map(|k| l3["coverage"][k][i]["below_median"].as_f64().map_or("-".to_string(), |b| format!("{b:.2}")))
                    .join(" / ")
            );
        }
    }
    s
}

pub fn markdown(run: &Run) -> String {
    let coverage = {
        let failures = run.coverage_failures();
        if failures.is_empty() {
            "Holdout coverage: a finned configuration below Mach 1.2 and one from Mach 1.2 up are held out.".to_string()
        } else {
            format!("**Holdout coverage is incomplete:** {}.", failures.join("; "))
        }
    };
    TEMPLATE
        .replace("<!--HEADLINE-->", &headline_table(run))
        .replace("<!--COVERAGE-->", &coverage)
        .replace("<!--REGISTRY-->", &registry_table(run))
        .replace("<!--TABLES-->", &tables(run))
        .replace("<!--CONFIGS-->", &configs_table(run))
        .replace("<!--FLIGHTS-->", &flights_section(run))
        .replace("<!--PEAKSPEED-->", &peak_speed_section(run))
        .replace("<!--DESCENT-->", &descent_section(run))
        .replace("<!--CALIBRATION-->", &calibration_section())
}

/// Deltas of `new` against `old` (two scorecard JSON files): headlines, groups, configurations, flights.
pub fn compare(old: &Value, new: &Value) -> String {
    let mut out = String::new();
    let delta = |o: Option<f64>, n: Option<f64>| match (o, n) {
        (Some(o), Some(n)) => format!(
            "{o:>9.3} -> {n:>9.3}  ({:+.3}){}",
            n - o,
            if n - o > 0.0005 {
                "  worse"
            } else if n - o < -0.0005 {
                "  better"
            } else {
                ""
            }
        ),
        (None, Some(n)) => format!("{:>9} -> {n:>9.3}  (new)", "-"),
        (Some(o), None) => format!("{o:>9.3} -> {:>9}  (gone)", "-"),
        (None, None) => String::new(),
    };
    let _ = writeln!(out, "headline rms z (lower is better)");
    for split in ["holdout", "training"] {
        for (name, _) in HEADLINES {
            let g = |v: &Value| v["headline"][split][name]["rms_z"].as_f64();
            let _ = writeln!(out, "  {split:<8} {name:<8} {}", delta(g(old), g(new)));
        }
    }
    let key = |v: &Value, fields: &[&str]| fields.iter().map(|f| v[*f].as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join(" / ");
    for (title, array, fields) in [
        ("by quantity, band and split: rms z", "groups", &["split", "quantity", "band"][..]),
        ("by configuration and quantity: rms z", "configs", &["config", "quantity"][..]),
    ] {
        let _ = writeln!(out, "\n{title}");
        let find = |v: &Value, k: &str| v[array].as_array().and_then(|a| a.iter().find(|e| key(e, fields) == k)).and_then(|e| e["stats"]["rms_z"].as_f64());
        let mut keys: Vec<String> = [old, new].iter().flat_map(|v| v[array].as_array().into_iter().flatten().map(|e| key(e, fields))).collect();
        keys.sort();
        keys.dedup();
        for k in keys {
            let _ = writeln!(out, "  {k:<44} {}", delta(find(old, &k), find(new, &k)));
        }
    }
    let _ = writeln!(out, "\nflights: predicted apogee error, percent of the measured (closer to 0 is better)");
    let flight = |v: &Value, id: &str| v["flights"].as_array().and_then(|a| a.iter().find(|f| f["id"] == id)).and_then(|f| f["error_pct"].as_f64());
    let mut ids: Vec<String> =
        [old, new].iter().flat_map(|v| v["flights"].as_array().into_iter().flatten().filter_map(|f| f["id"].as_str().map(str::to_string))).collect();
    ids.sort();
    ids.dedup();
    for id in ids {
        let _ = writeln!(out, "  {id:<44} {}", delta(flight(old, &id), flight(new, &id)).replace("worse", "").replace("better", ""));
    }
    for split in ["holdout", "training"] {
        let g = |v: &Value| v["flight_summary"][split]["all"]["mean_abs_pct"].as_f64();
        let _ = writeln!(out, "  mean |error| {split:<31} {}", delta(g(old), g(new)));
        let r = |v: &Value| v["flight_summary"][split]["recorded_launch_weight"]["all"]["mean_abs_pct"].as_f64();
        let _ = writeln!(out, "  mean |error|, recorded launch weight {split:<8} {}", delta(r(old), r(new)));
        let d = |v: &Value| v["flight_summary"][split]["design_setting"]["mean_abs_pct"].as_f64();
        let _ = writeln!(out, "  mean |error| at the design program's setting {split:<2} {}", delta(d(old), d(new)));
        let p = |v: &Value| v["flight_summary"][split]["peak_speed"]["all"]["mean_abs_pct"].as_f64();
        let _ = writeln!(out, "  mean |peak speed error| {split:<20} {}", delta(p(old), p(new)));
        let t = |v: &Value| v["flight_summary"][split]["time_to_apogee"]["mean_abs_pct"].as_f64();
        let _ = writeln!(out, "  mean |time to apogee error| {split:<16} {}", delta(t(old), t(new)));
    }
    out
}

/// How often the logged steady descent rate falls inside the model's own band of it (`descent::RateBand`): the calibration check of the canopy drag-area spread. **Not a fit**: the spread
/// ([`bowshock_sim::CANOPY_CDA_SIGMA`]) is sized from published data (its doc comment); this counts what lands inside, once, and the previous value of the app's spread is shown for
/// comparison. An ideal band holds 68 % and 90 %.
fn descent_coverage(rows: &[&descent::DescentRow]) -> String {
    let rows: Vec<descent::DescentRow> = rows.iter().map(|r| (*r).clone()).collect();
    let mut s = String::from(
        "\nCoverage of the descent-rate band (a calibration check, not a fit). For every scored rate the model's own band is flown: 200 flights of the same recovery with each canopy's drag area drawn \
         with a normal spread (`bowshock_sim::canopy_scale`, the draw of `monte_carlo`; everything else nominal), the rate read at the same altitude window as the log's. The table counts the measured rates that lie inside the central 68 % and \
         90 % intervals. The shipped spread is `bowshock_sim::CANOPY_CDA_SIGMA`, 20 %, sized from Firth's 15 flights of one canopy (-15 % to +19 % in descent speed) and Knacke's `Cd0` range (derivation in \
         its doc comment and in `docs/aero-calibration.md`); the earlier app value was 10 %. The spread was **not tuned on these flights**. What it leaves out is what the fixtures leave unknown: \
         the flown mass (design-file masses are unweighed, which moves a descent rate by the square root of the mass error), the wind's vertical component and the canopy's true size.\n\n\
         | rate | split | n | spread 10 % (earlier): inside 68 % | inside 90 % | spread 20 % (shipped): inside 68 % | inside 90 % |\n|---|---|---|---|---|---|---|\n",
    );
    for (label, role) in [("main", "main"), ("drogue (airframe drag not modelled: see above)", "drogue")] {
        for (name, split) in [("holdout", Some(Split::Holdout)), ("training", Some(Split::Training)), ("**all**", None)] {
            let cell = |previous: bool| {
                descent::coverage(&rows, split, role, previous).map_or(("-".to_string(), "-".to_string(), 0), |(n, a, b)| {
                    (format!("{a} of {n} ({:.0} %)", 100.0 * a as f64 / n as f64), format!("{b} of {n} ({:.0} %)", 100.0 * b as f64 / n as f64), n)
                })
            };
            let (before, after) = (cell(true), cell(false));
            if after.2 > 0 {
                let _ = writeln!(s, "| {label} | {name} | {} | {} | {} | {} | {} |", after.2, before.0, before.1, after.0, after.1);
            }
        }
    }
    s
}
