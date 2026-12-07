//! `pack_parts [data/parts] <out.bin>`: packs the raw parts catalog (see [`bowshock_parts::raw`]) into the binary container
//! ([`bowshock_parts::store`]) the library embeds at build time, for other uses.

use bowshock_parts::raw;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, out) = match args.as_slice() {
        [out] => (PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/parts")), out),
        [dir, out] => (PathBuf::from(dir), out),
        _ => {
            eprintln!("usage: pack_parts [data/parts] <out.bin>");
            return ExitCode::from(2);
        }
    };
    match raw::pack_file(&dir, Path::new(out)) {
        Ok(n) => {
            println!("{n} parts");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("pack_parts: {e}");
            ExitCode::FAILURE
        }
    }
}
