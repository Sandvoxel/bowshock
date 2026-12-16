//! Message routing: modal interception, top-level [`Message`] dispatch to domain routers, and `Request` lifting.

mod build;
mod files;
mod window;

use iced::{keyboard, Task};

pub(super) use build::{build_message, part_ids};
pub(super) use window::screen_detail_of;

use super::message::pick_intercept;
use crate::app::{bug_report, import, motor_fetch, scale, Action, App, KeyPress, Message, Mode, Request};
use bowshock_build::build::inspector::{self, ground_tests};
use bowshock_build::build::{parts_bin, BuildCtx};
use bowshock_build::{drag, export, viewport};
use bowshock_chrome::{chrome, prefs, print};
use bowshock_simulate::simulate;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Modal {
    Welcome,
    Unsaved,
    Export,
    Print,
    Preferences,
    GroundTests,
    MotorPicker,
    Import,
    Scale,
    BugReport,
    #[cfg(feature = "parts")]
    Parts,
}

impl App {
    pub(super) fn active_modal(&self) -> Option<Modal> {
        let visible = [
            (self.unsaved.is_some(), Modal::Unsaved),
            (self.welcome.is_open(), Modal::Welcome),
            (self.export.is_open(), Modal::Export),
            (self.print.is_open(), Modal::Print),
            (self.prefs.is_open(), Modal::Preferences),
            (self.ground_tests.is_open(), Modal::GroundTests),
            (self.chrome.picker_open(), Modal::MotorPicker),
            (self.import.is_some(), Modal::Import),
            (self.scale.is_some(), Modal::Scale),
            (self.bug_report.is_open(), Modal::BugReport),
            #[cfg(feature = "parts")]
            (self.ctx.mode == Mode::Parts && self.parts.modal_open(), Modal::Parts),
        ];
        visible.into_iter().find_map(|(open, modal)| open.then_some(modal))
    }

