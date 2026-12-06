//! The file name of a path for the status strip.

/// The file name of `path` for the status strip.
pub fn file_name(path: &std::path::Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}
