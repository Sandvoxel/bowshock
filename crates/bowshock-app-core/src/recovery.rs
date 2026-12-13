//! Crash recovery: while a document has unsaved changes, [`Recovery::update`] hands it to a writer thread that writes `<recovery dir>/<pid>-<time>.bowrec`
//! atomically (see [`crate::history`]); [`orphans`] lists files whose process is gone, held by an exclusive `<same>.lock`, and [`restore`] revives one.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use bowshock_model::{read_container, write_container, FormatError, Meta, Rocket, FORMAT};
use serde::Deserialize;

use crate::document::{AssemblyDoc, Document, History};
use crate::history::{self, StepCache, StoredHistory, StoredStep};
use crate::library::write_atomic;

/// The magic of a recovery file.
const MAGIC: &[u8; 8] = b"BOWSHREC";
/// File extension of a recovery file (no dot).
pub const EXTENSION: &str = "bowrec";

/// The recovery file's body as it is read back.
#[derive(Deserialize)]
struct RecoveryBody {
    /// First in the file: registers the carried materials before the rockets that use them are read (see [`history::put_materials`]).
    #[serde(default, rename = "materials", deserialize_with = "history::register_materials_entry")]
    _materials: (),
    title: String,
    path: Option<PathBuf>,
    assembly: Option<AssemblyDoc>,
    current: StoredStep,
    history: StoredHistory,
}

/// What the writer is asked for.
enum Msg {
    /// Write the recovery file.
    Snapshot(Box<Snapshot>),
    /// Write a saved document's local history.
    History(Box<HistorySave>),
    /// Remove the recovery file.
    Discard,
    /// Answer once everything before this has been done.
    Flush(Sender<()>),
    /// Finish; `remove_lock` also removes the lock file (a normal quit; a crash leaves it).
    Stop { remove_lock: bool },
}

/// The document as of one action.
struct Snapshot {
    title: String,
    path: Option<PathBuf>,
    assembly: Option<AssemblyDoc>,
    current: Rocket,
    history: History,
}

struct HistorySave {
    file: PathBuf,
    saved_hash: u64,
    history: History,
}

struct WriterHandle {
    tx: Sender<Msg>,
    thread: JoinHandle<()>,
}

/// The crash-recovery file and local history writer of one app. See the module docs.
pub struct Recovery {
    recovery_dir: Option<PathBuf>,
    history_dir: Option<PathBuf>,
    writer: Option<WriterHandle>,
    /// The writer thread could not be started (reported once); nothing is written this run.
    spawn_failed: bool,
}

impl fmt::Debug for Recovery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Recovery")
            .field("recovery_dir", &self.recovery_dir)
            .field("history_dir", &self.history_dir)
            .field("running", &self.writer.is_some())
            .finish()
    }
}

impl Recovery {
    /// A writer for `recovery_dir` (the crash-recovery files) and `history_dir` (the local undo histories); `None` switches that
    /// part off. The thread is started by the first thing it is asked to write.
    pub fn new(recovery_dir: Option<PathBuf>, history_dir: Option<PathBuf>) -> Self {
        Recovery { recovery_dir, history_dir, writer: None, spawn_failed: false }
    }

    fn writer(&mut self) -> Option<&Sender<Msg>> {
        if self.writer.is_none() && !self.spawn_failed {
            let dir = self.recovery_dir.clone();
            let (tx, rx) = mpsc::channel();
            match thread::Builder::new().name("bowshock-recovery".to_string()).spawn(move || run(&rx, dir)) {
                Ok(thread) => self.writer = Some(WriterHandle { tx, thread }),
                Err(e) => {
                    log::warn!("could not start the crash-recovery writer: {e}");
                    self.spawn_failed = true;
                }
            }
        }
        self.writer.as_ref().map(|w| &w.tx)
    }

    fn send(&mut self, msg: Msg) {
        if let Some(tx) = self.writer() {
            // The writer is gone only if it panicked; there is nothing more to do for the user's work than keep editing.
            let _ = tx.send(msg);
        }
    }

