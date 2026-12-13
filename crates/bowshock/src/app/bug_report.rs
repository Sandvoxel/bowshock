//! In-app Bug Report modal and startup unseen-crash notice banner.

use std::path::PathBuf;

use bowshock_app_core::bundle::{self, BundleInput};
use bowshock_app_core::diagnostics::{self, CrashReport, Level};
use bowshock_app_core::document::Document;
use bowshock_app_core::glitchtip::{self, AppContext, Dsn, ReportKind, Submission};
use bowshock_app_core::{history, open, recovery, worker, Ctx};
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL, TOPBAR_H};
use bowshock_ui::widgets::button::{button, icon_button, Weight};
use bowshock_ui::widgets::field::checkbox;
use bowshock_ui::widgets::glyph::{icon, Mark, Tone};
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::segmented::segmented;
use iced::widget::{column, container, mouse_area, row, scrollable, text, text_editor, text_input, Space};
use iced::{Background, Center, Element, Fill, Length, Padding, Task, Theme, Widget};

use crate::app::Message as AppMessage;

const MODAL_W: f32 = 600.0;
const BODY_MAX_H: f32 = 420.0;
const DESCRIPTION_H: f32 = 96.0;
const PREVIEW_H: f32 = 140.0;
const BANNER_W: f32 = 340.0;
const PREVIEW_LINES: usize = 1000;

