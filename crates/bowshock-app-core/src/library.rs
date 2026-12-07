//! The assemblies library: a folder on this computer, one `.bowasm` file per assembly ([`file_bytes`]), named
//! `<slug-of-name>-<first 8 hex digits of the identity>.bowasm`.
//!
//! The file name is only a convention for people looking at the folder; the identity inside the file is the truth. A scan reads
//! every `.bowasm` file: an unreadable or invalid one is skipped and counted ([`Library::skipped`]), never fatal, and when two files
//! hold one identity (a rename caught between two windows) the newer version is the one that counts. Files are written atomically
//! (a temporary file in the same folder, then a rename), so a second window scanning while the first saves never sees half a file.
//!
//! Nothing watches the folder. [`Library::refresh`] compares the folder's file list (names, sizes, modification times) with what the
//! last scan saw and rescans only when it differs, which is cheap enough to ask on every window focus and whenever the shelf is
//! shown again.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bowshock_model::{AssemblyDef, AssemblyId, SaveInfo};

/// `def` as the app writes an assembly file: with this app's version, the time and a thumbnail of the assembly.
pub fn file_bytes(def: &AssemblyDef) -> Vec<u8> {
    let (width, height) = crate::thumbnail::SIZE;
    let png = crate::thumbnail::render(&def.to_rocket(), width, height);
    let now = bowshock_motors::now_utc();
    def.to_file(&SaveInfo { app_version: env!("CARGO_PKG_VERSION"), now: &now, summary: None, thumbnail: Some(&png) })
}

/// File extension of an assembly (no dot).
pub const EXTENSION: &str = "bowasm";

/// One assembly of the library and the file it is in.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The definition read from the file.
    pub def: AssemblyDef,
    /// The file.
    pub path: PathBuf,
}

/// What a folder looked like at the last scan: each `.bowasm` file's name, modification time and size.
type Stamp = Vec<(OsString, Option<SystemTime>, u64)>;

/// The library folder and what the last scan found in it.
#[derive(Debug, Default)]
pub struct Library {
    dir: Option<PathBuf>,
    entries: Vec<Entry>,
    skipped: usize,
    stamp: Stamp,
    /// Files holding an identity another file holds at a newer version (or the same): they are not listed, and a save or a delete of
    /// that assembly removes them too.
    shadowed: Vec<(AssemblyId, PathBuf)>,
}

impl Library {
    /// The library kept in `dir` (`None`: no library on this computer), scanned now.
    pub fn at(dir: Option<PathBuf>) -> Library {
        let mut library = Library { dir, ..Library::default() };
        library.rescan();
        library
    }

    /// The folder, if there is one (it may not exist yet: the first save makes it).
    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Whether assemblies can be saved at all.
    pub fn available(&self) -> bool {
        self.dir.is_some()
    }

    /// The assemblies found, by name (case ignored), then identity.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// How many `.bowasm` files the last scan could not read.
    #[cfg_attr(not(test), allow(dead_code))] // For a Preferences storage page; read by the tests today.
    pub fn skipped(&self) -> usize {
        self.skipped
    }

    /// The entry of assembly `identity`.
    pub fn get(&self, identity: &AssemblyId) -> Option<&Entry> {
        self.entries.iter().find(|e| &e.def.identity == identity)
    }

    /// The definition of `identity`, if the library has it.
    pub fn def(&self, identity: &AssemblyId) -> Option<&AssemblyDef> {
        self.get(identity).map(|e| &e.def)
    }

    /// Reads the folder again. Returns whether what it holds changed.
    pub fn rescan(&mut self) -> bool {
        let Some(dir) = self.dir.clone() else { return false };
        let stamp = stamp_of(&dir);
        let (entries, skipped, shadowed) = scan(&dir);
        let changed = entries != self.entries || skipped != self.skipped;
        self.entries = entries;
        self.skipped = skipped;
        self.shadowed = shadowed;
        self.stamp = stamp;
        changed
    }

    /// Rescans when the folder's file list differs from the last scan's. Returns whether the entries changed.
    pub fn refresh(&mut self) -> bool {
        match self.dir.as_deref() {
            Some(dir) if stamp_of(dir) != self.stamp => self.rescan(),
            _ => false,
        }
    }

    /// Writes `def` to the library: over the file of the same identity (renamed to follow the name), else as a new file. Returns
    /// where it went.
    ///
    /// # Errors
    /// There is no library folder, or the folder or file could not be written.
    pub fn save(&mut self, def: &AssemblyDef) -> Result<PathBuf, String> {
        let dir = self.dir.clone().ok_or_else(|| "there is no library folder on this computer".to_string())?;
        let path = dir.join(file_name(def));
        write_atomic(&path, &file_bytes(def)).map_err(|e| format!("{}: {e}", path.display()))?;
        // The file of an earlier name of this assembly (and any other copy of the identity) goes: one file per assembly.
        for old in self.files_of(&def.identity).into_iter().filter(|p| *p != path) {
            let _ = std::fs::remove_file(old);
        }
        self.rescan();
        Ok(path)
    }

