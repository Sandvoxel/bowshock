//! The open document: the rocket plus everything about it being a file (path, dirty flag) and its undo history.
//!
//! **Every mutation of the rocket goes through here**, so undo/redo, the dirty flag and the physics refresh (which watches
//! [`Document::revision`]) happen in one place:
//!
//! * [`Document::edit`]: one undo step. The closure mutates a `&mut Rocket`; a step is recorded only if it changed something.
//! * [`Document::edit_merging`]: edits sharing a key coalesce into one step until [`Document::seal`] (the app seals when the
//!   mouse is released), so scrubbing a field or dragging a resize handle is one undo step however many messages it sends.
//! * [`Document::begin_drag`] / [`Document::drag_update`] / [`Document::end_drag`]: a drag that takes parts out of the rocket
//!   and puts them back. The state before the drag is kept whole; cancelling restores it exactly (materials, finishes,
//!   overrides, internals, motors in every configuration), committing records one step.
//!
//! Files are the model's binary format ([`Rocket::to_file`] / [`Rocket::from_file`]: a header with versions, metadata and a
//! thumbnail, then deflated CBOR) with the `.bowshock` extension.
//!
//! The undo steps share their snapshots (`Arc`), so [`Document::history`] hands the whole history to the crash-recovery writer and
//! to the local history store ([`crate::history`], [`crate::recovery`]) without copying a rocket.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bowshock_model::{AssemblyId, Carried, FormatError, FormatVersion, Rocket, SaveInfo, FORMAT};
use serde::{Deserialize, Serialize};

use crate::history::fnv1a;

/// File extension of a Bowshock document (no dot).
pub const EXTENSION: &str = "bowshock";
/// Name shown for a document that has never been saved.
pub const UNTITLED: &str = "untitled";
/// Most steps of history kept.
const MAX_UNDO: usize = 200;

/// A state of the rocket to go back to, and what the edit that left it was called. Steps share their snapshots, so cloning a
/// history copies no rocket.
#[derive(Clone, Debug)]
pub struct HistoryStep {
    /// The rocket as it was.
    pub rocket: Arc<Rocket>,
    /// What the edit that left this state was called.
    pub label: String,
    /// How far the viewport's camera moved along the axis with this step (a fore-end length drag keeps the part's aft end
    /// still on screen); undo moves it back by as much, redo forward again. Metres.
    pub shift: f32,
}

/// A document's undo and redo steps, oldest first (the last of each is the next to undo or redo).
#[derive(Clone, Debug, Default)]
pub struct History {
    /// Steps [`Document::undo`] reverts, the most recent last.
    pub undo: Vec<HistoryStep>,
    /// Steps [`Document::redo`] reapplies, the next last.
    pub redo: Vec<HistoryStep>,
}

/// Why a document could not be opened or saved.
#[derive(Debug)]
pub enum DocError {
    /// Reading or writing the file failed.
    Io(std::io::Error),
    /// The file is not a valid document.
    Format(FormatError),
    /// There is no path to save to (use Save As).
    NoPath,
}

impl fmt::Display for DocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocError::Io(e) => write!(f, "{e}"),
            DocError::Format(e) => write!(f, "{e}"),
            DocError::NoPath => f.write_str("the document has no file yet"),
        }
    }
}

impl std::error::Error for DocError {}

/// The open document. See the module docs.
#[derive(Debug)]
pub struct Document {
    rocket: Rocket,
    path: Option<PathBuf>,
    dirty: bool,
    undo: Vec<HistoryStep>,
    redo: Vec<HistoryStep>,
    revision: u64,
    /// The state before the drag in progress.
    drag: Option<HistoryStep>,
    /// Key of the coalescing run in progress.
    merging: Option<String>,
    /// The format version of the file this document was opened from, when that is newer than this app's own.
    newer: Option<FormatVersion>,
    /// A hash of the bytes last read from or written to `path`.
    file_hash: Option<u64>,
}

impl Default for Document {
    fn default() -> Self {
        Document::new(Rocket::default())
    }
}

