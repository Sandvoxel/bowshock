//! The scorecard as a regression gate: no headline number may be worse than the stored baseline allows (`tests/data/validation/baseline.json`, written by
//! `cargo run --release -p bowshock-sim --example scorecard -- --write-baseline`), training and holdout alike. Also checks the registry itself: every
//! configuration loads, the split is declared consistently, and the holdout keeps its finned coverage (see `docs/validation.md`).

#[path = "scorecard/mod.rs"]
mod scorecard;

use scorecard::registry::{self, Split};
use scorecard::{flight_stats, peak_speed_stats, report, stats::HEADLINES, Run};

#[test]
fn registry_loads_and_the_holdout_keeps_its_coverage() {
    let run = Run::new().unwrap_or_else(|e| panic!("{e}"));
    assert!(run.configs.iter().any(|c| c.split == Split::Training) && run.configs.iter().any(|c| c.split == Split::Holdout));
    let failures = run.coverage_failures();
    assert!(failures.is_empty(), "{failures:?}");
    let problems: Vec<String> = run.geometry().iter().flat_map(|g| g.problems.iter().map(move |p| format!("{} {}: {p}", g.config, g.vehicle))).collect();
    assert!(problems.is_empty(), "implausible geometry:\n{}", problems.join("\n"));
    // every point is finite
    for p in &run.card.points {
        assert!(p.model.is_finite(), "{} {} Mach {}: model value {}", p.config, p.quantity.name(), p.mach, p.model);
    }
}

#[test]
fn no_headline_is_worse_than_the_baseline() {
    let run = Run::new().unwrap_or_else(|e| panic!("{e}"));
    let text = std::fs::read_to_string(report::baseline_path()).expect("baseline.json: run the scorecard example with --write-baseline");
    let base: serde_json::Value = serde_json::from_str(&text).expect("baseline.json");
    let (rel, abs, flight_slack) =
        (base["rms_z_slack_rel"].as_f64().unwrap(), base["rms_z_slack_abs"].as_f64().unwrap(), base["flight_slack_pct"].as_f64().unwrap());
    let mut failures = Vec::new();
    for split in [Split::Holdout, Split::Training] {
        for (name, qs) in HEADLINES {
            let Some(was) = base["headline"][split.name()][name]["rms_z"].as_f64() else { continue };
            match run.card.headline(split, qs) {
                Some(now) if now.rms_z > was * (1.0 + rel) + abs => {
                    failures.push(format!("{} {name}: rms z {:.3} against the baseline {was:.3}", split.name(), now.rms_z));
                }
                None => failures.push(format!("{} {name}: no data any more (baseline {was:.3})", split.name())),
                _ => {}
            }
        }
        if let Some(was) = base["flights"][split.name()]["mean_abs_pct"].as_f64() {
            match flight_stats(&run.flights, split, None, false) {
                Some((_, now, _, _)) if now > was + flight_slack => {
                    failures.push(format!("{} flights: mean |apogee error| {now:.2} % against the baseline {was:.2} %", split.name()))
                }
                None => failures.push(format!("{} flights: none flown any more (baseline {was:.2} %)", split.name())),
                _ => {}
            }
        }
        // a baseline written before the peak-speed gate has no `peak_speed` key: skipped until `--write-baseline` rewrites it
        if let (Some(was), Some(slack)) = (base["peak_speed"][split.name()]["mean_abs_pct"].as_f64(), base["peak_speed_slack_pct"].as_f64()) {
            match peak_speed_stats(&run.flights, split, None, false) {
                Some((_, now, _, _)) if now > was + slack => {
                    failures.push(format!("{} flights: mean |peak speed error| {now:.2} % against the baseline {was:.2} %", split.name()))
                }
                None => failures.push(format!("{} flights: no peak speed compared any more (baseline {was:.2} %)", split.name())),
                _ => {}
            }
        }
    }
    assert!(failures.is_empty(), "scorecard regression:\n{}\n(an intended change: rerun the scorecard example with --write-baseline)", failures.join("\n"));
}

