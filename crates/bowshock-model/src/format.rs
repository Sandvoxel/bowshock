//! The `.bowshock` file: a [`Rocket`] in a small binary container. A standalone assembly (`.bowasm`, [`crate::AssemblyDef`]) uses
//! the same container with its own magic.
//!
//! # Layout
//!
//! All numbers little-endian.
//!
//! | bytes  | content |
//! |--------|---------|
//! | 0..8   | the magic `BOWSHOCK` (an assembly: `BOWSHASM`) |
//! | 8..10  | major version (`u16`) of the writer's format ([`FORMAT`]) |
//! | 10..12 | minor version (`u16`) |
//! | 12..16 | the version a reader needs at least to read this file: major, minor (`u16`, `u16`, [`Rocket::requires`]) |
//! | 16..20 | length of the metadata (`u32`) |
//! | 20..24 | length of the thumbnail (`u32`, 0 = none) |
//! | 24..   | the metadata ([`Meta`]) as CBOR, uncompressed; then the thumbnail PNG; then the body: CBOR deflated |
//!
//! The metadata and the thumbnail sit at fixed, cheap-to-find offsets so a file browser can show them without inflating the
//! document ([`peek`]). The body is the CBOR map `{"rocket": <Rocket>, "materials": [<MaterialCopy>…]}` (an assembly:
//! `"assembly"` instead of `"rocket"`): every material the document uses travels with it, so a reader whose table lacks a key
//! still has its properties (the reader's own table wins for keys it knows). Motor curves and chosen catalogue products travel
//! inside the rocket ([`Rocket::carried`]).
//!
//! Loading refuses a file with another magic, a file that requires a newer reader ([`FormatError::NeedsNewer`]), a damaged
//! stream, and documents whose ids, parents or ordering are inconsistent, so a loaded rocket always obeys the rules the editing
//! API keeps.
//!
//! # Versions
//!
//! The format is at version **1.2** ([`FORMAT`]); `tests/data/v1_0_example.bowshock` is the golden file of 1.0 and of the major (a 1.2 build
//! must keep loading it). A document needs at least [`FORMAT_BASE`] (1.0) and more only when it uses one of the additions below
//! ([`Rocket::requires`]), so a document that does not use them still opens in a 1.0 build.
//!
//! | version | added | raises `requires` to it when |
//! |---------|-------|------------------------------|
//! | 1.0 | the container, metadata, thumbnail, carried materials, motors and products | (the base) |
//! | 1.1 | [`Finish::Custom`](crate::Finish::Custom): a surface roughness of the user's own | a part has a custom finish |
//! | 1.1 | [`MotorCopy::listed_impulse`](crate::MotorCopy::listed_impulse): the certified impulse a carried motor's curve is flown at | a carried motor copy has one (a 1.0 reader would fly the curve file as it is) |
//! | 1.2 | [`MotorCluster`](crate::MotorCluster): several identical motors in one mount, in a pattern (a 1.1 reader would fly the one motor) | a motor mount is a cluster |
//!
//! # Changing the format
//!
//! Saved files outlive the build that wrote them, so every change keeps them loading:
//!
//! * **Major** = breaking: renaming, removing, retyping or restructuring a field or enum variant. Bump the major, keep reading
//!   older majors by migrating them forward in [`Rocket::from_file`] (decode into a `ciborium::Value`, rewrite, deserialise), and
//!   add one golden file per major under `tests/data/`.
//! * **Minor** = additive: a new field with `#[serde(default)]` (and `skip_serializing_if` when the default should stay out of the
//!   file). A newer-minor file loads in an older app and the fields it does not know are dropped (serde ignores them; never add
//!   `deny_unknown_fields` to a document type). When an older 1.x reader would *misread* a document using the addition (a new
//!   enum variant, a field that changes a computed result), [`Rocket::requires`] raises the file's `requires` to that minor, only
//!   for documents that use it, so other documents keep opening in older apps.
//!   Example: the document's check overrides ([`Rocket::check_overrides`]) are such a field: older readers skip it and keep
//!   judging by the user's settings, so a document that uses it still has the same `requires`. So is where a flight's site and
//!   weather values came from ([`Conditions::provenance`](crate::Conditions::provenance)): older readers skip it and fly the same
//!   flight. A *new variant* of its [`SourceKind`](crate::SourceKind) would not be skippable and would raise `requires`.
//! * Never change a built-in material's properties once released (saved files rely on them): add a new key instead.

use std::collections::HashSet;
use std::fmt;
use std::io::{Read, Write};

use ciborium::Value;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::config::Configuration;
use crate::geometry::{PartKind, MAX_COUNT};
use crate::material::{collect_used, register_carried, sees_custom_finish, MaterialCopy};
use crate::meta::{DocInfo, Meta, SaveInfo};
use crate::rocket::Rocket;
use crate::PartId;

/// A file format version: `major` changes break older readers, `minor` changes are additive (see the module docs).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FormatVersion {
    /// Breaking revision.
    pub major: u16,
    /// Additive revision.
    pub minor: u16,
}

impl fmt::Display for FormatVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// The version this build writes, and the newest it reads.
pub const FORMAT: FormatVersion = FormatVersion { major: 1, minor: 2 };

/// The version every document needs at least: what a document that uses none of the later additions (see the module docs) requires.
pub const FORMAT_BASE: FormatVersion = FormatVersion { major: 1, minor: 0 };

/// The first eight bytes of every `.bowshock` file.
pub const MAGIC: &[u8; 8] = b"BOWSHOCK";

/// Bytes before the metadata.
const HEADER_LEN: usize = 24;

/// The largest metadata block a load accepts.
const MAX_META_BYTES: u32 = 1 << 20;

/// The largest thumbnail a load accepts.
const MAX_THUMBNAIL_BYTES: u32 = 4 << 20;

/// The largest document a load will inflate (a guard against a decompression bomb, far above any real document).
const MAX_DOCUMENT_BYTES: u64 = 1 << 30;

/// Why a document could not be loaded.
#[derive(Debug)]
pub enum FormatError {
    /// The bytes do not start with the Bowshock magic (or are too short to).
    NotBowshock,
    /// The file needs a newer reader than this build: the format it requires, and the app version that wrote it (empty if
    /// unknown).
    NeedsNewer {
        /// The least format version that reads the file.
        requires: FormatVersion,
        /// [`Meta::written_with`].
        written_with: String,
    },
    /// The compressed stream or the CBOR inside it is damaged, or is not the shape of a rocket document.
    Corrupt(String),
    /// Well-formed but inconsistent, with what is wrong.
    Invalid(String),
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormatError::NotBowshock => write!(f, "Not a Bowshock document"),
            FormatError::NeedsNewer { requires, written_with } if !written_with.is_empty() => {
                write!(f, "Made with Bowshock {written_with} (file format {requires}); update Bowshock to open it")
            }
            FormatError::NeedsNewer { requires, .. } => write!(f, "Needs a newer Bowshock (file format {requires})"),
            FormatError::Corrupt(why) => write!(f, "damaged Bowshock document: {why}"),
            FormatError::Invalid(why) => write!(f, "inconsistent rocket document: {why}"),
        }
    }
}

