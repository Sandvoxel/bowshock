//! What a screen asks of the app beyond its own state ([`Request`]) and a screen's task output ([`Action`]).
//!
//! A screen never names the app-wide `Message`: its `update` returns `Task<Action<OwnMessage>>`, and a view that needs another
//! screen or an app command emits its own `Message::Request(Request)`. The router turns each request into exactly the app message
//! it stands for (`route::request_message`).

use std::path::PathBuf;

use bowshock_model::{ConfigId, Dim, PartId};

use crate::Mode;

/// What a screen asks of the app beyond its own state: another screen's action, or an app command.
#[derive(Debug, Clone)]
pub enum Request {
    // App commands.
    /// Switch to a screen.
    Mode(Mode),
    /// Undo the last document step.
    Undo,
    /// Remove the selected part.
    Delete,
    /// The selected assembly instance goes back to ordinary parts.
    Ungroup,
    /// New document.
    New,
    /// Fly the flights selected on the Simulate screen.
    RunSelected,
    /// Add and fly one flight per configuration.
    RunPerConfiguration,
    /// Forget the last run's report.
    DismissRun,
    /// Open the context menu of a part at the cursor.
    OpenPartMenu(PartId),

    // Analyze.
    /// Show an analysis on the Analyze screen.
    ShowAnalysis(crate::aero::Analysis),

    // Inspector.
    /// Put keyboard focus in the selected part's field for a dimension.
    InspectorFocus(Dim),
    /// Show the selected mount's motor in the Inspector.
    InspectorRevealMotor,
    /// Open the Ground tests window.
    GroundTestsShow,

    // Viewport.
    /// Move the viewport's camera along the axis to a station.
    ViewportTravel(f32),
    /// Frame a part in the viewport.
    ViewportFocus(PartId),

    // Chrome.
    /// Open the configuration editor on a configuration.
    ChromeEditConfig(ConfigId),
    /// Open or close the configuration menu.
    ChromeToggleConfigMenu,
    /// Select an issue (its part and field).
    ChromeSelectIssue(Option<PartId>, Option<Dim>),

    // Overlays.
    /// Open Preferences on a section.
    PrefsOpen(crate::menu::PrefsSection),
    /// Open Preferences where it was left.
    PrefsShow,
    /// Open the Scale overlay on the whole rocket.
    ScaleOpenWhole,
    /// Open an export dialog.
    ExportOpen(crate::menu::ExportKind),
    /// Export the rocket as an OpenRocket `.ork` (shows the save dialog).
    ExportOrk,
    /// Open the print dialog.
    PrintOpen,

    // Requested by analyze/ (add here).

    // Requested by build/, viewport/, export/ (add here).

    // Requested by simulate/ (add here).

    // Requested by chrome/, prefs/, print/ (add here).
    /// Redo the last undone step.
    Redo,
    /// Fly every flight in the list (the Run button, F5).
    Run,
    /// Open a document (shows the file dialog).
    Open,
    /// Load the built-in example rocket.
    Example,
    /// Load the example with this id ([`crate::examples`]).
    OpenExample(&'static str),
    /// Save to the document's path (Save As when it has none).
    Save,
    /// Save As (shows the file dialog).
    SaveAs,
    /// Import an OpenRocket file (shows the import dialog).
    ImportOrk,
    /// Open the window that imports assemblies from another file.
    ImportPick,
    /// Open a recent file.
    OpenRecent(PathBuf),
    /// Rename the selected part in the Inspector, else the active configuration (F2).
    Rename,
    /// The selected parts become one assembly.
    Group,
    /// Open this menu of the menu bar (`None` closes the open one).
    Menu(Option<crate::menu::TopMenu>),
}

/// A screen's task output: its own message, or a request the router turns into an app message.
#[derive(Debug, Clone)]
pub enum Action<M> {
    /// The screen's own message.
    Own(M),
    /// Something for the app or another screen.
    Request(Request),
}