/// The head-to-head with RASAero II (`docs/rasaero-head-to-head.md`): RASAero II's Aero Plots values on the registry's rows, stored with the Bowshock values of the
/// commit that ran them (`tools/compare-rasaero/registry/data/rows.json`, written by `tools/compare-rasaero/registry/score.py`). Per configuration and quantity, Bowshock's
/// mean error now may not exceed the larger of its stored error and RASAero II's (plus the head-to-head's tie margin, 1 % or 0.02 cal): where it led it may not fall
/// behind, where it trailed it may not get worse. Rows the registry no longer has (changed data) are skipped.
#[test]
fn bowshock_does_not_fall_behind_rasaero_on_the_registry() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/compare-rasaero/registry/data/rows.json");
    let rows: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&path).expect("rows.json")).expect("rows.json");
    let run = Run::new().unwrap_or_else(|e| panic!("{e}"));
    let err = |q: &str, model: f64, data: f64| if q == "Xcp_cal" { (model - data).abs() } else { (model / data - 1.0).abs() };
    let mut groups: std::collections::BTreeMap<(String, String), (f64, f64, f64, usize)> = Default::default();
    for r in &rows {
        let (config, vehicle, q) = (r["config"].as_str().unwrap(), r["vehicle"].as_str().unwrap(), r["q"].as_str().unwrap());
        let (mach, data) = (r["mach"].as_f64().unwrap(), r["data"].as_f64().unwrap());
        let Some(p) =
            run.card.points.iter().find(|p| {
                p.config == config && p.vehicle == vehicle && p.quantity.name() == q && (p.mach - mach).abs() < 1e-9 && (p.data - data).abs() < 1e-12
            })
        else {
            continue;
        };
        let g = groups.entry((config.to_string(), q.to_string())).or_default();
        g.0 += err(q, p.model, data);
        g.1 += r["eb"].as_f64().unwrap();
        g.2 += r["er"].as_f64().unwrap();
        g.3 += 1;
    }
    assert!(groups.len() > 30, "only {} configurations matched rows.json", groups.len());
    let mut behind = Vec::new();
    for ((config, q), (now, was, ras, n)) in &groups {
        let (now, was, ras) = (now / *n as f64, was / *n as f64, ras / *n as f64);
        let tol = if q == "Xcp_cal" { 0.02 } else { 0.01 };
        if now > was.max(ras + tol) + 1e-9 {
            behind.push(format!("{config} {q}: Bowshock {now:.4} (was {was:.4}), RASAero II {ras:.4}"));
        }
    }
    assert!(behind.is_empty(), "behind RASAero II or worse than before:\n{}", behind.join("\n"));
}

/// The descent phase of the fixtures that log one (`measured.descent`): every block is consistent with the design it describes (the canopies it lists are the devices the
/// flight flies, the apogee of the descent flight is the headline's: `descent::evaluate` errors otherwise), every number is finite, a device is scored only with a
/// stated canopy, and the fixtures that carry no usable canopy or whose recovery failed are listed as unscored with a reason. This is a check of the harness and of the
/// fixtures, not a gate on the model: the descent errors are reported in `docs/validation.md` and are not held to a baseline.
#[test]
fn the_logged_descents_are_consistent_with_their_fixtures() {
    let run = Run::new().unwrap_or_else(|e| panic!("{e}"));
    let broken: Vec<String> = run.flights.iter().filter_map(|f| f.descent_error.as_ref().map(|e| format!("{}: {e}", f.id))).collect();
    assert!(broken.is_empty(), "{broken:?}");
    let rows: Vec<&scorecard::descent::DescentRow> = run.flights.iter().filter_map(|f| f.descent.as_ref()).collect();
    assert!(rows.len() >= 7, "only {} fixtures carry a logged descent", rows.len());
    for r in &rows {
        assert!(r.time_measured_s > 0.0 && r.time_measured_s.is_finite() && r.time_predicted_s > 0.0, "{}: descent time", r.id);
        for d in &r.devices {
            assert!(
                d.unscored.is_some() || (d.measured_ft_s.is_some() && d.predicted_ft_s.is_some()),
                "{} {}: scored without a measured and a flown rate",
                r.id,
                d.role
            );
            for v in [d.measured_ft_s, d.predicted_ft_s].into_iter().flatten() {
                assert!(v.is_finite() && v > 0.0, "{} {}: rate {v}", r.id, d.role);
            }
        }
    }
    // a canopy the fixture does not state is never scored: nothing in the fixtures may be scored while its diameter or Cd is missing
    for r in &rows {
        if r.devices.iter().any(|d| d.canopy.contains("not stated")) {
            assert!(r.time_unscored.is_some() && r.devices.iter().all(|d| d.error_pct().is_none()), "{}: scored on a canopy the fixture does not state", r.id);
        }
    }
}

