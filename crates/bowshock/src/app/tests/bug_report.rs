use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use super::*;
use crate::app::bug_report::Message as BugMsg;
use crate::app::{env, Request};
use bowshock_app_core::diagnostics;
use bowshock_app_core::glitchtip::{Dsn, ReportKind};
use iced::widget::text_editor;

fn edit_note(app: &mut App, note: &str) {
    let action = text_editor::Action::Edit(text_editor::Edit::Paste(Arc::new(note.into())));
    let _ = app.update(Message::BugReport(BugMsg::NoteEdited(action)));
}

fn dialog_at_min_size(app: &App) -> iced_test::Simulator<'_, Message> {
    iced_test::Simulator::with_size(iced::Settings::default(), iced::Size::new(1120.0, 640.0), app.bug_report().view().unwrap())
}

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

    edit_note(&mut app, "Fin editor glitch");
    assert_eq!(app.bug_report().submission().summary, "Fin editor glitch");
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
fn compact_report_preserves_paste_and_crash_draft_until_discarded() {
    use iced::advanced::clipboard::{self, Content};
    use iced::event::Status;
    use iced::mouse::{Button, Event as MouseEvent};
    use iced_test::futures::futures::{FutureExt, StreamExt};
    use iced_test::runtime::{self, task, Action};

    let dir = temp_log_dir("compact-crash");
    let backtrace = "0: bowshock::test\n".repeat(40);
    diagnostics::write_crash_log(&dir, "modal crash fixture", "src/test.rs:42:1", &backtrace, "Build", &[]).unwrap();
    let mut app = App::launch_in(env::Env { log_dir: Some(dir.clone()), ..env::Env::for_tests() }, false);
    let _ = app.update(Message::BugReport(BugMsg::OpenCrash));
    let _ = app.update(Message::BugReport(BugMsg::KindChanged(ReportKind::Feedback)));
    let _ = app.update(Message::BugReport(BugMsg::IncludeLogsChanged(true)));
    let _ = app.update(Message::BugReport(BugMsg::IncludeRocketChanged(true)));
    let _ = app.update(Message::BugReport(BugMsg::ContactChanged("pilot@example.com".into())));

    let description = "Open the editor\nPick the fin\nChange its span";
    let messages = {
        let mut ui = dialog_at_min_size(&app);
        ui.click(iced::widget::Id::new("bug-report-description")).expect("description is visible");
        let paste = iced::Event::Clipboard(clipboard::Event::Read(Ok(Arc::new(Content::Text(description.into())))));
        assert_eq!(ui.simulate([paste]), [Status::Captured]);
        ui.point_at((10.0, 10.0));
        ui.simulate([iced::Event::Mouse(MouseEvent::ButtonPressed(Button::Left)), iced::Event::Mouse(MouseEvent::ButtonReleased(Button::Left))]);
        ui.into_messages()
    };
    for message in messages {
        let _ = app.update(message);
    }
    assert!(!app.bug_report().is_open(), "the backdrop hides the dialog");
    let _ = app.update(Message::Request(Request::ReportBug));
    let reopened = app.bug_report().submission();
    assert_eq!(reopened.summary, description);
    assert_eq!(reopened.contact, "pilot@example.com");
    assert_eq!(reopened.kind, ReportKind::Feedback);
    assert!(reopened.is_crash && reopened.rocket_snapshot.is_some());
    assert!(reopened.report.unwrap().contains("modal crash fixture"));
    assert!(app.bug_report().issue_url().contains("title=Crash%3A%20Open%20the%20editor&body="));

    let messages = {
        let mut ui = dialog_at_min_size(&app);
        ui.click("Copy").expect("Copy is reachable with a long crash log at 1120×640");
        ui.click("Close").expect("Close is reachable without scrolling the form");
        ui.into_messages()
    };
    let mut clipboard = None;
    for message in messages {
        let copy = matches!(message, Message::BugReport(BugMsg::CopyReport));
        let task = app.update(message);
        if copy {
            clipboard = task::into_stream(task);
        }
    }
    assert!(!app.bug_report().is_open(), "the Close button hides the dialog");
    let mut clipboard = clipboard.expect("Copy queues a clipboard task");
    let Some(Some(Action::Clipboard(runtime::clipboard::Action::Write { content: Content::Text(markdown), channel }))) = clipboard.next().now_or_never() else {
        panic!("expected the copied Markdown");
    };
    assert!(markdown.contains(description));
    assert!(markdown.contains("modal crash fixture"));
    let _ = app.update(Message::Request(Request::ReportBug));
    channel.send(Ok(())).unwrap();
    let Some(Some(Action::Output(copy_result))) = clipboard.next().now_or_never() else { panic!("expected the clipboard result") };
    let _ = app.update(copy_result);
    assert!(app.bug_report().feedback_text().is_none(), "the previous view's copy result cannot overwrite this view's status");
    assert_eq!(app.bug_report().submission().summary, description);

    let messages = {
        let mut ui = dialog_at_min_size(&app);
        ui.click("Discard draft").expect("Discard is reachable without scrolling");
        ui.into_messages()
    };
    for message in messages {
        let _ = app.update(message);
    }
    assert!(!app.bug_report().is_open());
    let _ = app.update(Message::Request(Request::ReportBug));
    let fresh = app.bug_report().submission();
    assert!(fresh.summary.is_empty() && fresh.contact.is_empty());
    assert!(!fresh.is_crash && fresh.rocket_snapshot.is_none());
    assert!(!fresh.report.unwrap().contains("## Crash log"));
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

    edit_note(&mut app, "Add keyboard shortcut for cutaway");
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

    let request = app.bug_report().send_request().unwrap();
    // Sent: the form closes with a notice, so the same report cannot be sent again.
    let _ = app.update(Message::BugReport(BugMsg::SendFinished { request, outcome: Ok("0123456789abcdef0123456789abcdef".into()) }));
    assert!(!app.bug_report().is_sending());
    assert!(!app.bug_report().is_open() && app.bug_report().view().is_none());
    assert_eq!(app.ctx.notice.as_ref().map(|n| n.0.as_str()), Some("Report sent. Thank you."));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn send_completion_only_applies_to_its_unchanged_draft() {
    let dir = temp_log_dir("send-race");
    diagnostics::write_crash_log(&dir, "send crash fixture", "src/test.rs:42:1", "bt", "Build", &[]).unwrap();
    let mut app = App::launch_in(env::Env { log_dir: Some(dir.clone()), ..env::Env::for_tests() }, false);
    let _ = app.update(Message::BugReport(BugMsg::OpenCrash));
    let dsn = Dsn::parse("https://abc123@127.0.0.1:1/42").unwrap();
    app.bug_report.set_dsn(Some(dsn.clone()));
    edit_note(&mut app, "First description");
    let _ = app.update(Message::BugReport(BugMsg::ContactChanged("pilot@example.com".into())));
    let _ = app.update(Message::BugReport(BugMsg::Send));
    let first = app.bug_report().send_request().unwrap();
    let _ = app.update(Message::Cancel);
    let _ = app.update(Message::Request(Request::ReportBug));
    app.bug_report.set_dsn(Some(dsn));
    let _ = app.update(Message::BugReport(BugMsg::Send));
    assert_eq!(app.bug_report().send_request(), Some(first), "reopening the same draft does not start another upload");

    let _ = app.update(Message::BugReport(BugMsg::NoteEdited(text_editor::Action::SelectAll)));
    edit_note(&mut app, "Updated description");
    let _ = app.update(Message::BugReport(BugMsg::Send));
    let second = app.bug_report().send_request().unwrap();
    let _ = app.update(Message::BugReport(BugMsg::SendFinished { request: first, outcome: Ok("old success".into()) }));
    assert!(!app.bug_report().can_send(), "the stale completion must not end the newer upload");
    assert_eq!(app.bug_report().feedback_text(), Some("Sending…"));
    assert_eq!(app.bug_report().submission().summary, "Updated description");

    let _ = app.update(Message::BugReport(BugMsg::SendFinished { request: second, outcome: Err("Server returned HTTP 503".into()) }));
    assert!(app.bug_report().can_send());
    assert_eq!(app.bug_report().feedback_text(), Some("Server returned HTTP 503"));
    let failed = app.bug_report().submission();
    assert_eq!(failed.summary, "Updated description");
    assert_eq!(failed.contact, "pilot@example.com");
    assert!(failed.is_crash);

    let _ = app.update(Message::BugReport(BugMsg::Send));
    let retry = app.bug_report().send_request().unwrap();
    let _ = app.update(Message::BugReport(BugMsg::Close));
    let _ = app.update(Message::BugReport(BugMsg::SendFinished { request: retry, outcome: Ok("latest success".into()) }));
    let _ = app.update(Message::Request(Request::ReportBug));
    assert_eq!(app.bug_report().feedback_text(), None, "a sent report leaves nothing behind");
    let fresh = app.bug_report().submission();
    assert!(fresh.summary.is_empty() && fresh.contact.is_empty());
    assert!(!fresh.is_crash);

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

    // Enabling Include rocket & undo history serializes rocket, undo steps, and zip bundle.
    app.ctx_mut().doc.edit("Rename rocket", |r| r.name = "ZipTest".to_string());
    let _ = app.update(Message::BugReport(BugMsg::IncludeRocketChanged(true)));
    assert!(app.bug_report().include_rocket());
    let sub = app.bug_report().submission();
    let snap = sub.rocket_snapshot.expect("rocket snapshot attached");
    assert!(snap.starts_with('{') && snap.contains("\"parts\""));
    assert_eq!(sub.undo_steps, vec!["undo: Rename rocket"]);
    assert!(sub.bundle_zip_b64.as_deref().is_some_and(|s| !s.is_empty()));
    assert!(app.bug_report().report_text().contains("## Rocket snapshot"));
    assert!(app.bug_report().view().is_some());

    let _ = app.update(Message::BugReport(BugMsg::SaveReport));
    let saved = fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("bowshock-bundle-") && n.ends_with(".zip")))
        .expect("saved zip bundle");
    let zip_bytes = fs::read(&saved).unwrap();
    assert!(zip_bytes.starts_with(&[0x50, 0x4b, 0x03, 0x04]));
    for entry in ["state.json", "logs.txt", "rocket.bowshock", "history.bowhist", "undo-steps.txt"] {
        assert!(zip_bytes.windows(entry.len()).any(|w| w == entry.as_bytes()), "missing {entry} in zip");
    }

    // Turning it off clears the snapshot, undo steps, and bundle again.
    let _ = app.update(Message::BugReport(BugMsg::IncludeRocketChanged(false)));
    assert!(!app.bug_report().include_rocket());
    let off = app.bug_report().submission();
    assert!(off.rocket_snapshot.is_none() && off.undo_steps.is_empty() && off.bundle_zip_b64.is_none());
    assert!(!app.bug_report().report_text().contains("## Rocket snapshot"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn crash_report_falls_back_to_saved_recovery_when_open_doc_is_blank() {
    use bowshock_app_core::document::Document;
    use bowshock_app_core::recovery::Recovery;
    use bowshock_model::{NoseShape, PartKind};

    let log_dir = temp_log_dir("crash-rec-logs");
    let rec_dir = temp_log_dir("crash-rec-state");
    diagnostics::write_crash_log(&log_dir, "boom", "src/test.rs:9:1", "bt", "Build", &[]).unwrap();

    let mut app = App::launch_in(env::Env { log_dir: Some(log_dir.clone()), recovery_dir: Some(rec_dir.clone()), ..env::Env::for_tests() }, false);
    assert!(app.ctx().doc.rocket().parts().is_empty(), "open doc starts blank");

    // Write an abandoned crash-recovery file containing a rocket + undo history.
    let mut crashed = Document::default();
    crashed.edit("Add nose", |r| {
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
    });
    crashed.edit("Name crashed", |r| r.name = "RecoveredBird".to_string());
    let mut rec = Recovery::new(Some(rec_dir.clone()), None);
    rec.update(&crashed, None);
    rec.flush();
    drop(rec);

    let _ = app.update(Message::BugReport(BugMsg::OpenCrash));
    let _ = app.update(Message::BugReport(BugMsg::IncludeRocketChanged(true)));
    let sub = app.bug_report().submission();
    assert!(sub.is_crash);
    assert!(sub.rocket_snapshot.as_deref().is_some_and(|s| s.contains("RecoveredBird")));
    assert_eq!(sub.undo_steps, vec!["undo: Add nose", "undo: Name crashed"]);
    assert!(sub.bundle_zip_b64.is_some());

    let _ = app.update(Message::BugReport(BugMsg::SaveReport));
    let saved = fs::read_dir(&log_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("bowshock-bundle-") && n.ends_with(".zip")))
        .expect("saved crash bundle zip");
    let zip_bytes = fs::read(&saved).unwrap();
    for entry in ["state.json", "logs.txt", "crash.log", "rocket.bowshock", "history.bowhist", "undo-steps.txt"] {
        assert!(zip_bytes.windows(entry.len()).any(|w| w == entry.as_bytes()), "missing {entry} in crash zip");
    }

    let _ = fs::remove_dir_all(&log_dir);
    let _ = fs::remove_dir_all(&rec_dir);
}