impl std::error::Error for FormatError {}

/// A read container: its versions, metadata, thumbnail and the inflated body CBOR.
#[derive(Clone, Debug)]
pub struct Container {
    /// The version that wrote it.
    pub version: FormatVersion,
    /// The least version that reads it.
    pub requires: FormatVersion,
    /// Its metadata.
    pub meta: Meta,
    /// Its PNG thumbnail.
    pub thumbnail: Option<Vec<u8>>,
    /// The body, inflated CBOR.
    pub body: Vec<u8>,
}

/// `value` as CBOR.
pub(crate) fn to_cbor<T: Serialize + ?Sized>(value: &T) -> Vec<u8> {
    let mut cbor = Vec::new();
    // Every value is a plain number, string or enum and the sink is a Vec; serialising cannot fail.
    ciborium::into_writer(value, &mut cbor).expect("documents always serialise");
    cbor
}

/// A container of this format (see the module docs): `magic`, version [`FORMAT`], `requires`, `meta`, the optional PNG
/// `thumbnail`, then `body_cbor` deflated.
pub fn write_container(magic: &[u8; 8], requires: FormatVersion, meta: &Meta, thumbnail: Option<&[u8]>, body_cbor: &[u8]) -> Vec<u8> {
    write_raw(magic, FORMAT, requires, &to_cbor(meta), thumbnail, body_cbor)
}

fn write_raw(magic: &[u8; 8], version: FormatVersion, requires: FormatVersion, meta: &[u8], thumbnail: Option<&[u8]>, body_cbor: &[u8]) -> Vec<u8> {
    let thumbnail = thumbnail.unwrap_or_default();
    let mut out = Vec::with_capacity(HEADER_LEN + meta.len() + thumbnail.len() + body_cbor.len() / 4);
    out.extend_from_slice(magic);
    for n in [version.major, version.minor, requires.major, requires.minor] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    out.extend_from_slice(&(meta.len() as u32).to_le_bytes());
    out.extend_from_slice(&(thumbnail.len() as u32).to_le_bytes());
    out.extend_from_slice(meta);
    out.extend_from_slice(thumbnail);
    let mut deflate = DeflateEncoder::new(out, Compression::best());
    deflate.write_all(body_cbor).expect("writing to a Vec cannot fail");
    deflate.finish().expect("writing to a Vec cannot fail")
}

/// A header read without the body: versions, metadata, thumbnail and the still-compressed body.
struct Header<'a> {
    version: FormatVersion,
    requires: FormatVersion,
    meta: Meta,
    thumbnail: Option<Vec<u8>>,
    body: &'a [u8],
}

fn read_header<'a>(bytes: &'a [u8], magic: &[u8; 8]) -> Result<Header<'a>, FormatError> {
    if bytes.len() < 10 || &bytes[..8] != magic {
        return Err(FormatError::NotBowshock);
    }
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    let major = u16_at(8);
    let corrupt = |why: &str| Err(FormatError::Corrupt(why.to_string()));
    if major == 0 {
        return corrupt("format version 0");
    }
    if bytes.len() < HEADER_LEN {
        return corrupt("the header is cut short");
    }
    let version = FormatVersion { major, minor: u16_at(10) };
    let requires = FormatVersion { major: u16_at(12), minor: u16_at(14) };
    let (meta_len, thumb_len) = (u32_at(16), u32_at(20));
    if meta_len > MAX_META_BYTES {
        return corrupt("the metadata is implausibly large");
    }
    if thumb_len > MAX_THUMBNAIL_BYTES {
        return corrupt("the thumbnail is implausibly large");
    }
    let meta_end = HEADER_LEN + meta_len as usize;
    let thumb_end = meta_end + thumb_len as usize;
    if thumb_end > bytes.len() {
        return corrupt("the metadata or thumbnail runs past the end of the file");
    }
    let meta: Meta = ciborium::from_reader(&bytes[HEADER_LEN..meta_end]).map_err(|e| FormatError::Corrupt(format!("metadata: {e}")))?;
    let thumbnail = (thumb_len > 0).then(|| bytes[meta_end..thumb_end].to_vec());
    Ok(Header { version, requires, meta, thumbnail, body: &bytes[thumb_end..] })
}

/// Reads a container with `magic` and inflates its body.
///
/// # Errors
/// [`FormatError::NotBowshock`] for another magic, [`FormatError::Corrupt`] for a damaged header, metadata or stream,
/// [`FormatError::NeedsNewer`] for a file that requires a newer reader.
pub fn read_container(bytes: &[u8], magic: &[u8; 8]) -> Result<Container, FormatError> {
    let h = read_header(bytes, magic)?;
    if h.requires > FORMAT {
        return Err(FormatError::NeedsNewer { requires: h.requires, written_with: h.meta.written_with });
    }
    let mut body = Vec::new();
    let mut inflate = DeflateDecoder::new(h.body).take(MAX_DOCUMENT_BYTES + 1);
    inflate.read_to_end(&mut body).map_err(|e| FormatError::Corrupt(e.to_string()))?;
    if body.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(FormatError::Corrupt("the document is implausibly large".to_string()));
    }
    Ok(Container { version: h.version, requires: h.requires, meta: h.meta, thumbnail: h.thumbnail, body })
}

/// What a file says about itself, read without inflating the document ([`peek`]).
#[derive(Clone, Debug)]
pub struct Peek {
    /// An assembly file (`.bowasm`) rather than a rocket.
    pub assembly: bool,
    /// The version that wrote it.
    pub version: FormatVersion,
    /// The least version that reads it.
    pub requires: FormatVersion,
    /// Its metadata.
    pub meta: Meta,
    /// Its PNG thumbnail.
    pub thumbnail: Option<Vec<u8>>,
}

/// The metadata and thumbnail of a rocket or assembly file, without reading the document (for file browsers and thumbnailers).
/// A file that requires a newer reader is peeked all the same.
///
/// # Errors
/// [`FormatError::NotBowshock`] for neither magic, [`FormatError::Corrupt`] for a damaged header or metadata.
pub fn peek(bytes: &[u8]) -> Result<Peek, FormatError> {
    let assembly = bytes.starts_with(crate::ASSEMBLY_MAGIC);
    let h = read_header(bytes, if assembly { crate::ASSEMBLY_MAGIC } else { MAGIC })?;
    Ok(Peek { assembly, version: h.version, requires: h.requires, meta: h.meta, thumbnail: h.thumbnail })
}