/// The band of a scored rate (`DescentRow::fill_bands`, which the report fills and `Run::new` does not): ordered, around the model's own rate, and wider with the larger canopy spread. Flown
/// with 40 dispersed descents of one flight, so the test is cheap; the report uses 200.
#[test]
fn a_scored_descent_rate_has_a_band_around_the_models_rate_that_widens_with_the_canopy_spread() {
    let run = Run::new().unwrap_or_else(|e| panic!("{e}"));
    let mut row = run
        .flights
        .iter()
        .filter_map(|f| f.descent.as_ref())
        .find(|r| r.id == "hmc-adventurer-2022-j570w")
        .expect("a fixture with a scored drogue and main")
        .clone();
    assert!(row.devices.iter().all(|d| d.band.is_none() && d.band_previous.is_none()), "Run::new does not fly the bands");
    let share = row.band_job.as_ref().and_then(|j| j.drogue_canopy_share()).expect("a drogue");
    row.fill_bands(40);
    // The canopy spread disperses the canopy's drag area only. Under the drogue the airframe adds a drag area of its own that it does not disperse (H1), so the drogue's
    // rate moves with the canopy's share `s` of the total: a drag-area factor `f` of the canopy is `1 + s (f - 1)` of the total, and the rate goes as its power -1/2.
    // The main's end-on airframe is a share too small to matter here, as before.
    let rate_at = |canopy_factor: f64| (1.0 + share * (canopy_factor - 1.0)).powf(-0.5);
    let mut scored = 0;
    for d in &row.devices {
        let (Some(p), Some(prev), Some(now)) = (d.predicted_ft_s, d.band_previous, d.band) else {
            assert!(d.unscored.is_some(), "{}: scored without a rate band", d.role);
            continue;
        };
        scored += 1;
        for b in [prev, now] {
            assert!(b.p05 < b.p16 && b.p16 < b.p84 && b.p84 < b.p95, "{}: {b:?}", d.role);
            assert!(b.p16 < p * 1.05 && p * 0.95 < b.p84, "{}: the 68 % band {b:?} does not hold the model's rate {p}", d.role);
        }
        // sigma 0.20 against 0.10: the interval of a rate that goes as the drag area to the power -1/2 is about twice as wide
        let (before, after) = (prev.p95 - prev.p05, now.p95 - now.p05);
        assert!(after > 1.5 * before && after < 2.6 * before, "{}: {prev:?} against {now:?}", d.role);
        // and the shipped 90 % interval is -13 % to +22 % of the rate, within the sampling of 40 flights
        let (lo, hi) = if d.role == "drogue" { (rate_at(0.87f64.powi(-2)), rate_at(1.22f64.powi(-2))) } else { (0.87, 1.22) };
        assert!((now.p05 / p - lo).abs() < 0.07 && (now.p95 / p - hi).abs() < 0.14, "{}: {now:?} against {p} (expected {lo:.3} to {hi:.3})", d.role);
    }
    assert_eq!(scored, 2, "the drogue and the main");
}

