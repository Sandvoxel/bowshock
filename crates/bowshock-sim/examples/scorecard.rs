//! The validation scorecard: Bowshock's aerodynamics against every dataset of `tests/data/validation/` and its flight simulation against the flight fixtures.
//!
//! ```text
//! cargo run --release -p bowshock-sim --example scorecard                          # writes docs/validation.md and target/scorecard.json
//! cargo run --release -p bowshock-sim --example scorecard -- --compare old.json    # then prints the deltas against an earlier scorecard.json
//! cargo run --release -p bowshock-sim --example scorecard -- --write-baseline      # also stores the numbers the regression test holds the model to
//! cargo run --release -p bowshock-sim --example scorecard -- --no-docs             # only target/scorecard.json (and the comparison)
//! cargo run --release -p bowshock-sim --example scorecard -- --check-geometry DIR  # builds the vehicles of one configuration folder and prints their sanity checks (no data is evaluated)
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
    let run = scorecard::Run::new().unwrap_or_else(|e| {
        eprintln!("scorecard: {e}");
        std::process::exit(1);
    });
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
    }
    s
}

fn usage() -> ! {
    eprintln!("usage: scorecard [--compare old.json] [--write-baseline] [--no-docs] [--check-geometry DIR]");
    std::process::exit(2);
}
