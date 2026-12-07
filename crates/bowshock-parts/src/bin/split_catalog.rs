//! `split_catalog <catalog.json> <data dir>`: turns the catalog pipeline's `catalog.json` into the bundled data: the parts rows
//! per vendor in `<data dir>/parts`, and the motor rows as the offers in the sidecars of `<data dir>/motors` (see
//! [`bowshock_parts::split`]). Prints what was kept, dropped and matched, and every motor row that matched no motor.

use bowshock_motors::raw as motors;
use bowshock_parts::{raw, split};
use std::path::Path;
use std::process::ExitCode;

fn run(catalog: &str, data: &Path) -> Result<split::Report, String> {
    let json = std::fs::read(catalog).map_err(|e| format!("{catalog}: {e}"))?;
    let mut entries = motors::read_dir(&data.join("motors")).map_err(|e| e.to_string())?;
    let (parts, report) = split::split(&json, &mut entries).map_err(|e| e.to_string())?;
    raw::write_dir(&data.join("parts"), &parts).map_err(|e| e.to_string())?;
    for entry in &entries {
        motors::write_sidecar(&entry.path, &entry.motor).map_err(|e| e.to_string())?;
    }
    Ok(report)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [catalog, data] = args.as_slice() else {
        eprintln!("usage: split_catalog <catalog.json> <data dir>");
        return ExitCode::from(2);
    };
    match run(catalog, Path::new(data)) {
        Ok(report) => {
            print!("{report}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("split_catalog: {e}");
            ExitCode::FAILURE
        }
    }
}