/// An assembly document: the document is an assembly opened for editing (see `AssemblyDef::to_rocket`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssemblyDoc {
    /// Which assembly.
    pub identity: AssemblyId,
    /// The version the document was opened at (Save writes the next one).
    pub version: u32,
    /// The file Save writes back to.
    pub path: PathBuf,
}

/// Why Simulate and Analyze are greyed (and what the status strip says if they are asked for) in an assembly document.
pub const NO_FLIGHTS: &str = "An assembly has no flights";

impl Document {
    /// An unsaved document holding `rocket`, with no history.
    pub fn new(rocket: Rocket) -> Self {
        Document {
            rocket,
            path: None,
            dirty: false,
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
            drag: None,
            merging: None,
            newer: None,
            file_hash: None,
        }
    }

    /// Reads the document at `path`.
    pub fn open(path: &Path) -> Result<Self, DocError> {
        let bytes = std::fs::read(path).map_err(DocError::Io)?;
        let opened = Rocket::from_file(&bytes).map_err(DocError::Format)?;
        let mut doc = Document::new(opened.rocket);
        doc.path = Some(path.to_path_buf());
        doc.newer = (opened.version > FORMAT).then_some(opened.version);
        doc.file_hash = Some(fnv1a(&bytes));
        Ok(doc)
    }

    /// A document rebuilt from a crash-recovery file: `rocket` with its `history`, at `path` if it had one. It is dirty (the work
    /// was never saved). Its revision is 1, so a caller that swaps it in for a fresh document (revision 0) sees every derived
    /// view refresh, and the recovery file is written again at once.
    pub fn restored(rocket: Rocket, path: Option<PathBuf>, history: History) -> Document {
        let mut doc = Document::new(rocket);
        doc.path = path;
        doc.dirty = true;
        doc.revision = 1;
        doc.set_history(history);
        doc
    }

    /// The rocket. Read it freely; change it only through the editing methods.
    pub fn rocket(&self) -> &Rocket {
        &self.rocket
    }

    /// Where the document is saved, if it has been.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The file format version the document was opened from, when it is newer than this app writes: saving over the file would drop
    /// what this version does not know, so the app asks for a new file instead. Cleared by a save.
    pub fn newer_format(&self) -> Option<FormatVersion> {
        self.newer
    }

    /// A hash ([`crate::history::fnv1a`]) of the bytes last read from or written to [`path`](Self::path); `None` for a document that
    /// is not from a file (new, imported, restored, an assembly).
    pub fn file_hash(&self) -> Option<u64> {
        self.file_hash
    }

    /// The file name without its extension (`hpr_l1_cert`); an unsaved document shows the rocket's name, else [`UNTITLED`].
    pub fn title(&self) -> String {
        match self.path.as_ref().and_then(|p| p.file_stem()) {
            Some(stem) => stem.to_string_lossy().into_owned(),
            None if !self.rocket.name.is_empty() => self.rocket.name.clone(),
            None => UNTITLED.to_string(),
        }
    }

    /// Whether there are changes since the last save (or since it was created or opened).
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Counts every change to the rocket, including live drag updates, undo and redo. Anything derived from the rocket
    /// (mesh, physics) is stale when this differs from the value it was computed at.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Whether [`undo`](Self::undo) would do something.
    pub fn can_undo(&self) -> bool {
        self.drag.is_none() && !self.undo.is_empty()
    }

    /// Whether [`redo`](Self::redo) would do something.
    pub fn can_redo(&self) -> bool {
        self.drag.is_none() && !self.redo.is_empty()
    }