    /// Lets worker results through, blocks input behind the active modal, and maps the modal's keyboard actions.
    pub(super) fn intercept_modals(&self, message: &mut Message) -> bool {
        if message.background() {
            return false;
        }
        let Some(modal) = self.active_modal() else { return false };
        let close = matches!(message, Message::CloseRequested);
        if close || matches!(message, Message::Cancel) {
            *message = match modal {
                Modal::Welcome => Message::Welcome(prefs::welcome::Message::Start(prefs::welcome::Start::Skip)),
                Modal::Unsaved => Message::UnsavedCancel,
                Modal::Export => Message::Export(export::Message::Close),
                Modal::Print => Message::Print(print::Message::Close),
                Modal::Preferences if close => Message::Prefs(prefs::Message::Close),
                Modal::Preferences => Message::Prefs(self.prefs.escape_message()),
                Modal::GroundTests => Message::GroundTests(ground_tests::Message::Close),
                Modal::MotorPicker => Message::Chrome(chrome::Message::Picker(chrome::config_picker::Message::Cancel)),
                Modal::Import => Message::Import(import::Message::Close),
                Modal::Scale => Message::Scale(scale::Message::Close),
                Modal::BugReport => Message::BugReport(bug_report::Message::Close),
                #[cfg(feature = "parts")]
                Modal::Parts => Message::Parts(bowshock_parts_ui::parts::Message::CloseModal),
            };
            return false;
        }
        use keyboard::key::Named;
        if matches!(message, Message::Key(KeyPress { key: keyboard::Key::Named(Named::Enter), modifiers, captured: false }) if modifiers.is_empty()) {
            *message = match modal {
                Modal::Unsaved => Message::UnsavedSave,
                Modal::Export => Message::Export(export::Message::Save),
                Modal::Print => Message::Print(print::Message::Save),
                Modal::Scale => Message::Scale(scale::Message::Apply),
                _ => return false,
            };
            return false;
        }
        if matches!(
            message,
            Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Window(_)
                | Message::WindowResized
                | Message::WindowMaximized(_)
                | Message::Released
                | Message::Key(_)
                | Message::PartsBin(parts_bin::Message::BinBounds(_) | parts_bin::Message::ShelfBounds(_))
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing)
        ) {
            return false;
        }
        !match modal {
            Modal::Welcome => matches!(message, Message::Welcome(_)),
            Modal::Unsaved => {
                matches!(message, Message::UnsavedSave | Message::UnsavedDiscard | Message::UnsavedCancel | Message::SavePath(_) | Message::OpenPath(_))
            }
            Modal::Export => matches!(message, Message::Export(_)),
            Modal::Print => matches!(message, Message::Print(_)),
            Modal::Preferences => matches!(message, Message::Prefs(_)),
            // Undo and Redo work with the window open: the log is the document's.
            Modal::GroundTests => matches!(message, Message::GroundTests(_) | Message::Undo | Message::Redo),
            Modal::MotorPicker => matches!(message, Message::Chrome(chrome::Message::Picker(_) | chrome::Message::MotorFiles(_)) | Message::Focused),
            Modal::Import => matches!(message, Message::Import(_) | Message::Focused),
            Modal::Scale => matches!(message, Message::Scale(_)),
            Modal::BugReport => matches!(message, Message::BugReport(_)),
            #[cfg(feature = "parts")]
            Modal::Parts => matches!(message, Message::Parts(_)),
        }
    }

    pub(super) fn route(&mut self, mut message: Message) -> Task<Message> {
        // A screen's request is routed as the message it stands for, before anything looks at it.
        if let Message::Request(r) = message {
            return self.route(request_message(r));
        }
        if self.intercept_modals(&mut message) {
            return Task::none();
        }
        // While a field is in pick mode a click on a part opens that part's value menu instead of selecting or grabbing it.
        if self.ctx.refs.is_picking() {
            if let Some(hit) = pick_intercept(&message) {
                if let (Some(part), Some(at)) = (hit, self.ctx.cursor) {
                    self.ctx.refs.open_menu(part, at);
                }
                return Task::none();
            }
        }
        // Pointer movement and layout probes are not decisions: they must never close an open menu.
        let passive = message.background()
            || matches!(
                message,
                Message::Frame(_)
                    | Message::Cursor(_)
                    | Message::WindowResized
                    | Message::WindowMaximized(_)
                    | Message::Released
                    | Message::Focused
                    | Message::Key(_)
                    | Message::PartsBin(
                        parts_bin::Message::BinEnter
                            | parts_bin::Message::BinExit
                            | parts_bin::Message::RowHover(_)
                            | parts_bin::Message::ShelfEnter
                            | parts_bin::Message::ShelfExit
                            | parts_bin::Message::BinBounds(_)
                            | parts_bin::Message::ShelfBounds(_)
                            | parts_bin::Message::TileEnter(_)
                            | parts_bin::Message::TileLeave(_)
                            | parts_bin::Message::LibraryTileEnter(_)
                            | parts_bin::Message::LibraryTileLeave(_)
                    )
            );
        if !passive && !matches!(message, Message::OpenPartMenu(_) | Message::PartMenu(_) | Message::Chrome(chrome::Message::Nothing)) {
            self.part_menu = None;
        }
        // Folding a File-menu group out keeps the menu open.
        if !passive && !matches!(message, Message::Menu(_) | Message::Chrome(chrome::Message::Nothing | chrome::Message::SetGroup(_))) {
            self.ctx.menu = None;
        }
        // A part held with no button down (click to place) is out of the rocket: put it back before reading or replacing the doc.
        if matches!(
            message,
            Message::Save
                | Message::SaveAs
                | Message::New
                | Message::Open
                | Message::Example
                | Message::OpenExample(_)
                | Message::ImportOrk
                | Message::OpenRecent(_)
                | Message::OpenDropped(_)
                | Message::Run
                | Message::RunSelected
                | Message::RunPerConfiguration
        ) {
            drag::cancel(&mut BuildCtx::new(&mut self.ctx, &mut self.drag));
        }
        for router in [Self::route_files, Self::route_build, Self::route_window] {
            message = match router(self, message) {
                Ok(task) => return task,
                Err(m) => m,
            };
        }
        let ctx = &mut self.ctx;
        match message {
            // In Simulate, Delete removes the selected flights, as the list's Remove does.
            Message::Delete if ctx.mode == Mode::Simulate => return self.simulate.update(simulate::Message::RemoveFlight, ctx).map(lift(Message::Simulate)),
            Message::Delete => {}
            Message::RunSelected if ctx.mode != Mode::Simulate => return Task::none(),
            // Running never changes the screen: flights fly in the background and Simulate shows them when opened.
            Message::Run | Message::RunSelected | Message::RunPerConfiguration => {
                self.chrome.dismiss();
                let message = match message {
                    Message::Run => simulate::Message::RunAll,
                    Message::RunSelected => simulate::Message::Run,
                    _ => simulate::Message::PerConfiguration,
                };
                return self.simulate.update(message, ctx).map(lift(Message::Simulate));
            }
            Message::DismissRun => ctx.dismiss_run(),
            Message::OpenRun => {
                if let Some(report) = ctx.run_toast_report() {
                    self.simulate.reveal_run(report);
                }
                return self.route(Message::Mode(Mode::Simulate));
            }
            Message::Simulate(m) => return self.simulate.update(m, ctx).map(lift(Message::Simulate)),
            #[cfg(feature = "parts")]
            Message::Parts(m) => return self.parts.update(m, ctx).map(lift(Message::Parts)),
            Message::Analyze(m) => {
                if let bowshock_analyze::analyze::Message::Select(a) = m {
                    self.active_analysis = a;
                }
                return self.analyze.update(m, ctx).map(lift(Message::Analyze));
            }
            Message::MotorsFetched(ticket, results) => motor_fetch::apply(ctx, ticket, results),
            Message::Request(_) => unreachable!("requests are routed as their message first"),
            other => unreachable!("unhandled message in route: {other:?}"),
        }
        Task::none()
    }
}