/// A fixture that lacks a canopy's size or Cd is unscored, never flown on a guess: blank the main's diameter of a fixture and every score of the flight disappears.
#[test]
fn a_canopy_without_a_stated_size_is_unscored() {
    let path = scorecard::flights::dir().join("ork/und-2023-03-05.json");
    let mut f: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let db = bowshock_motors::MotorDb::bundled();
    let input = scorecard::flights::input_for(&f, &db, None).unwrap();
    let apogee = bowshock_sim::simulate(&input).summary.apogee;
    let read = |z: f64| z;
    let whole = scorecard::descent::evaluate(&f, "t", Split::Holdout, &input, apogee, &read).unwrap().unwrap();
    assert!(whole.time_error_pct().is_some() && whole.device("main").unwrap().error_pct().is_some());
    for key in ["diameter_m", "cd"] {
        let mut g = f.clone();
        for c in g["measured"]["descent"]["canopies"].as_array_mut().unwrap() {
            if c["role"] == "main" {
                c[key] = serde_json::Value::Null;
            }
        }
        let row = scorecard::descent::evaluate(&g, "t", Split::Holdout, &input, apogee, &read).unwrap().unwrap();
        let main = row.device("main").unwrap();
        assert!(
            main.error_pct().is_none() && main.predicted_ft_s.is_none() && main.unscored.as_deref().is_some_and(|r| r.contains("does not state")),
            "{key}: {:?}",
            main.unscored
        );
        assert!(row.time_error_pct().is_none() && row.time_unscored.is_some(), "{key}: the time of a flight with an unknown canopy is not scored");
        // the drogue is unaffected by the main's missing size only in its measurement: its model rate needs the whole descent, so it is unscored with it
        assert!(row.device("drogue").unwrap().predicted_ft_s.is_none());
    }
    // a Cd that is the design program's default (`auto`) is not a stated one; the maker's published figure is
    for (basis, scored) in [("auto", false), ("manufacturer", true)] {
        let mut g = f.clone();
        for c in g["measured"]["descent"]["canopies"].as_array_mut().unwrap() {
            if c["role"] == "main" {
                c["cd_basis"] = basis.into();
            }
        }
        let row = scorecard::descent::evaluate(&g, "t", Split::Holdout, &input, apogee, &read).unwrap().unwrap();
        let main = row.device("main").unwrap();
        assert_eq!(main.error_pct().is_some(), scored, "{basis}: {:?}", main.unscored);
        assert_eq!(row.time_error_pct().is_some(), scored, "{basis}");
        if !scored {
            assert!(main.unscored.as_deref().is_some_and(|r| r.contains("Cd is OpenRocket's default, not stated")), "{:?}", main.unscored);
        }
    }
    // a canopy the design has and the fixture does not list is an inconsistent fixture, not an unscored one
    f["measured"]["descent"]["canopies"].as_array_mut().unwrap().retain(|c| c["role"] != "drogue");
    assert!(scorecard::descent::evaluate(&f, "t", Split::Holdout, &input, apogee, &read).is_err());
}

