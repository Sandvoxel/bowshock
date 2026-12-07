//! Lists the built-in presets, `data/presets/*.json` in the `bowshock-data` submodule, for `src/build/parts_bin/presets.rs` to
//! embed: it writes `$OUT_DIR/presets.rs`, a `FILES` list of `include_str!` of each file in file-name order. A new preset file
//! needs no code change. Cargo reruns this when anything under `data/presets` changes.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let dir = manifest.join("../../data/presets");
    println!("cargo:rerun-if-changed={}", dir.display());
    let listing = std::fs::read_dir(&dir).map(|entries| entries.filter_map(Result::ok).map(|e| e.path()).collect::<Vec<_>>());
    let mut files = match listing {
        Ok(files) => files,
        Err(e) => {
            eprintln!("error: {}: {e} (the data/ submodule is not checked out: run `git submodule update --init`)", dir.display());
            std::process::exit(1);
        }
    };
    files.retain(|p| p.extension().is_some_and(|e| e == "json"));
    files.sort();
    let mut out = String::from("/// Every built-in preset file's text, in file-name order.\nconst FILES: &[&str] = &[\n");
    for file in files {
        let path = file.canonicalize().unwrap_or(file);
        out += &format!("    include_str!({:?}),\n", path.display().to_string());
    }
    out += "];\n";
    let target = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("presets.rs");
    std::fs::write(&target, out).unwrap_or_else(|e| panic!("{}: {e}", target.display()));
}
