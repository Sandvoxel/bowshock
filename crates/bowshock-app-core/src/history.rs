//! The undo history of saved documents, kept on this computer, and the encoding of history shared with crash recovery.
//! Each save writes `<history dir>/<document id>.bowhist` with the saved bytes' hash; it is read back ([`apply_saved`]) only for an unchanged file, and pruned after [`KEEP`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use bowshock_model::{carried_materials, read_container, register_materials, write_container, DocInfo, FormatError, MaterialCopy, Meta, Rocket, FORMAT};
use serde::{Deserialize, Deserializer, Serialize};

use crate::document::{Document, History, HistoryStep};

/// The magic of a local history file.
pub(crate) const MAGIC: &[u8; 8] = b"BOWSHHIS";
/// File extension of a local history file (no dot).
pub const EXTENSION: &str = "bowhist";
/// How long a history file may go untouched before [`prune`] removes it at start-up.
pub const KEEP: Duration = Duration::from_secs(90 * 24 * 60 * 60);

/// 64-bit FNV-1a of `bytes`: the hash [`Document::file_hash`] keeps of a file.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    bytes.iter().fold(OFFSET, |hash, &b| (hash ^ u64::from(b)).wrapping_mul(PRIME))
}

/// The history file of the document `id` in `dir`; `None` for an id that is not a plain name (a file's id is not trusted to stay
/// inside `dir`).
pub(crate) fn file_for(dir: &Path, id: &str) -> Option<PathBuf> {
    let plain = !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    plain.then(|| dir.join(format!("{id}.{EXTENSION}")))
}

/// A history step as stored. [`Rocket::info`] is not part of a rocket's CBOR, so it is stored beside the rocket.
#[derive(Deserialize)]
pub(crate) struct StoredStep {
    rocket: Rocket,
    info: DocInfo,
    label: String,
    shift: f32,
}

impl StoredStep {
    /// The rocket the step stored, with its info back.
    pub(crate) fn into_rocket(self) -> Rocket {
        let StoredStep { mut rocket, info, .. } = self;
        rocket.info = info;
        rocket
    }

    fn into_step(self) -> HistoryStep {
        let (label, shift) = (self.label.clone(), self.shift);
        HistoryStep { rocket: Arc::new(self.into_rocket()), label, shift }
    }
}

/// The undo and redo steps as stored.
#[derive(Deserialize)]
pub(crate) struct StoredHistory {
    undo: Vec<StoredStep>,
    redo: Vec<StoredStep>,
}

impl StoredHistory {
    pub(crate) fn into_history(self) -> History {
        History { undo: self.undo.into_iter().map(StoredStep::into_step).collect(), redo: self.redo.into_iter().map(StoredStep::into_step).collect() }
    }
}

/// The body of a history file.
#[derive(Deserialize)]
struct HistoryBody {
    #[serde(default, rename = "materials", deserialize_with = "register_materials_entry")]
    _materials: (),
    saved_hash: u64,
    history: StoredHistory,
}

/// Appends the `"materials"` entry that starts a local file's body: the materials files opened in this process carried that the built-in table lacks
/// (usually none), which the process reading the file back may never have seen.
pub(crate) fn put_materials(out: &mut Vec<u8>) -> Result<(), String> {
    put(out, "materials")?;
    put(out, &carried_materials())
}

/// Reads the `"materials"` entry and registers its materials as a side effect (the field's `deserialize_with`). The entry must come
/// before every entry that holds a rocket: the entries of a body are read in order, and a material key is unknown until then.
pub(crate) fn register_materials_entry<'de, D: Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    register_materials(&Vec::<MaterialCopy>::deserialize(d)?);
    Ok(())
}

/// A step written (the field names are those of [`StoredStep`]).
#[derive(Serialize)]
struct StepOut<'a> {
    rocket: &'a Rocket,
    info: &'a DocInfo,
    label: &'a str,
    shift: f32,
}

