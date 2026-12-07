//! The bundled catalogue as editable text, and how it is packed into the [`MotorFile`] the library embeds.
//!
//! A catalogue directory (`data/motors` in the `bowshock-data` submodule) holds one motor per RASP file with a sidecar:
//!
//! ```text
//! SOURCE.toml                 source, attribution, snapshot (the MotorFile header)
//! <maker>/<designation>.eng   RASP text: designation, diameter and length in mm, delays, masses in kg, maker, thrust curve
//! <maker>/<designation>.toml  the rest: the id (`tc:<motorId>`), ThrustCurve.org's listing, `approximated`, `[[offers]]`
//! ```
//!
//! File names are the manufacturer and the designation with anything but letters, digits and `-.+` replaced by `_`; motors
//! whose names collide (even by case) all take their ThrustCurve motorId as a suffix. Numbers are written at `f32` precision,
//! the precision the packed catalogue keeps, in the shortest text that reads back to the same `f32`, so packing a written
//! catalogue gives the catalogue that was written.
//!
//! `build.rs` and the `pack_motors` command call [`pack_file`]; `tc_catalog` calls [`write_dir`]; the parts crate's
//! `split_catalog` rewrites sidecars with [`write_sidecar`]. A malformed file is reported with its path and the parser's
//! line and reason ([`RawError`]).

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::motor::{Motor, Offer, ThrustCurveInfo, THRUSTCURVE_ID_PREFIX};
use crate::rasp::parse_eng;
use crate::store::MotorFile;

/// The catalogue's header file, in the catalogue directory.
pub const SOURCE_FILE: &str = "SOURCE.toml";
/// Extension of a motor's RASP file.
const ENG: &str = "eng";
/// Extension of a motor's sidecar.
const SIDECAR: &str = "toml";

/// A file of a catalogue directory that cannot be read or written, and why.
#[derive(Debug)]
pub struct RawError {
    /// The file or directory.
    pub path: PathBuf,
    /// What is wrong, including the line for a syntax error.
    pub reason: String,
}

impl RawError {
    fn new(path: &Path, reason: impl fmt::Display) -> Self {
        RawError { path: path.to_path_buf(), reason: reason.to_string() }
    }
}

impl fmt::Display for RawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.reason)
    }
}

impl std::error::Error for RawError {}

/// `SOURCE.toml`: the [`MotorFile`] header.
#[derive(Serialize, Deserialize)]
struct Source {
    source: String,
    attribution: String,
    snapshot: String,
}

/// A motor's `.toml` sidecar as it is written: what the RASP header cannot carry. Its keys are the [`SidecarHead`]'s, then
/// [`ThrustCurveInfo`]'s, then the offers as tables.
#[derive(Serialize)]
struct Sidecar<'a> {
    id: &'a str,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    approximated: bool,
    #[serde(flatten)]
    info: ThrustCurveInfo,
    #[serde(skip_serializing_if = "<[Offer]>::is_empty")]
    offers: &'a [Offer],
}

/// The keys of a sidecar that are not [`ThrustCurveInfo`]'s, as they are read. (The two are read apart, not as one
/// flattened struct, so that a wrong value is reported at its line.)
#[derive(Deserialize)]
struct SidecarHead {
    id: String,
    /// The curve was hand-entered from manufacturer totals (the RASP file says so in a comment too, for other readers).
    #[serde(default)]
    approximated: bool,
    #[serde(default)]
    offers: Vec<Offer>,
}

/// A motor with the `.eng` file it was read from (its sidecar sits beside it).
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The RASP file.
    pub path: PathBuf,
    /// The motor: the file's curve and header, the sidecar's listing and offers.
    pub motor: Motor,
}

fn read_text(path: &Path) -> Result<String, RawError> {
    std::fs::read_to_string(path).map_err(|e| RawError::new(path, e))
}

fn write_text(path: &Path, text: &str) -> Result<(), RawError> {
    if std::fs::read_to_string(path).is_ok_and(|old| old == text) {
        return Ok(());
    }
    std::fs::write(path, text).map_err(|e| RawError::new(path, e))
}

