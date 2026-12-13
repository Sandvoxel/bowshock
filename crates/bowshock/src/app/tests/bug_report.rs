use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use super::*;
use crate::app::bug_report::Message as BugMsg;
use crate::app::{env, Request};
use bowshock_app_core::diagnostics;
use bowshock_app_core::glitchtip::{Dsn, ReportKind};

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
    assert_eq!(app.bug_report().kind(), ReportKind::Bug);
    assert!(app.bug_report().include_logs());
    assert!(!app.bug_report().is_sending());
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

#[test]
fn feedback_mode_toggles_logs_contact_and_submission() {
    let dir = temp_log_dir("feedback");
    let mut app = App::launch_in(env::Env { log_dir: Some(dir.clone()), ..env::Env::for_tests() }, false);
    let _ = app.update(Message::Request(Request::ReportBug));
    assert_eq!(app.bug_report().kind(), ReportKind::Bug);
    assert!(app.bug_report().include_logs());

    let _ = app.update(Message::BugReport(BugMsg::KindChanged(ReportKind::Feedback)));
    assert_eq!(app.bug_report().kind(), ReportKind::Feedback);
    assert!(!app.bug_report().include_logs());
    assert!(app.bug_report().issue_url().contains("title=Feedback"));
    assert!(app.bug_report().view().is_some());

    let _ = app.update(Message::BugReport(BugMsg::NoteChanged("Add keyboard shortcut for cutaway".to_string())));
    let _ = app.update(Message::BugReport(BugMsg::ContactChanged("pilot@example.com".to_string())));
    assert_eq!(app.bug_report().contact(), "pilot@example.com");
    let sub = app.bug_report().submission();
    assert_eq!(sub.kind, ReportKind::Feedback);
    assert_eq!(sub.summary, "Add keyboard shortcut for cutaway");
    assert_eq!(sub.contact, "pilot@example.com");
    assert!(sub.report.is_none());
    assert!(!sub.is_crash);

    let _ = app.update(Message::BugReport(BugMsg::IncludeLogsChanged(true)));
    assert!(app.bug_report().include_logs());
    assert!(app.bug_report().submission().report.is_some());
    assert!(app.bug_report().view().is_some());

    let _ = app.update(Message::BugReport(BugMsg::KindChanged(ReportKind::Bug)));
    assert_eq!(app.bug_report().kind(), ReportKind::Bug);
    assert!(app.bug_report().include_logs());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn send_state_transitions_and_dsn_gating() {
    let dir = temp_log_dir("send");
    let mut app = App::launch_in(env::Env { log_dir: Some(dir.clone()), ..env::Env::for_tests() }, false);
    let _ = app.update(Message::Request(Request::ReportBug));

    app.bug_report.set_dsn(None);
    assert!(!app.bug_report().can_send());
    assert!(app.bug_report().view().is_some());
    let _ = app.update(Message::BugReport(BugMsg::Send));
    assert!(!app.bug_report().is_sending());
    assert!(app.bug_report().feedback_text().unwrap_or("").contains("Direct reporting is not configured"));

    let dsn = Dsn::parse("https://abc123@127.0.0.1:1/42").unwrap();
    app.bug_report.set_dsn(Some(dsn));
    assert!(app.bug_report().can_send());

    // Explicit Send transitions into Sending… state and disables repeat clicks.
    let _ = app.update(Message::BugReport(BugMsg::Send));
    assert!(app.bug_report().is_sending());
    assert!(!app.bug_report().can_send());
    assert_eq!(app.bug_report().feedback_text(), Some("Sending\u{2026}"));
    assert!(app.bug_report().view().is_some());

    // Success transitions to Sent (id …).
    let _ = app.update(Message::BugReport(BugMsg::SendFinished(Ok("0123456789abcdef0123456789abcdef".to_string()))));
    assert!(!app.bug_report().is_sending());
    assert!(app.bug_report().can_send());
    assert_eq!(app.bug_report().feedback_text(), Some("Sent (id 0123456789abcdef0123456789abcdef)"));

    // Failure displays error text and re-enables Send.
    let _ = app.update(Message::BugReport(BugMsg::SendFinished(Err("Server returned HTTP 503".to_string()))));
    assert!(!app.bug_report().is_sending());
    assert!(app.bug_report().can_send());
    assert_eq!(app.bug_report().feedback_text(), Some("Server returned HTTP 503"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn modal_captures_app_context_and_respects_include_rocket() {
    let dir = temp_log_dir("context-rocket");
    let mut app = App::launch_in(env::Env { log_dir: Some(dir.clone()), ..env::Env::for_tests() }, false);
    let _ = app.update(Message::Mode(crate::app::Mode::Simulate));
    let _ = app.update(Message::Request(Request::ReportBug));

    let ctx_snap = app.bug_report().app_context().expect("app context captured on open");
    assert_eq!(ctx_snap.mode, "Simulate");
    assert_eq!(ctx_snap.theme, if app.ctx().dark { "dark" } else { "light" });
    assert_eq!(ctx_snap.units, app.ctx().units.label());
    assert!(ctx_snap.stages >= 1);
    assert_eq!(ctx_snap.dirty, app.ctx().doc.is_dirty());

    // Rocket snapshot is opt-in and off by default.
    assert!(!app.bug_report().include_rocket());
    assert!(app.bug_report().rocket_snapshot().is_none());
    let sub = app.bug_report().submission();
    assert_eq!(sub.app_context.as_ref(), Some(ctx_snap));
    assert!(sub.rocket_snapshot.is_none());
    assert!(!app.bug_report().report_text().contains("## Rocket snapshot"));

    // Enabling Include current rocket serializes the rocket into submission and saved report.
    let _ = app.update(Message::BugReport(BugMsg::IncludeRocketChanged(true)));
    assert!(app.bug_report().include_rocket());
    let snap = app.bug_report().submission().rocket_snapshot.expect("rocket snapshot attached");
    assert!(snap.starts_with('{') && snap.contains("\"parts\""));
    assert!(app.bug_report().report_text().contains("## Rocket snapshot"));
    assert!(app.bug_report().view().is_some());

    let _ = app.update(Message::BugReport(BugMsg::SaveReport));
    let saved = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("bowshock-report-")))
        .expect("saved report file");
    let saved_text = fs::read_to_string(&saved).unwrap();
    assert!(saved_text.contains("## Rocket snapshot"));
    assert!(saved_text.contains("\"parts\""));

    // Turning it off clears the snapshot again.
    let _ = app.update(Message::BugReport(BugMsg::IncludeRocketChanged(false)));
    assert!(!app.bug_report().include_rocket());
    assert!(app.bug_report().submission().rocket_snapshot.is_none());
    assert!(!app.bug_report().report_text().contains("## Rocket snapshot"));

    let _ = fs::remove_dir_all(&dir);
}