/// Bug Report modal and crash banner messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Open the modal (attaching any pending unseen crash automatically).
    Open,
    /// Open the modal pre-loaded with the pending startup crash.
    OpenCrash,
    /// Dismiss the startup crash notice banner and mark the crash as seen.
    DismissCrashBanner,
    /// Hide the modal without discarding the draft.
    Close,
    /// Explicitly discard the local draft and close the modal.
    Discard,
    /// User switched between Bug and Feedback modes.
    KindChanged(ReportKind),
    /// User interacted with the multiline description editor.
    NoteEdited(text_editor::Action),
    /// User edited the optional contact input.
    ContactChanged(String),
    /// User toggled whether diagnostic logs are included.
    IncludeLogsChanged(bool),
    /// User toggled whether the current rocket JSON snapshot is included.
    IncludeRocketChanged(bool),
    /// Copy the full redacted Markdown report to the clipboard.
    CopyReport,
    /// Result of a clipboard write for this report.
    CopyFinished { request: u64, outcome: Result<(), String> },
    /// Save the report (`.txt`, or `.zip` bundle when rocket is included) and open the folder.
    SaveReport,
    /// Open a pre-filled GitHub new-issue URL in the browser.
    OpenGitHubIssue,
    /// Explicitly send the report/feedback directly to the configured GlitchTip DSN.
    Send,
    /// Result of an in-flight GlitchTip upload.
    SendFinished { request: u64, outcome: Result<String, String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Feedback {
    Info(String),
    Ok(String),
    Err(String),
}

/// State of the in-app Bug Report / Feedback modal and startup crash notice.
#[derive(Debug, Clone)]
pub struct BugReportModal {
    open: bool,
    kind: ReportKind,
    include_logs: bool,
    include_rocket: bool,
    request_seq: u64,
    send_request: Option<u64>,
    copy_request: Option<u64>,
    dsn: Option<Dsn>,
    pending_crash: Option<CrashReport>,
    crash: Option<CrashReport>,
    note: text_editor::Content,
    contact: String,
    recent: Vec<String>,
    preview: String,
    app_context: Option<AppContext>,
    rocket_snapshot: Option<String>,
    rocket_json: Option<String>,
    state_json: String,
    rocket_bowshock: Option<Vec<u8>>,
    history_bowhist: Option<Vec<u8>>,
    undo_steps: Vec<String>,
    feedback: Option<Feedback>,
}

impl Default for BugReportModal {
    fn default() -> Self {
        Self {
            open: false,
            kind: ReportKind::Bug,
            include_logs: true,
            include_rocket: false,
            request_seq: 0,
            send_request: None,
            copy_request: None,
            dsn: None,
            pending_crash: None,
            crash: None,
            note: text_editor::Content::new(),
            contact: String::new(),
            recent: Vec::new(),
            preview: String::new(),
            app_context: None,
            rocket_snapshot: None,
            rocket_json: None,
            state_json: String::new(),
            rocket_bowshock: None,
            history_bowhist: None,
            undo_steps: Vec::new(),
            feedback: None,
        }
    }
}

impl BugReportModal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether direct GlitchTip sending is currently enabled.
    pub fn can_send(&self) -> bool {
        self.dsn.is_some() && self.send_request.is_none()
    }

    #[cfg(test)]
    pub fn has_pending_crash(&self) -> bool {
        self.pending_crash.is_some()
    }

    #[cfg(test)]
    pub fn has_crash(&self) -> bool {
        self.crash.is_some()
    }

    #[cfg(test)]
    pub fn kind(&self) -> ReportKind {
        self.kind
    }

    #[cfg(test)]
    pub fn include_logs(&self) -> bool {
        self.include_logs
    }

    #[cfg(test)]
    pub fn include_rocket(&self) -> bool {
        self.include_rocket
    }

    #[cfg(test)]
    pub fn app_context(&self) -> Option<&AppContext> {
        self.app_context.as_ref()
    }

    #[cfg(test)]
    pub fn rocket_snapshot(&self) -> Option<&str> {
        self.rocket_snapshot.as_deref()
    }

    #[cfg(test)]
    pub fn is_sending(&self) -> bool {
        self.send_request.is_some()
    }

    #[cfg(test)]
    pub fn send_request(&self) -> Option<u64> {
        self.send_request
    }

    #[cfg(test)]
    pub fn contact(&self) -> &str {
        &self.contact
    }

    #[cfg(test)]
    pub fn preview(&self) -> &str {
        &self.preview
    }

    #[cfg(test)]
    pub fn feedback_text(&self) -> Option<&str> {
        match self.feedback.as_ref()? {
            Feedback::Info(s) | Feedback::Ok(s) | Feedback::Err(s) => Some(s.as_str()),
        }
    }

    #[cfg(test)]
    pub fn set_dsn(&mut self, dsn: Option<Dsn>) {
        self.dsn = dsn;
    }

    /// Records an unseen crash found on startup so the banner is shown.
    pub fn set_pending_crash(&mut self, crash: CrashReport) {
        self.pending_crash = Some(crash);
    }

    fn show(&mut self, ctx: &Ctx, screen_detail: Option<String>) {
        if self.open {
            return;
        }
        if self.crash.is_none() {
            self.crash = self.pending_crash.take();
            if let (Some(crash), Some(dir)) = (&self.crash, resolved_log_dir(ctx)) {
                let _ = diagnostics::mark_crash_seen(&dir, &crash.file_name);
            }
        }
        self.recent = diagnostics::recent_lines(PREVIEW_LINES);
        self.refresh_preview();
        self.dsn = glitchtip::configured_dsn();
        self.refresh_context(ctx, screen_detail);
        self.open = true;
    }

    fn close(&mut self) {
        self.open = false;
        self.copy_request = None;
    }

    fn refresh_preview(&mut self) {
        self.preview = diagnostics::diagnostic_preview(self.crash.as_ref().map(|c| c.contents.as_str()), &self.recent);
    }

    fn next_request(&mut self) -> u64 {
        self.request_seq += 1;
        self.request_seq
    }

    fn draft_changed(&mut self) {
        // A result for the previous payload must not clear the user's newer edits.
        self.send_request = None;
        self.copy_request = None;
        self.feedback = None;
    }

    fn reset_draft(&mut self) {
        self.draft_changed();
        self.kind = ReportKind::Bug;
        self.include_logs = true;
        self.include_rocket = false;
        self.crash = None;
        self.note = text_editor::Content::new();
        self.contact.clear();
        self.rocket_snapshot = None;
        self.rocket_json = None;
        self.rocket_bowshock = None;
        self.history_bowhist = None;
        self.undo_steps.clear();
        self.refresh_preview();
    }

    fn has_draft(&self) -> bool {
        !self.note.is_empty()
            || !self.contact.is_empty()
            || self.crash.is_some()
            || self.kind != ReportKind::Bug
            || !self.include_logs
            || self.include_rocket
            || self.send_request.is_some()
    }

    fn refresh_context(&mut self, ctx: &Ctx, screen_detail: Option<String>) {
        self.app_context = Some(AppContext::from_ctx(ctx).with_screen_detail(screen_detail));
        self.state_json = bundle::state_json(ctx, self.app_context.as_ref());
        self.refresh_rocket_bundle(ctx);
    }

    fn refresh_rocket_bundle(&mut self, ctx: &Ctx) {
        if !self.include_rocket {
            self.rocket_snapshot = None;
            self.rocket_json = None;
            self.rocket_bowshock = None;
            self.history_bowhist = None;
            self.undo_steps.clear();
            return;
        }
        // Post-crash fallback: bundle the crashed recovery doc + undo tree if the open doc is blank.
        if self.crash.is_some() && is_blank_doc(&ctx.doc) {
            if let Some(rec) = ctx.env.recovery_dir.as_deref().and_then(recovery::latest_bundle) {
                self.rocket_snapshot = glitchtip::snapshot_rocket(&rec.rocket);
                self.rocket_json = bundle::rocket_json(&rec.rocket);
                self.rocket_bowshock = Some(rec.rocket_bowshock);
                self.history_bowhist = Some(rec.history_bowhist);
                self.undo_steps = rec.undo_steps;
                return;
            }
        }
        let rocket = ctx.doc.rocket();
        self.rocket_snapshot = glitchtip::snapshot_rocket(rocket);
        self.rocket_json = bundle::rocket_json(rocket);
        let bowshock = rocket.to_bytes();
        let hist = ctx.doc.history();
        self.undo_steps = history::step_summaries(&hist);
        self.history_bowhist = history::encode_history(history::fnv1a(&bowshock), &hist).ok();
        self.rocket_bowshock = Some(bowshock);
    }

    fn bundle_input(&self) -> BundleInput {
        let state_json = if self.state_json.is_empty() { "{}".to_string() } else { self.state_json.clone() };
        BundleInput {
            state_json,
            logs_txt: if self.include_logs { self.recent.join("\n") } else { String::new() },
            crash_log: self.include_logs.then(|| self.crash.as_ref().map(|c| c.contents.clone())).flatten(),
            rocket_bowshock: self.include_rocket.then(|| self.rocket_bowshock.clone()).flatten(),
            rocket_json: self.include_rocket.then(|| self.rocket_json.clone()).flatten(),
            history_bowhist: self.include_rocket.then(|| self.history_bowhist.clone()).flatten(),
            undo_summary_txt: self.include_rocket.then(|| bundle::format_undo_summary(&self.undo_steps)),
        }
    }

    fn diagnostic_report_text(&self, note: &str) -> String {
        if self.include_logs {
            diagnostics::build_report(note, self.crash.as_ref().map(|c| c.contents.as_str()), &self.recent)
        } else {
            let note = note.trim();
            let note_body = if note.is_empty() { "(not provided)" } else { note };
            diagnostics::redact_paths(&format!("## Feedback\n\n{note_body}\n\n## Environment\n\n- {}\n", diagnostics::system_summary()))
        }
    }

    /// Builds the full redacted Markdown report for local copy/save and fallback links.
    pub fn report_text(&self) -> String {
        self.report_with_note(&self.note.text())
    }

    fn report_with_note(&self, note: &str) -> String {
        let mut text = self.diagnostic_report_text(note);
        if self.include_rocket {
            if let Some(rocket) = &self.rocket_snapshot {
                text.push_str("\n## Rocket snapshot\n\n```json\n");
                text.push_str(rocket);
                text.push_str("\n```\n");
            }
        }
        text
    }

    /// Builds the GlitchTip submission payload for the current modal state.
    pub fn submission(&self) -> Submission {
        let summary = self.note.text();
        let report = self.include_logs.then(|| self.diagnostic_report_text(&summary));
        let bundle_zip_b64 =
            if self.include_rocket { bundle::build_zip(&self.bundle_input()).ok().and_then(|zip| glitchtip::encode_bundle_zip_b64(&zip)) } else { None };
        Submission {
            kind: self.kind,
            summary,
            contact: self.contact.clone(),
            report,
            is_crash: self.crash.is_some(),
            app_context: self.app_context.clone(),
            rocket_snapshot: self.include_rocket.then(|| self.rocket_snapshot.clone()).flatten(),
            undo_steps: if self.include_rocket { self.undo_steps.clone() } else { Vec::new() },
            bundle_zip_b64,
        }
    }

    /// Builds the GitHub issue title and URL for the current modal state.
    pub fn issue_url(&self) -> String {
        let note = self.note.text();
        let first_line = note.trim_start().lines().next().unwrap_or_default().trim_end();
        let title = if !first_line.is_empty() {
            let short: String = first_line.chars().take(72).collect();
            if self.crash.is_some() {
                format!("Crash: {short}")
            } else {
                short
            }
        } else if self.crash.is_some() {
            "Crash report".to_string()
        } else if self.kind == ReportKind::Feedback {
            "Feedback".to_string()
        } else {
            "Bug report".to_string()
        };
        diagnostics::github_issue_url(&title, &self.report_with_note(&note))
    }
    pub fn update(&mut self, message: Message, ctx: &mut Ctx, screen_detail: Option<String>) -> Task<AppMessage> {
        match message {
            Message::Open | Message::OpenCrash => {
                self.show(ctx, screen_detail);
                Task::none()
            }
            Message::DismissCrashBanner => {
                if let (Some(crash), Some(d)) = (self.pending_crash.take(), resolved_log_dir(ctx)) {
                    let _ = diagnostics::mark_crash_seen(&d, &crash.file_name);
                }
                Task::none()
            }
            Message::Close => {
                self.close();
                Task::none()
            }
            Message::Discard => {
                self.reset_draft();
                self.close();
                Task::none()
            }
            Message::KindChanged(kind) => {
                if self.kind != kind {
                    self.draft_changed();
                    self.kind = kind;
                    self.include_logs = kind == ReportKind::Bug;
                }
                Task::none()
            }
            Message::NoteEdited(action) => {
                if action.is_edit() {
                    self.draft_changed();
                }
                self.note.perform(action);
                Task::none()
            }
            Message::ContactChanged(text) => {
                if self.contact != text {
                    self.draft_changed();
                    self.contact = text;
                }
                Task::none()
            }
            Message::IncludeLogsChanged(on) => {
                if self.include_logs != on {
                    self.draft_changed();
                    self.include_logs = on;
                }
                Task::none()
            }
            Message::IncludeRocketChanged(on) => {
                if self.include_rocket != on {
                    self.draft_changed();
                    self.include_rocket = on;
                    self.refresh_rocket_bundle(ctx);
                }
                Task::none()
            }
            Message::CopyReport => {
                self.refresh_context(ctx, screen_detail);
                let report = self.report_text();
                let request = self.next_request();
                self.copy_request = Some(request);
                iced::clipboard::write(report)
                    .map(move |res| AppMessage::BugReport(Message::CopyFinished { request, outcome: res.map_err(|e| format!("{e:?}")) }))
            }
            Message::CopyFinished { request, outcome } => {
                if self.copy_request != Some(request) {
                    return Task::none();
                }
                self.copy_request = None;
                self.feedback = Some(match outcome {
                    Ok(()) => Feedback::Ok("Copied diagnostic report to clipboard.".to_string()),
                    Err(why) => Feedback::Err(format!("Could not copy report: {why}")),
                });
                Task::none()
            }
            Message::SaveReport => {
                self.copy_request = None;
                let Some(target_dir) = resolved_log_dir(ctx) else {
                    self.feedback = Some(Feedback::Err("Log directory is not configured.".to_string()));
                    return Task::none();
                };
                self.refresh_context(ctx, screen_detail);
                let saved = if self.include_rocket {
                    bundle::save_zip(&target_dir, &self.bundle_input())
                } else {
                    diagnostics::save_report(&target_dir, &self.report_text()).map_err(|e| e.to_string())
                };
                match saved {
                    Ok(path) => {
                        let shown = diagnostics::redact_paths(&path.display().to_string());
                        diagnostics::log(
                            Level::Info,
                            "diagnostics",
                            format!("report_saved kind={} path={shown}", if self.include_rocket { "zip" } else { "txt" }),
                        );
                        self.feedback = Some(Feedback::Ok(format!("Saved to {shown}")));
                        if cfg!(test) {
                            Task::none()
                        } else {
                            worker::perform(move || open::open(&target_dir), |_| AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing))
                        }
                    }
                    Err(e) => {
                        diagnostics::log(Level::Error, "diagnostics", format!("report_save_failed err={e}"));
                        self.feedback = Some(Feedback::Err(format!("Could not save report: {e}")));
                        Task::none()
                    }
                }
            }
            Message::OpenGitHubIssue => {
                self.copy_request = None;
                let url = self.issue_url();
                self.feedback = Some(Feedback::Ok("Opened GitHub issue in browser.".to_string()));
                if cfg!(test) {
                    Task::none()
                } else {
                    worker::perform(move || open::open(&url), |_| AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing))
                }
            }
            Message::Send => {
                if self.send_request.is_some() {
                    return Task::none();
                }
                let Some(dsn) = self.dsn.clone() else {
                    self.feedback = Some(Feedback::Err("Direct reporting is not configured in this build.".to_string()));
                    return Task::none();
                };
                self.refresh_context(ctx, screen_detail);
                let sub = self.submission();
                let request = self.next_request();
                self.send_request = Some(request);
                self.copy_request = None;
                self.feedback = Some(Feedback::Info("Sending\u{2026}".to_string()));
                if cfg!(test) {
                    Task::none()
                } else {
                    Task::perform(worker::offload(move || glitchtip::send(&dsn, &sub)), move |res| {
                        let outcome = res.unwrap_or_else(|| Err("Report upload was interrupted.".to_string()));
                        AppMessage::BugReport(Message::SendFinished { request, outcome })
                    })
                }
            }
            Message::SendFinished { request, outcome } => {
                if self.send_request != Some(request) {
                    return Task::none();
                }
                self.send_request = None;
                self.copy_request = None;
                match outcome {
                    // Sent: the form closes and starts fresh next time, so one report cannot go twice; a failure keeps it open to retry.
                    Ok(id) => {
                        diagnostics::log(Level::Info, "diagnostics", format!("Sent report {id}"));
                        self.reset_draft();
                        self.feedback = None;
                        self.close();
                        ctx.notify(if self.kind == ReportKind::Feedback { "Feedback sent. Thank you." } else { "Report sent. Thank you." });
                    }
                    Err(err) => {
                        diagnostics::log(Level::Error, "diagnostics", format!("Failed to send report: {err}"));
                        self.feedback = Some(Feedback::Err(err));
                    }
                }
                Task::none()
            }
        }
    }

    /// Non-modal floating crash notice banner shown on startup when an unseen crash log exists.
    pub fn banner_view(&self) -> Option<Element<'_, AppMessage>> {
        if self.open || self.pending_crash.is_none() {
            return None;
        }
        let wrap = AppMessage::BugReport;
        let nothing = AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing);
        let close: Element<'_, AppMessage> = icon_button(Mark::Close, "Dismiss").on_press(wrap(Message::DismissCrashBanner)).into();
        let head =
            row![icon(Mark::Warning, Tone::Warn, 14.0), text("Bowshock closed unexpectedly last time").size(TEXT_BODY).style(theme::ink).width(Fill), close,]
                .spacing(SPACE_2)
                .align_y(Center);
        let note = text("A crash log was saved. Review and send a report to help fix it.").size(12.0).style(theme::muted);
        let report: Element<'_, AppMessage> = button("Report crash…", Weight::Primary).on_press(wrap(Message::OpenCrash)).into();
        let dismiss: Element<'_, AppMessage> = button("Dismiss", Weight::Ghost).on_press(wrap(Message::DismissCrashBanner)).into();
        let actions = row![Space::new().width(Fill), dismiss, report].spacing(SPACE_2).align_y(Center);
        let inner = column![head, note, actions].spacing(SPACE_2);
        let panel = container(mouse_area(inner).on_press(nothing)).width(BANNER_W).padding([SPACE_2 + 2.0, SPACE_3]).style(theme::overlay);
        Some(
            container(panel)
                .width(Fill)
                .height(Fill)
                .padding(Padding { top: TOPBAR_H + SPACE_2, right: SPACE_3, ..Padding::ZERO })
                .align_right(Fill)
                .align_top(Fill)
                .boxed(),
        )
    }

    /// Modal card over a dimmed backdrop when open.
    pub fn view(&self) -> Option<Element<'_, AppMessage>> {
        if !self.open {
            return None;
        }
        let wrap = AppMessage::BugReport;
        let nothing = AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing);

        let mut items: Vec<Element<'_, AppMessage>> = Vec::new();
        let kind_toggle = segmented(&[(ReportKind::Bug, "Bug"), (ReportKind::Feedback, "Feedback")], self.kind, move |k| wrap(Message::KindChanged(k)));
        let top_row = row![kind_toggle, Space::new().width(Fill), text(diagnostics::system_summary()).font(MONO).size(12.0).style(theme::muted)]
            .spacing(SPACE_2)
            .align_y(Center);
        items.push(top_row.boxed());

        if let Some(crash) = &self.crash {
            let banner = container(
                row![
                    icon(Mark::Error, Tone::Err, 15.0),
                    column![
                        text("Crash log attached from previous session").font(SANS_SEMIBOLD).size(TEXT_BODY).style(theme::colored(|t| t.err)),
                        text(format!("File: {} (home paths are redacted below)", crash.file_name)).size(11.5).style(theme::muted),
                    ]
                    .spacing(2),
                ]
                .spacing(SPACE_2)
                .align_y(Center),
            )
            .width(Fill)
            .padding([SPACE_2, SPACE_3])
            .style(|t: &Theme| {
                let tok = theme::tokens(t);
                container::Style {
                    background: Some(Background::Color(tok.err.scale_alpha(0.10))),
                    border: theme::frame(tok.err),
                    ..container::Style::default()
                }
            });
            items.push(banner.boxed());
        }

        let (note_label, note_placeholder) = match self.kind {
            ReportKind::Bug => ("What happened?", "Briefly describe what you were doing\u{2026}"),
            ReportKind::Feedback => ("Your feedback", "Share an idea, suggestion, or experience\u{2026}"),
        };
        let note_input = column![
            text(note_label).size(TEXT_BODY).style(theme::ink),
            text_editor(&self.note)
                .id("bug-report-description")
                .placeholder(note_placeholder)
                .on_action(move |action| wrap(Message::NoteEdited(action)))
                .size(TEXT_BODY)
                .height(DESCRIPTION_H)
                .padding([SPACE_1 + 2.0, SPACE_2])
                .style(description_style),
        ]
        .spacing(SPACE_1);
        items.push(note_input.boxed());

        let contact_input = column![
            text("Contact (optional)").size(TEXT_BODY).style(theme::ink),
            text_input("Email or handle", &self.contact)
                .on_input(move |s| wrap(Message::ContactChanged(s)))
                .size(TEXT_BODY)
                .padding([SPACE_1 + 2.0, SPACE_2])
                .style(theme::input),
        ]
        .spacing(SPACE_1);
        items.push(contact_input.boxed());

        let logs_toggle = checkbox("Include diagnostic logs", self.include_logs, move |on| wrap(Message::IncludeLogsChanged(on)));
        let rocket_toggle = checkbox("Include rocket & undo history (.zip)", self.include_rocket, move |on| wrap(Message::IncludeRocketChanged(on)));
        let toggles = row![logs_toggle, rocket_toggle].spacing(SPACE_3).align_y(Center);
        items.push(toggles.boxed());
        if self.include_logs {
            let preview_label = if self.crash.is_some() { "Crash log (redacted)" } else { "Recent diagnostic log (redacted)" };
            let preview_scroll =
                scrollable(container(text(self.preview.as_str()).font(MONO).size(11.0).style(theme::muted)).width(Fill).padding([SPACE_2, SPACE_2]))
                    .direction(theme::thin_scrollbar())
                    .style(theme::scroll)
                    .width(Fill)
                    .height(PREVIEW_H);
            let preview_box = container(preview_scroll).width(Fill).style(theme::ground);
            items.push(column![text(preview_label).size(TEXT_LABEL).style(theme::faint), preview_box].spacing(SPACE_1).boxed());
        }

        let copy_btn: Element<'_, AppMessage> = button("Copy", Weight::Ghost).tooltip("Copy report to clipboard").on_press(wrap(Message::CopyReport)).into();
        let save_tip = if self.include_rocket { "Save diagnostic bundle (.zip)" } else { "Save report to file" };
        let save_btn: Element<'_, AppMessage> = button("Save\u{2026}", Weight::Ghost).tooltip(save_tip).on_press(wrap(Message::SaveReport)).into();
        let gh_btn: Element<'_, AppMessage> =
            button("GitHub\u{2026}", Weight::Ghost).tooltip("Open a pre-filled GitHub issue in browser").on_press(wrap(Message::OpenGitHubIssue)).into();
        let discard_btn: Element<'_, AppMessage> = if self.has_draft() {
            button("Discard draft", Weight::Destructive).on_press(wrap(Message::Discard)).into()
        } else {
            button("Discard draft", Weight::Destructive).disabled("No draft to discard").into()
        };
        let close_btn: Element<'_, AppMessage> = button("Close", Weight::Ghost).key("Esc").on_press(wrap(Message::Close)).into();
        let send_label = if self.kind == ReportKind::Feedback { "Send feedback" } else { "Send report" };
        let send_btn: Element<'_, AppMessage> = if self.send_request.is_some() {
            button("Sending\u{2026}", Weight::Primary).disabled("Sending report\u{2026}").into()
        } else if self.can_send() {
            button(send_label, Weight::Primary).on_press(wrap(Message::Send)).into()
        } else {
            button(send_label, Weight::Primary).disabled("Direct reporting is not configured in this build").into()
        };
        let buttons = row![copy_btn, save_btn, gh_btn, Space::new().width(Fill), discard_btn, close_btn, send_btn].spacing(SPACE_2).align_y(Center);
        let mut footer = column![buttons].spacing(SPACE_2);
        if let Some(fb) = &self.feedback {
            let status = match fb {
                Feedback::Info(m) => text(m.as_str()).style(theme::muted),
                Feedback::Ok(m) => text(m.as_str()).style(theme::colored(|t| t.ok)),
                Feedback::Err(m) => text(m.as_str()).style(theme::colored(|t| t.err)),
            };
            footer = footer.push(status.font(MONO).size(11.5).boxed());
        }

        let title = if self.crash.is_some() {
            "Report a crash"
        } else if self.kind == ReportKind::Feedback {
            "Send feedback"
        } else {
            "Found an issue"
        };
        let body_h = if self.include_logs { Length::Fixed(BODY_MAX_H) } else { Length::Shrink };
        let body = scrollable(column(items).spacing(SPACE_2 + 2.0).width(Fill))
            .direction(theme::thin_scrollbar())
            .style(theme::scroll)
            .width(Fill)
            .height(body_h)
            .boxed();
        Some(modal(title, body, footer.boxed(), MODAL_W, nothing, wrap(Message::Close)))
    }
}

fn description_style(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let status = match status {
        text_editor::Status::Active => text_input::Status::Active,
        text_editor::Status::Hovered => text_input::Status::Hovered,
        text_editor::Status::Focused { is_hovered } => text_input::Status::Focused { is_hovered },
        text_editor::Status::Disabled => text_input::Status::Disabled,
    };
    let text_input::Style { background, border, placeholder, value, selection } = theme::input(theme, status);
    text_editor::Style { background, border, placeholder, value, selection }
}

fn resolved_log_dir(ctx: &Ctx) -> Option<PathBuf> {
    ctx.env.log_dir.clone().or_else(diagnostics::log_dir)
}

fn is_blank_doc(doc: &Document) -> bool {
    let r = doc.rocket();
    r.parts().is_empty() && r.radials().is_empty() && r.internals().is_empty() && !doc.can_undo() && !doc.can_redo()
}
