use std::io::{Cursor, Read};

use zip::ZipArchive;

use super::{EmbeddedCurve, OrkError};

/// The design XML of an `.ork` and the `thrustcurves/*.rse` entries stored beside it (ZIP only; others have none).
pub(super) fn unpack(bytes: &[u8], notes: &mut Vec<String>) -> Result<(String, Vec<EmbeddedCurve>), OrkError> {
    let mut curves = Vec::new();
    let raw = if bytes.starts_with(b"PK") {
        let mut zip = ZipArchive::new(Cursor::new(bytes)).map_err(archive)?;
        let names: Vec<String> = zip.file_names().filter_map(Result::ok).map(std::borrow::Cow::into_owned).collect();
        curves = embedded_curves(&mut zip, &names, notes);
        extract_design(&mut zip, &names)?
    } else if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(bytes).read_to_end(&mut out).map_err(archive)?;
        out
    } else {
        bytes.to_vec()
    };
    let xml = String::from_utf8(raw).map_err(|e| OrkError::Xml(format!("not UTF-8: {e}")))?;
    Ok((xml, curves))
}

fn archive(e: impl ToString) -> OrkError {
    OrkError::Archive(e.to_string())
}

type Zip<'a> = ZipArchive<Cursor<&'a [u8]>>;

/// Extracts the design entry of a ZIP: `rocket.ork`, else the first `*.ork` or `*.xml`.
fn extract_design(zip: &mut Zip, names: &[String]) -> Result<Vec<u8>, OrkError> {
    let pick = names
        .iter()
        .find(|n| *n == "rocket.ork")
        .or_else(|| names.iter().find(|n| n.ends_with(".ork")))
        .or_else(|| names.iter().find(|n| n.ends_with(".xml")))
        .ok_or_else(|| OrkError::Archive("no rocket.ork in the archive".to_string()))?;
    read_entry(zip, pick)
}

/// The user-defined thrust curves of a design, the `thrustcurves/<digest>.rse` entries, with a note for each that cannot be
/// read (a damaged entry costs only its motor).
fn embedded_curves(zip: &mut Zip, names: &[String], notes: &mut Vec<String>) -> Vec<EmbeddedCurve> {
    let mut curves: Vec<EmbeddedCurve> = Vec::new();
    for name in names {
        let Some(file) = name.strip_prefix("thrustcurves/") else { continue };
        let Some(digest) = file.len().checked_sub(4).filter(|&n| file.is_char_boundary(n) && file[n..].eq_ignore_ascii_case(".rse")).map(|n| &file[..n]) else {
            continue;
        };
        if digest.is_empty() || digest.contains('/') || curves.iter().any(|c| c.digest == digest) {
            continue;
        }
        match read_entry(zip, name).and_then(|raw| String::from_utf8(raw).map_err(|e| OrkError::Archive(format!("not UTF-8: {e}")))) {
            Ok(rse) => curves.push(EmbeddedCurve { digest: digest.to_string(), rse }),
            Err(e) => notes.push(format!("thrust curve {name} in the file could not be read: {e}")),
        }
    }
    curves
}

/// The contents of one ZIP entry.
fn read_entry(zip: &mut Zip, name: &str) -> Result<Vec<u8>, OrkError> {
    let mut out = Vec::new();
    zip.by_name(name).map_err(archive)?.read_to_end(&mut out).map_err(archive)?;
    Ok(out)
}
