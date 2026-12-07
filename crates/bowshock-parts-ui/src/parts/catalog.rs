//! Which parts catalog the screen uses: the one built into the binary, or a newer snapshot kept on disk (pulled from the user's
//! parts server or loaded from a file). Nothing here touches the UI; the work runs on a worker thread.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use bowshock_parts::update::{self, is_newer};
use bowshock_parts::{store, Catalog};

/// How long the parts server may take to answer.
pub const SERVER_TIMEOUT: Duration = Duration::from_secs(10);

/// Where the catalog in use comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogSource {
    /// The snapshot compiled into the app.
    Bundled,
    /// A newer snapshot from the cache file.
    Cached,
}

/// The catalog in use.
#[derive(Clone, Debug)]
pub struct Active {
    /// Where it comes from.
    pub source: CatalogSource,
    /// The cached snapshot (`None` while the built-in one is in use).
    cached: Option<Arc<Catalog>>,
    /// The cache file exists but could not be read (the built-in one is used; the file is left alone).
    pub unreadable: bool,
}

impl Active {
    /// The built-in catalog.
    pub fn bundled() -> Active {
        Active { source: CatalogSource::Bundled, cached: None, unreadable: false }
    }

    /// A snapshot newer than the built-in one.
    pub fn cached(catalog: impl Into<Arc<Catalog>>) -> Active {
        Active { source: CatalogSource::Cached, cached: Some(catalog.into()), unreadable: false }
    }

    /// The catalog rows come from.
    pub fn catalog(&self) -> &Catalog {
        self.cached.as_deref().unwrap_or_else(|| Catalog::bundled())
    }

    /// The header line: `Prices as of 2026-04-12 · built-in`.
    pub fn header(&self) -> String {
        let generated = &self.catalog().generated;
        let date = generated.get(..10).unwrap_or(generated);
        let how = match self.source {
            CatalogSource::Bundled => "built-in",
            CatalogSource::Cached => "updated",
        };
        format!("Prices as of {date} \u{b7} {how}")
    }
}

/// The catalog to use given the cache file at `cache`: the cached snapshot when it exists, decodes and is later than the built-in
/// one, else the built-in one. A cache that fails to decode is ignored (and flagged), never deleted.
pub fn active_catalog(cache: &Path) -> Active {
    if !cache.exists() {
        return Active::bundled();
    }
    match store::read(cache) {
        Ok(c) if is_newer(&c.generated, &Catalog::bundled().generated) => Active::cached(c),
        Ok(_) => Active::bundled(),
        Err(_) => Active { unreadable: true, ..Active::bundled() },
    }
}

/// Loads a `.bin` or `.json` catalog from `path`, keeps it as the cache (when there is a cache path) and returns what
/// [`active_catalog`] makes of it, and whether the file was not later than the built-in catalog.
pub fn load_file(path: &Path, cache: Option<&Path>) -> Result<(Active, bool), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let is_json = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("json"));
    let catalog = if is_json { Catalog::from_json(&bytes) } else { store::from_bytes(&bytes) }.map_err(|e| e.to_string())?;
    let older = !is_newer(&catalog.generated, &Catalog::bundled().generated);
    match cache {
        Some(cache) => {
            store::write_atomic(cache, &store::to_bytes(&catalog)).map_err(|e| e.to_string())?;
            Ok((active_catalog(cache), older))
        }
        None if older => Ok((Active::bundled(), true)),
        None => Ok((Active::cached(catalog), false)),
    }
}

/// Asks the parts server at `base` for a snapshot later than `current` (a `generated` stamp); downloads it and keeps it as the
/// cache. `None` when the server has nothing newer.
pub fn fetch(base: &str, cache: Option<&Path>, current: &str) -> Result<Option<Catalog>, String> {
    let manifest = update::check(base, SERVER_TIMEOUT).map_err(|e| e.to_string())?;
    if !is_newer(&manifest.generated, current) {
        return Ok(None);
    }
    let catalog = update::download(base, &manifest, SERVER_TIMEOUT).map_err(|e| e.to_string())?;
    if let Some(cache) = cache {
        store::write_atomic(cache, &store::to_bytes(&catalog)).map_err(|e| e.to_string())?;
    }
    Ok(Some(catalog))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("bowshock-parts-ui-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir.join("catalog.bin")
    }

    fn snapshot(generated: &str) -> Catalog {
        Catalog { generated: generated.to_string(), parts: Vec::new() }
    }

    #[test]
    fn a_missing_cache_uses_the_built_in_catalog() {
        let active = active_catalog(&temp("missing"));
        assert_eq!(active.source, CatalogSource::Bundled);
        assert!(!active.unreadable);
        assert!(active.header().ends_with("built-in"));
    }

    #[test]
    fn an_older_cache_loses_to_the_built_in_catalog() {
        let path = temp("older");
        store::write(&path, &snapshot("2000-01-01T00:00:00Z")).expect("write");
        let active = active_catalog(&path);
        assert_eq!(active.source, CatalogSource::Bundled);
        assert!(!active.unreadable);
    }

    #[test]
    fn a_newer_cache_is_used() {
        let path = temp("newer");
        store::write(&path, &snapshot("9999-01-01T00:00:00Z")).expect("write");
        let active = active_catalog(&path);
        assert_eq!(active.source, CatalogSource::Cached);
        assert_eq!(active.catalog().generated, "9999-01-01T00:00:00Z");
        assert_eq!(active.header(), "Prices as of 9999-01-01 \u{b7} updated");
    }

    #[test]
    fn a_corrupt_cache_is_flagged_and_left_alone() {
        let path = temp("corrupt");
        std::fs::write(&path, b"not a catalog").expect("write");
        let active = active_catalog(&path);
        assert_eq!(active.source, CatalogSource::Bundled);
        assert!(active.unreadable);
        assert_eq!(std::fs::read(&path).expect("still there"), b"not a catalog");
    }

    #[test]
    fn loading_an_older_file_keeps_the_built_in_catalog_and_says_so() {
        let cache = temp("load-older-cache");
        let file = temp("load-older-file").with_file_name("old.json");
        std::fs::write(&file, serde_json::to_vec(&snapshot("2000-01-01T00:00:00Z")).expect("json")).expect("write");
        let (active, older) = load_file(&file, Some(&cache)).expect("loads");
        assert!(older);
        assert_eq!(active.source, CatalogSource::Bundled);
    }

    #[test]
    fn loading_a_newer_json_converts_it_into_the_cache() {
        let cache = temp("load-newer-cache");
        let file = temp("load-newer-file").with_file_name("new.json");
        std::fs::write(&file, serde_json::to_vec(&snapshot("9999-01-01T00:00:00Z")).expect("json")).expect("write");
        let (active, older) = load_file(&file, Some(&cache)).expect("loads");
        assert!(!older);
        assert_eq!(active.source, CatalogSource::Cached);
        assert_eq!(store::read(&cache).expect("cache written").generated, "9999-01-01T00:00:00Z");
    }
}