    /// The label of the step [`undo`](Self::undo) would revert.
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    /// The label of the step [`redo`](Self::redo) would reapply.
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }

    /// Records that the last step moved the viewport's camera `shift` along the axis (see [`HistoryStep::shift`]).
    pub fn set_undo_shift(&mut self, shift: f32) {
        if let Some(step) = self.undo.last_mut() {
            step.shift = shift;
        }
    }

    /// The camera shift [`undo`](Self::undo) would revert.
    pub fn undo_shift(&self) -> f32 {
        if self.drag.is_some() {
            return 0.0;
        }
        self.undo.last().map_or(0.0, |s| s.shift)
    }

    /// The camera shift [`redo`](Self::redo) would reapply.
    pub fn redo_shift(&self) -> f32 {
        if self.drag.is_some() {
            return 0.0;
        }
        self.redo.last().map_or(0.0, |s| s.shift)
    }

    /// The undo and redo steps. The snapshots are shared, not copied.
    pub fn history(&self) -> History {
        History { undo: self.undo.clone(), redo: self.redo.clone() }
    }

    /// Replaces the undo and redo steps (a reopened file's saved history), keeping the most recent [`MAX_UNDO`] of each. The
    /// rocket, path and dirty flag are untouched, and so is the revision: nothing derived from the rocket changes.
    pub fn set_history(&mut self, history: History) {
        self.merging = None;
        self.undo = most_recent(history.undo);
        self.redo = most_recent(history.redo);
    }

    /// Stores the copies of the motors and chosen products the file should carry (see [`Carried`]). Not an edit: no undo step, no
    /// revision bump, and the document does not become unsaved.
    pub fn set_carried(&mut self, carried: Carried) {
        self.rocket.set_carried(carried);
    }

    fn push_undo(&mut self, step: HistoryStep) {
        self.undo.push(step);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn changed(&mut self) {
        self.dirty = true;
        self.revision += 1;
    }

    /// After an edit: the formulas (see `bowshock_model::Formula`) are evaluated again so every dependant follows its source, and
    /// the formulas of parts that are gone are dropped (not while a drag carries parts out of the rocket).
    fn settle(&mut self) {
        self.rocket.apply_formulas();
        if self.drag.is_none() {
            self.rocket.prune_formulas();
        }
    }

    /// Applies `f` to the rocket as one undo step called `label` (recorded only if the rocket changed). Ends any
    /// coalescing run first.
    pub fn edit<R>(&mut self, label: &str, f: impl FnOnce(&mut Rocket) -> R) -> R {
        self.seal();
        let before = Arc::new(self.rocket.clone());
        let out = f(&mut self.rocket);
        self.settle();
        if self.rocket != *before {
            self.push_undo(HistoryStep { rocket: before, label: label.to_string(), shift: 0.0 });
            self.changed();
        }
        out
    }

    /// Like [`edit`](Self::edit), but consecutive calls with the same `key` are one step until [`seal`](Self::seal) (or any
    /// other edit, undo or redo) ends the run.
    pub fn edit_merging<R>(&mut self, label: &str, key: &str, f: impl FnOnce(&mut Rocket) -> R) -> R {
        if self.merging.as_deref() == Some(key) && !self.undo.is_empty() {
            let before = self.rocket.clone();
            let out = f(&mut self.rocket);
            self.settle();
            if self.rocket != before {
                self.changed();
            }
            return out;
        }
        let out = self.edit(label, f);
        if self.undo.last().is_some_and(|s| s.label == label && *s.rocket != self.rocket) {
            self.merging = Some(key.to_string());
        }
        out
    }

    /// Ends the coalescing run in progress. If the run ended exactly where it began (a drag put back where it started) its
    /// step is dropped.
    pub fn seal(&mut self) {
        if self.merging.take().is_some() && self.undo.last().is_some_and(|s| *s.rocket == self.rocket) {
            self.undo.pop();
        }
    }

    /// Starts a drag that will change the rocket live. Until [`end_drag`](Self::end_drag), changes go through
    /// [`drag_update`](Self::drag_update) and undo/redo are unavailable.
    pub fn begin_drag(&mut self, label: &str) {
        self.seal();
        if self.drag.is_none() {
            self.drag = Some(HistoryStep { rocket: Arc::new(self.rocket.clone()), label: label.to_string(), shift: 0.0 });
        }
    }

    /// Gives the drag in progress's undo step another label (what the drag turned out to do).
    pub fn rename_drag(&mut self, label: &str) {
        if let Some(step) = self.drag.as_mut() {
            step.label = label.to_string();
        }
    }

    /// Whether a drag is in progress.
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }

    /// Whether an interaction is changing the rocket live: a drag in progress, or a run of merged edits (a handle, a lane bar, a
    /// scrubbed field) that has not been sealed by the release yet.
    pub fn editing_live(&self) -> bool {
        self.drag.is_some() || self.merging.is_some()
    }

    /// The rocket as it was when the drag began.
    pub fn drag_base(&self) -> Option<&Rocket> {
        self.drag.as_ref().map(|s| &*s.rocket)
    }

    /// Changes the rocket during a drag without recording a step. Outside a drag this is a plain [`edit`](Self::edit).
    pub fn drag_update<R>(&mut self, f: impl FnOnce(&mut Rocket) -> R) -> R {
        if self.drag.is_none() {
            return self.edit("Edit", f);
        }
        let before = self.rocket.clone();
        let out = f(&mut self.rocket);
        self.rocket.apply_formulas();
        if self.rocket != before {
            self.revision += 1;
        }
        out
    }

    /// Ends the drag. With `commit` the drag is one undo step (if it changed anything); without, the rocket goes back to
    /// exactly what it was. Returns whether the document differs from before the drag.
    pub fn end_drag(&mut self, commit: bool) -> bool {
        let Some(base) = self.drag.take() else {
            return false;
        };
        if commit && self.rocket != *base.rocket {
            self.push_undo(base);
            self.changed();
            true
        } else {
            if self.rocket != *base.rocket {
                let mut restored = Arc::unwrap_or_clone(base.rocket);
                carry_over(&mut restored, &self.rocket);
                self.rocket = restored;
                self.revision += 1;
            }
            false
        }
    }

    /// Reverts the last step; returns its label.
    pub fn undo(&mut self) -> Option<String> {
        if self.drag.is_some() {
            return None;
        }
        self.seal();
        let step = self.undo.pop()?;
        let mut restored = Arc::unwrap_or_clone(step.rocket);
        carry_over(&mut restored, &self.rocket);
        let current = std::mem::replace(&mut self.rocket, restored);
        self.redo.push(HistoryStep { rocket: Arc::new(current), label: step.label.clone(), shift: step.shift });
        self.changed();
        Some(step.label)
    }

    /// Reapplies the last undone step; returns its label.
    pub fn redo(&mut self) -> Option<String> {
        if self.drag.is_some() {
            return None;
        }
        self.seal();
        let step = self.redo.pop()?;
        let mut restored = Arc::unwrap_or_clone(step.rocket);
        carry_over(&mut restored, &self.rocket);
        let current = std::mem::replace(&mut self.rocket, restored);
        self.undo.push(HistoryStep { rocket: Arc::new(current), label: step.label.clone(), shift: step.shift });
        self.changed();
        Some(step.label)
    }

    #[cfg(feature = "cfd")]
    /// Stores a solved CFD table with the document (see `bowshock_model::CfdTable`). Not an edit: no undo step and no revision
    /// bump (nothing derived from the rocket changes), but the file differs from what is on disk, so it is marked unsaved.
    /// Returns whether the table was accepted.
    pub fn store_cfd_table(&mut self, table: bowshock_model::CfdTable) -> bool {
        let stored = self.rocket.store_cfd_table(table);
        self.dirty |= stored;
        stored
    }

    /// Replaces the whole document (New, Open, the example): clears history, the dirty flag and what is known of the file.
    pub fn replace(&mut self, rocket: Rocket, path: Option<PathBuf>) {
        self.rocket = rocket;
        self.path = path;
        self.dirty = false;
        self.undo.clear();
        self.redo.clear();
        self.drag = None;
        self.merging = None;
        self.newer = None;
        self.file_hash = None;
        self.revision += 1;
    }

    /// Starts a new empty document.
    pub fn new_document(&mut self) {
        self.replace(Rocket::default(), None);
    }

    /// Opens the file at `path`, replacing the document, after `fix` has brought the rocket up to date (what an older version
    /// stored differently; it is not an edit, so the document is clean and has no history). On failure the document is untouched.
    pub fn load(&mut self, path: &Path, fix: impl FnOnce(&mut Rocket)) -> Result<(), DocError> {
        let mut opened = Document::open(path)?;
        fix(&mut opened.rocket);
        let (newer, file_hash) = (opened.newer, opened.file_hash);
        self.replace(opened.rocket, opened.path);
        self.newer = newer;
        self.file_hash = file_hash;
        Ok(())
    }

    /// Marks the document as saved (no unsaved changes) without writing it: what a save that went elsewhere (an assembly written to
    /// its library file) does.
    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    /// Writes the document to its path.
    pub fn save(&mut self, save: &SaveInfo) -> Result<(), DocError> {
        let path = self.path.clone().ok_or(DocError::NoPath)?;
        self.save_as(&path, save)
    }

    /// Writes the document to `path` (given the `.bowshock` extension if it has none) and makes that its path. The first save gives
    /// the document its permanent id and its creation date and version (not edits: no undo step, the document is not made unsaved).
    pub fn save_as(&mut self, path: &Path, save: &SaveInfo) -> Result<(), DocError> {
        let path = if path.extension().is_none() { path.with_extension(EXTENSION) } else { path.to_path_buf() };
        let info = &mut self.rocket.info;
        if info.id.is_empty() {
            info.id = AssemblyId::random().to_string();
        }
        if info.created.is_empty() {
            info.created = save.now.to_string();
        }
        if info.created_with.is_empty() {
            info.created_with = save.app_version.to_string();
        }
        let bytes = self.rocket.to_file(save);
        std::fs::write(&path, &bytes).map_err(DocError::Io)?;
        self.file_hash = Some(fnv1a(&bytes));
        self.newer = None;
        self.path = Some(path);
        self.dirty = false;
        Ok(())
    }
}

