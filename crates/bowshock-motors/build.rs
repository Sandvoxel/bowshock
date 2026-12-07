//! Packs the bundled catalogue, `data/motors` in the `bowshock-data` submodule, into `$OUT_DIR/thrustcurve.bin` for
//! `src/db.rs` to embed. The reading and packing code is the library's own (`src/raw.rs` and what it uses, included as modules),
//! so the file format exists once. Cargo reruns this when anything under `data/motors` changes.

// The library's modules are included whole; this build script uses a part of each.
#![allow(dead_code)]

#[path = "src/motor.rs"]
mod motor;
#[path = "src/rasp.rs"]
mod rasp;
#[path = "src/raw.rs"]
mod raw;
#[path = "src/store.rs"]
mod store;

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let data = manifest.join("../../data/motors");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("thrustcurve.bin");
    println!("cargo:rerun-if-changed={}", data.display());
    if !data.join(raw::SOURCE_FILE).is_file() {
        eprintln!("error: {} is missing: the data/ submodule is not checked out (run `git submodule update --init`)", data.join(raw::SOURCE_FILE).display());
        std::process::exit(1);
    }
    if let Err(e) = raw::pack_file(&data, &out) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