/// Appends the CBOR head of major type `major` with argument `n` (RFC 8949, 3).
fn head(out: &mut Vec<u8>, major: u8, n: u64) {
    let tag = major << 5;
    if n < 24 {
        out.push(tag | n as u8);
    } else if let Ok(n) = u8::try_from(n) {
        out.extend([tag | 24, n]);
    } else if let Ok(n) = u16::try_from(n) {
        out.push(tag | 25);
        out.extend(n.to_be_bytes());
    } else if let Ok(n) = u32::try_from(n) {
        out.push(tag | 26);
        out.extend(n.to_be_bytes());
    } else {
        out.push(tag | 27);
        out.extend(n.to_be_bytes());
    }
}

/// Starts a CBOR map of `entries` entries; the caller writes each key and value with [`put`].
pub(crate) fn map_head(out: &mut Vec<u8>, entries: usize) {
    head(out, 5, entries as u64);
}

/// Starts a CBOR array of `len` items.
fn array_head(out: &mut Vec<u8>, len: usize) {
    head(out, 4, len as u64);
}

/// Appends `value` as CBOR.
pub(crate) fn put<T: Serialize + ?Sized>(out: &mut Vec<u8>, value: &T) -> Result<(), String> {
    ciborium::into_writer(value, &mut *out).map_err(|e| e.to_string())
}

/// Appends a step holding `rocket` (with its info), called `label`, that moved the camera `shift`.
pub(crate) fn put_step(out: &mut Vec<u8>, rocket: &Rocket, label: &str, shift: f32) -> Result<(), String> {
    put(out, &StepOut { rocket, info: &rocket.info, label, shift })
}

/// The undo and redo steps as `{"undo": [..], "redo": [..]}`, each step's bytes from `cache` (which must hold them: see
/// [`StepCache::sync`]).
pub(crate) fn put_history(out: &mut Vec<u8>, history: &History, cache: &StepCache) -> Result<(), String> {
    map_head(out, 2);
    for (key, steps) in [("undo", &history.undo), ("redo", &history.redo)] {
        put(out, key)?;
        array_head(out, steps.len());
        for step in steps {
            out.extend_from_slice(cache.bytes(step)?);
        }
    }
    Ok(())
}

/// The bytes of a history file: `history` as it was when the file whose hash is `saved_hash` was saved.
pub(crate) fn encode_file(saved_hash: u64, history: &History, cache: &StepCache) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    map_head(&mut body, 3);
    put_materials(&mut body)?;
    put(&mut body, "saved_hash")?;
    put(&mut body, &saved_hash)?;
    put(&mut body, "history")?;
    put_history(&mut body, history, cache)?;
    Ok(write_container(MAGIC, FORMAT, &Meta::default(), None, &body))
}

/// Encodes `history` into standalone `.bowhist` container bytes bound to `saved_hash`.
pub fn encode_history(saved_hash: u64, history: &History) -> Result<Vec<u8>, String> {
    let mut cache = StepCache::default();
    cache.sync(history, true)?;
    encode_file(saved_hash, history, &cache)
}

/// Human-readable labels for `history`'s undo steps (oldest first) and redo steps (next-to-redo first).
pub fn step_summaries(history: &History) -> Vec<String> {
    let mut out = Vec::with_capacity(history.undo.len() + history.redo.len());
    for step in &history.undo {
        out.push(format!("undo: {}", step.label));
    }
    for step in history.redo.iter().rev() {
        out.push(format!("redo: {}", step.label));
    }
    out
}

/// Reads step summaries back from encoded `.bowhist` bytes.
pub fn decode_step_summaries(bytes: &[u8]) -> Result<Vec<String>, FormatError> {
    let body = decode_file(bytes)?;
    let mut out = Vec::with_capacity(body.history.undo.len() + body.history.redo.len());
    for step in &body.history.undo {
        out.push(format!("undo: {}", step.label));
    }
    for step in body.history.redo.iter().rev() {
        out.push(format!("redo: {}", step.label));
    }
    Ok(out)
}

fn decode_file(bytes: &[u8]) -> Result<HistoryBody, FormatError> {
    let container = read_container(bytes, MAGIC)?;
    ciborium::from_reader(container.body.as_slice()).map_err(|e| FormatError::Corrupt(e.to_string()))
}

/// The encoded bytes of history steps, by snapshot identity: a step is encoded the first time it is seen and then only copied into
/// each file, so writing a history of a hundred steps after every action costs one step, not a hundred.
#[derive(Default)]
pub(crate) struct StepCache {
    entries: HashMap<usize, Cached>,
    generation: u64,
}