/// A screen's task output as the app's message: its own message wrapped by `wrap`, a request as [`Message::Request`].
pub(super) fn lift<M>(wrap: fn(M) -> Message) -> impl Fn(Action<M>) -> Message {
    move |a| match a {
        Action::Own(m) => wrap(m),
        Action::Request(r) => Message::Request(r),
    }
}

/// The app message a screen's request stands for.
pub(super) fn request_message(r: Request) -> Message {
    match r {
        Request::Mode(mode) => Message::Mode(mode),
        Request::Undo => Message::Undo,
        Request::Copy => Message::Copy,
        Request::Paste => Message::Paste,
        Request::Delete => Message::Delete,
        Request::Ungroup => Message::Ungroup,
        Request::New => Message::New,
        Request::RunSelected => Message::RunSelected,
        Request::RunPerConfiguration => Message::RunPerConfiguration,
        Request::DismissRun => Message::DismissRun,
        Request::OpenRun => Message::OpenRun,
        Request::OpenPartMenu(id) => Message::OpenPartMenu(id),
        Request::ShowAnalysis(a) => Message::Analyze(bowshock_analyze::analyze::Message::Select(a)),
        Request::InspectorFocus(target) => Message::Inspector(inspector::Message::Reveal(target)),
        Request::InspectorRevealMotor => Message::Inspector(inspector::Message::RevealMotor),
        Request::GroundTestsShow => Message::GroundTests(ground_tests::Message::Show),
        Request::GroundTestsReveal(id) => Message::GroundTests(ground_tests::Message::Reveal(id)),
        Request::ViewportTravel(along) => Message::Viewport(viewport::Message::Travel(along)),
        Request::ViewportFocus(id) => Message::Viewport(viewport::Message::Focus(id)),
        Request::ChromeEditConfig(id, mount) => Message::Chrome(chrome::Message::EditMount(id, mount)),
        Request::ChromeToggleConfigMenu => Message::Chrome(chrome::Message::ToggleConfigMenu),
        Request::ChromeSelectIssue(part, dim) => Message::Chrome(chrome::Message::SelectIssue(part, dim)),
        Request::PrefsOpen(section) => Message::Prefs(prefs::Message::Open(section)),
        Request::PrefsShow => Message::Prefs(prefs::Message::Show),
        Request::ScaleOpenWhole => Message::Scale(scale::Message::OpenWhole),
        Request::ExportModel => Message::Export(export::Message::Open),
        Request::ExportOrk => Message::ExportOrk,
        Request::ExportCdx1 => Message::ExportCdx1,
        Request::PrintOpen => Message::Print(print::Message::Open),
        Request::PrintSelection => Message::Print(print::Message::OpenSelection),
        Request::Redo => Message::Redo,
        Request::Run => Message::Run,
        Request::Open => Message::Open,
        Request::OpenExample(id) => Message::OpenExample(id),
        Request::Save => Message::Save,
        Request::SaveAs => Message::SaveAs,
        Request::ImportOrk => Message::ImportOrk,
        Request::ImportPick => Message::Import(import::Message::Pick),
        Request::OpenRecent(path) => Message::OpenRecent(path),
        Request::Rename => Message::Rename,
        Request::Group => Message::Group,
        Request::Menu(menu) => Message::Menu(menu),
        // Exactly what the OS's close button sends, so the unsaved-changes guard and the modals treat both alike.
        Request::Window(bowshock_app_core::WindowRequest::Close) => Message::CloseRequested,
        Request::Window(request) => Message::Window(request),
        Request::ReportBug => Message::ReportBug,
        Request::InstallUpdate => Message::InstallUpdate,
    }
}
