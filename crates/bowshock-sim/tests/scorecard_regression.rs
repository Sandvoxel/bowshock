//! The scorecard as a regression gate: no headline number may be worse than the stored baseline allows (`tests/data/validation/baseline.json`, written by
//! `cargo run --release -p bowshock-sim --example scorecard -- --write-baseline`), training and holdout alike. Also checks the registry itself: every
//! configuration loads, the split is declared consistently, and the holdout keeps its finned coverage (see `docs/validation.md`).

#[path = "scorecard/mod.rs"]
mod scorecard;

use scorecard::registry::{self, Split};
use scorecard::{flight_stats, report, stats::HEADLINES, Run};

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
    }
    assert!(failures.is_empty(), "scorecard regression:\n{}\n(an intended change: rerun the scorecard example with --write-baseline)", failures.join("\n"));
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