/// The version a reader needs for `document` (the rule of [`Rocket::requires`]): [`FORMAT_BASE`], raised to the minor of each addition the
/// document, as it is written, uses. Found by writing the document out and watching what it contains, so nothing hides in a nested
/// definition.
pub(crate) fn required_by<T: Serialize>(document: &T) -> FormatVersion {
    let (((), custom_finish), cluster) = crate::cluster::sees_cluster(|| {
        sees_custom_finish(|| {
            ciborium::into_writer(document, std::io::sink()).expect("documents always serialise");
        })
    });
    let mut needs = FORMAT_BASE;
    if custom_finish {
        // 1.1: `Finish::Custom`.
        needs = needs.max(FormatVersion { major: 1, minor: 1 });
    }
    if cluster {
        // 1.2: `MotorCluster`.
        needs = needs.max(FormatVersion { major: 1, minor: 2 });
    }
    needs
}

/// The body map `{key: value, "materials": [...]}` of `value`, with a copy of every material it uses.
pub(crate) fn body_with_materials<T: Serialize>(key: &str, value: &T) -> Vec<u8> {
    let (value, materials) = collect_used(|| Value::serialized(value).expect("documents always serialise"));
    let materials = Value::serialized(&materials).expect("materials always serialise");
    to_cbor(&Value::Map(vec![(Value::Text(key.to_string()), value), (Value::Text("materials".to_string()), materials)]))
}

/// Reads a body: the map of [`body_with_materials`], whose carried materials
/// are registered before `T` is read.
pub(crate) fn read_body<T: DeserializeOwned>(c: &Container, key: &str) -> Result<T, FormatError> {
    let corrupt = |e: &dyn fmt::Display| FormatError::Corrupt(e.to_string());
    let body: Value = ciborium::from_reader(c.body.as_slice()).map_err(|e| corrupt(&e))?;
    let Value::Map(entries) = body else {
        return Err(FormatError::Corrupt("the body is not a map".to_string()));
    };
    let get = |k: &str| entries.iter().find(|(name, _)| name.as_text() == Some(k)).map(|(_, v)| v);
    if let Some(materials) = get("materials") {
        let materials: Vec<MaterialCopy> = materials.deserialized().map_err(|e| corrupt(&e))?;
        materials.iter().for_each(register_carried);
    }
    get(key).ok_or_else(|| FormatError::Corrupt(format!("the body has no `{key}`")))?.deserialized().map_err(|e| corrupt(&e))
}

/// A rocket file, opened ([`Rocket::from_file`]).
#[derive(Clone, Debug)]
pub struct Opened {
    /// The document (its [`Rocket::info`] filled from the metadata).
    pub rocket: Rocket,
    /// The file's metadata.
    pub meta: Meta,
    /// The version that wrote it (newer than [`FORMAT`] for a file from a newer app whose additions this build dropped).
    pub version: FormatVersion,
    /// Its PNG thumbnail.
    pub thumbnail: Option<Vec<u8>>,
}

impl Rocket {
    /// The least format version that reads this document.
    ///
    /// Each feature an older 1.x reader would misread (a new enum variant, a field that changes a computed result) raises the
    /// result to the minor that introduced it, only when this document uses it; fields older readers can skip don't.
    ///
    /// Today: 1.1 when any part (also in a pod or an assembly definition the document carries) has a [`Finish::Custom`](crate::Finish::Custom),
    /// or when a motor copy the document carries has a certified impulse ([`MotorCopy::listed_impulse`](crate::MotorCopy::listed_impulse): a 1.0
    /// reader would drop it and fly the copy's curve file unscaled), or 1.2 when a motor mount is a cluster ([`MotorCluster`](crate::MotorCluster):
    /// a 1.1 reader would drop it and fly one motor); else 1.0 ([`FORMAT_BASE`]).
    pub fn requires(&self) -> FormatVersion {
        let mut needs = required_by(self);
        if self.carried().motors.iter().any(|m| m.listed_impulse > 0.0) {
            // 1.1: `MotorCopy::listed_impulse`.
            needs = needs.max(FormatVersion { major: 1, minor: 1 });
        }
        needs
    }

    /// The document as a `.bowshock` file (see the module docs for the layout), with what `save` adds to its metadata. A plugged
    /// motor's infinite delay is stored as the CBOR float it is.
    pub fn to_file(&self, save: &SaveInfo) -> Vec<u8> {
        let meta = Meta {
            written_with: save.app_version.to_string(),
            modified: save.now.to_string(),
            id: self.info.id.clone(),
            created: self.info.created.clone(),
            created_with: self.info.created_with.clone(),
            name: self.name.clone(),
            designer: self.designer.clone(),
            description: self.info.description.clone(),
            tags: self.info.tags.clone(),
            summary: save.summary.clone(),
            vendor: self.info.vendor.clone(),
        };
        write_container(MAGIC, self.requires(), &meta, save.thumbnail, &body_with_materials("rocket", self))
    }