    /// Hands the document to the writer as of now: the recovery file will hold it (and replaces any older one). Call it when the
    /// document has unsaved changes and changed; it copies the rocket and shares the history's snapshots, then returns.
    pub fn update(&mut self, doc: &Document, assembly: Option<&AssemblyDoc>) {
        if self.recovery_dir.is_none() {
            return;
        }
        let snapshot = Snapshot {
            title: doc.title(),
            path: doc.path().map(Path::to_path_buf),
            assembly: assembly.cloned(),
            current: doc.rocket().clone(),
            history: doc.history(),
        };
        self.send(Msg::Snapshot(Box::new(snapshot)));
    }

    /// Removes the recovery file (the document has nothing unsaved now). The writer and its lock stay.
    pub fn discard(&mut self) {
        if let Some(w) = &self.writer {
            let _ = w.tx.send(Msg::Discard);
        }
    }

    /// A normal quit: removes the recovery file and the lock, and stops the writer after it has written everything asked of it.
    pub fn shutdown(&mut self) {
        if let Some(w) = self.writer.take() {
            let _ = w.tx.send(Msg::Discard);
            let _ = w.tx.send(Msg::Stop { remove_lock: true });
            let _ = w.thread.join();
        }
    }

    /// Blocks until the writer has done everything asked of it so far (the newest [`update`](Self::update) is on disk). For tests.
    pub fn flush(&mut self) {
        let Some(w) = &self.writer else { return };
        let (ack, done) = mpsc::channel();
        if w.tx.send(Msg::Flush(ack)).is_ok() {
            let _ = done.recv();
        }
    }

    /// Writes `doc`'s undo history for the next time its file is opened ([`crate::history::apply_saved`]); call after a successful save.
    /// Does nothing without a history directory, or for a document with no path, id or file hash.
    pub fn save_history(&mut self, doc: &Document) {
        let Some(dir) = &self.history_dir else { return };
        let (Some(_), Some(saved_hash)) = (doc.path(), doc.file_hash()) else { return };
        let Some(file) = history::file_for(dir, &doc.rocket().info.id) else { return };
        self.send(Msg::History(Box::new(HistorySave { file, saved_hash, history: doc.history() })));
    }
}

impl Drop for Recovery {
    /// Stops the writer after it has written what it was given, but leaves the recovery file and the lock file on disk: what is
    /// left after a crash (the lock is released when the writer's file closes).
    fn drop(&mut self) {
        if let Some(w) = self.writer.take() {
            drop(w.tx);
            let _ = w.thread.join();
        }
    }
}

/// The lock file beside a recovery file.
fn lock_path(rec: &Path) -> PathBuf {
    let mut name = rec.as_os_str().to_owned();
    name.push(".lock");
    PathBuf::from(name)
}

/// The writer's own recovery file and the lock that says its process lives.
struct Session {
    rec: PathBuf,
    lock_path: PathBuf,
    lock: File,
}

/// A number no earlier call in this process returned and not below the clock: names sessions.
fn unique_nanos() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX));
    let mut last = LAST.load(Ordering::Relaxed);
    loop {
        let next = now.max(last.saturating_add(1));
        match LAST.compare_exchange_weak(last, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next,
            Err(seen) => last = seen,
        }
    }
}

fn open_session(dir: &Path) -> io::Result<Session> {
    fs::create_dir_all(dir)?;
    let rec = dir.join(format!("{}-{}.{EXTENSION}", std::process::id(), unique_nanos()));
    let lock_path = lock_path(&rec);
    // The lock first: a recovery file without one counts as abandoned.
    let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&lock_path)?;
    lock.try_lock().map_err(io::Error::from)?;
    Ok(Session { rec, lock_path, lock })
}

/// The writer thread: takes what it is sent, newest snapshot only.
fn run(rx: &Receiver<Msg>, recovery_dir: Option<PathBuf>) {
    let mut writer = Writer { recovery_dir, session: None, session_failed: false, cache: StepCache::default(), last_error: None };
    while let Ok(first) = rx.recv() {
        let mut batch = vec![first];
        while let Ok(more) = rx.try_recv() {
            batch.push(more);
        }
        // A snapshot is pointless when a later one, or a discard, follows in the same batch.
        let mut superseded = false;
        let mut keep = vec![true; batch.len()];
        for (i, msg) in batch.iter().enumerate().rev() {
            match msg {
                Msg::Snapshot(_) => {
                    keep[i] = !superseded;
                    superseded = true;
                }
                Msg::Discard => superseded = true,
                _ => {}
            }
        }
        for (msg, keep) in batch.into_iter().zip(keep) {
            match msg {
                Msg::Snapshot(snapshot) if keep => {
                    let result = writer.write_snapshot(&snapshot);
                    writer.note(result);
                }
                Msg::Snapshot(_) => {}
                Msg::History(save) => {
                    let result = writer.write_history(&save);
                    writer.note(result);
                }
                Msg::Discard => writer.discard(),
                Msg::Flush(ack) => {
                    let _ = ack.send(());
                }
                Msg::Stop { remove_lock } => {
                    writer.stop(remove_lock);
                    return;
                }
            }
        }
    }
}