#[test]
fn the_registry_copies_match_the_reference_constants() {
    use bowshock_reference::{anf, arcas, arcas_stab};
    let configs = registry::load_all().unwrap();
    let value = |config: &str, q: registry::Quantity, mach: f64, note: &str| {
        let c = configs.iter().find(|c| c.name == config).unwrap_or_else(|| panic!("{config}"));
        c.points
            .iter()
            .find(|p| p.quantity == q && (p.mach - mach).abs() < 1e-9 && p.notes.contains(note))
            .unwrap_or_else(|| panic!("{config} {q:?} {mach}"))
            .value
    };
    use registry::Quantity::{CaNoBase, Cd0, Cna, XcpCal};
    for &(m, off, on) in &arcas::SUPERSONIC {
        assert!((value("arcas-short-fins", CaNoBase, m, "") - on).abs() < 1e-5);
        assert!((value("arcas-short-nofins", CaNoBase, m, "") - off).abs() < 1e-5);
    }
    for &(m, cna_on, cna_off, xcp) in &arcas_stab::SHORT_SUPERSONIC {
        assert!((value("arcas-short-fins", Cna, m, "") - cna_on).abs() < 1e-5);
        assert!((value("arcas-short-nofins", Cna, m, "") - cna_off).abs() < 1e-5);
        assert!((value("arcas-short-fins", XcpCal, m, "") - xcp).abs() < 1e-4);
    }
    for &(m, xcp) in &arcas_stab::LONG_SUPERSONIC {
        assert!((value("arcas-long-fins", XcpCal, m, "") - xcp).abs() < 1e-4);
    }
    for (kind, set) in [("wind_tunnel", anf::WIND_TUNNEL), ("free_flight", anf::FREE_FLIGHT)] {
        for p in set {
            assert!((value("basic-finner", Cna, p.mach, kind) - p.cn_alpha).abs() < 1e-3);
            assert!((value("basic-finner", XcpCal, p.mach, kind) - p.x_cp_cal).abs() < 1e-4);
        }
    }
    for &(m, cd) in anf::CD0 {
        assert!((value("basic-finner", Cd0, m, "free_flight") - cd).abs() < 1e-5);
    }
}

/// `data/aero-calibration.json` was fitted to exactly this registry: a data file or geometry that changed without a re-fit (`scorecard --calibrate`) fails here, and the file's
/// split and switches are consistent.
#[test]
fn the_calibration_was_fitted_to_this_registry() {
    use bowshock_sim::aero::calibration::Calibration;
    let cal = Calibration::shipped();
    let now = scorecard::calibrate::registry_hashes();
    let changed: Vec<&String> = now.iter().filter(|(k, v)| cal.data_hashes.get(*k) != Some(v)).map(|(k, _)| k).collect();
    let gone: Vec<&String> = cal.data_hashes.keys().filter(|k| !now.contains_key(*k)).collect();
    assert!(changed.is_empty() && gone.is_empty(), "registry changed without a re-fit of data/aero-calibration.json: changed {changed:?}, removed {gone:?}");
    let configs = registry::load_all().unwrap();
    for c in &configs {
        let side = if c.split == Split::Training { &cal.split.training } else { &cal.split.holdout };
        assert!(side.contains(&c.name), "{} is not in the calibration's {} list", c.name, c.split.name());
    }
    let accepted = cal.factors.iter().any(|f| f.status == "accepted");
    assert_eq!(
        cal.enabled_by_default,
        accepted && cal.evidence["holdout_evaluated"].as_bool() == Some(true),
        "calibrated output is on by default only for accepted, holdout-tested factors"
    );
    // the model as the app builds it is the physics-only one unless the calibration is on by default
    let v = &configs[0].vehicles.values().next().unwrap();
    let (a, b) = (bowshock_sim::Aero::new(v), bowshock_sim::Aero::new(v).physics_only());
    assert_eq!(a.factors().is_some(), cal.enabled_by_default && !cal.factors_in_use().is_zero());
    let _ = b;
}

/// The sealed split: a sealed configuration or flight is in no normal output, and only `registry::load_sealed`, `--sealed` and `--check-geometry` reach it.
mod sealed_split {
    use super::*;
    use scorecard::flights::SplitLists;
    use scorecard::sealed;