    /// [`to_file`](Self::to_file) with no app version, time, summary or thumbnail: the bytes depend only on the document.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_file(&SaveInfo::anonymous())
    }

    /// Loads a document written by [`to_file`](Self::to_file) and checks it: unique ids, parents that
    /// exist, one nose cone at the fore end only, symmetry counts in range. Next-id counters are repaired if behind,
    /// configuration lists are made non-empty with a valid active entry, and motors for mounts that do not exist are dropped.
    ///
    /// # Errors
    /// [`FormatError::NotBowshock`] for anything without the magic (including plain JSON), [`FormatError::NeedsNewer`],
    /// [`FormatError::Corrupt`] for a damaged file and [`FormatError::Invalid`] for an inconsistent document.
    pub fn from_file(bytes: &[u8]) -> Result<Opened, FormatError> {
        let c = read_container(bytes, MAGIC)?;
        let mut rocket: Rocket = read_body(&c, "rocket")?;
        rocket.info = DocInfo::from_meta(&c.meta);
        rocket.repair_and_check().map_err(FormatError::Invalid)?;
        Ok(Opened { rocket, meta: c.meta, version: c.version, thumbnail: c.thumbnail })
    }

    /// The document of [`from_file`](Self::from_file).
    ///
    /// # Errors
    /// As [`from_file`](Self::from_file).
    pub fn from_bytes(bytes: &[u8]) -> Result<Rocket, FormatError> {
        Self::from_file(bytes).map(|o| o.rocket)
    }

    fn repair_and_check(&mut self) -> Result<(), String> {
        let mut seen: HashSet<PartId> = HashSet::new();
        let ids = self.ids();
        for id in ids {
            if !seen.insert(id) {
                return Err(format!("part id {id} is used twice"));
            }
        }
        self.next_id = self.next_id.max(seen.iter().max().map_or(0, |m| m + 1));

        for (i, p) in self.parts.iter().enumerate() {
            let sizes = match p.kind {
                PartKind::NoseCone { length, diameter, .. } | PartKind::BodyTube { length, diameter } => [length, diameter, 0.0],
                PartKind::Transition { length, fore_diameter, aft_diameter } => [length, fore_diameter, aft_diameter],
            };
            if sizes.iter().any(|s| !s.is_finite() || *s < 0.0) || !p.thickness.is_finite() || p.thickness < 0.0 {
                return Err(format!("part {} has a negative or non-finite size", p.id));
            }
            if let PartKind::NoseCone { tip_radius, .. } = p.kind {
                if !tip_radius.is_finite() || tip_radius < 0.0 {
                    return Err(format!("nose cone {} has a negative or non-finite tip radius", p.id));
                }
                if tip_radius > 0.0 && p.kind.nose_blunt().is_none() {
                    return Err(format!(
                        "nose cone {} has a tip radius no tangent sphere fits (at most 0.9 of the base radius, and only where one is tangent)",
                        p.id
                    ));
                }
            }
            if matches!(p.kind, PartKind::NoseCone { .. }) && i != 0 {
                return Err(format!("nose cone {} is not at the fore end", p.id));
            }
        }
        if self.parts.len() > 1 && self.parts[1..].iter().any(|p| matches!(p.kind, PartKind::NoseCone { .. })) {
            return Err("more than one nose cone".to_string());
        }
        for r in &self.radials {
            if self.index_of(r.parent).is_none() {
                return Err(format!("radial part {} is on {}, which is not an airframe part", r.id, r.parent));
            }
            if r.count == 0 || r.count > MAX_COUNT {
                return Err(format!("radial part {} has {} copies", r.id, r.count));
            }
        }
        // Per-copy overrides that name a copy or field that does not exist are dropped.
        self.check_pods()?;
        for r in &mut self.radials {
            r.prune_overrides();
        }
        for i in &self.internals {
            if self.index_of(i.parent).is_none() {
                return Err(format!("internal part {} is in {}, which is not an airframe part", i.id, i.parent));
            }
        }

        if self.configs.is_empty() {
            self.configs.push(Configuration::new(self.next_config_id, ""));
        }
        let mut config_ids: HashSet<u64> = HashSet::new();
        for c in &self.configs {
            if !config_ids.insert(c.id) {
                return Err(format!("configuration id {} is used twice", c.id));
            }
        }
        self.next_config_id = self.next_config_id.max(config_ids.iter().max().map_or(0, |m| m + 1));
        if !config_ids.contains(&self.active_config) {
            self.active_config = self.configs[0].id;
        }
        self.prune_configs();
        self.repair_flights();
        self.repair_plots();
        self.repair_cfd();
        self.repair_formulas();
        self.repair_assemblies();
        Ok(())
    }
}

/// The uncompressed CBOR of `rocket` as lossy text: field names and strings are readable, so tests can check what a document
/// does (not) mention.
#[cfg(test)]
pub(crate) fn cbor_text(rocket: &Rocket) -> String {
    let mut cbor = Vec::new();
    ciborium::into_writer(rocket, &mut cbor).unwrap();
    String::from_utf8_lossy(&cbor).into_owned()
}

/// `rocket` as a loose CBOR value tree, for tests that edit a document the way an older or hand-edited file differs.
#[cfg(test)]
pub(crate) fn to_value(rocket: &Rocket) -> ciborium::Value {
    ciborium::Value::serialized(rocket).unwrap()
}

/// Loads a (possibly edited) value tree as if it were a file.
#[cfg(test)]
pub(crate) fn from_value(value: &ciborium::Value) -> Result<Rocket, FormatError> {
    let body = Value::Map(vec![(Value::Text("rocket".to_string()), value.clone())]);
    Rocket::from_bytes(&write_container(MAGIC, FORMAT, &Meta::default(), None, &to_cbor(&body)))
}

