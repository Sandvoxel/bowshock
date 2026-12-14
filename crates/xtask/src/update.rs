//! Ed25519 key generation and signed `latest.json` update manifest builder for releases.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use base64::Engine as _;
use ed25519_dalek::{Signer, SigningKey};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::{take, version_arg, REPO};

#[derive(Serialize)]
struct UpdateAsset {
    name: String,
    url: String,
    sha256: String,
}

#[derive(Serialize)]
struct UpdateManifest {
    version: String,
    url: String,
    macos_universal: Option<UpdateAsset>,
    windows_x64: Option<UpdateAsset>,
    linux_x64: Option<UpdateAsset>,
}

/// Prints a fresh Ed25519 signing keypair in standard base64.
pub fn keygen() -> Result<(), String> {
    let mut secret = [0u8; 32];
    getrandom::fill(&mut secret).map_err(|e| format!("could not generate random key: {e}"))?;
    let signing = SigningKey::from_bytes(&secret);
    let priv_b64 = base64::engine::general_purpose::STANDARD.encode(signing.to_bytes());
    let pub_b64 = base64::engine::general_purpose::STANDARD.encode(signing.verifying_key().to_bytes());
    println!("UPDATE_SIGNING_KEY (GitHub Actions secret):\n{priv_b64}\n");
    println!("BOWSHOCK_UPDATE_PUBKEY (GitHub Actions variable):\n{pub_b64}");
    Ok(())
}

/// Scans `dist-dir` for release archives, writes `latest.json`, and signs it into `latest.json.sig` if the key env var is non-empty.
pub fn manifest(mut args: Vec<String>) -> Result<(), String> {
    let key_env = take(&mut args, "--key-env").unwrap_or_else(|| "UPDATE_SIGNING_KEY".to_string());
    if args.len() != 2 {
        return Err("usage: cargo xtask update-manifest <version> <dist-dir> [--key-env UPDATE_SIGNING_KEY]".into());
    }
    let version = version_arg(args.first(), "update-manifest")?;
    let dist_dir = Path::new(&args[1]);
    let key_b64 = std::env::var(&key_env).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let signed = write_manifest(&version, dist_dir, key_b64.as_deref())?;
    if signed {
        println!("wrote {}/latest.json and {}/latest.json.sig", dist_dir.display(), dist_dir.display());
    } else {
        println!("wrote {}/latest.json (unsigned: {key_env} not set)", dist_dir.display());
    }
    Ok(())
}

fn write_manifest(version: &str, dist_dir: &Path, key_b64: Option<&str>) -> Result<bool, String> {
    let mut entries: Vec<_> = fs::read_dir(dist_dir)
        .map_err(|e| format!("could not read {}: {e}", dist_dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    entries.sort();

    let mut macos_universal = None;
    let mut windows_x64 = None;
    let mut linux_x64 = None;

    for path in entries {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        let slot = if name.ends_with(".app.tar.gz") {
            &mut macos_universal
        } else if name.ends_with("-setup.exe") {
            &mut windows_x64
        } else if name.ends_with("-linux.tar.gz") {
            &mut linux_x64
        } else {
            continue;
        };
        let sha256 = sha256_file(&path)?;
        *slot = Some(UpdateAsset { name: name.to_string(), url: format!("{REPO}/releases/download/v{version}/{name}"), sha256 });
    }

    let manifest = UpdateManifest { version: version.to_string(), url: format!("{REPO}/releases/tag/v{version}"), macos_universal, windows_x64, linux_x64 };
    let json = format!("{}\n", serde_json::to_string_pretty(&manifest).map_err(|e| format!("json error: {e}"))?);
    let manifest_path = dist_dir.join("latest.json");
    fs::write(&manifest_path, json.as_bytes()).map_err(|e| format!("could not write {}: {e}", manifest_path.display()))?;

    let Some(key_b64) = key_b64 else {
        return Ok(false);
    };
    let key_raw = base64::engine::general_purpose::STANDARD.decode(key_b64).map_err(|e| format!("invalid base64 signing key: {e}"))?;
    let key_arr: [u8; 32] = key_raw.try_into().map_err(|_| "signing key must decode to 32 bytes".to_string())?;
    let signing = SigningKey::from_bytes(&key_arr);
    let sig = signing.sign(json.as_bytes());
    let sig_b64 = format!("{}\n", base64::engine::general_purpose::STANDARD.encode(sig.to_bytes()));
    let sig_path = dist_dir.join("latest.json.sig");
    fs::write(&sig_path, sig_b64.as_bytes()).map_err(|e| format!("could not write {}: {e}", sig_path.display()))?;
    Ok(true)
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("could not open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("could not read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signature, VerifyingKey};

    use super::*;

    #[test]
    fn manifest_scans_assets_and_signs_when_key_given() {
        let dir = std::env::temp_dir().join(format!("bowshock-xtask-manifest-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("Bowshock_0.2.0_universal.app.tar.gz"), b"mac").unwrap();
        fs::write(dir.join("Bowshock_0.2.0_x64-setup.exe"), b"win").unwrap();
        fs::write(dir.join("bowshock_0.2.0_x86_64-linux.tar.gz"), b"lin").unwrap();

        let signing = SigningKey::from_bytes(&[3u8; 32]);
        let key_b64 = base64::engine::general_purpose::STANDARD.encode(signing.to_bytes());
        assert!(write_manifest("0.2.0", &dir, Some(&key_b64)).unwrap());

        let json_bytes = fs::read(dir.join("latest.json")).unwrap();
        let sig_text = fs::read_to_string(dir.join("latest.json.sig")).unwrap();
        let sig_raw: [u8; 64] = base64::engine::general_purpose::STANDARD.decode(sig_text.trim()).unwrap().try_into().unwrap();
        let vk: VerifyingKey = signing.verifying_key();
        vk.verify_strict(&json_bytes, &Signature::from_bytes(&sig_raw)).unwrap();

        let parsed: serde_json::Value = serde_json::from_slice(&json_bytes).unwrap();
        assert_eq!(parsed["version"], "0.2.0");
        assert!(parsed["macos_universal"]["sha256"].as_str().unwrap().len() == 64);
        assert!(parsed["windows_x64"]["name"] == "Bowshock_0.2.0_x64-setup.exe");
        assert!(parsed["linux_x64"]["name"] == "bowshock_0.2.0_x86_64-linux.tar.gz");

        let _ = fs::remove_dir_all(&dir);
    }
}
