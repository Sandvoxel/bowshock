//! In-app Bug Report modal and startup unseen-crash notice banner.

use std::path::PathBuf;

use bowshock_app_core::diagnostics::{self, CrashReport, Level};
use bowshock_app_core::glitchtip::{self, AppContext, Dsn, ReportKind, Submission};
use bowshock_app_core::{open, worker, Ctx};
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL, TOPBAR_H};
use bowshock_ui::widgets::button::{button, icon_button, Weight};
use bowshock_ui::widgets::field::checkbox;
use bowshock_ui::widgets::glyph::{icon, Mark, Tone};
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::segmented::segmented;
use iced::widget::{column, container, mouse_area, row, scrollable, text, text_input, Space};
use iced::{Background, Center, Element, Fill, Length, Padding, Task, Theme, Widget};

use crate::app::Message as AppMessage;

const MODAL_W: f32 = 600.0;
const BODY_MAX_H: f32 = 460.0;
const PREVIEW_H: f32 = 210.0;
const BANNER_W: f32 = 340.0;
const PREVIEW_LINES: usize = 200;

/// Bug Report modal and crash banner messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Open the modal (attaching any pending unseen crash automatically).
    Open,
    /// Open the modal pre-loaded with the pending startup crash.
    OpenCrash,
    /// Dismiss the startup crash notice banner and mark the crash as seen.
    DismissCrashBanner,
    /// Close the modal.
    Close,
    /// User switched between Bug and Feedback modes.
    KindChanged(ReportKind),
    /// User edited the summary / feedback input.
    NoteChanged(String),
    /// User edited the optional contact input.
    ContactChanged(String),
    /// User toggled whether diagnostic logs are included.
    IncludeLogsChanged(bool),
    /// User toggled whether the current rocket JSON snapshot is included.
    IncludeRocketChanged(bool),
    /// Copy the full redacted Markdown report to the clipboard.
    CopyReport,
    /// Clipboard write failed.
    CopyFailed(String),
    /// Save the report to `<log_dir>/bowshock-report-<ts>.txt` and open the folder.
    SaveReport,
    /// Open a pre-filled GitHub new-issue URL in the browser.
    OpenGitHubIssue,
    /// Explicitly send the report/feedback directly to the configured GlitchTip DSN.
    Send,
    /// Result of an in-flight GlitchTip upload.
    SendFinished(Result<String, String>),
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
    sending: bool,
    dsn: Option<Dsn>,
    pending_crash: Option<CrashReport>,
    crash: Option<CrashReport>,
    note: String,
    contact: String,
    recent: Vec<String>,
    preview: String,
    app_context: Option<AppContext>,
    rocket_snapshot: Option<String>,
    feedback: Option<Feedback>,
}