struct Cached {
    /// Held so the snapshot's address (the key) cannot be reused while the entry lives.
    _rocket: Arc<Rocket>,
    label: String,
    shift: f32,
    bytes: Vec<u8>,
    seen: u64,
}

fn key(step: &HistoryStep) -> usize {
    Arc::as_ptr(&step.rocket) as usize
}

impl StepCache {
    /// Encodes the steps of `history` that are not cached (a step whose label or camera shift changed is encoded again). With
    /// `sweep`, steps `history` does not hold are forgotten.
    pub(crate) fn sync(&mut self, history: &History, sweep: bool) -> Result<(), String> {
        self.generation += 1;
        let generation = self.generation;
        for step in history.undo.iter().chain(&history.redo) {
            let key = key(step);
            let current = self.entries.get_mut(&key).is_some_and(|c| {
                let same = c.label == step.label && c.shift.to_bits() == step.shift.to_bits();
                if same {
                    c.seen = generation;
                }
                same
            });
            if !current {
                let mut bytes = Vec::new();
                put_step(&mut bytes, &step.rocket, &step.label, step.shift)?;
                self.entries.insert(key, Cached { _rocket: step.rocket.clone(), label: step.label.clone(), shift: step.shift, bytes, seen: generation });
            }
        }
        if sweep {
            self.entries.retain(|_, c| c.seen == generation);
        }
        Ok(())
    }

    fn bytes(&self, step: &HistoryStep) -> Result<&[u8], String> {
        self.entries.get(&key(step)).map(|c| c.bytes.as_slice()).ok_or_else(|| "a history step was not encoded".to_string())
    }
}

/// Gives `doc`, just opened, the undo history saved for it if the file is still what that save wrote ([`Document::file_hash`]); returns whether it did.
/// A history for another version is left alone; an unreadable one is deleted.
pub fn apply_saved(doc: &mut Document, dir: &Path) -> bool {
    let Some(hash) = doc.file_hash() else { return false };
    let Some(file) = file_for(dir, &doc.rocket().info.id) else { return false };
    let Ok(bytes) = std::fs::read(&file) else { return false };
    match decode_file(&bytes) {
        Ok(body) if body.saved_hash == hash => {
            doc.set_history(body.history.into_history());
            log::info!("restored the undo history of {} from {}", doc.title(), file.display());
            true
        }
        Ok(_) | Err(FormatError::NeedsNewer { .. }) => false,
        Err(e) => {
            log::warn!("discarding the undo history {}: {e}", file.display());
            let _ = std::fs::remove_file(&file);
            false
        }
    }
}