    /// Every file the library has of `identity`: the one listed and the copies it shadows.
    fn files_of(&self, identity: &AssemblyId) -> Vec<PathBuf> {
        let listed = self.entries.iter().filter(|e| &e.def.identity == identity).map(|e| e.path.clone());
        listed.chain(self.shadowed.iter().filter(|(id, _)| id == identity).map(|(_, p)| p.clone())).collect()
    }

    /// Deletes the file of assembly `identity` (and any copy of it the library holds). Rockets that hold a copy are not touched.
    ///
    /// # Errors
    /// A file could not be removed.
    pub fn delete(&mut self, identity: &AssemblyId) -> Result<(), String> {
        for path in self.files_of(identity) {
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
        }
        self.rescan();
        Ok(())
    }
}

/// `<slug>-<first 8 hex digits of the identity>.bowasm`.
pub fn file_name(def: &AssemblyDef) -> String {
    format!("{}-{}.{EXTENSION}", slug(&def.name), &def.identity.as_str()[..8])
}

/// The name as a file-name stem: lower-case letters and digits, anything else a single `-`, at most 40 characters; `assembly` for
/// a name with nothing in it.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let trimmed = out.trim_end_matches('-');
    let cut: String = trimmed.chars().take(40).collect();
    let cut = cut.trim_end_matches('-');
    if cut.is_empty() {
        "assembly".to_string()
    } else {
        cut.to_string()
    }
}

/// Writes `bytes` to `path` so a reader sees the old file or the new one, never a part: a temporary file beside it (not a `.bowasm`,
/// so a scan ignores it), flushed to disk, then renamed over `path`. The folder is made if it is not there.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let temp = dir.join(format!(".{name}.{}.tmp", std::process::id()));
    let written = (|| {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(e) = written.and_then(|()| std::fs::rename(&temp, path)) {
        let _ = std::fs::remove_file(&temp);
        return Err(e);
    }
    Ok(())
}

/// The `.bowasm` files of `dir`: name, modification time and size of each, in name order.
fn stamp_of(dir: &Path) -> Stamp {
    let Ok(read) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut stamp: Stamp = read
        .flatten()
        .filter(|e| is_assembly_file(&e.path()))
        .map(|e| {
            let meta = e.metadata().ok();
            (e.file_name(), meta.as_ref().and_then(|m| m.modified().ok()), meta.map_or(0, |m| m.len()))
        })
        .collect();
    stamp.sort();
    stamp
}

fn is_assembly_file(path: &Path) -> bool {
    path.extension().is_some_and(|x| x.eq_ignore_ascii_case(EXTENSION)) && path.file_name().is_some_and(|n| !n.to_string_lossy().starts_with('.'))
}

/// Every readable assembly of `dir`, how many `.bowasm` files could not be read, and the files whose identity another file holds at a
/// newer (or the same) version.
fn scan(dir: &Path) -> (Vec<Entry>, usize, Vec<(AssemblyId, PathBuf)>) {
    let Ok(read) = std::fs::read_dir(dir) else { return (Vec::new(), 0, Vec::new()) };
    let mut paths: Vec<PathBuf> = read.flatten().map(|e| e.path()).filter(|p| is_assembly_file(p) && p.is_file()).collect();
    paths.sort();
    let mut skipped = 0;
    let mut entries: Vec<Entry> = Vec::new();
    let mut shadowed = Vec::new();
    for path in paths {
        match std::fs::read(&path).ok().and_then(|bytes| AssemblyDef::from_bytes(&bytes).ok()) {
            Some(def) => match entries.iter_mut().find(|e| e.def.identity == def.identity) {
                Some(seen) if seen.def.version >= def.version => shadowed.push((def.identity, path)),
                Some(seen) => {
                    shadowed.push((def.identity.clone(), std::mem::replace(&mut seen.path, path)));
                    seen.def = def;
                }
                None => entries.push(Entry { def, path }),
            },
            None => skipped += 1,
        }
    }
    entries.sort_by(|a, b| a.def.name.to_lowercase().cmp(&b.def.name.to_lowercase()).then_with(|| a.def.identity.cmp(&b.def.identity)));
    (entries, skipped, shadowed)
}

/// Starts a second Bowshock on `path` (an assembly to edit). The new process is detached: it outlives this one and has its own window.
///
/// # Errors
/// The running program could not be found or started.
pub fn open_in_new_window(path: &Path) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    std::process::Command::new(exe)
        .arg(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_becomes_a_plain_file_stem() {
        assert_eq!(slug("Avionics bay"), "avionics-bay");
        assert_eq!(slug("  Ø76 — Booster / 2  "), "76-booster-2");
        assert_eq!(slug("---"), "assembly");
        assert_eq!(slug(""), "assembly");
        assert_eq!(slug(&"a".repeat(80)).len(), 40);
    }
}