impl Default for BugReportModal {
    fn default() -> Self {
        Self {
            open: false,
            kind: ReportKind::Bug,
            include_logs: true,
            include_rocket: false,
            sending: false,
            dsn: None,
            pending_crash: None,
            crash: None,
            note: String::new(),
            contact: String::new(),
            recent: Vec::new(),
            preview: String::new(),
            app_context: None,
            rocket_snapshot: None,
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
        self.dsn.is_some() && !self.sending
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
        self.sending
    }

    #[cfg(test)]
    pub fn note(&self) -> &str {
        &self.note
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

    /// Opens the modal, attaching `crash` when provided (or any pending crash).
    pub fn open_with(&mut self, crash: Option<CrashReport>, ctx: &Ctx) {
        let log_dir = resolved_log_dir(ctx);
        let attached = crash.or_else(|| self.pending_crash.take());
        if let (Some(c), Some(dir)) = (&attached, log_dir.as_deref()) {
            let _ = diagnostics::mark_crash_seen(dir, &c.file_name);
        }
        self.recent = diagnostics::recent_lines(PREVIEW_LINES);
        self.preview = diagnostics::diagnostic_preview(attached.as_ref().map(|c| c.contents.as_str()), &self.recent);
        self.crash = attached;
        self.kind = ReportKind::Bug;
        self.include_logs = true;
        self.include_rocket = false;
        self.sending = false;
        self.dsn = glitchtip::configured_dsn();
        self.note.clear();
        self.contact.clear();
        self.app_context = Some(AppContext::from_ctx(ctx));
        self.rocket_snapshot = None;
        self.feedback = None;
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.sending = false;
        self.feedback = None;
    }

    fn refresh_context(&mut self, ctx: &Ctx) {
        self.app_context = Some(AppContext::from_ctx(ctx));
        self.rocket_snapshot = if self.include_rocket { glitchtip::snapshot_rocket(ctx.doc.rocket()) } else { None };
    }

    fn diagnostic_report_text(&self) -> String {
        if self.include_logs {
            diagnostics::build_report(&self.note, self.crash.as_ref().map(|c| c.contents.as_str()), &self.recent)
        } else {
            let note = self.note.trim();
            let note_body = if note.is_empty() { "(not provided)" } else { note };
            diagnostics::redact_paths(&format!("## Feedback\n\n{note_body}\n\n## Environment\n\n- {}\n", diagnostics::system_summary()))
        }
    }

    /// Builds the full redacted Markdown report for local copy/save and fallback links.
    pub fn report_text(&self) -> String {
        let mut text = self.diagnostic_report_text();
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
        Submission {
            kind: self.kind,
            summary: self.note.clone(),
            contact: self.contact.clone(),
            report: self.include_logs.then(|| self.diagnostic_report_text()),
            is_crash: self.crash.is_some(),
            app_context: self.app_context.clone(),
            rocket_snapshot: self.include_rocket.then(|| self.rocket_snapshot.clone()).flatten(),
        }
    }

    /// Builds the GitHub issue title and URL for the current modal state.
    pub fn issue_url(&self) -> String {
        let summary = self.note.trim();
        let title = if !summary.is_empty() {
            let short: String = summary.chars().take(72).collect();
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
        diagnostics::github_issue_url(&title, &self.report_text())
    }
    pub fn update(&mut self, message: Message, ctx: &Ctx) -> Task<AppMessage> {
        let dir = resolved_log_dir(ctx);
        match message {
            Message::Open | Message::OpenCrash => {
                self.open_with(None, ctx);
                Task::none()
            }
            Message::DismissCrashBanner => {
                if let (Some(crash), Some(d)) = (self.pending_crash.take(), dir.as_deref()) {
                    let _ = diagnostics::mark_crash_seen(d, &crash.file_name);
                }
                Task::none()
            }
            Message::Close => {
                self.close();
                Task::none()
            }
            Message::KindChanged(kind) => {
                self.kind = kind;
                self.include_logs = kind == ReportKind::Bug;
                Task::none()
            }
            Message::NoteChanged(text) => {
                self.note = text;
                Task::none()
            }
            Message::ContactChanged(text) => {
                self.contact = text;
                Task::none()
            }
            Message::IncludeLogsChanged(on) => {
                self.include_logs = on;
                Task::none()
            }
            Message::IncludeRocketChanged(on) => {
                self.include_rocket = on;
                self.rocket_snapshot = if on { glitchtip::snapshot_rocket(ctx.doc.rocket()) } else { None };
                Task::none()
            }
            Message::CopyReport => {
                self.refresh_context(ctx);
                let report = self.report_text();
                self.feedback = Some(Feedback::Ok("Copied diagnostic report to clipboard.".to_string()));
                iced::clipboard::write(report).map(|res| match res {
                    Ok(()) => AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing),
                    Err(e) => AppMessage::BugReport(Message::CopyFailed(format!("{e:?}"))),
                })
            }
            Message::CopyFailed(why) => {
                self.feedback = Some(Feedback::Err(format!("Could not copy report: {why}")));
                Task::none()
            }
            Message::SaveReport => {
                let Some(target_dir) = dir else {
                    self.feedback = Some(Feedback::Err("Log directory is not configured.".to_string()));
                    return Task::none();
                };
                self.refresh_context(ctx);
                let report = self.report_text();
                match diagnostics::save_report(&target_dir, &report) {
                    Ok(path) => {
                        let shown = diagnostics::redact_paths(&path.display().to_string());
                        diagnostics::log(Level::Info, "diagnostics", format!("Saved bug report to {shown}"));
                        self.feedback = Some(Feedback::Ok(format!("Saved to {shown}")));
                        if cfg!(test) {
                            Task::none()
                        } else {
                            worker::perform(move || open::open(&target_dir), |_| AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing))
                        }
                    }
                    Err(e) => {
                        diagnostics::log(Level::Error, "diagnostics", format!("Failed to save bug report: {e}"));
                        self.feedback = Some(Feedback::Err(format!("Could not save report: {e}")));
                        Task::none()
                    }
                }
            }
            Message::OpenGitHubIssue => {
                let url = self.issue_url();
                self.feedback = Some(Feedback::Ok("Opened GitHub issue in browser.".to_string()));
                if cfg!(test) {
                    Task::none()
                } else {
                    worker::perform(move || open::open(&url), |_| AppMessage::Chrome(bowshock_chrome::chrome::Message::Nothing))
                }
            }
            Message::Send => {
                if self.sending {
                    return Task::none();
                }
                let Some(dsn) = self.dsn.clone() else {
                    self.feedback = Some(Feedback::Err("Set BOWSHOCK_GLITCHTIP_DSN to send directly.".to_string()));
                    return Task::none();
                };
                self.refresh_context(ctx);
                let sub = self.submission();
                self.sending = true;
                self.feedback = Some(Feedback::Info("Sending\u{2026}".to_string()));
                if cfg!(test) {
                    Task::none()
                } else {
                    Task::perform(worker::offload(move || glitchtip::send(&dsn, &sub)), |res| {
                        let outcome = res.unwrap_or_else(|| Err("Report upload was interrupted.".to_string()));
                        AppMessage::BugReport(Message::SendFinished(outcome))
                    })
                }
            }
            Message::SendFinished(outcome) => {
                self.sending = false;
                match outcome {
                    Ok(id) => {
                        diagnostics::log(Level::Info, "diagnostics", format!("Sent report {id}"));
                        self.feedback = Some(Feedback::Ok(format!("Sent (id {id})")));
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
            text_input(note_placeholder, &self.note)
                .on_input(move |s| wrap(Message::NoteChanged(s)))
                .size(TEXT_BODY)
                .padding([SPACE_1 + 2.0, SPACE_2])
                .style(theme::input),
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
        let rocket_toggle = checkbox("Include current rocket", self.include_rocket, move |on| wrap(Message::IncludeRocketChanged(on)));
        let toggles = row![logs_toggle, rocket_toggle].spacing(SPACE_3).align_y(Center);
        if self.include_logs {
            let preview_label = if self.crash.is_some() { "Crash log (redacted)" } else { "Recent diagnostic log (redacted)" };
            let preview_scroll =
                scrollable(container(text(self.preview.as_str()).font(MONO).size(11.0).style(theme::muted)).width(Fill).padding([SPACE_2, SPACE_2]))
                    .direction(theme::thin_scrollbar())
                    .style(theme::scroll)
                    .width(Fill)
                    .height(PREVIEW_H);
            let preview_box = container(preview_scroll).width(Fill).style(theme::ground);
            items.push(
                column![row![toggles, Space::new().width(Fill), text(preview_label).size(TEXT_LABEL).style(theme::faint)].align_y(Center), preview_box,]
                    .spacing(SPACE_1)
                    .boxed(),
            );
        } else {
            items.push(toggles.boxed());
        }

        if let Some(fb) = &self.feedback {
            let line = match fb {
                Feedback::Info(m) => text(m.as_str()).font(MONO).size(11.5).style(theme::muted),
                Feedback::Ok(m) => text(m.as_str()).font(MONO).size(11.5).style(theme::colored(|t| t.ok)),
                Feedback::Err(m) => text(m.as_str()).font(MONO).size(11.5).style(theme::colored(|t| t.err)),
            };
            items.push(line.boxed());
        }

        let copy_btn: Element<'_, AppMessage> = button("Copy", Weight::Ghost).tooltip("Copy report to clipboard").on_press(wrap(Message::CopyReport)).into();
        let save_btn: Element<'_, AppMessage> = button("Save\u{2026}", Weight::Ghost).tooltip("Save report to file").on_press(wrap(Message::SaveReport)).into();
        let gh_btn: Element<'_, AppMessage> =
            button("GitHub\u{2026}", Weight::Ghost).tooltip("Open a pre-filled GitHub issue in browser").on_press(wrap(Message::OpenGitHubIssue)).into();
        let close_btn: Element<'_, AppMessage> = button("Close", Weight::Ghost).key("Esc").on_press(wrap(Message::Close)).into();
        let send_label = if self.kind == ReportKind::Feedback { "Send feedback" } else { "Send report" };
        let send_btn: Element<'_, AppMessage> = if self.sending {
            button("Sending\u{2026}", Weight::Primary).disabled("Sending report\u{2026}").into()
        } else if self.can_send() {
            button(send_label, Weight::Primary).on_press(wrap(Message::Send)).into()
        } else {
            button(send_label, Weight::Primary).disabled("Set BOWSHOCK_GLITCHTIP_DSN to send directly").into()
        };
        let buttons = row![copy_btn, save_btn, gh_btn, Space::new().width(Fill), close_btn, send_btn].spacing(SPACE_2).align_y(Center).boxed();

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
        Some(modal(title, body, buttons, MODAL_W, nothing, wrap(Message::Close)))
    }
}

fn resolved_log_dir(ctx: &Ctx) -> Option<PathBuf> {
    ctx.env.log_dir.clone().or_else(diagnostics::log_dir)
}
