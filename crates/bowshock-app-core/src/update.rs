//! The build's version, the check for a newer release (the latest published GitHub release, compared by [`newer`]), optional
//! Ed25519-signed manifest verification + SHA-256 asset download, and the bug-report link.

mod install;

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub use install::launch_installer;

/// This build's version (the workspace version of `Cargo.toml`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Base64-encoded 32-byte Ed25519 public key used to verify `latest.json.sig` when compiled in.
pub const UPDATE_PUBLIC_KEY_B64: Option<&str> = option_env!("BOWSHOCK_UPDATE_PUBKEY");
pub const STAGE: &str = "pre-alpha";
/// The repository's releases page, where the installers are.
pub const RELEASES_URL: &str = "https://github.com/Sandvoxel/bowshock/releases";
/// GitHub's API for the latest published release of the repository.
pub const LATEST_API: &str = "https://api.github.com/repos/Sandvoxel/bowshock/releases/latest";
/// Where a bug is reported.
pub const ISSUES_URL: &str = "https://github.com/Sandvoxel/bowshock/issues/new";
/// The motor data's source, credited in Preferences > About.
pub const THRUSTCURVE_URL: &str = "https://www.thrustcurve.org";
/// The longest the metadata check may take: short, so an offline machine finds out at once.
const TIMEOUT: Duration = Duration::from_secs(8);
/// Generous timeout for downloading a full installer binary.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

/// A downloadable, SHA-256-pinned installer asset for one platform.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateAsset {
    pub name: String,
    pub url: String,
    pub sha256: String,
}

/// The signed `latest.json` release manifest attached to GitHub releases.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    pub url: String,
    pub macos_universal: Option<UpdateAsset>,
    pub windows_x64: Option<UpdateAsset>,
    pub linux_x64: Option<UpdateAsset>,
}

impl UpdateManifest {
    /// Returns the asset matching the running OS and architecture, if present.
    pub fn current_os_asset(&self) -> Option<&UpdateAsset> {
        #[cfg(target_os = "macos")]
        {
            self.macos_universal.as_ref()
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
        {
            self.windows_x64.as_ref()
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            self.linux_x64.as_ref()
        }
        #[cfg(not(any(target_os = "macos", all(target_os = "windows", target_arch = "x86_64"), all(target_os = "linux", target_arch = "x86_64"),)))]
        {
            None
        }
    }
}

/// What the last check or install step found.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum UpdateStatus {
    /// Not checked in this session.
    #[default]
    NotChecked,
    /// A check is running.
    Checking,
    /// This build is the latest release (or no release is published yet).
    UpToDate,
    /// A newer release: its version (without the `v`), its page, and an optional verified installer asset.
    Available { version: String, url: String, asset: Option<UpdateAsset> },
    /// Downloading and verifying the installer asset.
    Downloading { version: String },
    /// Launching the installer or replacing the app bundle.
    Installing { version: String },
    /// The check or install failed: why, in the user's words.
    Failed(String),
}

/// A published release.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// The version of its tag, without the `v`.
    pub version: String,
    /// Its page.
    pub url: String,
    /// Verified installer asset for this OS when a signed `latest.json` is present.
    pub asset: Option<UpdateAsset>,
}
/// The latest published release at `api` (GitHub's `releases/latest`); `Ok(None)` when none is published yet. Blocking: run it on a worker.
pub fn latest(api: &str) -> Result<Option<Release>, String> {
    let started = std::time::Instant::now();
    let result = latest_inner(api);
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(Some(r)) => log::info!(target: "bowshock::net", "GET {api}: ok, latest release {}, {ms} ms", r.version),
        Ok(None) => log::info!(target: "bowshock::net", "GET {api}: ok, no release published, {ms} ms"),
        Err(e) => log::warn!(target: "bowshock::net", "GET {api}: failed after {ms} ms: {e}"),
    }
    result
}

