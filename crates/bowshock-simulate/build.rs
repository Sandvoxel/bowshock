//! Lists the launch-site files, every `.toml` under `data/sites` in the `bowshock-data` submodule (`<country>/<region>.toml`),
//! for `src/simulate/sites.rs` to embed: it writes `$OUT_DIR/sites.rs`, a `FILES` list of `(path, include_str!)` in path order.
//! A new site file needs no code change. Cargo reruns this when anything under `data/sites` changes.

use std::path::{Path, PathBuf};

/// Every `.toml` file under `dir`, recursively.
fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "toml") {
            out.push(path);
        }
    }
    Ok(())
}

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let dir = manifest.join("../../data/sites");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files = Vec::new();
    if let Err(e) = collect(&dir, &mut files) {
        eprintln!("error: {}: {e} (the data/ submodule is not checked out: run `git submodule update --init`)", dir.display());
        std::process::exit(1);
    }
    files.sort();
    let mut out = String::from("/// Every site file as `(path under data/sites, text)`, in path order.\nconst FILES: &[(&str, &str)] = &[\n");
    for file in files {
        let relative = file.strip_prefix(&dir).unwrap_or(&file).to_string_lossy().replace('\\', "/");
        let path = file.canonicalize().unwrap_or(file);
        out += &format!("    ({relative:?}, include_str!({:?})),\n", path.display().to_string());
    }
    out += "];\n";
    let target = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("sites.rs");
    std::fs::write(&target, out).unwrap_or_else(|e| panic!("{}: {e}", target.display()));
}