struct Writer {
    recovery_dir: Option<PathBuf>,
    session: Option<Session>,
    /// Starting the session failed (reported once): no recovery file this run.
    session_failed: bool,
    cache: StepCache,
    /// The last failure reported, so a full disk is said once, not after every action.
    last_error: Option<String>,
}

impl Writer {
    fn note(&mut self, result: Result<(), String>) {
        match result {
            Ok(()) => self.last_error = None,
            Err(e) => {
                if self.last_error.as_deref() != Some(e.as_str()) {
                    log::warn!("{e}");
                    self.last_error = Some(e);
                }
            }
        }
    }

    /// The recovery file this process writes, starting the session on first use; `None` when there is no directory or the session
    /// could not start.
    fn rec_path(&mut self) -> Result<Option<PathBuf>, String> {
        let Some(dir) = &self.recovery_dir else { return Ok(None) };
        if let Some(session) = &self.session {
            return Ok(Some(session.rec.clone()));
        }
        if self.session_failed {
            return Ok(None);
        }
        match open_session(dir) {
            Ok(session) => {
                let rec = session.rec.clone();
                log::info!("crash recovery file started: {}", rec.display());
                self.session = Some(session);
                Ok(Some(rec))
            }
            Err(e) => {
                self.session_failed = true;
                Err(format!("could not start crash recovery in {}: {e}", dir.display()))
            }
        }
    }

    fn write_snapshot(&mut self, snapshot: &Snapshot) -> Result<(), String> {
        let Some(rec) = self.rec_path()? else { return Ok(()) };
        self.cache.sync(&snapshot.history, true)?;
        let mut body = Vec::new();
        history::map_head(&mut body, 6);
        history::put_materials(&mut body)?;
        history::put(&mut body, "title")?;
        history::put(&mut body, &snapshot.title)?;
        history::put(&mut body, "path")?;
        // A path that is not UTF-8 cannot be written as it is; the lossy form still names the document.
        history::put(&mut body, &snapshot.path.as_ref().map(|p| p.to_string_lossy().into_owned()))?;
        history::put(&mut body, "assembly")?;
        history::put(&mut body, &snapshot.assembly)?;
        history::put(&mut body, "current")?;
        history::put_step(&mut body, &snapshot.current, "", 0.0)?;
        history::put(&mut body, "history")?;
        history::put_history(&mut body, &snapshot.history, &self.cache)?;
        let bytes = write_container(MAGIC, FORMAT, &Meta::default(), None, &body);
        write_atomic(&rec, &bytes).map_err(|e| format!("could not write {}: {e}", rec.display()))
    }

    fn write_history(&mut self, save: &HistorySave) -> Result<(), String> {
        if save.history.undo.is_empty() && save.history.redo.is_empty() {
            // Nothing to keep; an older history of the file would only be stale.
            let _ = fs::remove_file(&save.file);
            return Ok(());
        }
        self.cache.sync(&save.history, false)?;
        let bytes = history::encode_file(save.saved_hash, &save.history, &self.cache)?;
        write_atomic(&save.file, &bytes).map_err(|e| format!("could not write {}: {e}", save.file.display()))
    }

    fn discard(&self) {
        if let Some(session) = &self.session {
            if fs::remove_file(&session.rec).is_ok() {
                log::info!("crash recovery file discarded: {}", session.rec.display());
            }
        }
    }

    fn stop(&mut self, remove_lock: bool) {
        if let (true, Some(session)) = (remove_lock, self.session.take()) {
            let Session { lock_path, lock, .. } = session;
            // Closed first: a file that is open cannot be removed everywhere.
            drop(lock);
            let _ = fs::remove_file(lock_path);
        }
    }
}

