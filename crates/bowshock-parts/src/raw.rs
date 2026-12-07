//! The bundled catalog as editable text, and how it is packed into the [`store`] container the library embeds.
//!
//! A catalog directory (`data/parts` in the `bowshock-data` submodule) holds
//!
//! ```text
//! SOURCE.toml        generated = "<ISO-8601 UTC>": when the snapshot was built (`Catalog::generated`)
//! <vendor>.jsonl     the vendor's rows, one JSON object per line (the row schema of `catalog.json`), sorted by id
//! ```
//!
//! `build.rs` and the `pack_parts` command call [`pack_file`]; `split_catalog` calls [`write_dir`] with the rows the pipeline's
//! `catalog.json` yields (see [`split`](crate::split)). A malformed line is reported with its file and line
//! ([`CatalogError::Source`]).

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::{Catalog, CatalogError, CatalogPart};
use crate::store;

/// The catalog's header file, in the catalog directory.
pub const SOURCE_FILE: &str = "SOURCE.toml";
/// Extension of a vendor's rows.
const ROWS: &str = "jsonl";

/// `SOURCE.toml`.
#[derive(Serialize, Deserialize)]
struct Source {
    generated: String,
}

fn fail(path: &Path, reason: impl std::fmt::Display) -> CatalogError {
    CatalogError::Source(format!("{}: {reason}", path.display()))
}

fn read_text(path: &Path) -> Result<String, CatalogError> {
    std::fs::read_to_string(path).map_err(|e| fail(path, e))
}

/// The vendor files of `dir`, sorted by name.
fn vendor_files(dir: &Path) -> Result<Vec<PathBuf>, CatalogError> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| fail(dir, e))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == ROWS))
        .collect();
    files.sort();
    Ok(files)
}

/// Reads the catalog directory `dir`: every row of every vendor file, in file then line order. A row must name the vendor of
/// its file, and ids must be unique.
pub fn read_dir(dir: &Path) -> Result<Catalog, CatalogError> {
    let path = dir.join(SOURCE_FILE);
    let source: Source = toml::from_str(&read_text(&path)?).map_err(|e| fail(&path, e))?;
    let mut parts = Vec::new();
    let mut ids = HashSet::new();
    for file in vendor_files(dir)? {
        let vendor = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        for (index, line) in read_text(&file)?.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
            let at = |reason: String| fail(&file, format!("line {}: {reason}", index + 1));
            let part: CatalogPart = serde_json::from_str(line).map_err(|e| at(e.to_string()))?;
            if part.vendor != vendor {
                return Err(at(format!("row {} is of vendor `{}`, not `{vendor}`", part.id, part.vendor)));
            }
            if !ids.insert(part.id.clone()) {
                return Err(at(format!("the id {} is used twice", part.id)));
            }
            parts.push(part);
        }
    }
    Ok(Catalog { generated: source.generated, parts })
}

/// Packs the catalog directory `dir` into the binary file `out` (see [`store`]). Returns the row count.
pub fn pack_file(dir: &Path, out: &Path) -> Result<usize, CatalogError> {
    let catalog = read_dir(dir)?;
    store::write(out, &catalog).map_err(|e| fail(out, e))?;
    Ok(catalog.parts.len())
}

fn write_text(path: &Path, text: &str) -> Result<(), CatalogError> {
    if std::fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    std::fs::write(path, text).map_err(|e| fail(path, e))
}

/// Writes `catalog` as the catalog directory `dir`: `SOURCE.toml` and a file per vendor with its rows sorted by id. Files of
/// vendors that have no rows left are removed, and files that would not change are left alone, so a refresh is a normal diff.
pub fn write_dir(dir: &Path, catalog: &Catalog) -> Result<(), CatalogError> {
    std::fs::create_dir_all(dir).map_err(|e| fail(dir, e))?;
    let mut vendors: BTreeMap<&str, Vec<&CatalogPart>> = BTreeMap::new();
    for part in &catalog.parts {
        if part.vendor.is_empty() || !part.vendor.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
            return Err(CatalogError::Source(format!("row {}: vendor `{}` is not a file name (lower case letters, digits, `_`)", part.id, part.vendor)));
        }
        vendors.entry(&part.vendor).or_default().push(part);
    }
    let mut written = HashSet::new();
    for (vendor, mut rows) in vendors {
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        let mut text = String::new();
        for row in rows {
            text += &serde_json::to_string(row).map_err(|e| fail(dir, e))?;
            text.push('\n');
        }
        let path = dir.join(format!("{vendor}.{ROWS}"));
        write_text(&path, &text)?;
        written.insert(path);
    }
    for stale in vendor_files(dir)?.into_iter().filter(|p| !written.contains(p)) {
        std::fs::remove_file(&stale).map_err(|e| fail(&stale, e))?;
    }
    let path = dir.join(SOURCE_FILE);
    write_text(&path, &toml::to_string(&Source { generated: catalog.generated.clone() }).map_err(|e| fail(&path, e))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bowshock-parts-raw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn mini() -> Catalog {
        Catalog::from_json(include_bytes!("../tests/fixtures/mini_catalog.json")).unwrap()
    }

    #[test]
    fn a_written_catalog_reads_back_with_its_rows_sorted_by_vendor_and_id() {
        let dir = temp("roundtrip");
        let catalog = mini();
        write_dir(&dir, &catalog).unwrap();
        let back = read_dir(&dir).unwrap();
        assert_eq!(back.generated, catalog.generated);
        let key = |p: &CatalogPart| (p.vendor.clone(), p.id.clone());
        let mut expected = catalog.parts.clone();
        expected.sort_by_key(key);
        assert_eq!(back.parts, expected);
        let out = dir.join("packed.bin");
        assert_eq!(pack_file(&dir, &out).unwrap(), catalog.parts.len());
        assert_eq!(store::read(&out).unwrap(), back);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_vendor_with_no_rows_left_loses_its_file() {
        let dir = temp("stale");
        let mut catalog = mini();
        write_dir(&dir, &catalog).unwrap();
        let gone = catalog.parts[0].vendor.clone();
        catalog.parts.retain(|p| p.vendor != gone);
        write_dir(&dir, &catalog).unwrap();
        assert!(!dir.join(format!("{gone}.jsonl")).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bad_line_names_its_file_and_line() {
        let dir = temp("bad");
        write_dir(&dir, &mini()).unwrap();
        let file = vendor_files(&dir).unwrap().remove(0);
        let mut text = read_text(&file).unwrap();
        text.push_str("{\"id\": 1}\n");
        std::fs::write(&file, &text).unwrap();
        let e = read_dir(&dir).unwrap_err().to_string();
        let line = text.lines().count();
        assert!(e.contains(file.file_name().unwrap().to_str().unwrap()) && e.contains(&format!("line {line}")), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_row_in_the_wrong_vendor_file_is_refused() {
        let dir = temp("misplaced");
        write_dir(&dir, &mini()).unwrap();
        let files = vendor_files(&dir).unwrap();
        let first = read_text(&files[0]).unwrap();
        let other = first.lines().next().unwrap().to_string();
        let mut second = read_text(&files[1]).unwrap();
        second.push_str(&other);
        second.push('\n');
        std::fs::write(&files[1], &second).unwrap();
        let e = read_dir(&dir).unwrap_err().to_string();
        assert!(e.contains("is of vendor"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
