//! The validation scorecard: Bowshock's aerodynamics against every dataset of `tests/data/validation/` and its flight simulation against the flight fixtures.
//!
//! ```text
//! cargo run --release -p bowshock-sim --example scorecard                          # writes docs/validation.md and target/scorecard.json
//! cargo run --release -p bowshock-sim --example scorecard -- --compare old.json    # then prints the deltas against an earlier scorecard.json
//! cargo run --release -p bowshock-sim --example scorecard -- --write-baseline      # also stores the numbers the regression test holds the model to
//! cargo run --release -p bowshock-sim --example scorecard -- --no-docs             # only target/scorecard.json (and the comparison)
//! cargo run --release -p bowshock-sim --example scorecard -- --check-geometry DIR  # builds the vehicles of one configuration folder and prints their sanity checks (no data is evaluated)
//! cargo run --release -p bowshock-sim --example scorecard -- --calibrate           # fits the aerodynamic calibration on the TRAINING configurations only, writes data/aero-calibration.json
//! cargo run --release -p bowshock-sim --example scorecard -- --calibrate-holdout   # evaluates that calibration on the holdout, ONCE, and finalises the file
//! cargo run --release -p bowshock-sim --example scorecard -- --sealed               # the SEALED configurations and flights, ONCE: prints, writes target/sealed.json, logs sealed-log.json (a rerun needs BOWSHOCK_SEALED_RERUN=1)
//! cargo run --release -p bowshock-sim --example scorecard -- --level3              # the apogee intervals of the dispersion Monte Carlo against the measured apogees (tests/data/validation/level3.json)
//! ```
//!
//! Method, split and registry: `docs/validation.md`.

#[path = "../tests/scorecard/mod.rs"]
mod scorecard;

use scorecard::report;

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut compare, mut baseline, mut docs) = (None, false, true);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--compare" => compare = Some(args.next().unwrap_or_else(|| usage())),
            "--write-baseline" => baseline = true,
            "--no-docs" => docs = false,
            "--level3" => {
                let runs = 400;
                let rows = scorecard::flights::level3(runs);
                let variants = scorecard::flights::level3_variants();
                for r in &rows {
                    let cells: Vec<String> = (0..variants.len())
                        .map(|v| {
                            let (i68, i90) = r.inside(v);
                            format!(
                                "{} {:.0}-{:.0}",
                                if i68 {
                                    "in68"
                                } else if i90 {
                                    "in90"
                                } else {
                                    "out "
                                },
                                r.variants[v].1[0],
                                r.variants[v].1[4]
                            )
                        })
                        .collect();
                    println!("{:<26} {:?} measured {:>7.0} ft nominal {:>7.0}  {}", r.id, r.split.name(), r.measured_ft, r.nominal_ft, cells.join("  |  "));
                }
                for (v, (name, _)) in variants.iter().enumerate() {
                    for (label, split) in
                        [("all", None), ("training", Some(scorecard::registry::Split::Training)), ("holdout", Some(scorecard::registry::Split::Holdout))]
                    {
                        let (n, c68, c90) = scorecard::flights::level3_coverage(&rows, split, v);
                        let below = scorecard::flights::level3_below_median(&rows, split, v);
                        println!("{name:<38} {label:<9} {n:>3} flights: inside 68 % interval {c68:.2}, inside 90 % interval {c90:.2}, measured below the median {below:.2}");
                    }
                }
                let path = scorecard::flights::level3_path();
                std::fs::write(&path, serde_json::to_string_pretty(&scorecard::flights::level3_json(&rows, runs)).expect("json") + "\n")
                    .expect("write level3.json");
                println!("wrote {}", path.display());
                return;
            }
            "--sealed" => {
                match scorecard::sealed::evaluate() {
                    Ok(text) => print!("{text}"),
                    Err(e) => {
                        eprintln!("scorecard: {e}");
                        std::process::exit(3);
                    }
                }
                return;
            }
            "--calibrate" | "--calibrate-holdout" => {
                let configs = scorecard::registry::load_all().unwrap_or_else(|e| {
                    eprintln!("scorecard: {e}");
                    std::process::exit(1);
                });
                let result = if a == "--calibrate" {
                    scorecard::calibrate::fit_training(&configs).map(|_| ())
                } else {
                    scorecard::calibrate::holdout(&configs).map(|_| ())
                };
                if let Err(e) = result {
                    eprintln!("scorecard: {e}");
                    std::process::exit(1);
                }
                return;
            }
            "--check-geometry" => {
                let dir = args.next().unwrap_or_else(|| usage());
                let config = scorecard::registry::load_config(std::path::Path::new(&dir)).unwrap_or_else(|e| {
                    eprintln!("scorecard: {e}");
                    std::process::exit(1);
                });
                let mut bad = false;
                for g in scorecard::stats::check_geometry(&config) {
                    println!(
                        "{} {:<14} length {:>6.2} cal  fins {:?}  CP body {:>7.2} cal  CP with fins {:>6.2} cal  {}",
                        g.config,
                        g.vehicle,
                        g.length_cal,
                        g.fins,
                        g.cp_body_cal,
                        g.cp_full_cal,
                        if g.problems.is_empty() { "ok".to_string() } else { g.problems.join("; ") }
                    );
                    bad |= !g.problems.is_empty();
                }
                println!("{} data rows, {} scored", config.points.len(), config.points.iter().filter(|p| !p.reference_only).count());
                std::process::exit(i32::from(bad));
            }
            _ => usage(),
        }
    }
    let started = std::time::Instant::now();
    let mut run = scorecard::Run::new().unwrap_or_else(|e| {
        eprintln!("scorecard: {e}");
        std::process::exit(1);
    });
    run.add_descent_bands();
    let json = report::to_json(&run);
    let write = |path: std::path::PathBuf, text: String| {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).expect("create output directory");
        }
        std::fs::write(&path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        println!("wrote {}", path.display());
    };
    write(report::json_path(), serde_json::to_string_pretty(&json).expect("json") + "\n");
    if docs {
        write(report::docs_path(), report::markdown(&run));
    }
    if std::env::var_os("BOWSHOCK_RASP_ENG").is_some() && run.flights.iter().any(|f| f.local) {
        write(scorecard::flights::local_path(), serde_json::to_string_pretty(&scorecard::flights::local_json(&run.flights)).expect("json") + "\n");
    }
    if baseline {
        write(report::baseline_path(), serde_json::to_string_pretty(&report::baseline_json(&run)).expect("json") + "\n");
    }
    println!("\n{}", headline(&run));
    for f in run.coverage_failures() {
        println!("COVERAGE: {f}");
    }
    for s in &run.skipped {
        println!("skipped flight {}: {}", s.id, s.reason);
    }
    if let Some(path) = compare {
        let old: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).unwrap_or_else(|e| panic!("{path}: {e}"));
        println!("\n=== against {path} ===\n{}", report::compare(&old, &json));
    }
    println!("scorecard took {:.2} s", started.elapsed().as_secs_f64());
}