/// Whether the process that wrote `rec` is gone: its lock file is missing or can be locked (the probe lock is released at once).
fn abandoned(rec: &Path) -> bool {
    match OpenOptions::new().read(true).write(true).open(lock_path(rec)) {
        Ok(lock) => lock.try_lock().is_ok(),
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

fn remove_with_lock(rec: &Path) {
    let _ = fs::remove_file(rec);
    let _ = fs::remove_file(lock_path(rec));
}

/// The recovery files in `dir` whose process is gone (a crash, a kill, a power cut), oldest first. A file that cannot be read is
/// deleted and not listed; one written by a newer Bowshock is not listed and left alone.
pub fn orphans(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<(SystemTime, PathBuf)> = Vec::new();
    for entry in read.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != EXTENSION) || !abandoned(&path) {
            continue;
        }
        let readable = fs::read(&path).map_err(|e| e.to_string()).and_then(|bytes| match read_container(&bytes, MAGIC) {
            Ok(_) => Ok(true),
            Err(FormatError::NeedsNewer { .. }) => Ok(false),
            Err(e) => Err(e.to_string()),
        });
        match readable {
            Ok(true) => found.push((entry.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH), path)),
            Ok(false) => {}
            Err(e) => {
                log::warn!("discarding the unreadable recovery file {}: {e}", path.display());
                remove_with_lock(&path);
            }
        }
    }
    found.sort();
    found.into_iter().map(|(_, path)| path).collect()
}

/// Why a recovery file could not be read, and whether it should be kept (it is from a newer Bowshock).
struct Unreadable {
    why: String,
    keep: bool,
}

fn read_recovery(path: &Path) -> Result<(Document, Option<AssemblyDoc>, String), Unreadable> {
    let bad = |e: &dyn fmt::Display| Unreadable { why: e.to_string(), keep: false };
    let bytes = fs::read(path).map_err(|e| bad(&e))?;
    let container = read_container(&bytes, MAGIC).map_err(|e| Unreadable { keep: matches!(e, FormatError::NeedsNewer { .. }), why: e.to_string() })?;
    let body: RecoveryBody = ciborium::from_reader(container.body.as_slice()).map_err(|e| bad(&e))?;
    let rocket = body.current.into_rocket();
    let doc = Document::restored(rocket, body.path, body.history.into_history());
    Ok((doc, body.assembly, body.title))
}

/// Reads the recovery file `path` back into a dirty document (plus its assembly session and title), then deletes it and its lock; an unreadable file is deleted too.
/// Errors when the file cannot be read or a running Bowshock uses it.
pub fn restore(path: &Path) -> Result<(Document, Option<AssemblyDoc>, String), String> {
    // Taking the lock keeps a second launch from restoring the same file, and a live session's file from being taken.
    let lock = OpenOptions::new().read(true).write(true).open(lock_path(path)).ok();
    if lock.as_ref().is_some_and(|l| l.try_lock().is_err()) {
        return Err("another Bowshock is using it".to_string());
    }
    let result = read_recovery(path);
    drop(lock);
    match result {
        Ok(restored) => {
            remove_with_lock(path);
            log::info!("restored unsaved work from {} (\"{}\")", path.display(), restored.2);
            Ok(restored)
        }
        Err(e) => {
            if !e.keep {
                log::warn!("discarding the unreadable recovery file {}: {}", path.display(), e.why);
                remove_with_lock(path);
            }
            Err(e.why)
        }
    }
}

/// Rocket and undo history extracted from a crash-recovery file without consuming it.
#[derive(Debug, Clone)]
pub struct RecoveryBundle {
    pub rocket: Rocket,
    pub rocket_bowshock: Vec<u8>,
    pub history_bowhist: Vec<u8>,
    pub undo_steps: Vec<String>,
}

/// Non-destructively reads `path` into native `.bowshock` + `.bowhist` bytes and undo step summaries.
pub fn read_bundle(path: &Path) -> Result<RecoveryBundle, String> {
    let (doc, _, _) = read_recovery(path).map_err(|e| e.why)?;
    let rocket = doc.rocket().clone();
    let rocket_bowshock = rocket.to_bytes();
    let hist = doc.history();
    let undo_steps = history::step_summaries(&hist);
    let history_bowhist = history::encode_history(history::fnv1a(&rocket_bowshock), &hist)?;
    Ok(RecoveryBundle { rocket, rocket_bowshock, history_bowhist, undo_steps })
}

