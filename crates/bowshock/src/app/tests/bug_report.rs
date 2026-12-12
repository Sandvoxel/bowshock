use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use bowshock_app_core::diagnostics;

use super::*;
use crate::app::bug_report::Message as BugMsg;
use crate::app::{env, Request};

fn temp_log_dir(label: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("bowshock-bugreport-{}-{label}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn bug_report_modal_opens_edits_saves_and_closes_on_escape() {
    let dir = temp_log_dir("modal");
    let mut app = App::launch_in(env::Env { log_dir: Some(dir.clone()), ..env::Env::for_tests() }, false);
    assert!(!app.bug_report().is_open());

    let _ = app.update(Message::Request(Request::ReportBug));
    assert!(app.bug_report().is_open());
    assert!(!app.bug_report().has_crash());
    assert!(app.bug_report().view().is_some());

    let _ = app.update(Message::BugReport(BugMsg::NoteChanged("Fin editor glitch".to_string())));
    assert_eq!(app.bug_report().note(), "Fin editor glitch");
    let url = app.bug_report().issue_url();
    assert!(url.starts_with("https://github.com/Sandvoxel/bowshock/issues/new?title=Fin%20editor%20glitch"));

    let _ = app.update(Message::BugReport(BugMsg::SaveReport));
    let saved: Vec<PathBuf> = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("bowshock-report-")))
        .collect();
    assert_eq!(saved.len(), 1);
    let text = fs::read_to_string(&saved[0]).unwrap();
    assert!(text.contains("Fin editor glitch"));

    // Escape closes the modal via intercept_modals.
    let _ = app.update(Message::Cancel);
    assert!(!app.bug_report().is_open());
    assert!(app.bug_report().view().is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn startup_detects_unseen_crash_surfaces_banner_and_marks_seen() {
    let dir = temp_log_dir("crash-boot");
    let crash_path = diagnostics::write_crash_log(&dir, "simulated panic", "src/test.rs:42:1", "fake bt", "Simulate", &[]).unwrap();
    let crash_name = crash_path.file_name().unwrap().to_str().unwrap().to_string();

    let mut app = App::launch_in(env::Env { log_dir: Some(dir.clone()), ..env::Env::for_tests() }, false);
    assert!(app.bug_report().has_pending_crash());
    assert!(app.bug_report().banner_view().is_some());

    // Opening from the banner loads the crash log and marks it seen on disk.
    let _ = app.update(Message::BugReport(BugMsg::OpenCrash));
    assert!(app.bug_report().is_open());
    assert!(app.bug_report().has_crash());
    assert!(!app.bug_report().has_pending_crash());
    assert!(app.bug_report().preview().contains("simulated panic"));
    assert_eq!(fs::read_to_string(dir.join("last_seen_crash")).unwrap().trim(), crash_name);

    // Next launch sees no unseen crash.
    let next = App::launch_in(env::Env { log_dir: Some(dir.clone()), ..env::Env::for_tests() }, false);
    assert!(!next.bug_report().has_pending_crash());
    assert!(next.bug_report().banner_view().is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn dismissing_crash_banner_marks_crash_seen() {
    let dir = temp_log_dir("crash-dismiss");
    let _ = diagnostics::write_crash_log(&dir, "dismissed panic", "src/test.rs:1:1", "bt", "Build", &[]).unwrap();

    let mut app = App::launch_in(env::Env { log_dir: Some(dir.clone()), ..env::Env::for_tests() }, false);
    assert!(app.bug_report().has_pending_crash());
    let _ = app.update(Message::BugReport(BugMsg::DismissCrashBanner));
    assert!(!app.bug_report().has_pending_crash());
    assert!(!app.bug_report().is_open());
    assert!(diagnostics::latest_unseen_crash(&dir).is_none());
    let _ = fs::remove_dir_all(&dir);
}