fn latest_inner(api: &str) -> Result<Option<Release>, String> {
    let agent = http_agent(TIMEOUT);
    let unreachable = |e: &dyn std::fmt::Display| format!("Could not reach GitHub: {e}");
    let mut response = agent.get(api).header("Accept", "application/vnd.github+json").call().map_err(|e| unreachable(&e))?;
    let status = response.status().as_u16();
    if status == 404 {
        return Ok(None);
    }
    if status != 200 {
        return Err(format!("GitHub answered {status}"));
    }
    let body = response.body_mut().read_to_string().map_err(|e| unreachable(&e))?;
    let (mut release, manifest_urls) = parse_release(&body)?;
    if let (Some(pubkey), Some((manifest_url, sig_url))) = (configured_pubkey(), manifest_urls) {
        match fetch_verified_asset(&agent, &manifest_url, &sig_url, &release.version, pubkey) {
            Ok(asset) => release.asset = asset,
            Err(e) => log::warn!(target: "bowshock::net", "ignoring update manifest for {}: {e}", release.version),
        }
    }
    Ok(Some(release))
}

fn http_agent(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(timeout))
        .user_agent(concat!("Bowshock/", env!("CARGO_PKG_VERSION"), " (update check)"))
        .build()
        .into()
}

fn configured_pubkey() -> Option<&'static str> {
    UPDATE_PUBLIC_KEY_B64.map(str::trim).filter(|s| !s.is_empty())
}

fn fetch_bytes(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
    let mut resp = agent.get(url).call().map_err(|e| format!("Could not download {url}: {e}"))?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(format!("Server answered {status} for {url}"));
    }
    resp.body_mut().read_to_vec().map_err(|e| format!("Could not read {url}: {e}"))
}

fn fetch_verified_asset(
    agent: &ureq::Agent,
    manifest_url: &str,
    sig_url: &str,
    expected_version: &str,
    pubkey_b64: &str,
) -> Result<Option<UpdateAsset>, String> {
    let manifest_bytes = fetch_bytes(agent, manifest_url)?;
    let sig_bytes = fetch_bytes(agent, sig_url)?;
    let manifest = verify_and_parse_manifest(&manifest_bytes, &sig_bytes, pubkey_b64)?;
    if manifest.version.trim_start_matches('v') != expected_version {
        return Err(format!("Manifest version {} does not match release {}", manifest.version, expected_version));
    }
    Ok(manifest.current_os_asset().cloned())
}

/// Verifies an Ed25519 signature (`sig_bytes`: base64 or raw 64 bytes) over `manifest_bytes` against `pubkey_b64`.
pub fn verify_manifest_signature(manifest_bytes: &[u8], sig_bytes: &[u8], pubkey_b64: &str) -> Result<(), String> {
    let key_raw = base64::engine::general_purpose::STANDARD.decode(pubkey_b64.trim()).map_err(|e| format!("Invalid update public key: {e}"))?;
    let key_arr: [u8; 32] = key_raw.try_into().map_err(|_| "Update public key must be 32 bytes".to_string())?;
    let key = VerifyingKey::from_bytes(&key_arr).map_err(|e| format!("Invalid Ed25519 public key: {e}"))?;

    let sig_raw: Vec<u8> = if sig_bytes.len() == 64 {
        sig_bytes.to_vec()
    } else {
        let text = std::str::from_utf8(sig_bytes).map_err(|_| "Update signature is not valid UTF-8".to_string())?;
        base64::engine::general_purpose::STANDARD.decode(text.trim()).map_err(|e| format!("Invalid update signature encoding: {e}"))?
    };
    let sig_arr: [u8; 64] = sig_raw.try_into().map_err(|_| "Update signature must be 64 bytes".to_string())?;
    let sig = Signature::from_bytes(&sig_arr);
    key.verify_strict(manifest_bytes, &sig).map_err(|_| "Update manifest signature verification failed".to_string())
}

/// Verifies `manifest_bytes` with `sig_bytes` and `pubkey_b64`, then parses it as [`UpdateManifest`].
pub fn verify_and_parse_manifest(manifest_bytes: &[u8], sig_bytes: &[u8], pubkey_b64: &str) -> Result<UpdateManifest, String> {
    verify_manifest_signature(manifest_bytes, sig_bytes, pubkey_b64)?;
    serde_json::from_slice(manifest_bytes).map_err(|e| format!("Unreadable update manifest: {e}"))
}