/// Removes the history files of `dir` nobody has touched for `max_age`.
pub fn prune(dir: &Path, max_age: Duration) {
    let Ok(read) = std::fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for entry in read.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != EXTENSION) {
            continue;
        }
        let age = entry.metadata().and_then(|m| m.modified()).ok().and_then(|modified| now.duration_since(modified).ok());
        if age.is_some_and(|age| age > max_age) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recovery::Recovery;
    use bowshock_model::{materials, MaterialId, MaterialKind, NoseShape, PartKind, SaveInfo};

    fn nose() -> PartKind {
        PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }
    }

    fn tube(length: f64) -> PartKind {
        PartKind::BodyTube { length, diameter: 0.1 }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bowshock-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn stamp() -> SaveInfo<'static> {
        SaveInfo { app_version: "1.0.0", now: "2026-12-06T18:21:34Z", ..SaveInfo::default() }
    }

    fn labels(steps: &[HistoryStep]) -> Vec<&str> {
        steps.iter().map(|s| s.label.as_str()).collect()
    }

    #[test]
    fn fnv1a_matches_the_published_vectors() {
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }

    fn carried_copy(key: &str, density: f64) -> MaterialCopy {
        MaterialCopy {
            key: key.to_string(),
            name: "Carried stock".to_string(),
            density,
            kind: MaterialKind::Bulk,
            default_wall: 0.002,
            shear_modulus: 1.0e9,
            shear_source: "test".to_string(),
        }
    }

    /// The key of the first entry of a file's body, and its value.
    fn first_entry(file: &[u8], magic: &[u8; 8]) -> (String, ciborium::Value) {
        let body: ciborium::Value = ciborium::from_reader(read_container(file, magic).unwrap().body.as_slice()).unwrap();
        let ciborium::Value::Map(mut entries) = body else { panic!("the body is a map") };
        let (key, value) = entries.remove(0);
        (key.into_text().unwrap(), value)
    }

    #[test]
    fn the_materials_entry_registers_them_before_the_entries_after_it_are_read() {
        #[derive(Deserialize)]
        struct Probe {
            #[serde(default, rename = "materials", deserialize_with = "register_materials_entry")]
            _materials: (),
            material: MaterialId,
        }
        // A body that names a material this process has never seen.
        let carried = carried_copy("test:history-probe", 1234.0);
        assert!(MaterialId::from_key(&carried.key).is_none());
        let body = |entry: Option<&MaterialCopy>, key: &str| {
            let mut out = Vec::new();
            map_head(&mut out, if entry.is_some() { 2 } else { 1 });
            if let Some(copy) = entry {
                put(&mut out, "materials").unwrap();
                put(&mut out, std::slice::from_ref(copy)).unwrap();
            }
            put(&mut out, "material").unwrap();
            put(&mut out, key).unwrap();
            out
        };
        assert!(ciborium::from_reader::<Probe, _>(body(None, &carried.key).as_slice()).is_err(), "unknown without the entry");
        // With the entry first, it is registered by the time the key is read.
        let probe: Probe = ciborium::from_reader(body(Some(&carried), &carried.key).as_slice()).unwrap();
        assert_eq!(probe.material.material().density, 1234.0);
        assert!(MaterialId::from_key(&carried.key).is_some());
        // A body with no entry still reads when its keys are the built-in ones (an older file).
        let builtin = materials()[0].id;
        let probe: Probe = ciborium::from_reader(body(None, &MaterialCopy::from(builtin.material()).key).as_slice()).unwrap();
        assert_eq!(probe.material, builtin);
    }

    #[test]
    fn a_history_file_starts_with_the_carried_materials_and_reads_without_them() {
        let carried = carried_copy("test:history-carried", 777.0);
        bowshock_model::register_materials(std::slice::from_ref(&carried));
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        let tube_id = doc.rocket().parts()[1].id;
        doc.edit("Carried stock", |r| r.set_material(tube_id, MaterialId::from_key(&carried.key).unwrap()));
        let history = doc.history();
        let mut cache = StepCache::default();
        cache.sync(&history, true).unwrap();
        let file = encode_file(7, &history, &cache).unwrap();

        let (key, value) = first_entry(&file, MAGIC);
        assert_eq!(key, "materials");
        let copies: Vec<MaterialCopy> = value.deserialized().unwrap();
        assert!(copies.contains(&carried));
        let back = decode_file(&file).unwrap().history.into_history();
        assert_eq!(labels(&back.undo), labels(&history.undo));

        // The same body without the entry (what an older build wrote) still reads.
        let body: ciborium::Value = ciborium::from_reader(read_container(&file, MAGIC).unwrap().body.as_slice()).unwrap();
        let ciborium::Value::Map(mut entries) = body else { panic!("the body is a map") };
        entries.remove(0);
        let mut bytes = Vec::new();
        ciborium::into_writer(&ciborium::Value::Map(entries), &mut bytes).unwrap();
        let bare = write_container(MAGIC, FORMAT, &Meta::default(), None, &bytes);
        let back = decode_file(&bare).unwrap();
        assert_eq!(back.saved_hash, 7);
        assert_eq!(labels(&back.history.into_history().undo), labels(&history.undo));
    }

    #[test]
    fn heads_are_the_shortest_cbor_form() {
        let head = |major, n| {
            let mut out = Vec::new();
            super::head(&mut out, major, n);
            out
        };
        assert_eq!(head(4, 0), [0x80]);
        assert_eq!(head(4, 23), [0x97]);
        assert_eq!(head(4, 24), [0x98, 24]);
        assert_eq!(head(4, 255), [0x98, 255]);
        assert_eq!(head(4, 256), [0x99, 1, 0]);
        assert_eq!(head(4, 70_000), [0x9a, 0, 1, 0x11, 0x70]);
        assert_eq!(head(5, 5), [0xa5]);
        // They agree with the encoder's own.
        for n in [0usize, 7, 23, 24, 200, 300, 70_000] {
            let mut ours = Vec::new();
            array_head(&mut ours, n);
            let mut theirs = Vec::new();
            ciborium::into_writer(&ciborium::Value::Array(vec![ciborium::Value::Null; n]), &mut theirs).unwrap();
            assert_eq!(&theirs[..ours.len()], ours.as_slice(), "array of {n}");
        }
    }

    #[test]
    fn a_stored_history_reads_back_and_the_cache_encodes_each_step_once() {
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        doc.edit("Longer", |r| {
            let id = r.parts()[1].id;
            r.set_kind(id, tube(0.6));
        });
        doc.edit("Describe", |r| r.info.description = "A test rocket".to_string());
        doc.undo();
        let history = doc.history();

        let mut cache = StepCache::default();
        cache.sync(&history, true).unwrap();
        let first = cache.bytes(&history.undo[0]).unwrap().as_ptr();
        let file = encode_file(0xfeed, &history, &cache).unwrap();
        cache.sync(&history, true).unwrap();
        assert_eq!(cache.bytes(&history.undo[0]).unwrap().as_ptr(), first, "a step already encoded is not encoded again");
        assert_eq!(encode_file(0xfeed, &history, &cache).unwrap(), file);

        let body = decode_file(&file).unwrap();
        assert_eq!(body.saved_hash, 0xfeed);
        let back = body.history.into_history();
        assert_eq!((labels(&back.undo), labels(&back.redo)), (labels(&history.undo), labels(&history.redo)));
        for (a, b) in back.undo.iter().chain(&back.redo).zip(history.undo.iter().chain(&history.redo)) {
            assert_eq!(a.rocket, b.rocket);
            assert_eq!(a.shift.to_bits(), b.shift.to_bits());
        }
        // The description edit's snapshot kept its info (it is stored beside the rocket).
        assert_eq!(back.redo[0].label, "Describe");
        assert_eq!(back.redo[0].rocket.info.description, "A test rocket");
        assert_eq!(back.undo[2].rocket.info.description, "");

        // A step whose label changes is encoded again; a sweep forgets steps the history no longer holds.
        let mut relabelled = history.clone();
        relabelled.undo[0].label = "Renamed".to_string();
        cache.sync(&relabelled, true).unwrap();
        assert_ne!(cache.bytes(&relabelled.undo[0]).unwrap().as_ptr(), first);
        assert_eq!(cache.entries.len(), history.undo.len() + history.redo.len());
        cache.sync(&History::default(), true).unwrap();
        assert!(cache.entries.is_empty());
    }

    #[test]
    fn a_saved_history_comes_back_with_the_file_it_was_saved_with() {
        let dir = temp_dir("saved");
        let history_dir = dir.join("history");
        let path = dir.join("rocket.bowshock");

        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        doc.save_as(&path, &stamp()).unwrap();
        doc.edit("Longer", |r| {
            let id = r.parts()[1].id;
            r.set_kind(id, tube(0.6));
        });
        doc.edit("Rename", |r| r.name = "Alpha".to_string());
        doc.save(&stamp()).unwrap();
        let mut recovery = Recovery::new(None, Some(history_dir.clone()));
        recovery.save_history(&doc);
        recovery.flush();
        let id = doc.rocket().info.id.clone();
        assert!(history_dir.join(format!("{id}.bowhist")).exists());

        // Reopened, the file is what this computer saved: the history is back, and undo goes through the saves.
        let mut reopened = Document::open(&path).unwrap();
        assert!(!reopened.can_undo());
        assert!(apply_saved(&mut reopened, &history_dir));
        assert!(!reopened.is_dirty() && reopened.can_undo() && !reopened.can_redo());
        assert_eq!(reopened.undo_label(), Some("Rename"));
        assert_eq!(reopened.undo().as_deref(), Some("Rename"));
        assert_eq!(reopened.undo().as_deref(), Some("Longer"));
        assert_eq!(reopened.rocket().parts()[1].kind.length(), 0.5);
        assert_eq!(reopened.undo().as_deref(), Some("Add tube"));
        assert_eq!(reopened.undo().as_deref(), Some("Add nose"));
        assert_eq!(reopened.undo(), None);
        assert_eq!(reopened.rocket().info.id, id, "undoing past the first save keeps the document's id");
        assert_eq!(reopened.redo().as_deref(), Some("Add nose"));

        // The file changed elsewhere (another save of it, here by a second document): its bytes are not the saved ones.
        let mut elsewhere = Document::open(&path).unwrap();
        elsewhere.edit("Longer still", |r| {
            let id = r.parts()[1].id;
            r.set_kind(id, tube(0.9));
        });
        elsewhere.save(&SaveInfo { now: "2026-12-07T08:00:00Z", ..stamp() }).unwrap();
        let mut changed = Document::open(&path).unwrap();
        assert!(!apply_saved(&mut changed, &history_dir));
        assert!(!changed.can_undo() && !changed.can_redo());
        assert!(history_dir.join(format!("{id}.bowhist")).exists(), "a history for another version of the file is left alone");

        // A document that was never opened or saved has nothing to look up; neither has an unreadable history.
        assert!(!apply_saved(&mut Document::default(), &history_dir));
        std::fs::write(history_dir.join(format!("{id}.bowhist")), b"not a history").unwrap();
        let mut again = Document::open(&path).unwrap();
        assert!(!apply_saved(&mut again, &history_dir));
        assert!(!history_dir.join(format!("{id}.bowhist")).exists(), "an unreadable history is deleted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saving_a_history_needs_a_dir_a_path_an_id_and_a_hash() {
        let dir = temp_dir("needs");
        let history_dir = dir.join("history");
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());

        // No directory, no thread, no file.
        let mut none = Recovery::new(None, None);
        none.save_history(&doc);
        none.flush();
        // Never saved: no path, no id, no hash.
        let mut recovery = Recovery::new(None, Some(history_dir.clone()));
        recovery.save_history(&doc);
        recovery.flush();
        assert!(!history_dir.exists());
        // Saved: all four.
        doc.save_as(&dir.join("a.bowshock"), &stamp()).unwrap();
        recovery.save_history(&doc);
        recovery.flush();
        assert_eq!(std::fs::read_dir(&history_dir).unwrap().count(), 1);

        // A history with nothing in it removes the file instead of writing an empty one.
        let fresh = Document::open(&dir.join("a.bowshock")).unwrap();
        assert!(fresh.history().undo.is_empty());
        recovery.save_history(&fresh);
        recovery.flush();
        assert_eq!(std::fs::read_dir(&history_dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_id_that_is_not_a_plain_name_has_no_history_file() {
        let dir = Path::new("/h");
        assert_eq!(file_for(dir, "0123abcd"), Some(PathBuf::from("/h/0123abcd.bowhist")));
        assert_eq!(file_for(dir, ""), None);
        assert_eq!(file_for(dir, "../x"), None);
        assert_eq!(file_for(dir, "a/b"), None);
        assert_eq!(file_for(dir, &"a".repeat(65)), None);
    }

    #[test]
    fn prune_removes_only_old_history_files() {
        let dir = temp_dir("prune");
        let old = dir.join("old.bowhist");
        let fresh = dir.join("fresh.bowhist");
        let other = dir.join("old.txt");
        for file in [&old, &fresh, &other] {
            std::fs::write(file, b"x").unwrap();
        }
        let long_ago = SystemTime::now() - Duration::from_secs(100 * 24 * 60 * 60);
        for file in [&old, &other] {
            std::fs::File::options().write(true).open(file).unwrap().set_modified(long_ago).unwrap();
        }
        prune(&dir, KEEP);
        assert!(!old.exists() && fresh.exists() && other.exists());
        prune(&dir.join("missing"), KEEP);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn encode_history_and_step_summaries_round_trip() {
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        doc.edit("Rename", |r| r.name = "Beta".to_string());
        doc.undo();
        let history = doc.history();
        let expected = vec!["undo: Add nose".to_string(), "undo: Add tube".to_string(), "redo: Rename".to_string()];
        assert_eq!(step_summaries(&history), expected);
        let bytes = encode_history(fnv1a(&doc.rocket().to_bytes()), &history).unwrap();
        assert_eq!(decode_step_summaries(&bytes).unwrap(), expected);
    }
}