    fn probe_registry(name: &str) -> std::path::PathBuf {
        let tmp = std::env::temp_dir().join(format!("bowshock-sealed-probe-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let source = registry::root().join("nose-ogive-syvertson-dennis");
        for (dst, split) in [("normal", "training"), ("hidden", "sealed")] {
            let dir = tmp.join(dst);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::copy(source.join("data.csv"), dir.join("data.csv")).unwrap();
            let geometry = std::fs::read_to_string(source.join("geometry.toml")).unwrap();
            let sources = std::fs::read_to_string(source.join("source.md")).unwrap();
            let (old_g, old_s) = (
                geometry.lines().find(|l| l.trim_start().starts_with("split")).unwrap().to_string(),
                sources.lines().find(|l| l.contains("**Split:**")).unwrap().to_string(),
            );
            std::fs::write(dir.join("geometry.toml"), geometry.replace(&old_g, &format!("split = \"{split}\""))).unwrap();
            std::fs::write(dir.join("source.md"), sources.replace(&old_s, &format!("**Split:** {split}"))).unwrap();
        }
        tmp
    }

    #[test]
    fn the_loaders_keep_sealed_configurations_apart() {
        let tmp = probe_registry("loaders");
        let normal: Vec<String> = registry::load_all_in(&tmp).unwrap().into_iter().map(|c| c.name).collect();
        let sealed_only: Vec<String> = registry::load_sealed_in(&tmp).unwrap().into_iter().map(|c| c.name).collect();
        assert_eq!(normal, ["normal"]);
        assert_eq!(sealed_only, ["hidden"]);
        assert!(registry::is_sealed(&tmp.join("hidden")) && !registry::is_sealed(&tmp.join("normal")));
        // `--check-geometry` loads a sealed folder directly and gets its geometry
        let config = registry::load_config(&tmp.join("hidden")).unwrap();
        assert_eq!(config.split, Split::Sealed);
        assert!(!scorecard::stats::check_geometry(&config).is_empty());
        // a folder whose two split declarations disagree is refused
        std::fs::write(
            tmp.join("hidden/source.md"),
            std::fs::read_to_string(tmp.join("hidden/source.md")).unwrap().replace("**Split:** sealed", "**Split:** training"),
        )
        .unwrap();
        assert!(registry::load_config(&tmp.join("hidden")).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn no_normal_output_shows_a_sealed_configuration_or_flight() {
        let run = Run::new().unwrap_or_else(|e| panic!("{e}"));
        assert!(run.configs.iter().all(|c| c.split != Split::Sealed));
        assert!(run.card.points.iter().all(|p| p.split != Split::Sealed));
        assert!(run.flights.iter().all(|f| f.split != Split::Sealed));
        let sealed_names: Vec<String> = registry::load_sealed().unwrap().into_iter().map(|c| c.name).collect();
        let lists = SplitLists::load();
        let outputs = [
            ("target/scorecard.json", report::to_json(&run).to_string()),
            ("baseline", report::baseline_json(&run).to_string()),
            // the generated parts of docs/validation.md: the template's own text (it names the sealed folders in the split assignment) is not generated
            ("docs/validation.md (generated)", {
                let template =
                    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/scorecard/validation_template.md")).unwrap();
                let fixed: std::collections::HashSet<&str> = template.lines().collect();
                report::markdown(&run).lines().filter(|l| !fixed.contains(l)).collect::<Vec<_>>().join("\n")
            }),
        ];
        for (what, text) in &outputs {
            for name in sealed_names.iter().chain(&lists.sealed) {
                assert!(!text.contains(name.as_str()), "{what} mentions the sealed `{name}`");
            }
            assert!(!text.contains("\"split\":\"sealed\"") && !text.contains("| sealed |"), "{what} has a sealed row");
        }
        // the checked-in baseline and the calibration do not have them either
        let baseline = std::fs::read_to_string(report::baseline_path()).unwrap();
        let hashes = scorecard::calibrate::registry_hashes();
        for name in &sealed_names {
            assert!(!baseline.contains(name.as_str()));
            assert!(hashes.keys().all(|k| !k.starts_with(&format!("{name}/"))), "the calibration hashes include the sealed `{name}`");
        }
        assert!(registry::load_all().unwrap().iter().all(|c| !sealed_names.contains(&c.name)));
        // level 3 flies every non-sealed fixture only
        assert!(scorecard::flights::level3(1).iter().all(|r| r.split != Split::Sealed));
    }

    #[test]
    fn a_sealed_flight_is_sealed_even_when_it_is_also_listed_as_training() {
        let lists = SplitLists::parse("training = [\"a\", \"b\"]\nsealed = [\"b\", \"c\"]\n").unwrap();
        assert_eq!(
            (lists.split_of("a"), lists.split_of("b"), lists.split_of("c"), lists.split_of("d")),
            (Split::Training, Split::Sealed, Split::Sealed, Split::Holdout)
        );
        assert_eq!(SplitLists::parse("training = [\"a\"]\n").unwrap().split_of("c"), Split::Holdout);
    }

    #[test]
    fn a_second_look_at_the_same_set_is_refused() {
        let (log, file) =
            (serde_json::json!({ "evaluations": [{ "set": "abc", "date": "2026-12-08", "git_sha": "deadbeef" }] }), std::path::Path::new("sealed-log.json"));
        assert_eq!(sealed::gate(&log, file, "other", false), Ok(false));
        assert_eq!(sealed::gate(&serde_json::json!({ "evaluations": [] }), file, "abc", false), Ok(false));
        assert!(sealed::gate(&log, file, "abc", false).unwrap_err().contains("BOWSHOCK_SEALED_RERUN=1"));
        assert_eq!(sealed::gate(&log, file, "abc", true), Ok(true));
        assert_eq!(sealed::utc_date(0), "1970-01-01");
        assert_eq!(sealed::utc_date(1_700_000_000), "2023-11-14");
    }

    /// The whole `--sealed` flow on a temporary registry (a copy of a training nose configuration marked sealed, no flights): evaluated once, logged, refused the
    /// second time, allowed with the rerun switch and logged as a rerun.
    #[test]
    fn the_flow_evaluates_once_and_logs() {
        let tmp = probe_registry("flow");
        let paths = sealed::Paths { root: tmp.clone(), log: tmp.join("sealed-log.json"), json: tmp.join("out/sealed.json"), flights: false };
        let first = sealed::evaluate_in(&paths, false).unwrap();
        assert!(first.contains("SEALED SET") && first.contains("`hidden`") && !first.contains("`normal`"), "{first}");
        let json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&paths.json).unwrap()).unwrap();
        assert!(json["points"].as_array().unwrap().iter().all(|p| p["split"] == "sealed" && p["config"] == "hidden"));
        let log: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&paths.log).unwrap()).unwrap();
        assert_eq!(log["evaluations"].as_array().unwrap().len(), 1);
        assert_eq!(log["evaluations"][0]["configs"], serde_json::json!(["hidden"]));
        assert_eq!(log["evaluations"][0]["rerun"], false);
        assert!(log["evaluations"][0]["date"].as_str().unwrap().len() == 10);
        assert!(sealed::evaluate_in(&paths, false).unwrap_err().contains("BOWSHOCK_SEALED_RERUN=1"));
        sealed::evaluate_in(&paths, true).unwrap();
        let log: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&paths.log).unwrap()).unwrap();
        assert_eq!((log["evaluations"].as_array().unwrap().len(), log["evaluations"][1]["rerun"].clone()), (2, serde_json::json!(true)));
        // changing the data makes it a new set
        let csv = tmp.join("hidden/data.csv");
        std::fs::write(&csv, std::fs::read_to_string(&csv).unwrap() + "\n# a changed file\n").unwrap();
        sealed::evaluate_in(&paths, false).unwrap();
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn the_sealed_geometry_is_plausible() {
        for c in registry::load_sealed().unwrap() {
            for g in scorecard::stats::check_geometry(&c) {
                assert!(g.problems.is_empty(), "{} {}: {:?}", g.config, g.vehicle, g.problems);
            }
        }
    }
}