/// The visible entries of `dir`, sorted by path.
fn children(dir: &Path) -> Result<Vec<PathBuf>, RawError> {
    let mut paths: Vec<PathBuf> =
        std::fs::read_dir(dir).map_err(|e| RawError::new(dir, e))?.map(|e| e.map(|e| e.path()).map_err(|e| RawError::new(dir, e))).collect::<Result<_, _>>()?;
    paths.retain(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')));
    paths.sort();
    Ok(paths)
}

fn extension(path: &Path) -> Option<&str> {
    path.extension().and_then(|e| e.to_str())
}

/// Reads one motor: the `.eng` file at `eng` and its sidecar.
fn read_motor(eng: &Path) -> Result<Motor, RawError> {
    let mut parsed = parse_eng(&read_text(eng)?).map_err(|e| RawError::new(eng, e))?;
    if parsed.len() != 1 {
        return Err(RawError::new(eng, format!("holds {} motors; a catalogue file holds one", parsed.len())));
    }
    let mut motor = parsed.remove(0);
    let path = eng.with_extension(SIDECAR);
    let text = read_text(&path)?;
    let head: SidecarHead = toml::from_str(&text).map_err(|e| RawError::new(&path, e))?;
    let info: ThrustCurveInfo = toml::from_str(&text).map_err(|e| RawError::new(&path, e))?;
    let motor_id = head.id.strip_prefix(THRUSTCURVE_ID_PREFIX).filter(|id| !id.is_empty());
    let motor_id = motor_id.ok_or_else(|| RawError::new(&path, format!("id `{}` is not `tc:` and a ThrustCurve.org motorId", head.id)))?;
    motor.thrustcurve = Some(ThrustCurveInfo { motor_id: motor_id.to_string(), ..info });
    motor.id = head.id;
    motor.approximated = head.approximated;
    motor.offers = head.offers;
    Ok(motor)
}

/// Every motor of the catalogue directory `dir` with its file, in path order.
pub fn read_dir(dir: &Path) -> Result<Vec<Entry>, RawError> {
    let mut entries = Vec::new();
    for maker in children(dir)?.into_iter().filter(|p| p.is_dir()) {
        for file in children(&maker)? {
            match extension(&file) {
                Some(ENG) => entries.push(Entry { motor: read_motor(&file)?, path: file }),
                Some(SIDECAR) if !file.with_extension(ENG).is_file() => return Err(RawError::new(&file, "a sidecar without its .eng file")),
                _ => {}
            }
        }
    }
    let mut ids = HashSet::new();
    for e in &entries {
        if !ids.insert(&e.motor.id) {
            return Err(RawError::new(&e.path, format!("the id {} is used by another motor too", e.motor.id)));
        }
    }
    Ok(entries)
}

/// The order of the packed catalogue: manufacturer, total impulse, designation, then id.
pub fn sort_catalogue(motors: &mut [Motor]) {
    motors.sort_by(|a, b| {
        a.manufacturer
            .cmp(&b.manufacturer)
            .then_with(|| a.total_impulse().total_cmp(&b.total_impulse()))
            .then_with(|| a.designation.cmp(&b.designation))
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// Reads the catalogue directory `dir` as a [`MotorFile`], motors in [`sort_catalogue`] order.
pub fn pack(dir: &Path) -> Result<MotorFile, RawError> {
    let path = dir.join(SOURCE_FILE);
    let source: Source = toml::from_str(&read_text(&path)?).map_err(|e| RawError::new(&path, e))?;
    let mut motors: Vec<Motor> = read_dir(dir)?.into_iter().map(|e| e.motor).collect();
    sort_catalogue(&mut motors);
    Ok(MotorFile { source: source.source, attribution: source.attribution, snapshot: source.snapshot, motors })
}

/// Packs the catalogue directory `dir` into the binary file `out` (see [`MotorFile`]). Returns the motor count.
pub fn pack_file(dir: &Path, out: &Path) -> Result<usize, RawError> {
    let file = pack(dir)?;
    file.write(out).map_err(|e| RawError::new(out, e))?;
    Ok(file.motors.len())
}

/// The shortest text of `v` as an `f32` that reads back as the same `f32`.
fn f32_text(v: f64) -> String {
    (v as f32).to_string()
}

/// `v` as an `f32`, written as a shortest decimal and read back as an `f64`: what a sidecar holds for a number.
fn tidy(v: f64) -> f64 {
    f32_text(v).parse().unwrap_or(v)
}

/// A length in millimetres: the fewest decimals that [`parse_eng`] turns back into `metres` as an `f32` (`152.4` for the `f32`
/// nearest 0.1524 m).
fn mm_text(metres: f64) -> String {
    let mm = metres * 1000.0;
    let reads_back = |text: &str| text.parse::<f64>().is_ok_and(|mm| (mm / 1000.0) as f32 == metres as f32);
    (0..=12).map(|decimals| format!("{mm:.decimals$}")).find(|text| reads_back(text)).unwrap_or_else(|| mm.to_string())
}

/// The motor as a RASP file: the comments, the header and the curve.
fn eng_text(m: &Motor) -> String {
    let mut out = String::new();
    for comment in &m.comments {
        out += &format!("; {comment}\n");
    }
    if m.approximated && !m.comments.iter().any(|c| c.to_ascii_uppercase().contains("APPROXIMATED")) {
        out += "; APPROXIMATED\n";
    }
    let delays = if m.delays.is_empty() { "P".to_string() } else { m.delays.iter().map(|&d| f32_text(d)).collect::<Vec<_>>().join("-") };
    out += &format!(
        "{} {} {} {} {} {} {}\n",
        m.designation,
        mm_text(m.diameter),
        mm_text(m.length),
        delays,
        f32_text(m.propellant_mass),
        f32_text(m.total_mass),
        m.manufacturer
    );
    for &(t, f) in &m.points {
        out += &format!("{} {}\n", f32_text(t), f32_text(f));
    }
    out
}

/// Writes the sidecar of the motor whose RASP file is `eng`.
pub fn write_sidecar(eng: &Path, motor: &Motor) -> Result<(), RawError> {
    let path = eng.with_extension(SIDECAR);
    let info = motor.thrustcurve.clone().ok_or_else(|| RawError::new(&path, format!("motor {} has no ThrustCurve.org listing", motor.id)))?;
    let info = ThrustCurveInfo {
        listed_impulse: tidy(info.listed_impulse),
        listed_average_thrust: tidy(info.listed_average_thrust),
        listed_burn_time: tidy(info.listed_burn_time),
        ..info
    };
    let sidecar = Sidecar { id: &motor.id, approximated: motor.approximated, info, offers: &motor.offers };
    write_text(&path, &toml::to_string(&sidecar).map_err(|e| RawError::new(&path, e))?)
}

/// Writes the RASP file `eng` and the sidecar beside it.
pub fn write_motor(eng: &Path, motor: &Motor) -> Result<(), RawError> {
    if motor.designation.split_whitespace().count() != 1 {
        return Err(RawError::new(eng, format!("designation `{}` is not one word, which a RASP header needs", motor.designation)));
    }
    write_text(eng, &eng_text(motor))?;
    write_sidecar(eng, motor)
}

/// A name for a file or directory: `name` with anything but ASCII letters, digits and `-.+` replaced by `_`, and no leading dot.
fn file_name(name: &str) -> String {
    let safe: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '+') { c } else { '_' }).collect();
    let safe = safe.trim_start_matches('.');
    if safe.is_empty() {
        "_".to_string()
    } else {
        safe.to_string()
    }
}

/// Writes `file` as the catalogue directory `dir`: `SOURCE.toml` and a RASP file and sidecar per motor. Files of motors that
/// are no longer in `file` are removed, and files that would not change are left alone, so a refresh is a normal diff.
pub fn write_dir(dir: &Path, file: &MotorFile) -> Result<(), RawError> {
    let stem = |m: &Motor| (file_name(&m.manufacturer), file_name(&m.designation));
    let mut groups: BTreeMap<(String, String), usize> = BTreeMap::new();
    for m in &file.motors {
        let (maker, designation) = stem(m);
        *groups.entry((maker.to_lowercase(), designation.to_lowercase())).or_default() += 1;
    }
    let mut written = HashSet::new();
    for m in &file.motors {
        let (maker, mut name) = stem(m);
        if groups[&(maker.to_lowercase(), name.to_lowercase())] > 1 {
            name = format!("{name}-{}", file_name(m.thrustcurve_id().unwrap_or(&m.id)));
        }
        let folder = dir.join(&maker);
        std::fs::create_dir_all(&folder).map_err(|e| RawError::new(&folder, e))?;
        let eng = folder.join(format!("{name}.{ENG}"));
        write_motor(&eng, m)?;
        written.extend([eng.with_extension(SIDECAR), eng]);
    }
    for maker in children(dir)?.into_iter().filter(|p| p.is_dir()) {
        for path in children(&maker)? {
            if matches!(extension(&path), Some(ENG | SIDECAR)) && !written.contains(&path) {
                std::fs::remove_file(&path).map_err(|e| RawError::new(&path, e))?;
            }
        }
        if children(&maker)?.is_empty() {
            std::fs::remove_dir(&maker).map_err(|e| RawError::new(&maker, e))?;
        }
    }
    let path = dir.join(SOURCE_FILE);
    let source = Source { source: file.source.clone(), attribution: file.attribution.clone(), snapshot: file.snapshot.clone() };
    write_text(&path, &toml::to_string(&source).map_err(|e| RawError::new(&path, e))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn motor(designation: &str, maker: &str, id: &str, thrust: f64) -> Motor {
        let mut m = parse_eng(&format!("{designation} 29 194.5 4-7-10 0.09408 0.2016 {maker}\n0.024 102.4\n0.5 {thrust}\n1.293 0\n")).unwrap().remove(0);
        m.id = format!("tc:{id}");
        m.thrustcurve = Some(ThrustCurveInfo {
            motor_id: id.into(),
            simfile_id: "sim".into(),
            manufacturer_name: format!("{maker} Inc."),
            common_name: "H128".into(),
            motor_type: "SU".into(),
            cert_org: "Tripoli".into(),
            availability: "regular".into(),
            data_source: "cert".into(),
            propellant: "Blue".into(),
            listed_impulse: 172.9,
            listed_average_thrust: 133.7,
            listed_burn_time: 1.29,
            updated_on: "2026-01-02".into(),
            ..Default::default()
        });
        m
    }

    fn file(motors: Vec<Motor>) -> MotorFile {
        MotorFile { source: "ThrustCurve.org".into(), attribution: "credit".into(), snapshot: "2026-11-15".into(), motors }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bowshock-raw-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// `file` as a catalogue packs back: numbers at `f32`, offers kept, comments gone.
    fn packed(file: &MotorFile) -> MotorFile {
        MotorFile::from_bytes(&file.to_bytes()).unwrap()
    }

    #[test]
    fn a_written_catalogue_packs_to_the_same_motors() {
        let dir = temp("roundtrip");
        let mut a = motor("H128W", "AeroTech", "aaa", 180.0);
        a.offers = vec![Offer {
            vendor: "wildman".into(),
            url: "https://example.com/a".into(),
            price_usd: Some(54.99),
            pack_qty: 2,
            available: Some(true),
            fetched: "t".into(),
        }];
        let mut b = motor("B6-0", "Estes", "bbb", 5.5);
        b.delays.clear();
        b.approximated = true;
        let c = motor("163H133-14A", "Cesaroni", "ccc", 150.25);
        let written = file(vec![a, b, c]);
        write_dir(&dir, &written).unwrap();
        assert_eq!(packed(&pack(&dir).unwrap()).motors.len(), 3);
        let mut expected = packed(&written);
        sort_catalogue(&mut expected.motors);
        assert_eq!(packed(&pack(&dir).unwrap()), expected);
        let eng = std::fs::read_to_string(dir.join("Estes/B6-0.eng")).unwrap();
        assert_eq!(eng, "; APPROXIMATED\nB6-0 29 194.5 P 0.09408 0.2016 Estes\n0.024 102.4\n0.5 5.5\n1.293 0\n");
        let sidecar = std::fs::read_to_string(dir.join("AeroTech/H128W.toml")).unwrap();
        assert!(
            sidecar.starts_with("id = \"tc:aaa\"\n") && sidecar.contains("listed_impulse = 172.9\n") && sidecar.contains("[[offers]]\nvendor = \"wildman\""),
            "{sidecar}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lengths_read_back_to_the_same_f32() {
        for metres in [0.029_f32, 0.0183, 0.0985, 0.1, 0.194, 0.00013, 1.5, 0.0762, 0.1524, 0.3264, 1.2065] {
            let text = format!("X1 {} {} 3 0.01 0.02 M\n0 1\n", mm_text(f64::from(metres)), mm_text(f64::from(metres)));
            let m = parse_eng(&text).unwrap().remove(0);
            assert_eq!((m.diameter as f32, m.length as f32), (metres, metres), "{text}");
        }
        assert_eq!(mm_text(0.029_f32.into()), "29");
        assert_eq!(mm_text(0.1524_f32.into()), "152.4");
        assert_eq!(mm_text(0.3264_f32.into()), "326.4");
    }

    #[test]
    fn colliding_names_take_their_ids_and_stale_files_go() {
        let dir = temp("names");
        let one = motor("F27R/L", "AeroTech", "id1", 10.0);
        let two = motor("f27r_l", "AeroTech", "id2", 20.0);
        let gone = motor("A1", "Gone", "id3", 1.0);
        write_dir(&dir, &file(vec![one.clone(), two.clone(), gone])).unwrap();
        assert!(dir.join("Gone/A1.eng").is_file());
        write_dir(&dir, &file(vec![one, two])).unwrap();
        let names: Vec<String> = read_dir(&dir).unwrap().iter().map(|e| e.path.strip_prefix(&dir).unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["AeroTech/F27R_L-id1.eng", "AeroTech/f27r_l-id2.eng"]);
        assert!(!dir.join("Gone").exists(), "a maker with no motors left goes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_malformed_file_names_its_path_and_line() {
        let dir = temp("bad");
        write_dir(&dir, &file(vec![motor("H128W", "AeroTech", "aaa", 180.0)])).unwrap();
        let eng = dir.join("AeroTech/H128W.eng");
        std::fs::write(&eng, "H128W 29 194 4 0.09 0.2 AeroTech\n0.5 180\n0.1 5\n").unwrap();
        let e = pack(&dir).unwrap_err().to_string();
        assert!(e.contains("H128W.eng") && e.contains("line 3"), "{e}");
        write_motor(&eng, &motor("H128W", "AeroTech", "aaa", 180.0)).unwrap();
        std::fs::write(eng.with_extension("toml"), "id = \"tc:aaa\"\nsimfile_id = 4\n").unwrap();
        let e = pack(&dir).unwrap_err().to_string();
        assert!(e.contains("H128W.toml") && e.contains("line 2"), "{e}");
        let mut wrong = motor("H128W", "AeroTech", "aaa", 180.0);
        wrong.id = "eng:aaa".into();
        write_motor(&eng, &wrong).unwrap();
        assert!(pack(&dir).unwrap_err().to_string().contains("not `tc:`"));
        std::fs::remove_file(&eng).unwrap();
        assert!(pack(&dir).unwrap_err().to_string().contains("sidecar without its .eng"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_packed_order_is_maker_then_impulse() {
        let mut motors = vec![motor("Z9", "Estes", "a", 50.0), motor("A1", "Estes", "b", 5.0), motor("B2", "AeroTech", "c", 500.0)];
        sort_catalogue(&mut motors);
        let names: Vec<&str> = motors.iter().map(|m| m.designation.as_str()).collect();
        assert_eq!(names, ["B2", "A1", "Z9"]);
    }
}