fn headline(run: &scorecard::Run) -> String {
    use scorecard::registry::Split;
    let mut s = String::from("headline: rms of the error / stated uncertainty\n");
    for (name, qs) in scorecard::stats::HEADLINES {
        let cell = |split| run.card.headline(split, qs).map_or("      -".to_string(), |h| format!("{:>7.2} (n {})", h.rms_z, h.n));
        s += &format!("  {name:<8} holdout {}  training {}\n", cell(Split::Holdout), cell(Split::Training));
    }
    for split in [Split::Holdout, Split::Training] {
        if let Some((n, mean, bias, worst)) = scorecard::flight_stats(&run.flights, split, None, true) {
            s += &format!("  flights  {:<8} {n} flights: apogee mean |e| {mean:.1} %, bias {bias:+.1} %, worst {worst:.1} %\n", split.name());
        }
        if let Some((n, mean, bias, worst)) = scorecard::recorded_weight_stats(&run.flights, split, None, true) {
            s += &format!(
                "  flights  {:<8} {n} flights with a recorded launch weight: apogee mean |e| {mean:.1} %, bias {bias:+.1} %, worst {worst:.1} %\n",
                split.name()
            );
        }
        if let Some((n, mean, bias, worst)) = scorecard::design_setting_stats(&run.flights, split, None, true) {
            s += &format!(
                "  flights  {:<8} {n} flights at the design program's setting: apogee mean |e| {mean:.1} %, bias {bias:+.1} %, worst {worst:.1} %\n",
                split.name()
            );
        }
        if let Some((n, mean, bias, worst)) = scorecard::peak_speed_stats(&run.flights, split, None, true) {
            s += &format!("  flights  {:<8} {n} flights: peak speed mean |e| {mean:.1} %, bias {bias:+.1} %, worst {worst:.1} %\n", split.name());
        }
        if let Some((n, mean, bias, worst)) = scorecard::time_to_apogee_stats(&run.flights, split, None, true) {
            s += &format!("  flights  {:<8} {n} flights: time to apogee mean |e| {mean:.1} %, bias {bias:+.1} %, worst {worst:.1} % (no gate)\n", split.name());
        }
    }
    s
}

fn usage() -> ! {
    eprintln!("usage: scorecard [--compare old.json] [--write-baseline] [--no-docs] [--check-geometry DIR] [--sealed]");
    std::process::exit(2);
}
