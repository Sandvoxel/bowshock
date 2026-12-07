//! `parts_catalog <catalog.json> <out.bin>`: converts the catalog pipeline's `catalog.json` into the binary container.

use bowshock_parts::{store, Catalog};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output] = args.as_slice() else {
        eprintln!("usage: parts_catalog <catalog.json> <out.bin>");
        return ExitCode::from(2);
    };
    let run = || -> Result<usize, String> {
        let json = std::fs::read(input).map_err(|e| format!("{input}: {e}"))?;
        let catalog = Catalog::from_json(&json).map_err(|e| e.to_string())?;
        store::write(output, &catalog).map_err(|e| format!("{output}: {e}"))?;
        Ok(catalog.parts.len())
    };
    match run() {
        Ok(n) => {
            println!("{n} parts");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("parts_catalog: {e}");
            ExitCode::FAILURE
        }
    }
}