/// Downloads `asset` into a temporary file, verifying its SHA-256 digest while streaming; deletes the file on mismatch.
pub fn download_and_verify(asset: &UpdateAsset) -> Result<PathBuf, String> {
    let file_name =
        Path::new(&asset.name).file_name().and_then(|n| n.to_str()).filter(|n| !n.is_empty()).ok_or_else(|| "Invalid update asset filename".to_string())?;
    let dir = std::env::temp_dir().join(format!("bowshock-update-{}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create temp directory: {e}"))?;
    let dest = dir.join(file_name);

    let agent = http_agent(DOWNLOAD_TIMEOUT);
    let mut resp = agent.get(&asset.url).call().map_err(|e| format!("Could not download update: {e}"))?;
    let status = resp.status().as_u16();
    if status != 200 {
        return Err(format!("Download server answered {status}"));
    }
    let mut reader = resp.body_mut().as_reader();
    stream_and_verify(&mut reader, &dest, &asset.sha256)?;
    Ok(dest)
}

/// Streams `reader` into `dest` and checks its SHA-256 hex digest; removes `dest` on error or mismatch.
pub fn stream_and_verify<R: Read>(mut reader: R, dest: &Path, expected_sha256: &str) -> Result<(), String> {
    let mut file = File::create(dest).map_err(|e| format!("Could not create {}: {e}", dest.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let res: Result<(), String> = (|| {
        loop {
            let n = reader.read(&mut buf).map_err(|e| format!("Download read failed: {e}"))?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n]).map_err(|e| format!("Could not write update file: {e}"))?;
            hasher.update(&buf[..n]);
        }
        file.flush().map_err(|e| format!("Could not flush update file: {e}"))?;
        let actual = hex_lower(&hasher.finalize());
        let expected = expected_sha256.trim().to_ascii_lowercase();
        if actual != expected {
            return Err(format!("SHA-256 mismatch: expected {expected}, got {actual}"));
        }
        Ok(())
    })();
    drop(file);
    if res.is_err() {
        let _ = fs::remove_file(dest);
    }
    res
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

/// The release and optional `(latest.json, latest.json.sig)` asset URLs in a `releases/latest` answer.
fn parse_release(body: &str) -> Result<(Release, Option<(String, String)>), String> {
    let json: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("Unreadable answer from GitHub: {e}"))?;
    let tag = json.get("tag_name").and_then(|v| v.as_str()).ok_or("GitHub's answer has no tag")?;
    let url = json.get("html_url").and_then(|v| v.as_str()).unwrap_or(RELEASES_URL);
    let mut manifest_url = None;
    let mut sig_url = None;
    if let Some(assets) = json.get("assets").and_then(|v| v.as_array()) {
        for item in assets {
            let name = item.get("name").and_then(|v| v.as_str());
            let dl = item.get("browser_download_url").and_then(|v| v.as_str());
            match (name, dl) {
                (Some("latest.json"), Some(u)) => manifest_url = Some(u.to_string()),
                (Some("latest.json.sig"), Some(u)) => sig_url = Some(u.to_string()),
                _ => {}
            }
        }
    }
    let release = Release { version: tag.trim_start_matches('v').to_string(), url: url.to_string(), asset: None };
    Ok((release, manifest_url.zip(sig_url)))
}

/// What the check's outcome means for this build.
pub fn status(outcome: Result<Option<Release>, String>) -> UpdateStatus {
    match outcome {
        Ok(Some(r)) if newer(VERSION, &r.version) => UpdateStatus::Available { version: r.version, url: r.url, asset: r.asset },
        Ok(_) => UpdateStatus::UpToDate,
        Err(why) => UpdateStatus::Failed(why),
    }
}