/// Non-destructively reads the newest abandoned crash-recovery file in `dir`, if any.
pub fn latest_bundle(dir: &Path) -> Option<RecoveryBundle> {
    orphans(dir).into_iter().rev().find_map(|path| read_bundle(&path).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{AssemblyId, MaterialCopy, MaterialId, MaterialKind, NoseShape, PartKind};
    use ciborium::Value;

    fn nose() -> PartKind {
        PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }
    }

    fn tube(length: f64) -> PartKind {
        PartKind::BodyTube { length, diameter: 0.1 }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bowshock-recovery-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The files of `dir` with this extension, by name.
    fn files(dir: &Path, extension: &str) -> Vec<PathBuf> {
        let mut found: Vec<PathBuf> =
            fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == extension)).collect();
        found.sort();
        found
    }

    /// A document with four edits, one of them undone.
    fn edited() -> Document {
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        doc.edit("Longer", |r| {
            let id = r.parts()[1].id;
            r.set_kind(id, tube(0.6));
        });
        doc.edit("Rename", |r| r.name = "Alpha".to_string());
        doc.undo();
        doc
    }

    fn labels(doc: &Document) -> (Vec<String>, Vec<String>) {
        let h = doc.history();
        (h.undo.iter().map(|s| s.label.clone()).collect(), h.redo.iter().map(|s| s.label.clone()).collect())
    }

    #[test]
    fn a_crash_leaves_a_file_that_restores_the_edited_document_with_its_history() {
        let dir = temp_dir("crash");
        let doc = edited();
        let mut recovery = Recovery::new(Some(dir.clone()), None);
        recovery.update(&doc, None);
        recovery.flush();
        let recs = files(&dir, "bowrec");
        assert_eq!(recs.len(), 1);
        assert_eq!(files(&dir, "lock").len(), 1, "the lock sits beside it");
        // While its process lives, the file is not abandoned.
        assert!(orphans(&dir).is_empty());
        assert!(restore(&recs[0]).is_err(), "nor can it be restored");
        assert!(recs[0].exists());

        // No shutdown: a crash. The files stay and the lock is gone.
        drop(recovery);
        assert_eq!(files(&dir, "bowrec"), recs);
        assert_eq!(orphans(&dir), recs);

        let (restored, assembly, title) = restore(&recs[0]).unwrap();
        assert!(assembly.is_none());
        assert_eq!(title, doc.title());
        assert!(restored.is_dirty());
        assert_eq!(restored.rocket(), doc.rocket());
        assert_eq!(labels(&restored), labels(&doc));
        assert_eq!(restored.undo_label(), Some("Longer"));
        assert_eq!(restored.redo_label(), Some("Rename"));
        let (a, b) = (restored.history(), doc.history());
        for (x, y) in a.undo.iter().chain(&a.redo).zip(b.undo.iter().chain(&b.redo)) {
            assert_eq!(x.rocket, y.rocket);
        }
        assert!(files(&dir, "bowrec").is_empty() && files(&dir, "lock").is_empty(), "restoring consumes the files");

        // The restored document is itself undoable all the way back.
        let mut restored = restored;
        assert_eq!(restored.undo().as_deref(), Some("Longer"));
        assert_eq!(restored.undo().as_deref(), Some("Add tube"));
        assert_eq!(restored.undo().as_deref(), Some("Add nose"));
        assert_eq!(restored.undo(), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_newest_of_many_updates_is_what_is_written() {
        let dir = temp_dir("newest");
        let mut doc = Document::default();
        let mut recovery = Recovery::new(Some(dir.clone()), None);
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        for n in 1..=30 {
            doc.edit("Rename", |r| r.name = format!("Rocket {n}"));
            recovery.update(&doc, None);
        }
        recovery.flush();
        drop(recovery);
        let recs = orphans(&dir);
        assert_eq!(recs.len(), 1);
        let (restored, _, _) = restore(&recs[0]).unwrap();
        assert_eq!(restored.rocket().name, "Rocket 30");
        assert_eq!(restored.history().undo.len(), 31);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_recovery_file_starts_with_the_carried_materials_and_reads_without_them() {
        let dir = temp_dir("materials");
        let carried = MaterialCopy {
            key: "test:recovery-carbon".to_string(),
            name: "Carried carbon".to_string(),
            density: 1500.0,
            kind: MaterialKind::Bulk,
            default_wall: 0.002,
            shear_modulus: 4.0e9,
            shear_source: "test".to_string(),
        };
        // As a file that carried a material this build lacks would have registered it.
        bowshock_model::register_materials(std::slice::from_ref(&carried));
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        let tube_id = doc.rocket().parts()[1].id;
        doc.edit("Carried carbon", |r| assert!(r.set_material(tube_id, MaterialId::from_key(&carried.key).unwrap())));

        let mut recovery = Recovery::new(Some(dir.clone()), None);
        recovery.update(&doc, None);
        recovery.flush();
        drop(recovery);
        let rec = orphans(&dir).remove(0);
        let bytes = fs::read(&rec).unwrap();

        // The `materials` entry is written first, and holds the material.
        let body: Value = ciborium::from_reader(read_container(&bytes, MAGIC).unwrap().body.as_slice()).unwrap();
        let Value::Map(entries) = body else { panic!("the body is a map") };
        assert_eq!(entries.len(), 6);
        assert_eq!(entries[0].0.as_text(), Some("materials"));
        let copies: Vec<MaterialCopy> = entries[0].1.deserialized().unwrap();
        assert!(copies.contains(&carried));

        // The same body without the entry (what a build before it wrote) is a second recovery file.
        let mut bare = Vec::new();
        ciborium::into_writer(&Value::Map(entries[1..].to_vec()), &mut bare).unwrap();
        let bare_file = dir.join("1-1.bowrec");
        fs::write(&bare_file, write_container(MAGIC, FORMAT, &Meta::default(), None, &bare)).unwrap();
        assert_eq!(orphans(&dir).len(), 2);

        for file in [&rec, &bare_file] {
            let (restored, _, _) = restore(file).unwrap();
            assert_eq!(restored.rocket(), doc.rocket());
            assert_eq!(restored.rocket().part(tube_id).unwrap().material.material().density, 1500.0);
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_path_and_an_assembly_session_survive() {
        let dir = temp_dir("assembly");
        let mut doc = Document::default();
        doc.replace(edited().rocket().clone(), Some(dir.join("lib").join("bay.bowasm")));
        doc.edit("Rename", |r| r.name = "Bay".to_string());
        let assembly = AssemblyDoc { identity: AssemblyId::random(), version: 3, path: dir.join("lib").join("bay.bowasm") };
        let mut recovery = Recovery::new(Some(dir.clone()), None);
        recovery.update(&doc, Some(&assembly));
        recovery.flush();
        drop(recovery);
        let recs = orphans(&dir);
        let (restored, restored_assembly, title) = restore(&recs[0]).unwrap();
        assert_eq!(restored_assembly, Some(assembly));
        assert_eq!(restored.path(), doc.path());
        assert_eq!(title, "bay");
        assert!(restored.is_dirty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn discard_removes_the_file_and_shutdown_leaves_nothing() {
        let dir = temp_dir("discard");
        let doc = edited();
        let mut recovery = Recovery::new(Some(dir.clone()), None);
        recovery.update(&doc, None);
        recovery.flush();
        assert_eq!(files(&dir, "bowrec").len(), 1);
        // A clean document has no recovery file; the writer and its lock stay for the next change.
        recovery.discard();
        recovery.flush();
        assert!(files(&dir, "bowrec").is_empty());
        assert_eq!(files(&dir, "lock").len(), 1);
        recovery.update(&doc, None);
        recovery.flush();
        assert_eq!(files(&dir, "bowrec").len(), 1);

        // A snapshot followed at once by a discard is never written.
        recovery.update(&doc, None);
        recovery.discard();
        recovery.flush();
        assert!(files(&dir, "bowrec").is_empty());
        recovery.update(&doc, None);
        recovery.flush();

        // A normal quit leaves no trace.
        recovery.shutdown();
        assert!(files(&dir, "bowrec").is_empty() && files(&dir, "lock").is_empty());
        assert!(orphans(&dir).is_empty());
        // The same object starts a new session if it is used again.
        recovery.update(&doc, None);
        recovery.flush();
        assert_eq!(files(&dir, "bowrec").len(), 1);
        drop(recovery);
        assert_eq!(orphans(&dir).len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn two_sessions_in_one_folder_are_told_apart() {
        let dir = temp_dir("two");
        let (a, b) = (edited(), Document::default());
        let mut first = Recovery::new(Some(dir.clone()), None);
        let mut second = Recovery::new(Some(dir.clone()), None);
        first.update(&a, None);
        second.update(&b, None);
        first.flush();
        second.flush();
        assert_eq!(files(&dir, "bowrec").len(), 2);
        assert!(orphans(&dir).is_empty());
        drop(first);
        let left = orphans(&dir);
        assert_eq!(left.len(), 1, "only the dropped one is abandoned");
        assert_eq!(restore(&left[0]).unwrap().0.rocket(), a.rocket());
        drop(second);
        let left = orphans(&dir);
        assert_eq!(left.len(), 1);
        assert_eq!(restore(&left[0]).unwrap().0.rocket(), b.rocket());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_file_is_deleted_and_never_listed_and_a_newer_one_is_kept() {
        let dir = temp_dir("corrupt");
        let mut recovery = Recovery::new(Some(dir.clone()), None);
        recovery.update(&edited(), None);
        recovery.flush();
        drop(recovery);
        let good = files(&dir, "bowrec").remove(0);
        let bytes = fs::read(&good).unwrap();
        // Garbage, a recognisable header with nothing behind it, and a good file cut short; no lock beside any of them.
        fs::write(dir.join("1-1.bowrec"), b"garbage").unwrap();
        fs::write(dir.join("1-2.bowrec"), b"BOWSHREC").unwrap();
        fs::write(dir.join("1-3.bowrec"), &bytes[..bytes.len() / 2]).unwrap();
        // A file from a newer Bowshock (it requires file format 1.9).
        let mut newer = bytes.clone();
        newer[14..16].copy_from_slice(&9u16.to_le_bytes());
        let newer_file = dir.join("1-4.bowrec");
        fs::write(&newer_file, &newer).unwrap();

        assert_eq!(orphans(&dir), vec![good.clone()]);
        let mut expected = vec![good.clone(), newer_file.clone()];
        expected.sort();
        assert_eq!(files(&dir, "bowrec"), expected);

        // Restoring an unreadable file says why and deletes it; a newer one says why and stays.
        fs::write(dir.join("1-5.bowrec"), b"garbage").unwrap();
        assert!(restore(&dir.join("1-5.bowrec")).is_err());
        assert!(!dir.join("1-5.bowrec").exists());
        let why = restore(&newer_file).unwrap_err();
        assert!(why.contains("1.9"), "{why}");
        assert!(newer_file.exists());
        assert!(restore(&dir.join("missing.bowrec")).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_is_written_without_a_directory() {
        let mut recovery = Recovery::new(None, None);
        recovery.update(&edited(), None);
        recovery.discard();
        recovery.flush();
        recovery.shutdown();
        assert!(recovery.writer.is_none(), "no thread is started for nothing");
    }

    #[test]
    fn latest_bundle_extracts_crashed_rocket_and_history_without_removing_file() {
        let dir = temp_dir("bundle-peek");
        let doc = edited();
        let mut recovery = Recovery::new(Some(dir.clone()), None);
        recovery.update(&doc, None);
        recovery.flush();
        drop(recovery);
        let bundle = latest_bundle(&dir).expect("abandoned recovery bundle");
        assert_eq!(bundle.rocket, *doc.rocket());
        assert_eq!(Rocket::from_bytes(&bundle.rocket_bowshock).unwrap(), *doc.rocket());
        assert_eq!(bundle.undo_steps, vec!["undo: Add nose", "undo: Add tube", "undo: Longer", "redo: Rename"]);
        assert_eq!(history::decode_step_summaries(&bundle.history_bowhist).unwrap(), bundle.undo_steps);
        assert_eq!(files(&dir, "bowrec").len(), 1, "peeking must not consume the recovery file");
        let _ = fs::remove_dir_all(&dir);
    }
}
