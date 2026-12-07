//! Handing a folder or a web address to the system (Finder, Explorer, the default browser). Blocking: run it on a worker.

use std::ffi::OsStr;

/// Opens `target` (a folder path or a URL) with the system's default handler. Failures are ignored: there is nothing to retry.
pub fn open(target: impl AsRef<OsStr>) {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(target).status();
}