/// The last [`MAX_UNDO`] of `steps`.
fn most_recent(mut steps: Vec<HistoryStep>) -> Vec<HistoryStep> {
    let excess = steps.len().saturating_sub(MAX_UNDO);
    steps.drain(..excess);
    steps
}

/// What belongs to the file and its caches rather than to the design survives a swap of snapshots (undo, redo, a cancelled drag):
/// the CFD tables solved since, and the id and creation stamp a save gave the document after the snapshot was taken.
fn carry_over(to: &mut Rocket, from: &Rocket) {
    to.carry_cfd_from(from);
    to.info.id.clone_from(&from.info.id);
    to.info.created.clone_from(&from.info.created);
    to.info.created_with.clone_from(&from.info.created_with);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{NoseShape, PartKind};

    fn nose() -> PartKind {
        PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }
    }

    fn tube(length: f64) -> PartKind {
        PartKind::BodyTube { length, diameter: 0.1 }
    }

    #[test]
    fn edits_undo_and_redo_one_step_each() {
        let mut doc = Document::default();
        assert!(!doc.is_dirty() && !doc.can_undo());
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        let tube_id = doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        assert!(doc.is_dirty());
        assert_eq!(doc.rocket().parts().len(), 2);
        assert_eq!(doc.undo().as_deref(), Some("Add tube"));
        assert_eq!(doc.rocket().parts().len(), 1);
        assert_eq!(doc.redo().as_deref(), Some("Add tube"));
        assert!(doc.rocket().part(tube_id).is_some());
        // A new edit clears redo.
        doc.undo();
        doc.edit("Add other", |r| r.insert(1, tube(0.3)).unwrap());
        assert!(!doc.can_redo());
        // An edit that changes nothing records nothing.
        let steps = doc.undo.len();
        doc.edit("Nothing", |_| ());
        assert_eq!(doc.undo.len(), steps);
    }

    fn cfd_table() -> bowshock_model::CfdTable {
        use bowshock_model::{CfdPoint, CfdQuality, CfdTable};
        let point = |mach: f64| CfdPoint {
            mach,
            cd: 0.4,
            friction: 0.1,
            pressure: 0.1,
            base: 0.1,
            fins: 0.1,
            other: 0.0,
            interference: 0.0,
            quality: CfdQuality::Converged,
            restart: None,
        };
        CfdTable {
            key: 1,
            geometry: 2,
            stage: 1,
            solved_at: 1_700_000_000,
            solve_seconds: 30.0,
            bands: false,
            backend: "GPU (Luma)".into(),
            fallback: None,
            altitude: 120.0,
            notes: Vec::new(),
            points: vec![point(0.5), point(1.0)],
            grid: Default::default(),
            lift: None,
            boattail: false,
            power_on: None,
        }
    }

    /// A build without the CFD solver still carries a stored table through undo, redo and the file.
    #[test]
    fn a_stored_cfd_table_survives_undo_and_the_file() {
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        let table = cfd_table();
        assert!(doc.rocket.store_cfd_table(table.clone()));
        // Undo and redo swap whole rockets; the table stays.
        doc.undo();
        assert_eq!(doc.rocket().parts().len(), 1);
        assert_eq!(doc.rocket().cfd_table(1), Some(&table));
        doc.redo();
        assert_eq!(doc.rocket().cfd_table(1), Some(&table));
        // And it is written with the document.
        let back = Rocket::from_bytes(&doc.rocket().to_bytes()).unwrap();
        assert_eq!(back.cfd_table(1), Some(&table));
    }

    #[cfg(feature = "cfd")]
    #[test]
    fn storing_a_cfd_table_is_not_an_edit() {
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        let table = cfd_table();
        let (revision, steps) = (doc.revision(), doc.undo.len());
        assert!(doc.store_cfd_table(table.clone()));
        assert_eq!((doc.revision(), doc.undo.len()), (revision, steps), "a table is a cache: no revision bump, no undo step");
        // A document with nothing to save is dirty once a table arrives.
        doc.replace(Rocket::default(), None);
        assert!(!doc.is_dirty());
        assert!(doc.store_cfd_table(table));
        assert!(doc.is_dirty());
    }

    #[test]
    fn merged_edits_are_one_step_and_a_round_trip_is_none() {
        let mut doc = Document::default();
        doc.edit("Add", |r| r.insert(0, nose()).unwrap());
        let id = doc.rocket().parts()[0].id;
        let revision = doc.revision();
        for length in [0.21, 0.22, 0.25, 0.3] {
            let kind = PartKind::NoseCone { shape: NoseShape::TangentOgive, length, diameter: 0.1, tip_radius: 0.0 };
            doc.edit_merging("Resize", "resize", |r| r.set_kind(id, kind));
        }
        assert!(doc.revision() > revision);
        doc.seal();
        assert_eq!(doc.undo.len(), 2);
        assert_eq!(doc.undo().as_deref(), Some("Resize"));
        assert_eq!(doc.rocket().part(id).unwrap().kind.length(), 0.2);

        // A drag that ends where it started leaves no step.
        let steps = doc.undo.len();
        for length in [0.3, 0.2] {
            let kind = PartKind::NoseCone { shape: NoseShape::TangentOgive, length, diameter: 0.1, tip_radius: 0.0 };
            doc.edit_merging("Resize", "resize", |r| r.set_kind(id, kind));
        }
        doc.seal();
        assert_eq!(doc.undo.len(), steps);
    }

    #[test]
    fn a_drag_is_one_step_and_cancelling_restores_everything() {
        let mut doc = Document::default();
        doc.edit("Add", |r| {
            r.insert(0, nose()).unwrap();
            let t = r.insert(1, tube(0.5)).unwrap();
            r.set_name(t, Some("Payload".to_string()));
            r.set_thickness(t, 0.004);
        });
        let tube_id = doc.rocket().parts()[1].id;
        let before = doc.rocket().clone();

        doc.begin_drag("Move part");
        assert!(doc.dragging() && !doc.can_undo());
        doc.drag_update(|r| r.remove(tube_id));
        assert!(doc.rocket().part(tube_id).is_none());
        assert!(!doc.end_drag(false));
        assert_eq!(doc.rocket(), &before);
        // The name and wall survived because the whole rocket came back.
        assert_eq!(doc.rocket().part(tube_id).unwrap().name.as_deref(), Some("Payload"));

        doc.begin_drag("Move part");
        doc.drag_update(|r| r.remove(tube_id));
        assert!(doc.end_drag(true));
        assert_eq!(doc.undo().as_deref(), Some("Move part"));
        assert_eq!(doc.rocket(), &before);
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = std::env::temp_dir().join(format!("bowshock-document-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut doc = Document::default();
        assert!(matches!(doc.save(&SaveInfo::anonymous()), Err(DocError::NoPath)));
        doc.edit("Add", |r| {
            r.insert(0, nose()).unwrap();
            r.insert(1, tube(0.5)).unwrap();
        });
        assert!(doc.is_dirty());
        // The extension is added when missing.
        doc.save_as(&dir.join("rocket"), &SaveInfo::anonymous()).unwrap();
        assert!(!doc.is_dirty());
        assert_eq!(doc.path().unwrap(), dir.join("rocket.bowshock"));
        assert_eq!(doc.title(), "rocket");

        let mut other = Document::default();
        other.load(&dir.join("rocket.bowshock"), |_| {}).unwrap();
        assert_eq!(other.rocket(), doc.rocket());
        assert!(!other.is_dirty() && !other.can_undo());

        // Edit, save again in place; a bad file leaves the open document alone.
        other.edit("Longer", |r| {
            let id = r.parts()[1].id;
            r.set_kind(id, tube(0.6));
        });
        assert!(other.is_dirty());
        other.save(&SaveInfo::anonymous()).unwrap();
        assert!(!other.is_dirty());
        // Plain text (including the old JSON format) is refused with the plain message.
        std::fs::write(dir.join("bad.bowshock"), "{\"format_version\":2}").unwrap();
        let refused = other.load(&dir.join("bad.bowshock"), |_| {});
        assert!(matches!(refused, Err(DocError::Format(FormatError::NotBowshock))));
        assert_eq!(refused.unwrap_err().to_string(), "Not a Bowshock document");
        assert_eq!(other.rocket().parts()[1].kind.length(), 0.6);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bowshock-document-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn stamped<'a>(app_version: &'a str, now: &'a str) -> SaveInfo<'a> {
        SaveInfo { app_version, now, ..SaveInfo::default() }
    }

    #[test]
    fn saving_and_reopening_keeps_the_id_and_creation_and_updates_modified() {
        let dir = temp_dir("meta");
        let path = dir.join("a.bowshock");
        let mut doc = Document::default();
        doc.edit("Add", |r| {
            r.insert(0, nose()).unwrap();
            r.insert(1, tube(0.5)).unwrap();
        });
        let steps = doc.undo.len();
        doc.save_as(&path, &stamped("1.0.0", "2026-12-06T18:21:34Z")).unwrap();
        // The first save names the document; that is not an edit.
        let id = doc.rocket().info.id.clone();
        assert_eq!(id.len(), 32);
        assert_eq!((doc.rocket().info.created.as_str(), doc.rocket().info.created_with.as_str()), ("2026-12-06T18:21:34Z", "1.0.0"));
        assert!(!doc.is_dirty() && doc.undo.len() == steps);
        let first = Rocket::from_file(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!((first.meta.id.as_str(), first.meta.modified.as_str()), (id.as_str(), "2026-12-06T18:21:34Z"));

        // Opened and saved again (by a later version a day on): same id, same creation, new modification.
        let mut again = Document::open(&path).unwrap();
        assert_eq!(again.rocket().info.id, id);
        again.edit("Longer", |r| {
            let tube_id = r.parts()[1].id;
            r.set_kind(tube_id, tube(0.6));
        });
        again.save(&stamped("1.1.0", "2026-12-07T09:00:00Z")).unwrap();
        let second = Rocket::from_file(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(second.meta.id, id);
        assert_eq!((second.meta.created.as_str(), second.meta.created_with.as_str()), ("2026-12-06T18:21:34Z", "1.0.0"));
        assert_eq!((second.meta.modified.as_str(), second.meta.written_with.as_str()), ("2026-12-07T09:00:00Z", "1.1.0"));
        assert_eq!(second.rocket.info.id, id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn undoing_past_the_first_save_keeps_the_documents_id() {
        let dir = temp_dir("undo-id");
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        doc.save_as(&dir.join("a.bowshock"), &stamped("1.0.0", "2026-12-06T18:21:34Z")).unwrap();
        let id = doc.rocket().info.id.clone();
        doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        assert_eq!(doc.undo().as_deref(), Some("Add tube"));
        assert_eq!(doc.undo().as_deref(), Some("Add nose"));
        assert_eq!(doc.rocket().info.id, id, "the snapshot before the first save has no id; the document keeps its own");
        assert_eq!(doc.rocket().info.created, "2026-12-06T18:21:34Z");
        assert_eq!(doc.redo().as_deref(), Some("Add nose"));
        assert_eq!(doc.rocket().info.id, id);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_from_a_newer_minor_is_noted_until_it_is_saved_over() {
        let dir = temp_dir("newer");
        let path = dir.join("n.bowshock");
        let mut doc = Document::default();
        doc.edit("Add", |r| r.insert(0, nose()).unwrap());
        doc.save_as(&path, &SaveInfo::anonymous()).unwrap();
        assert_eq!(doc.newer_format(), None);
        assert_eq!(doc.file_hash(), Some(fnv1a(&std::fs::read(&path).unwrap())));

        // A 2.9 writer (the version is the header's minor at bytes 10..12; it still requires only what this app reads).
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[10..12].copy_from_slice(&9u16.to_le_bytes());
        std::fs::write(&path, &bytes).unwrap();
        let mut opened = Document::open(&path).unwrap();
        assert_eq!(opened.newer_format(), Some(FormatVersion { major: 2, minor: 9 }));
        assert_eq!(opened.file_hash(), Some(fnv1a(&bytes)));
        // `load` keeps both; a replacement clears them.
        let mut loaded = Document::default();
        loaded.load(&path, |_| {}).unwrap();
        assert_eq!((loaded.newer_format(), loaded.file_hash()), (opened.newer_format(), opened.file_hash()));
        opened.save(&SaveInfo::anonymous()).unwrap();
        assert_eq!(opened.newer_format(), None);
        loaded.new_document();
        assert_eq!((loaded.newer_format(), loaded.file_hash()), (None, None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_is_shared_trimmed_and_restorable() {
        let mut doc = Document::default();
        doc.edit("Add nose", |r| r.insert(0, nose()).unwrap());
        doc.edit("Add tube", |r| r.insert(1, tube(0.5)).unwrap());
        doc.undo();
        let history = doc.history();
        assert_eq!((history.undo.len(), history.redo.len()), (1, 1));
        assert!(Arc::ptr_eq(&history.undo[0].rocket, &doc.history().undo[0].rocket), "no rocket is copied");

        // A restored document is dirty, at its path, with the history it was given.
        let restored = Document::restored(doc.rocket().clone(), Some(PathBuf::from("/x/a.bowshock")), history.clone());
        assert!(restored.is_dirty() && restored.can_undo() && restored.can_redo());
        assert_eq!(restored.path(), Some(Path::new("/x/a.bowshock")));
        assert_eq!((restored.undo_label(), restored.redo_label()), (Some("Add nose"), Some("Add tube")));
        assert_ne!(restored.revision(), Document::default().revision());

        // Setting a history keeps the rocket, path and dirty flag, and only the most recent steps.
        let step = |n: usize| HistoryStep { rocket: Arc::new(Rocket::default()), label: format!("step {n}"), shift: 0.0 };
        let long = History { undo: (0..MAX_UNDO + 5).map(step).collect(), redo: Vec::new() };
        let mut clean = Document::default();
        let revision = clean.revision();
        clean.set_history(long);
        assert_eq!(clean.undo.len(), MAX_UNDO);
        assert_eq!(clean.undo_label(), Some(format!("step {}", MAX_UNDO + 4).as_str()));
        assert_eq!(clean.undo[0].label, "step 5");
        assert!(!clean.is_dirty() && clean.revision() == revision);
    }
}
