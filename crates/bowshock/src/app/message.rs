//! The top-level [`Message`], the key press it carries, and the global keyboard map.

use std::path::PathBuf;
use std::time::Instant;

use bowshock_model::PartId;
use iced::{keyboard, Point};

use crate::app::{bug_report, import, part_menu, scale, Mode};
use bowshock_analyze::analyze;
use bowshock_build::build::{inspector, inspector::ground_tests, lanes, parts_bin};
use bowshock_build::export;
use bowshock_build::viewport;
use bowshock_chrome::{chrome, prefs, print};
use bowshock_simulate::simulate;

/// A key press, as the subscription reports it.
#[derive(Debug, Clone)]
pub struct KeyPress {
    /// The key.
    pub key: keyboard::Key,
    /// Modifier keys held.
    pub modifiers: keyboard::Modifiers,
    /// A widget (a focused text field, say) already handled it: plain-character shortcuts must not fire.
    pub captured: bool,
}

/// The top-level message: shared actions plus one variant per area, each wrapping that area's own `Message`.
#[derive(Debug, Clone)]
pub enum Message {
    /// A pane divider of the Build screen moved.
    Resized(iced::widget::pane_grid::ResizeEvent),
    /// The top bar's Build / Simulate / Analyze (/ Source) switch.
    Mode(Mode),
    /// Animation / notice clock tick.
    Frame(Instant),
    /// The cursor moved (window coordinates).
    Cursor(Point),
    /// Left button released anywhere nothing took it.
    Released,
    /// Escape: abandon the drag or press in progress and close menus.
    Cancel,
    /// F2: rename the selected part in the Inspector, else the active configuration.
    Rename,
    /// Right-click on a part (the viewport and the lanes have selected it): open its context menu at the cursor.
    OpenPartMenu(PartId),
    /// An entry of the part context menu (or a click outside it).
    PartMenu(part_menu::Action),
    /// The Scale overlay: open it, edit it, apply it.
    Scale(scale::Message),
    /// Any key press (the app maps global shortcuts and forwards the rest to the active area).
    Key(KeyPress),
    /// Delete / Backspace: remove the selected part.
    Delete,
    /// Cmd/Ctrl+C, Edit > Copy: copy the selected part(s) as a fragment to the OS clipboard.
    Copy,
    /// Cmd/Ctrl+V, Edit > Paste: paste a fragment from the OS clipboard into hand for placement.
    Paste,
    /// Cmd/Ctrl+G, Edit > Group: the selected parts become one assembly.
    Group,
    /// Shift+Cmd/Ctrl+G, Edit > Ungroup: the selected assembly instance goes back to ordinary parts.
    Ungroup,
    /// File > Import assemblies… and its window.
    Import(import::Message),
    /// The window gained focus: the assemblies library is looked at again (another window may have saved to it).
    Focused,
    /// Undo the last document step.
    Undo,
    /// Redo the last undone step.
    Redo,
    /// New document.
    New,
    /// Help > Report a bug… (opens the Bug Report modal).
    ReportBug,
    /// The Bug Report modal and crash banner.
    BugReport(bug_report::Message),
    /// Preferences > About: download, verify, and install the available update, then restart.
    InstallUpdate,
    /// The update asset download and SHA-256 verification finished.
    UpdateDownloaded(String, Result<PathBuf, String>),
    /// The update installer / replacement helper launch finished.
    UpdateInstalled(Result<(), String>),
    /// Open a document (shows the file dialog).
    Open,
    /// The open dialog finished.
    OpenPath(Option<PathBuf>),
    /// Save (to the document's path, or Save As when it has none).
    Save,
    /// Save As (shows the file dialog).
    SaveAs,
    /// The save dialog finished.
    SavePath(Option<PathBuf>),
    /// Dismiss the persistent file error.
    DismissFileError,
    /// Load the built-in example rocket.
    Example,
    /// Load the example with this id (File > EXAMPLES).
    OpenExample(&'static str),
    /// The menu bar: open this menu (`None` closes the open one).
    Menu(Option<crate::app::menu::TopMenu>),
    /// File > Import OpenRocket (.ork)…: shows the import dialog.
    ImportOrk,
    /// File > Export OpenRocket (.ork)…: shows the save dialog.
    ExportOrk,
    /// The `.ork` export finished: where it went and what OpenRocket cannot hold (`None` when the dialog was cancelled).
    ExportedOrk(Result<Option<(PathBuf, Vec<String>)>, String>),
    /// File > Export RASAero II (.CDX1)…: shows the save dialog.
    ExportCdx1,
    /// The `.CDX1` export finished: where it went and what RASAero II cannot hold (`None` when the dialog was cancelled).
    ExportedCdx1(Option<Result<(PathBuf, Vec<String>), String>>),
    /// File > a recent file.
    OpenRecent(PathBuf),
    /// A file dropped on the window: opened like a recent file (a rocket, an assembly, an OpenRocket design).
    OpenDropped(PathBuf),
    /// The "Save changes?" modal's *Save* (Enter): save, then run the held command.
    UnsavedSave,
    /// The modal's *Don't save*: run the held command and lose the changes.
    UnsavedDiscard,
    /// The modal's *Cancel* (Escape): keep the document.
    UnsavedCancel,
    /// The Simulate button (F5): fly every flight in the list. The screen stays where it is.
    Run,
    /// The Simulate button's menu, *Run selected flights*: fly the flights selected on the Simulate screen.
    RunSelected,
    /// The Simulate button's menu, *One flight per configuration*: add and fly one flight per configuration.
    RunPerConfiguration,
    /// The run toast's close button: forget the last run's report.
    DismissRun,
    /// Reveal the last run's flights in Simulate.
    OpenRun,
    /// The parts bin.
    PartsBin(parts_bin::Message),
    /// The viewport.
    Viewport(viewport::Message),
    /// Station Lanes.
    Lanes(lanes::Message),
    /// The inspector.
    Inspector(inspector::Message),
    /// The Simulate screen.
    Simulate(simulate::Message),
    /// The Parts screen.
    #[cfg(feature = "parts")]
    Parts(bowshock_parts_ui::parts::Message),
    /// The Analyze screen.
    Analyze(analyze::Message),
    /// The top bar and status strip: configuration menu, phase, issues, motor picker.
    Chrome(chrome::Message),
    /// The window's close button, Cmd+Q or Alt+F4: exits at once when nothing is unsaved, else asks first.
    CloseRequested,
    /// The own title bar asked something of the window (move, maximize, minimize, the OS menu, a resize from an edge).
    Window(bowshock_app_core::WindowRequest),
    /// The window changed size: it may have been maximized or restored.
    WindowResized,
    /// Whether the window is maximized, as the OS reports it.
    WindowMaximized(bool),
    /// The export 3D model and export image dialogs.
    Export(export::Message),
    /// The print / PDF dialog.
    Print(print::Message),
    /// The Preferences window.
    Prefs(prefs::Message),
    /// The first-launch welcome.
    Welcome(prefs::welcome::Message),
    /// The Ground tests window: the ground-test plan and log of every ejection charge.
    GroundTests(ground_tests::Message),
    /// A screen's request (another screen's action or an app command); the router turns it into the message it stands for.
    Request(super::request::Request),
    /// The lookup of the motors a loaded document was missing finished (the load it was started for, what each reference got).
    MotorsFetched(u64, Vec<super::motor_fetch::Outcome>),
}

impl Message {
    /// Whether the message is news from off-UI-thread work (solver progress, a finished flight, a lookup) or a report of held keys, not something
    /// the person did: such a message must not close an open menu (a solve reports about ten times a second).
    pub(super) fn background(&self) -> bool {
        use analyze::Message as Analyze;
        use simulate::Message as Simulate;
        #[cfg(feature = "cfd")]
        if matches!(self, Message::Analyze(Analyze::Cfd(..) | Analyze::ExportedOpenRocket(..))) {
            return true;
        }
        #[cfg(feature = "parts")]
        if matches!(
            self,
            Message::Parts(
                bowshock_parts_ui::parts::Message::Booted(..)
                    | bowshock_parts_ui::parts::Message::Fetched(..)
                    | bowshock_parts_ui::parts::Message::FileLoaded(..)
            )
        ) {
            return true;
        }
        matches!(
            self,
            Message::MotorsFetched(..)
                | Message::ExportedOrk(..)
                | Message::ExportedCdx1(..)
                | Message::Export(export::Message::Path(..) | export::Message::Written(..))
                | Message::Print(print::Message::Path(..) | print::Message::Built(..))
                | Message::BugReport(bug_report::Message::SendFinished { .. } | bug_report::Message::CopyFinished { .. })
                | Message::UpdateDownloaded(..)
                | Message::UpdateInstalled(..)
                | Message::Analyze(Analyze::OptEvent(..) | Analyze::Done(..) | Analyze::CompareDone(..) | Analyze::CompareFile(..) | Analyze::Exported(..))
                | Message::Simulate(
                    Simulate::Done(..)
                        | Simulate::Band(..)
                        | Simulate::ForecastDone(..)
                        | Simulate::Modifiers(..)
                        | Simulate::Imagery(..)
                        | Simulate::Terrain(..)
                        | Simulate::TerrainBuilt(..)
                        | Simulate::Replay(simulate::replay::ReplayMsg::Baked(..))
                )
                | Message::Chrome(chrome::Message::Picker(
                    chrome::config_picker::Message::Results(..) | chrome::config_picker::Message::Downloaded(..) | chrome::config_picker::Message::Quick(..)
                ))
        )
    }
}

/// What a click means while a field is in pick mode (the viewport and the lanes are pickable): `Some(Some(part))` opens the part's
/// value menu, `Some(None)` is swallowed (a click on nothing, a grab, a drag of a bar), `None` is not a pick at all.
pub(super) fn pick_intercept(message: &Message) -> Option<Option<PartId>> {
    use bowshock_build::build::lanes::Message as Lanes;
    use bowshock_build::viewport::Message as Viewport;
    match message {
        Message::Viewport(Viewport::Select(Some(pick)) | Viewport::Toggle(pick)) => Some(Some(pick.id())),
        Message::Viewport(Viewport::SelectPart(Some(id))) => Some(Some(*id)),
        Message::Viewport(
            Viewport::Select(None)
            | Viewport::SelectPart(None)
            | Viewport::SelectSeparation(_)
            | Viewport::Grab(_)
            | Viewport::GrabCopy(_)
            | Viewport::Focus(_),
        ) => Some(None),
        Message::Lanes(Lanes::Select(Some(key)) | Lanes::Toggle(key)) => Some(Some(key.part())),
        Message::Viewport(Viewport::PartMenu(_)) | Message::Lanes(Lanes::PartMenu(_)) => Some(None),
        Message::Lanes(
            Lanes::Select(None)
            | Lanes::SelectSeparation(_)
            | Lanes::Focus(_)
            | Lanes::GrabAxial(..)
            | Lanes::GrabAxialCopy(..)
            | Lanes::MoveTo { .. }
            | Lanes::ResizeTo { .. },
        ) => Some(None),
        _ => None,
    }
}

/// The global keyboard map: shortcuts that work in every mode, whatever has focus.
pub(super) fn shortcut(press: &KeyPress) -> Option<Message> {
    use keyboard::key::Named;
    let mods = press.modifiers;
    match &press.key {
        keyboard::Key::Named(Named::Escape) => Some(Message::Cancel),
        keyboard::Key::Named(Named::F5) => Some(Message::Run),
        keyboard::Key::Named(Named::F2) => Some(Message::Rename),
        keyboard::Key::Named(Named::Delete | Named::Backspace) if !press.captured && !mods.command() => Some(Message::Delete),
        keyboard::Key::Character(c) if mods.command() => {
            let c = c.as_str().to_lowercase();
            match (c.as_str(), mods.shift()) {
                ("z", false) => Some(Message::Undo),
                ("z", true) | ("y", false) => Some(Message::Redo),
                ("c", false) if !press.captured => Some(Message::Copy),
                ("v", false) if !press.captured => Some(Message::Paste),
                ("n", false) => Some(Message::New),
                ("o", false) => Some(Message::Open),
                ("s", false) => Some(Message::Save),
                ("s", true) => Some(Message::SaveAs),
                ("e", false) => Some(Message::Example),
                ("g", false) => Some(Message::Group),
                ("g", true) => Some(Message::Ungroup),
                ("l", false) => Some(Message::Chrome(chrome::Message::NewConfiguration)),
                ("p", false) => Some(Message::Print(print::Message::Open)),
                (",", false) => Some(Message::Prefs(prefs::Message::Show)),
                ("t", true) => Some(Message::GroundTests(ground_tests::Message::Show)),
                _ => None,
            }
        }
        _ => None,
    }
}