/// The map entry `key` of a CBOR map value, for tests that edit a document value.
#[cfg(test)]
pub(crate) fn entry<'a>(map: &'a mut ciborium::Value, key: &str) -> Option<&'a mut ciborium::Value> {
    map.as_map_mut()?.iter_mut().find(|(k, _)| k.as_text() == Some(key)).map(|(_, v)| v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bulkhead::{Bulkhead, Hole};
    use crate::config::{Ballast, EventKind, MotorRef, StageEvent, StageTrigger};
    use crate::geometry::{FinSection, NoseShape, RadialKind};
    use crate::internal::{DeployEvent, Deployment, InternalKind, MassRole};
    use crate::material::{Finish, MaterialId};

    /// The version 1.0 golden file (the app's `hpr_l1_cert` example as 1.0 wrote it). It must load for as long as this build
    /// reads version 1: if this fails, a change broke existing files. Never regenerate it to make a failure go away; change the
    /// format with a new major and a migration (see the module docs) and add a new golden file for the new version beside this
    /// one.
    #[test]
    fn the_version_1_0_golden_file_loads_and_round_trips() {
        const GOLDEN: &[u8] = include_bytes!("../tests/data/v1_0_example.bowshock");
        assert_eq!(&GOLDEN[..8], MAGIC);
        let opened = Rocket::from_file(GOLDEN).expect("the golden file loads");
        assert_eq!(opened.version, FormatVersion { major: 1, minor: 0 });
        let r = opened.rocket;
        assert_eq!(r.parts().len(), 2);
        assert_eq!(r.flights().len(), 4);
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap(), r);
    }

    /// Writes `tests/data/v1_0_example.bowshock` from the app's example (`cargo test -p bowshock-model -- --ignored write_v1_0_golden`).
    #[test]
    #[ignore = "writes the committed golden file"]
    fn write_v1_0_golden() {
        let r = Rocket::from_bytes(include_bytes!("../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/v1_0_example.bowshock"), r.to_bytes()).unwrap();
    }

    fn header(version: FormatVersion, requires: FormatVersion, meta: &[u8], thumbnail: Option<&[u8]>, body: &[u8]) -> Vec<u8> {
        write_raw(MAGIC, version, requires, meta, thumbnail, body)
    }

    #[test]
    fn a_file_that_requires_a_newer_reader_is_refused_with_who_wrote_it() {
        let meta = Meta { written_with: "2.7.1".to_string(), ..Meta::default() };
        let body = to_cbor(&Value::Map(Vec::new()));
        let bytes = header(FormatVersion { major: 1, minor: 3 }, FormatVersion { major: 1, minor: 3 }, &to_cbor(&meta), None, &body);
        let e = Rocket::from_bytes(&bytes).unwrap_err();
        assert!(matches!(&e, FormatError::NeedsNewer { requires, .. } if *requires == FormatVersion { major: 1, minor: 3 }));
        assert!(e.to_string().contains("2.7.1"), "{e}");
        assert!(e.to_string().contains("1.3"), "{e}");
        let anonymous = header(FormatVersion { major: 2, minor: 0 }, FormatVersion { major: 2, minor: 0 }, &to_cbor(&Meta::default()), None, &body);
        assert_eq!(Rocket::from_bytes(&anonymous).unwrap_err().to_string(), "Needs a newer Bowshock (file format 2.0)");
        // Peeking still works on it.
        assert_eq!(peek(&bytes).unwrap().meta.written_with, "2.7.1");
    }

    /// A file from a newer minor that this build can read: unknown metadata and document keys are dropped, the rest loads.
    #[test]
    fn a_newer_minor_file_loads_and_drops_what_it_does_not_know() {
        let r = full_rocket();
        let mut meta = Value::serialized(&Meta { name: r.name.clone(), id: "abc".to_string(), ..Meta::default() }).unwrap();
        meta.as_map_mut().unwrap().push((Value::Text("from_the_future".to_string()), Value::Bool(true)));
        let mut rocket = to_value(&r);
        rocket.as_map_mut().unwrap().push((Value::Text("hologram".to_string()), Value::Integer(7.into())));
        let body = Value::Map(vec![(Value::Text("rocket".to_string()), rocket), (Value::Text("materials".to_string()), Value::Array(Vec::new()))]);
        let bytes = header(FormatVersion { major: 1, minor: 9 }, FORMAT, &to_cbor(&meta), None, &to_cbor(&body));
        let opened = Rocket::from_file(&bytes).unwrap();
        assert_eq!(opened.version, FormatVersion { major: 1, minor: 9 });
        assert_eq!(opened.rocket.info.id, "abc");
        let mut expected = r;
        expected.info.id = "abc".to_string();
        assert_eq!(opened.rocket, expected);
    }

    #[test]
    fn peek_reads_metadata_and_thumbnail_without_the_body() {
        let meta = Meta { name: "Peeked".to_string(), tags: vec!["l1".to_string()], ..Meta::default() };
        let png = [0x89, b'P', b'N', b'G', 1, 2, 3];
        let bytes = header(FORMAT, FORMAT, &to_cbor(&meta), Some(&png), &[0xff; 40]);
        let p = peek(&bytes).unwrap();
        assert!(!p.assembly);
        assert_eq!((p.version, p.requires), (FORMAT, FORMAT));
        assert_eq!(p.meta, meta);
        assert_eq!(p.thumbnail.as_deref(), Some(&png[..]));
        assert!(matches!(Rocket::from_file(&bytes), Err(FormatError::Corrupt(_))));
        // The saved metadata and thumbnail sit where the header says.
        let mut r = full_rocket();
        r.info.description = "A test".to_string();
        let saved = r.to_file(&SaveInfo { app_version: "9.9.9", now: "2026-01-02T03:04:05Z", summary: None, thumbnail: Some(&png) });
        let p = peek(&saved).unwrap();
        assert_eq!((p.meta.written_with.as_str(), p.meta.modified.as_str()), ("9.9.9", "2026-01-02T03:04:05Z"));
        assert_eq!((p.meta.name.as_str(), p.meta.description.as_str()), ("Test rocket", "A test"));
        assert_eq!(p.thumbnail.as_deref(), Some(&png[..]));
        let back = Rocket::from_file(&saved).unwrap();
        assert_eq!(back.rocket, r);
        assert_eq!(back.thumbnail.as_deref(), Some(&png[..]));
    }

    #[test]
    fn a_material_the_reader_does_not_know_loads_with_its_carried_properties() {
        let r = full_rocket();
        let upper = r.parts()[1].id;
        let mut rocket = to_value(&r);
        let text = cbor_text(&r);
        assert!(text.contains("fiberglass"));
        // Rename the material in the document to a key this build does not know and carry its copy.
        fn rename(v: &mut Value) {
            match v {
                Value::Text(t) if t == "fiberglass" => *t = "unobtainium_test".to_string(),
                Value::Array(a) => a.iter_mut().for_each(rename),
                Value::Map(m) => m.iter_mut().for_each(|(_, v)| rename(v)),
                _ => {}
            }
        }
        rename(&mut rocket);
        let copy = MaterialCopy {
            key: "unobtainium_test".to_string(),
            name: "Unobtainium".to_string(),
            density: 1234.5,
            ..MaterialCopy::from(MaterialId::FIBERGLASS.material())
        };
        // A carried copy of a key this build knows, with another density, is ignored.
        let fake = MaterialCopy { density: 1.0, ..MaterialCopy::from(MaterialId::CARDBOARD.material()) };
        let materials = Value::serialized(&vec![copy, fake]).unwrap();
        let body = Value::Map(vec![(Value::Text("rocket".to_string()), rocket), (Value::Text("materials".to_string()), materials)]);
        let back = Rocket::from_bytes(&write_container(MAGIC, FORMAT, &Meta::default(), None, &to_cbor(&body))).unwrap();
        let m = back.part(upper).unwrap().material;
        assert_eq!(m.key(), "unobtainium_test");
        assert_eq!((m.density(), m.name()), (1234.5, "Unobtainium"));
        assert_eq!(MaterialId::CARDBOARD.density(), 680.0);
        // Written again, the carried material travels on.
        assert!(Rocket::from_bytes(&back.to_bytes()).unwrap().part(upper).unwrap().material == m);
        assert!(!crate::materials().iter().any(|x| x.id == m), "the pickers offer built-in materials only");
    }

    #[test]
    fn the_materials_a_document_uses_travel_with_it() {
        let r = full_rocket();
        let c = read_container(&r.to_bytes(), MAGIC).unwrap();
        let Value::Map(entries) = ciborium::from_reader::<Value, _>(c.body.as_slice()).unwrap() else { panic!("a map") };
        let materials: Vec<MaterialCopy> = entries.iter().find(|(k, _)| k.as_text() == Some("materials")).unwrap().1.deserialized().unwrap();
        let keys: Vec<&str> = materials.iter().map(|m| m.key.as_str()).collect();
        for key in ["fiberglass", "kevlar_line", "brass"] {
            assert!(keys.contains(&key), "{key} in {keys:?}");
        }
        assert!(!keys.contains(&"lead"));
    }

    #[test]
    fn the_same_rocket_writes_the_same_bytes() {
        let r = full_rocket();
        assert_eq!(r.to_bytes(), r.to_bytes());
        assert_eq!(r.to_bytes(), r.clone().to_bytes());
    }

    /// Each fin section, the hexagonal one with its wedge length, survives a save and a load.
    #[test]
    fn every_fin_section_round_trips() {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.2, diameter: 0.05, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.4, diameter: 0.05 }).unwrap();
        let fins = r.attach_radial(tube, 0.2, 0.0, 3, RadialKind::EllipticalFin { root_chord: 0.1, span: 0.06, thickness: 0.003 }).unwrap();
        for section in [FinSection::DoubleWedge, FinSection::Hexagonal(0.3), FinSection::Hexagonal(FinSection::DEFAULT_WEDGE_FRACTION), FinSection::Biconvex] {
            assert!(r.set_fin_section(fins, section));
            let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
            assert_eq!(back.radial(fins).unwrap().cross_section, section);
            assert_eq!(back, r);
        }
    }

    #[test]
    fn section_volume_factors_are_the_area_fractions_of_the_bounding_rectangle() {
        assert_eq!(FinSection::DoubleWedge.volume_factor(), 0.5);
        assert_eq!(FinSection::Hexagonal(0.25).volume_factor(), 0.75);
        assert_eq!(FinSection::Hexagonal(0.5).volume_factor(), FinSection::DoubleWedge.volume_factor());
        assert_eq!(FinSection::Biconvex.volume_factor(), 2.0 / 3.0);
        assert_eq!(FinSection::Hexagonal(2.0).volume_factor(), 0.5, "limited to a double wedge");
    }

    /// A rocket using every kind of part and every optional field.
    fn full_rocket() -> Rocket {
        let mut r = Rocket { name: "Test rocket".to_string(), designer: "Bowshock".to_string(), ..Rocket::default() };
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::Haack(1.0 / 3.0), length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        r.insert(2, PartKind::Transition { length: 0.1, fore_diameter: 0.0762, aft_diameter: 0.054 }).unwrap();
        let booster = r.insert(3, PartKind::BodyTube { length: 0.4, diameter: 0.054 }).unwrap();
        r.set_name(nose, Some("Nose".to_string()));
        r.set_finish(upper, Finish::SmoothPaint);
        r.set_material(upper, MaterialId::FIBERGLASS);
        r.set_thickness(upper, 0.002);
        r.set_mass_override(upper, Some(0.5));
        r.set_cg_override(upper, Some(0.2));
        assert!(r.set_cd_override(upper, Some(0.3)));

        let fins = r.attach_radial(booster, 0.2, 0.3, 3, RadialKind::EllipticalFin { root_chord: 0.1, span: 0.06, thickness: 0.003 }).unwrap();
        r.set_fin_section(fins, FinSection::Airfoil);
        r.set_cant(fins, 0.02);
        assert!(r.set_fin_shear_modulus(fins, Some(3.5e9)));
        assert!(r.set_fin_tip_to_tip(fins, true));
        assert!(r.set_fin_tab(fins, Some(crate::FinTab { height: 0.012, length: 0.05, position: 0.02 })));
        assert!(r.set_cd_override(fins, Some(0.12)));
        r.attach_radial(upper, 0.1, 0.0, 2, RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.04, 0.05), (0.1, 0.0)], thickness: 0.003 }).unwrap();
        r.attach_radial(upper, 0.1, 1.0, 1, RadialKind::LaunchLug { length: 0.05, diameter: 0.01 }).unwrap();
        r.attach_radial(upper, 0.3, 1.0, 2, RadialKind::RailButton { height: 0.008, diameter: 0.011 }).unwrap();

        let m_up = r
            .attach_internal(upper, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let m_low = r
            .attach_internal(booster, 0.2, InternalKind::InnerTube { outer_diameter: 0.038, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.01 })
            .unwrap();
        r.attach_internal(upper, 0.45, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        r.attach_internal(upper, 0.0, InternalKind::Bulkhead(Bulkhead::new(0.006).with_outer(0.07).with_hole(Hole::Solid))).unwrap();
        r.attach_internal(upper, 0.05, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
        r.attach_internal(booster, 0.0, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Custom(0.02)))).unwrap();
        r.attach_internal(
            upper,
            0.1,
            InternalKind::Parachute {
                diameter: 0.5,
                cd: 0.8,
                line_count: 6,
                line_length: 0.5,
                line_material: MaterialId::KEVLAR_LINE,
                packed_length: 0.1,
                packed_diameter: Some(0.05),
                deploy: Deployment { event: DeployEvent::Altitude(150.0), delay: 1.0 },
            },
        )
        .unwrap();
        r.attach_internal(
            upper,
            0.2,
            InternalKind::Streamer { length: 1.0, width: 0.05, cd: 0.4, deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 } },
        )
        .unwrap();
        r.attach_internal(upper, 0.25, InternalKind::ShockCord { length: 2.0, packed_length: 0.04 }).unwrap();
        let altimeter =
            r.attach_internal(upper, 0.05, InternalKind::MassComponent { mass: 0.05, length: 0.08, diameter: None, role: MassRole::Altimeter }).unwrap();
        r.set_material(altimeter, MaterialId::BRASS);

        let first = r.active_config_id();
        r.set_motor(first, m_up, Some(MotorRef::new("H128W", "Aerotech"))).unwrap();
        r.set_motor(first, m_low, Some(MotorRef::new("I284W", "Aerotech"))).unwrap();
        r.set_motor_delay(first, m_up, f64::INFINITY).unwrap();
        let event = |stage, kind, trigger, delay| StageEvent { stage, kind, trigger, delay, tilt_lockout: None };
        r.set_stage_event(first, event(2, EventKind::Ignition, StageTrigger::Separation, 1.5)).unwrap();
        r.set_stage_event(first, event(1, EventKind::Separation, StageTrigger::Altitude(120.0), 0.5)).unwrap();
        let chute = r.internals().iter().find(|p| matches!(p.kind, InternalKind::Parachute { .. })).unwrap().id;
        r.set_deployment(first, chute, Deployment { event: DeployEvent::TimeFromLaunch, delay: 12.0 }).unwrap();
        r.set_ballast(first, Some(Ballast { mass: 0.04, station: 0.6 })).unwrap();
        let second = r.duplicate_configuration(first).unwrap();
        r.rename_configuration(second, "Light");
        r.select_configuration(second);
        r
    }

    #[test]
    fn round_trips_a_full_document() {
        let r = full_rocket();
        let bytes = r.to_bytes();
        assert_eq!(&bytes[..8], MAGIC);
        assert_eq!((u16::from_le_bytes([bytes[8], bytes[9]]), u16::from_le_bytes([bytes[10], bytes[11]])), (FORMAT.major, FORMAT.minor));
        assert_eq!((u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]])), (1, 0), "requires 1.0");
        let back = Rocket::from_bytes(&bytes).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.active_configuration().name, "Light");
        assert!(back.configuration(back.configurations()[0].id).unwrap().slot(back.motor_mounts()[0].id).unwrap().is_plugged());
        // The loaded document keeps working: new ids do not collide.
        let mut back = back;
        let fresh = back.insert(4, PartKind::BodyTube { length: 0.1, diameter: 0.054 }).unwrap();
        assert!(!r.ids().contains(&fresh));
        // And its derived quantities are the same.
        assert_eq!(back.stages().len(), 2);
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().dry_mass(), r.dry_mass());
    }

    #[test]
    fn a_mount_reaching_out_of_its_tube_is_saved_and_loaded_where_it_is() {
        let mut r = full_rocket();
        let m = r.motor_mounts()[1];
        let (tube_aft, length) = (r.part_span(m.parent).unwrap().1, r.part(m.parent).unwrap().kind.length());
        r.move_internal(m.id, m.parent, length - 0.2 + 0.04).unwrap();
        assert!((r.part_span(m.id).unwrap().1 - (tube_aft + 0.04)).abs() < 1e-9);
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.internal(m.id).unwrap().offset, r.internal(m.id).unwrap().offset);
    }

    #[test]
    fn default_rocket_round_trips() {
        let r = Rocket::default();
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap(), r);
    }

    #[test]
    fn the_file_is_compressed_binary_not_text() {
        let bytes = full_rocket().to_bytes();
        assert!(std::str::from_utf8(&bytes).is_err() || !bytes.contains(&b'{'));
        let cbor = read_container(&bytes, MAGIC).unwrap().body;
        assert!(bytes.len() < cbor.len(), "deflate shrinks the document ({} < {})", bytes.len(), cbor.len());
    }

    #[test]
    fn rejects_foreign_and_damaged_files() {
        let good = full_rocket().to_bytes();
        // Not ours: empty, plain JSON (the old format), a wrong magic.
        assert!(matches!(Rocket::from_bytes(&[]), Err(FormatError::NotBowshock)));
        assert!(matches!(Rocket::from_bytes(b"{\"format_version\":2,\"rocket\":{}}"), Err(FormatError::NotBowshock)));
        let mut wrong_magic = good.clone();
        wrong_magic[0] = b'X';
        assert!(matches!(Rocket::from_bytes(&wrong_magic), Err(FormatError::NotBowshock)));
        assert_eq!(FormatError::NotBowshock.to_string(), "Not a Bowshock document");
        // Version 0, and a file that requires a newer reader.
        let mut zero = good.clone();
        zero[8..10].copy_from_slice(&0u16.to_le_bytes());
        assert!(matches!(Rocket::from_bytes(&zero), Err(FormatError::Corrupt(_))));
        let mut newer = good.clone();
        newer[14..16].copy_from_slice(&(FORMAT.minor + 1).to_le_bytes());
        assert!(matches!(Rocket::from_bytes(&newer), Err(FormatError::NeedsNewer { .. })));
        // Right header, damaged body: truncated, garbage, valid deflate of non-CBOR, valid CBOR of the wrong shape.
        assert!(matches!(Rocket::from_bytes(&good[..good.len() / 2]), Err(FormatError::Corrupt(_))));
        let meta_end = HEADER_LEN + u32::from_le_bytes([good[16], good[17], good[18], good[19]]) as usize;
        let mut garbage = good[..meta_end].to_vec();
        garbage.extend_from_slice(&[0xff; 64]);
        assert!(matches!(Rocket::from_bytes(&garbage), Err(FormatError::Corrupt(_))));
        let mut lengths = good.clone();
        lengths[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(Rocket::from_bytes(&lengths), Err(FormatError::Corrupt(_))));
        assert!(matches!(Rocket::from_bytes(&good[..20]), Err(FormatError::Corrupt(_))));
        let string = write_container(MAGIC, FORMAT, &Meta::default(), None, &to_cbor("just a string"));
        assert!(matches!(Rocket::from_bytes(&string), Err(FormatError::Corrupt(_))));
        assert!(matches!(Rocket::from_bytes(&good[..meta_end]), Err(FormatError::Corrupt(_))));
    }

    #[test]
    fn rejects_inconsistent_documents() {
        let mut r = full_rocket();
        let id = r.parts()[1].id;
        r.parts[2].id = id;
        assert!(matches!(Rocket::from_bytes(&r.to_bytes()), Err(FormatError::Invalid(why)) if why.contains("twice")));
        let mut r = full_rocket();
        r.radials[0].parent = 9999;
        assert!(matches!(Rocket::from_bytes(&r.to_bytes()), Err(FormatError::Invalid(_))));
        let mut r = full_rocket();
        r.radials[0].count = 0;
        assert!(matches!(Rocket::from_bytes(&r.to_bytes()), Err(FormatError::Invalid(_))));
        let mut r = full_rocket();
        r.parts.swap(0, 1);
        assert!(matches!(Rocket::from_bytes(&r.to_bytes()), Err(FormatError::Invalid(_))));
    }

    #[test]
    fn repairs_counters_and_configurations() {
        let mut r = full_rocket();
        r.next_id = 0;
        r.next_config_id = 0;
        r.configs[0].motors.push(crate::config::MotorSlot::empty(12345));
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert!(back.next_id > *back.ids().iter().max().unwrap());
        assert!(back.next_config_id > back.configurations().iter().map(|c| c.id).max().unwrap());
        assert!(back.configurations()[0].slot(12345).is_none());
        let mut r = full_rocket();
        r.configs.clear();
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().configurations().len(), 1);
        let mut r = full_rocket();
        r.active_config = 4242;
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.active_config_id(), back.configurations()[0].id);
    }

    /// A nose with a spherical tip keeps its tip radius through a save and a load, a pointed nose does not write the field at
    /// all (so a file without a tip radius is the same as one with 0), and the golden file reads as pointed.
    #[test]
    fn a_blunted_nose_round_trips_and_the_golden_file_loads_pointed() {
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.25, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        r.insert(1, PartKind::BodyTube { length: 0.4, diameter: 0.0762 }).unwrap();
        assert!(!cbor_text(&r).contains("tip_radius"), "a pointed nose writes no tip radius");
        assert_eq!(r.set_dim(nose, crate::Dim::TipRadius, 0.012).map(|e| e.applied), Some(0.012));
        assert_eq!(r.part(nose).unwrap().kind.tip_radius(), 0.012);
        assert!(cbor_text(&r).contains("tip_radius"));
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.part(nose).unwrap().kind.tip_radius(), 0.012);
        assert_eq!(back.part(nose).unwrap().kind.length(), 0.25, "the stored length is the length as built");

        const GOLDEN: &[u8] = include_bytes!("../tests/data/v1_0_example.bowshock");
        let golden = Rocket::from_bytes(GOLDEN).unwrap();
        assert!(matches!(golden.parts()[0].kind, PartKind::NoseCone { tip_radius, .. } if tip_radius == 0.0));
    }

    #[test]
    fn rejects_a_tip_radius_no_sphere_fits() {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.25, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        for bad in [-0.001, f64::NAN, f64::INFINITY, 0.0762 / 2.0] {
            let mut broken = r.clone();
            broken.parts[0].kind = PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.25, diameter: 0.0762, tip_radius: bad };
            assert!(matches!(Rocket::from_bytes(&broken.to_bytes()), Err(FormatError::Invalid(_)) | Err(FormatError::Corrupt(_))), "{bad}");
        }
        // a power series with n < 1/2 has no tangent sphere at all
        let mut broken = r;
        broken.parts[0].kind = PartKind::NoseCone { shape: NoseShape::PowerSeries(0.3), length: 0.25, diameter: 0.0762, tip_radius: 0.01 };
        assert!(matches!(Rocket::from_bytes(&broken.to_bytes()), Err(FormatError::Invalid(_))));
    }

    /// 1.1 added the certified impulse of a carried motor copy: a 1.0 build would drop the field and fly the copy's curve file as it is (the J570W
    /// file holds 1033.8 N·s, the motor flies its certified 973.1), so a document whose copies have one requires 1.1; a copy without (a user's file) does not.
    #[test]
    fn a_carried_motors_certified_impulse_raises_requires_to_1_1() {
        let requires_of = |bytes: &[u8]| (u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]]));
        let copy = |listed_impulse: f64| crate::MotorCopy {
            id: "tc:5f4294d20002310000000126".to_string(),
            designation: "J570W".to_string(),
            manufacturer: "AeroTech".to_string(),
            common_name: "J570".to_string(),
            diameter: 0.038,
            length: 0.479,
            delays: vec![4.0, 6.0, 8.0, 10.0],
            propellant_mass: 0.5479,
            total_mass: 0.8861,
            points: vec![(0.039, 1149.795), (1.0, 550.0), (2.052, 0.0)],
            approximated: false,
            listed_impulse,
        };
        let mut r = full_rocket();
        // a copy of a user's own file: no certified impulse, nothing a 1.0 reader would misread
        r.set_carried(crate::Carried { motors: vec![copy(0.0)], products: Vec::new() });
        assert_eq!(r.requires(), FORMAT_BASE);
        let bytes = r.to_bytes();
        assert_eq!(requires_of(&bytes), (1, 0));
        assert_eq!(Rocket::from_bytes(&bytes).unwrap().carried().motors[0].listed_impulse, 0.0);
        // a copy of a catalogue motor
        r.set_carried(crate::Carried { motors: vec![copy(0.0), copy(973.1)], products: Vec::new() });
        assert_eq!(r.requires(), FormatVersion { major: 1, minor: 1 });
        let bytes = r.to_bytes();
        assert_eq!(requires_of(&bytes), (1, 1));
        assert_eq!(peek(&bytes).unwrap().requires, FormatVersion { major: 1, minor: 1 });
        let back = Rocket::from_bytes(&bytes).unwrap();
        assert_eq!(back.carried().motors.iter().map(|m| m.listed_impulse).collect::<Vec<_>>(), [0.0, 973.1]);
        assert!(r.requires() <= FORMAT);
    }

    /// 1.1 added `Finish::Custom`: a document raises its `requires` to 1.1 only when it uses one, so a 1.0 build still opens every other file this build
    /// writes, and refuses (does not misread) the one that has a custom finish.
    #[test]
    fn a_custom_finish_raises_requires_to_1_1_only_when_the_document_uses_it() {
        let requires_of = |bytes: &[u8]| (u16::from_le_bytes([bytes[12], bytes[13]]), u16::from_le_bytes([bytes[14], bytes[15]]));
        let mut r = full_rocket();
        assert_eq!(r.requires(), FORMAT_BASE);
        assert_eq!(requires_of(&r.to_bytes()), (1, 0), "no custom finish: a 1.0 build opens it");
        assert_eq!(FORMAT, FormatVersion { major: 1, minor: 2 });
        assert_eq!(read_container(&r.to_bytes(), MAGIC).unwrap().version, FORMAT, "every file records the version that wrote it");

        // On an airframe part.
        let tube = r.parts()[1].id;
        assert!(r.set_finish(tube, Finish::Custom(60_000)));
        assert_eq!(r.requires(), FormatVersion { major: 1, minor: 1 });
        let bytes = r.to_bytes();
        assert_eq!(requires_of(&bytes), (1, 1));
        let back = Rocket::from_bytes(&bytes).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.part(tube).unwrap().finish, Finish::Custom(60_000));
        assert_eq!(back.part(tube).unwrap().finish.roughness(), 60e-6);
        // A 1.0 reader (simulated: a file whose `requires` is past this build) is refused, and peeking still shows what it needs.
        assert_eq!(peek(&bytes).unwrap().requires, FormatVersion { major: 1, minor: 1 });
        assert!(r.requires() <= FORMAT);

        // Back to a preset: 1.0 again.
        r.set_finish(tube, Finish::Polished);
        assert_eq!(r.requires(), FORMAT_BASE);
        assert_eq!(requires_of(&r.to_bytes()), (1, 0));

        // On a fin.
        let fin = r.radials()[0].id;
        r.set_finish(fin, Finish::Custom(2_000));
        assert_eq!(r.requires(), FormatVersion { major: 1, minor: 1 });
        assert_eq!(Rocket::from_bytes(&r.to_bytes()).unwrap().radial(fin).unwrap().finish, Finish::Custom(2_000));
    }

    /// The golden file has no chosen separation joints, and an automatic rocket writes none.
    #[test]
    fn the_golden_file_has_no_separation_choices() {
        const GOLDEN: &[u8] = include_bytes!("../tests/data/v1_0_example.bowshock");
        let r = Rocket::from_bytes(GOLDEN).unwrap();
        assert!(r.separation_joints.is_empty());
        assert!(r.stages().iter().all(|s| s.separation.is_none_or(|sep| !sep.chosen)));
    }
}
