//! `pack_motors [data/motors] <out.bin>`: packs the raw motor catalogue (see [`bowshock_motors::raw`]) into the binary
//! [`MotorFile`](bowshock_motors::MotorFile) the library embeds at build time, for other uses.

use bowshock_motors::raw;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, out) = match args.as_slice() {
        [out] => (PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/motors")), out),
        [dir, out] => (PathBuf::from(dir), out),
        _ => {
            eprintln!("usage: pack_motors [data/motors] <out.bin>");
            return ExitCode::from(2);
        }
    };
    match raw::pack_file(&dir, Path::new(out)) {
        Ok(n) => {
            println!("{n} motors");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("pack_motors: {e}");
            ExitCode::FAILURE
        }
    }
}
