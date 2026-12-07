//! Pulls newer catalog snapshots from a user-run server (feature `server`).
//!
//! The server serves two static files: `GET <base>/manifest.json` returns `{"generated": "<ISO-8601 UTC>", "file":
//! "parts.bin", "parts": <count>}` and `GET <base>/<file>` returns the `BSPARTS` binary.

use crate::catalog::{Catalog, CatalogError};
use crate::store;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::time::Duration;

/// The most a download reads.
const MAX_BODY: u64 = 256 << 20;

/// What `manifest.json` says about the published snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// When the snapshot was generated, ISO-8601 UTC.
    pub generated: String,
    /// The binary's file name, relative to the base URL.
    pub file: String,
    /// How many parts it holds.
    pub parts: usize,
}

/// Why an update failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateError {
    /// The server was unreachable or answered with an error status.
    Http(String),
    /// `manifest.json` did not parse.
    Manifest(String),
    /// The downloaded file is not a readable catalog.
    Catalog(CatalogError),
    /// The downloaded catalog is not the snapshot the manifest announced.
    Mismatch,
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpdateError::Http(e) => write!(f, "server request failed: {e}"),
            UpdateError::Manifest(e) => write!(f, "invalid manifest: {e}"),
            UpdateError::Catalog(e) => write!(f, "{e}"),
            UpdateError::Mismatch => f.write_str("the downloaded catalog does not match the manifest"),
        }
    }
}

impl std::error::Error for UpdateError {}

/// Whether snapshot `candidate` is later than `current` (ISO-8601 UTC strings sort lexically).
pub fn is_newer(candidate: &str, current: &str) -> bool {
    candidate > current
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(timeout.min(Duration::from_secs(5))))
        .timeout_global(Some(timeout))
        .user_agent(concat!("Bowshock/", env!("CARGO_PKG_VERSION"), " (rocket design app; https://github.com/Sandvoxel/bowshock)"))
        .build()
        .into()
}

fn get(base: &str, name: &str, timeout: Duration) -> Result<Vec<u8>, UpdateError> {
    let url = format!("{}/{}", base.trim_end_matches('/'), name.trim_start_matches('/'));
    let mut response = agent(timeout).get(&url).call().map_err(|e| UpdateError::Http(e.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(UpdateError::Http(format!("{url}: {status}")));
    }
    response.body_mut().with_config().limit(MAX_BODY).read_to_vec().map_err(|e| UpdateError::Http(e.to_string()))
}

/// Fetches `<base>/manifest.json`.
pub fn check(base: &str, timeout: Duration) -> Result<Manifest, UpdateError> {
    serde_json::from_slice(&get(base, "manifest.json", timeout)?).map_err(|e| UpdateError::Manifest(e.to_string()))
}

/// Downloads and decodes the snapshot `manifest` announces; refuses one whose `generated` differs from the manifest's.
pub fn download(base: &str, manifest: &Manifest, timeout: Duration) -> Result<Catalog, UpdateError> {
    let catalog = store::from_bytes(&get(base, &manifest.file, timeout)?).map_err(UpdateError::Catalog)?;
    if catalog.generated != manifest.generated {
        return Err(UpdateError::Mismatch);
    }
    Ok(catalog)
}
