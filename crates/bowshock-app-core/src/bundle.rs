//! Diagnostic ZIP bundle builder for bug reports (Deflate + CRC32, zero extra dependencies).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use serde_json::json;

use crate::ctx::Ctx;
use crate::diagnostics;
use crate::glitchtip::AppContext;

/// Inputs packed into a diagnostic `.zip` bundle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BundleInput {
    pub state_json: String,
    pub logs_txt: String,
    pub crash_log: Option<String>,
    pub rocket_bowshock: Option<Vec<u8>>,
    pub rocket_json: Option<String>,
    pub history_bowhist: Option<Vec<u8>>,
    pub undo_summary_txt: Option<String>,
}

/// Builds redacted `state.json` from `ctx` (AppContext, active config, balance, warnings, settings).
pub fn state_json(ctx: &Ctx, app_context: Option<&AppContext>) -> String {
    let app = app_context.cloned().unwrap_or_else(|| AppContext::from_ctx(ctx));
    let rocket = ctx.doc.rocket();
    let cfg = rocket.active_configuration();
    let balance = ctx.physics.balance().map(|b| {
        let fin = |v: f64| v.is_finite().then_some(v);
        json!({
            "mass_kg": fin(b.mass),
            "motor_mass_kg": fin(b.motor_mass),
            "length_m": fin(b.length),
            "ref_diameter_m": fin(b.reference_diameter),
            "cg_m": fin(b.cg),
            "cp_m": fin(b.cp),
            "margin_cal": fin(b.margin_cal),
            "cn_alpha": fin(b.cn_alpha),
        })
    });
    let warnings: Vec<_> =
        ctx.physics.issues().map(|w| json!({ "level": format!("{:?}", w.level), "message": diagnostics::redact_paths(&w.message) })).collect();
    let val = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "git_sha": diagnostics::GIT_SHA,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "app_context": app,
        "active_config": {
            "name": cfg.display_name(),
            "motors": cfg.motors.len(),
        },
        "balance": balance,
        "warnings": warnings,
        "settings": {
            "units": ctx.units.label(),
            "dark": ctx.dark,
            "satellite_imagery": ctx.satellite_imagery,
            "terrain": ctx.terrain,
            "experimental_cfd": ctx.experimental_cfd,
            "click_to_place": ctx.click_to_place,
            "check_updates": ctx.check_updates,
        },
    });
    let raw = serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".to_string());
    diagnostics::redact_paths(&raw)
}

/// Serializes `rocket` as redacted pretty-printed JSON for `rocket.json` in a `.zip` bundle.
pub fn rocket_json(rocket: &bowshock_model::Rocket) -> Option<String> {
    serde_json::to_string_pretty(rocket).ok().map(|raw| diagnostics::redact_paths(&raw))
}

/// Formats undo/redo step labels into a numbered text summary for `undo-steps.txt`.
pub fn format_undo_summary(steps: &[String]) -> String {
    if steps.is_empty() {
        return "(no undo/redo steps)\n".to_string();
    }
    let mut out = String::new();
    for (i, step) in steps.iter().enumerate() {
        let _ = std::fmt::Write::write_fmt(&mut out, format_args!("{}. {}\n", i + 1, diagnostics::redact_paths(step)));
    }
    out
}

/// Packs `input` into a standard Deflate ZIP archive.
pub fn build_zip(input: &BundleInput) -> Result<Vec<u8>, String> {
    let state = diagnostics::redact_paths(&input.state_json);
    let logs = diagnostics::redact_paths(&input.logs_txt);
    let crash = input.crash_log.as_deref().map(diagnostics::redact_paths);
    let rocket_json = input.rocket_json.as_deref().map(diagnostics::redact_paths);
    let undo_txt = input.undo_summary_txt.as_deref().map(diagnostics::redact_paths);

    let mut entries: Vec<(&str, &[u8])> = Vec::with_capacity(7);
    entries.push(("state.json", state.as_bytes()));
    entries.push(("logs.txt", logs.as_bytes()));
    if let Some(c) = &crash {
        entries.push(("crash.log", c.as_bytes()));
    }
    if let Some(rocket) = &input.rocket_bowshock {
        entries.push(("rocket.bowshock", rocket.as_slice()));
    }
    if let Some(rj) = &rocket_json {
        entries.push(("rocket.json", rj.as_bytes()));
    }
    if let Some(hist) = &input.history_bowhist {
        entries.push(("history.bowhist", hist.as_slice()));
    }
    if let Some(txt) = &undo_txt {
        entries.push(("undo-steps.txt", txt.as_bytes()));
    }
    write_zip(&entries)
}

