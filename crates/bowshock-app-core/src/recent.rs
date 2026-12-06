//! The recently opened or saved documents (File menu), persisted one path per line.

use std::path::{Path, PathBuf};

/// How many recent files the File menu keeps.
pub const RECENT_MAX: usize = 5;

/// The most recently opened or saved documents, newest first, persisted one path per line.
#[derive(Debug, Clone, Default)]
pub struct Recent {
    list: Vec<PathBuf>,
    file: Option<PathBuf>,
}

impl Recent {
    /// The list stored at `file` (empty when it is missing); later changes are written back to it.
    pub fn load(file: Option<PathBuf>) -> Self {
        let text = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
        let list = text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).take(RECENT_MAX).collect();
        Recent { list, file }
    }

    /// The paths, newest first.
    pub fn paths(&self) -> &[PathBuf] {
        &self.list
    }

    /// Moves `path` to the front (dropping an earlier entry for it), keeps [`RECENT_MAX`] and persists.
    pub fn push(&mut self, path: &Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        self.list.retain(|p| *p != path);
        self.list.insert(0, path);
        self.list.truncate(RECENT_MAX);
        if let Some(file) = &self.file {
            if let Some(dir) = file.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let text: String = self.list.iter().map(|p| format!("{}\n", p.display())).collect();
            let _ = std::fs::write(file, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Newest first, no duplicates, at most five, and it survives a reload.
    #[test]
    fn recent_files_order_dedupe_and_persist() {
        let file = std::env::temp_dir().join(format!("bowshock-{}-recent.txt", std::process::id()));
        std::fs::remove_file(&file).ok();
        let mut recent = Recent::load(Some(file.clone()));
        assert!(recent.paths().is_empty());
        for n in 0..7 {
            recent.push(Path::new(&format!("/tmp/r{n}.bowshock")));
        }
        recent.push(Path::new("/tmp/r4.bowshock"));
        let names: Vec<String> = recent.paths().iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["r4.bowshock", "r6.bowshock", "r5.bowshock", "r3.bowshock", "r2.bowshock"]);
        let again = Recent::load(Some(file.clone()));
        std::fs::remove_file(&file).ok();
        assert_eq!(again.paths(), recent.paths());
    }
}