/// Whether `candidate` is later than `current`: `major.minor.patch` as numbers, a release after a pre-release of the same numbers (`0.2.0` after
/// `0.2.0-beta.1`), pre-releases by text. A version that is not `x.y.z` is never newer.
pub fn newer(current: &str, candidate: &str) -> bool {
    fn split(v: &str) -> Option<([u64; 3], Option<&str>)> {
        let v = v.trim().trim_start_matches('v');
        let (numbers, pre) = match v.split_once('-') {
            Some((n, p)) => (n, Some(p)),
            None => (v, None),
        };
        let mut parts = numbers.split('.').map(|p| p.parse::<u64>().ok());
        let triple = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some((triple, pre))
    }
    let (Some((a, a_pre)), Some((b, b_pre))) = (split(current), split(candidate)) else { return false };
    match b.cmp(&a) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (a_pre, b_pre) {
            (Some(_), None) => true,
            (Some(x), Some(y)) => y > x,
            _ => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer, SigningKey};

    use super::*;

    #[test]
    fn versions_compare_as_numbers_and_releases_follow_their_pre_releases() {
        assert!(newer("0.1.0", "0.2.0"));
        assert!(newer("0.9.0", "0.10.0"), "numbers, not text");
        assert!(newer("0.1.0", "v0.1.1"));
        assert!(newer("0.2.0-beta.1", "0.2.0"));
        assert!(newer("0.2.0-alpha.1", "0.2.0-beta.1"));
        assert!(!newer("0.2.0", "0.2.0"));
        assert!(!newer("0.2.0", "0.2.0-rc.1"), "a pre-release of this version is older");
        assert!(!newer("0.2.0", "0.1.9"));
        assert!(!newer("0.1.0", "nightly"), "an unreadable tag is never offered");
    }

    #[test]
    fn a_github_answer_becomes_a_release_and_a_status() {
        let (r, urls) = parse_release(
            r#"{"tag_name":"v9.0.0","html_url":"https://github.com/Sandvoxel/bowshock/releases/tag/v9.0.0","assets":[{"name":"latest.json","browser_download_url":"https://example.invalid/latest.json"},{"name":"latest.json.sig","browser_download_url":"https://example.invalid/latest.json.sig"}]}"#,
        )
        .unwrap();
        assert_eq!(r.version, "9.0.0");
        assert!(urls.is_some());
        assert!(matches!(status(Ok(Some(r))), UpdateStatus::Available { ref version, .. } if version == "9.0.0"));
        assert_eq!(status(Ok(None)), UpdateStatus::UpToDate, "no release published yet is nothing to update to");
        assert!(parse_release("{}").is_err());
    }

    #[test]
    fn ed25519_manifest_signature_verification() {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let other = SigningKey::from_bytes(&[9u8; 32]);
        let pub_b64 = base64::engine::general_purpose::STANDARD.encode(signing.verifying_key().to_bytes());
        let wrong_pub_b64 = base64::engine::general_purpose::STANDARD.encode(other.verifying_key().to_bytes());

        let manifest = UpdateManifest {
            version: "0.2.0".into(),
            url: "https://github.com/Sandvoxel/bowshock/releases/tag/v0.2.0".into(),
            macos_universal: Some(UpdateAsset {
                name: "Bowshock_0.2.0_universal.app.tar.gz".into(),
                url: "https://example.invalid/macos.app.tar.gz".into(),
                sha256: "00".repeat(32),
            }),
            windows_x64: None,
            linux_x64: None,
        };
        let bytes = serde_json::to_vec(&manifest).unwrap();
        let sig = signing.sign(&bytes);
        let sig_b64 = format!("{}\n", base64::engine::general_purpose::STANDARD.encode(sig.to_bytes()));

        // Valid base64 and raw signatures both verify and parse.
        let parsed = verify_and_parse_manifest(&bytes, sig_b64.as_bytes(), &pub_b64).unwrap();
        assert_eq!(parsed, manifest);
        verify_manifest_signature(&bytes, &sig.to_bytes(), &pub_b64).unwrap();

        // Tampered manifest fails.
        let mut tampered = bytes.clone();
        tampered[0] ^= 0x01;
        assert!(verify_manifest_signature(&tampered, sig_b64.as_bytes(), &pub_b64).is_err());

        // Wrong public key fails.
        assert!(verify_manifest_signature(&bytes, sig_b64.as_bytes(), &wrong_pub_b64).is_err());
    }

    #[test]
    fn sha256_stream_verification_accepts_match_and_deletes_on_mismatch() {
        let payload = b"bowshock update payload bytes";
        let expected = hex_lower(&Sha256::digest(payload));
        let dir = std::env::temp_dir().join(format!("bowshock-sha-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        let ok_path = dir.join("ok.bin");
        stream_and_verify(&payload[..], &ok_path, &expected).unwrap();
        assert_eq!(fs::read(&ok_path).unwrap(), payload);
        let _ = fs::remove_file(&ok_path);

        let bad_path = dir.join("bad.bin");
        let err = stream_and_verify(&payload[..], &bad_path, &"ff".repeat(32)).unwrap_err();
        assert!(err.contains("SHA-256 mismatch"), "{err}");
        assert!(!bad_path.exists(), "temp file must be deleted on mismatch");
        let _ = fs::remove_dir(&dir);
    }
}