/// Writes `bowshock-bundle-<epoch_secs>.zip` into `dir` and returns the written path.
pub fn save_zip(dir: &Path, input: &BundleInput) -> Result<PathBuf, String> {
    let bytes = build_zip(input)?;
    fs::create_dir_all(dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let path = unique_zip_path(dir, &format!("bowshock-bundle-{ts}"));
    fs::write(&path, &bytes).map_err(|e| format!("could not write {}: {e}", path.display()))?;
    Ok(path)
}

fn unique_zip_path(dir: &Path, stem: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.zip"));
    if !first.exists() {
        return first;
    }
    for i in 1u32..1000 {
        let candidate = dir.join(format!("{stem}-{i}.zip"));
        if !candidate.exists() {
            return candidate;
        }
    }
    first
}

/// Standard Deflate ZIP writer (local headers + central directory + EOCD).
fn write_zip(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, String> {
    let count = u16::try_from(entries.len()).map_err(|_| "too many ZIP entries".to_string())?;
    let mut out = Vec::new();
    let mut central = Vec::new();
    for &(name, data) in entries {
        let name_len = u16::try_from(name.len()).map_err(|_| "ZIP entry name too long".to_string())?;
        let raw_len = u32::try_from(data.len()).map_err(|_| "ZIP entry exceeds 4 GiB".to_string())?;
        let mut crc = Crc::new();
        crc.update(data);
        let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
        enc.write_all(data).map_err(|e| e.to_string())?;
        let packed = enc.finish().map_err(|e| e.to_string())?;
        let packed_len = u32::try_from(packed.len()).map_err(|_| "compressed ZIP entry exceeds 4 GiB".to_string())?;
        let offset = u32::try_from(out.len()).map_err(|_| "ZIP archive exceeds 4 GiB".to_string())?;

        // Version 2.0, flags 0 (ASCII names), Deflate (8), DOS time 00:00 1980-01-01.
        let common = |buf: &mut Vec<u8>| {
            buf.extend_from_slice(&20u16.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&8u16.to_le_bytes());
            buf.extend_from_slice(&0u16.to_le_bytes());
            buf.extend_from_slice(&0x21u16.to_le_bytes());
            buf.extend_from_slice(&crc.sum().to_le_bytes());
            buf.extend_from_slice(&packed_len.to_le_bytes());
            buf.extend_from_slice(&raw_len.to_le_bytes());
            buf.extend_from_slice(&name_len.to_le_bytes());
        };

        out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
        common(&mut out);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&packed);

        central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
        central.extend_from_slice(&20u16.to_le_bytes());
        common(&mut central);
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }

    let cd_offset = u32::try_from(out.len()).map_err(|_| "ZIP central directory offset exceeds 4 GiB".to_string())?;
    let cd_size = u32::try_from(central.len()).map_err(|_| "ZIP central directory exceeds 4 GiB".to_string())?;
    out.extend_from_slice(&central);
    out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::io::Read;

    use bowshock_model::{NoseShape, PartKind, Rocket};
    use flate2::read::DeflateDecoder;

    use super::*;
    use crate::document::Document;
    use crate::history;

    fn read_u16(b: &[u8], o: usize) -> u16 {
        u16::from_le_bytes([b[o], b[o + 1]])
    }

    fn read_u32(b: &[u8], o: usize) -> u32 {
        u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
    }

    /// Parses and inflates all entries via the EOCD + central directory, verifying CRCs and sizes.
    fn unzip_all(zip: &[u8]) -> BTreeMap<String, Vec<u8>> {
        assert!(zip.starts_with(&[0x50, 0x4b, 0x03, 0x04]), "missing local header magic");
        let eocd = zip.len() - 22;
        assert_eq!(&zip[eocd..eocd + 4], &[0x50, 0x4b, 0x05, 0x06], "missing EOCD magic");
        let count = read_u16(zip, eocd + 10) as usize;
        let cd_size = read_u32(zip, eocd + 12) as usize;
        let cd_off = read_u32(zip, eocd + 16) as usize;
        assert_eq!(cd_off + cd_size, eocd);

        let mut out = BTreeMap::new();
        let mut pos = cd_off;
        for _ in 0..count {
            assert_eq!(&zip[pos..pos + 4], &[0x50, 0x4b, 0x01, 0x02], "missing central dir magic");
            let method = read_u16(zip, pos + 10);
            assert_eq!(method, 8, "expected deflate method");
            let expected_crc = read_u32(zip, pos + 16);
            let comp_size = read_u32(zip, pos + 20) as usize;
            let raw_size = read_u32(zip, pos + 24) as usize;
            let name_len = read_u16(zip, pos + 28) as usize;
            let extra_len = read_u16(zip, pos + 30) as usize;
            let comment_len = read_u16(zip, pos + 32) as usize;
            let local_off = read_u32(zip, pos + 42) as usize;
            let name = String::from_utf8(zip[pos + 46..pos + 46 + name_len].to_vec()).unwrap();
            pos += 46 + name_len + extra_len + comment_len;

            assert_eq!(&zip[local_off..local_off + 4], &[0x50, 0x4b, 0x03, 0x04]);
            let l_name_len = read_u16(zip, local_off + 26) as usize;
            let l_extra_len = read_u16(zip, local_off + 28) as usize;
            let data_start = local_off + 30 + l_name_len + l_extra_len;
            let packed = &zip[data_start..data_start + comp_size];

            let mut inflated = Vec::new();
            DeflateDecoder::new(packed).read_to_end(&mut inflated).unwrap();
            assert_eq!(inflated.len(), raw_size);
            let mut crc = Crc::new();
            crc.update(&inflated);
            assert_eq!(crc.sum(), expected_crc);
            out.insert(name, inflated);
        }
        assert_eq!(pos, eocd);
        out
    }

    #[test]
    fn build_and_save_zip_round_trip_all_bundle_entries() {
        let mut doc = Document::default();
        doc.edit("Add nose", |r| {
            r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        });
        doc.edit("Add tube", |r| {
            r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        });
        let rocket_bytes = doc.rocket().to_bytes();
        let rocket_json = serde_json::to_string_pretty(doc.rocket()).unwrap();
        let hist = doc.history();
        let hist_bytes = history::encode_history(history::fnv1a(&rocket_bytes), &hist).unwrap();
        let undo_summary = format_undo_summary(&history::step_summaries(&hist));

        let input = BundleInput {
            state_json: r#"{"mode":"Build"}"#.to_string(),
            logs_txt: "INFO start\nWARN low margin".to_string(),
            crash_log: Some("panic at src/main.rs:10".to_string()),
            rocket_bowshock: Some(rocket_bytes.clone()),
            rocket_json: Some(rocket_json.clone()),
            history_bowhist: Some(hist_bytes.clone()),
            undo_summary_txt: Some(undo_summary.clone()),
        };

        let dir = std::env::temp_dir().join(format!("bowshock-bundle-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = save_zip(&dir, &input).unwrap();
        let file_name = path.file_name().unwrap().to_str().unwrap();
        assert!(file_name.starts_with("bowshock-bundle-") && file_name.ends_with(".zip"));

        let saved = fs::read(&path).unwrap();
        let entries = unzip_all(&saved);
        assert_eq!(entries.len(), 7);
        assert_eq!(entries["state.json"], br#"{"mode":"Build"}"#);
        assert_eq!(entries["logs.txt"], b"INFO start\nWARN low margin");
        assert_eq!(entries["crash.log"], b"panic at src/main.rs:10");
        assert_eq!(entries["rocket.bowshock"], rocket_bytes);
        assert_eq!(Rocket::from_bytes(&entries["rocket.bowshock"]).unwrap(), *doc.rocket());
        assert_eq!(String::from_utf8(entries["rocket.json"].clone()).unwrap(), rocket_json);
        assert_eq!(entries["history.bowhist"], hist_bytes);
        assert_eq!(history::decode_step_summaries(&entries["history.bowhist"]).unwrap(), vec!["undo: Add nose", "undo: Add tube"]);
        assert_eq!(String::from_utf8(entries["undo-steps.txt"].clone()).unwrap(), undo_summary);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_zip_omits_optional_entries_when_none_and_redacts_home() {
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
        let logs = if home.is_empty() { "plain log".to_string() } else { format!("opened {home}/secret.bowshock") };
        let input = BundleInput { state_json: "{}".to_string(), logs_txt: logs, ..BundleInput::default() };
        let entries = unzip_all(&build_zip(&input).unwrap());
        assert_eq!(entries.keys().cloned().collect::<Vec<_>>(), vec!["logs.txt", "state.json"]);
        if !home.is_empty() {
            let log_str = String::from_utf8(entries["logs.txt"].clone()).unwrap();
            assert!(!log_str.contains(&home) && log_str.contains("~/secret.bowshock"));
        }
    }
}
