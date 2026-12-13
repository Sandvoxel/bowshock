//! The open document: the rocket, its file state (path, dirty flag) and undo history. Every mutation goes through here: [`Document::edit`] (one undo step),
//! [`Document::edit_merging`] (keyed edits coalesce until [`Document::seal`]) and the drag trio [`Document::begin_drag`]/[`Document::drag_update`]/[`Document::end_drag`].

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
        Document { rocket, path: None, dirty: false, undo: Vec::new(), redo: Vec::new(), revision: 0, drag: None, merging: None, newer: None, file_hash: None }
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

    /// A document rebuilt from a crash-recovery file: `rocket` with its `history`, at `path` if it had one. Dirty, at revision 1, so a swapped-in
    /// document refreshes every derived view and the recovery file is rewritten at once.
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

    /// The identity a pre-id file will get at its first save. Derive it from the opened file and its version so external
    /// records still match if the original file is reopened before saving its metadata.
    pub fn legacy_id(&self) -> Option<AssemblyId> {
        let path = self.path.as_deref()?;
        let hash = self.file_hash?;
        let path_hash = fnv1a(path.as_os_str().as_encoded_bytes());
        AssemblyId::parse(&format!("{path_hash:016x}{hash:016x}"))
    }

    /// Commits an id reserved for an external record, even before the document's first save. Like the id assigned by Save,
    /// this identity is not undone with the design. Mark the document dirty so the id travels with it.
    pub fn assign_id_if_missing(&mut self, id: AssemblyId) {
        if self.rocket.info.id.is_empty() {
            self.rocket.info.id = id.into();
            self.changed();
        }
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
    fn settle(&mut self, before: &Rocket) {
        self.rocket.apply_formulas();
        self.rocket.refit_fin_tabs(before);
        if self.drag.is_none() {
            self.rocket.prune_formulas();
        }
    }

    /// Applies `f` to the rocket as one undo step called `label` (recorded only if the rocket changed). Ends any
    /// coalescing run first.
    pub fn edit<R>(&mut self, label: &str, f: impl FnOnce(&mut Rocket) -> R) -> R {
        self.edit_step(label, f, true)
    }

    /// [`edit`](Self::edit); `log` writes the step to the log now (a merged run logs once, when [`seal`](Self::seal) ends it).
    fn edit_step<R>(&mut self, label: &str, f: impl FnOnce(&mut Rocket) -> R, log: bool) -> R {
        self.seal();
        let before = Arc::new(self.rocket.clone());
        let out = f(&mut self.rocket);
        self.settle(&before);
        if self.rocket != *before {
            if log {
                crate::edit_log::log_edit(label, &before, &self.rocket);
            }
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
            self.settle(&before);
            if self.rocket != before {
                self.changed();
            }
            return out;
        }
        let out = self.edit_step(label, f, false);
        if self.undo.last().is_some_and(|s| s.label == label && *s.rocket != self.rocket) {
            self.merging = Some(key.to_string());
        }
        out
    }

    /// Ends the coalescing run in progress. If the run ended exactly where it began (a drag put back where it started) its
    /// step is dropped.
    pub fn seal(&mut self) {
        if self.merging.take().is_none() {
            return;
        }
        match self.undo.last() {
            Some(s) if *s.rocket == self.rocket => {
                self.undo.pop();
            }
            Some(s) => crate::edit_log::log_edit(&s.label, &s.rocket, &self.rocket),
            None => {}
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
        self.rocket.refit_fin_tabs(&before);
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
            crate::edit_log::log_edit(&base.label, &base.rocket, &self.rocket);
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
        log::info!(target: "bowshock::edit", "Undo \"{}\"", step.label);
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
        log::info!(target: "bowshock::edit", "Redo \"{}\"", step.label);
        Some(step.label)
    }

    #[cfg(feature = "cfd")]
    /// Stores a solved CFD table with the document (`bowshock_model::CfdTable`). Not an edit (no undo step or revision bump) but marks the file unsaved.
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
        if self.rocket.info.id.is_empty() {
            self.rocket.info.id = self.legacy_id().unwrap_or_else(AssemblyId::random).into();
        }
        let info = &mut self.rocket.info;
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
mod tests;
