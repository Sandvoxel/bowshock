//! In-app Bug Report modal and startup unseen-crash notice banner.

use std::path::PathBuf;

use bowshock_app_core::diagnostics::{self, CrashReport, Level};
use bowshock_app_core::{open, worker, Ctx};
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL, TOPBAR_H};
use bowshock_ui::widgets::button::{button, icon_button, Weight};
use bowshock_ui::widgets::glyph::{icon, Mark, Tone};
use bowshock_ui::widgets::modal::modal;
use iced::widget::{column, container, mouse_area, row, scrollable, text, text_input, Space};
use iced::{Background, Center, Element, Fill, Padding, Task, Theme, Widget};

use crate::app::Message as AppMessage;

const MODAL_W: f32 = 600.0;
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
    /// User edited the "What happened?" input.
    NoteChanged(String),
    /// Copy the full redacted Markdown report to the clipboard.
    CopyReport,
    /// Clipboard write failed.
    CopyFailed(String),
    /// Save the report to `<log_dir>/bowshock-report-<ts>.txt` and open the folder.
    SaveReport,
    /// Open a pre-filled GitHub new-issue URL in the browser.
    OpenGitHubIssue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Feedback {
    Ok(String),
    Err(String),
}

/// State of the in-app Bug Report modal and startup crash notice.
#[derive(Debug, Clone, Default)]
pub struct BugReportModal {
    open: bool,
    pending_crash: Option<CrashReport>,
    crash: Option<CrashReport>,
    note: String,
    recent: Vec<String>,
    preview: String,
    feedback: Option<Feedback>,
}

impl BugReportModal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.open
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
    pub fn note(&self) -> &str {
        &self.note
    }

    #[cfg(test)]
    pub fn preview(&self) -> &str {
        &self.preview
    }

    /// Records an unseen crash found on startup so the banner is shown.
    pub fn set_pending_crash(&mut self, crash: CrashReport) {
        self.pending_crash = Some(crash);
    }

    /// Opens the modal, attaching `crash` when provided (or any pending crash).
    pub fn open_with(&mut self, crash: Option<CrashReport>, log_dir: Option<&std::path::Path>) {
        let attached = crash.or_else(|| self.pending_crash.take());
        if let (Some(c), Some(dir)) = (&attached, log_dir) {
            let _ = diagnostics::mark_crash_seen(dir, &c.file_name);
        }
        self.recent = diagnostics::recent_lines(PREVIEW_LINES);
        self.preview = diagnostics::diagnostic_preview(attached.as_ref().map(|c| c.contents.as_str()), &self.recent);
        self.crash = attached;
        self.note.clear();
        self.feedback = None;
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.feedback = None;
    }

    /// Builds the full redacted Markdown report for the current modal state.
    pub fn report_text(&self) -> String {
        diagnostics::build_report(&self.note, self.crash.as_ref().map(|c| c.contents.as_str()), &self.recent)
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
        } else {
            "Bug report".to_string()
        };
        diagnostics::github_issue_url(&title, &self.report_text())
    }

    pub fn update(&mut self, message: Message, ctx: &Ctx) -> Task<AppMessage> {
        let dir = resolved_log_dir(ctx);
        match message {
            Message::Open | Message::OpenCrash => {
                self.open_with(None, dir.as_deref());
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
            Message::NoteChanged(text) => {
                self.note = text;
                Task::none()
            }
            Message::CopyReport => {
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

        let sys_info =
            row![text("System").size(TEXT_LABEL).style(theme::faint), text(diagnostics::system_summary()).font(MONO).size(12.0).style(theme::muted),]
                .spacing(SPACE_2)
                .align_y(Center);
        items.push(sys_info.boxed());

        let note_input = column![
            text("What happened?").size(TEXT_BODY).style(theme::ink),
            text_input("Briefly describe what you were doing…", &self.note)
                .on_input(move |s| wrap(Message::NoteChanged(s)))
                .size(TEXT_BODY)
                .padding([SPACE_1 + 2.0, SPACE_2])
                .style(theme::input),
        ]
        .spacing(SPACE_1);
        items.push(note_input.boxed());

        let preview_label = if self.crash.is_some() { "Crash log (redacted)" } else { "Recent diagnostic log (redacted)" };
        let preview_scroll =
            scrollable(container(text(self.preview.as_str()).font(MONO).size(11.0).style(theme::muted)).width(Fill).padding([SPACE_2, SPACE_2]))
                .direction(theme::thin_scrollbar())
                .style(theme::scroll)
                .width(Fill)
                .height(PREVIEW_H);
        let preview_box = container(preview_scroll).width(Fill).style(theme::ground);
        items.push(column![text(preview_label).size(TEXT_LABEL).style(theme::faint), preview_box].spacing(SPACE_1).boxed());

        if let Some(fb) = &self.feedback {
            let (msg, tone): (&str, fn(&bowshock_ui::tokens::Tokens) -> iced::Color) = match fb {
                Feedback::Ok(m) => (m.as_str(), |t| t.ok),
                Feedback::Err(m) => (m.as_str(), |t| t.err),
            };
            items.push(text(msg).font(MONO).size(11.5).style(theme::colored(tone)).boxed());
        }

        let copy_btn: Element<'_, AppMessage> = button("Copy report", Weight::Secondary).on_press(wrap(Message::CopyReport)).into();
        let save_btn: Element<'_, AppMessage> = button("Save report…", Weight::Secondary).on_press(wrap(Message::SaveReport)).into();
        let gh_btn: Element<'_, AppMessage> = button("Open GitHub Issue", Weight::Primary).on_press(wrap(Message::OpenGitHubIssue)).into();
        let close_btn: Element<'_, AppMessage> = button("Close", Weight::Ghost).key("Esc").on_press(wrap(Message::Close)).into();
        let buttons = row![copy_btn, save_btn, Space::new().width(Fill), close_btn, gh_btn].spacing(SPACE_2).align_y(Center).boxed();

        let title = if self.crash.is_some() { "Report a crash" } else { "Report a bug" };
        Some(modal(title, column(items).spacing(SPACE_2 + 2.0).boxed(), buttons, MODAL_W, nothing, wrap(Message::Close)))
    }
}

fn resolved_log_dir(ctx: &Ctx) -> Option<PathBuf> {
    ctx.env.log_dir.clone().or_else(diagnostics::log_dir)
}
