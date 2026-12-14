//! What a screen asks of the app beyond its own state ([`Request`]) and a screen's task output ([`Action`]).
//! A screen never names the app-wide `Message`; the router turns each request into the message it stands for (`route::request_message`).

use std::path::PathBuf;

use bowshock_model::{ConfigId, PartId};

use crate::Mode;

/// What a screen asks of the app beyond its own state: another screen's action, or an app command.
#[derive(Debug, Clone)]
pub enum Request {
    // App commands.
    /// Switch to a screen.
    Mode(Mode),
    /// Undo the last document step.
    Undo,
    /// Copy the selected part(s) to the OS clipboard as a fragment.
    Copy,
    /// Paste a fragment from the OS clipboard into the user's hand for placement.
    Paste,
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
    /// Hide the last run's toast.
    DismissRun,
    /// Open Simulate on a flight from the run toast.
    OpenRun,
    /// Open the context menu of a part at the cursor.
    OpenPartMenu(PartId),

    // Analyze.
    /// Show an analysis on the Analyze screen.
    ShowAnalysis(crate::aero::Analysis),

    // Inspector.
    /// Open the inspector section holding `Target` of the selected part (or of the rocket), scroll it into view and focus it when it is a number.
    InspectorFocus(bowshock_sim::from_model::Target),
    /// Show the selected mount's motor in the Inspector.
    InspectorRevealMotor,
    /// Open the Ground tests window.
    GroundTestsShow,
    /// Open Ground tests and reveal the originating charge.
    GroundTestsReveal(PartId),

    // Viewport.
    /// Move the viewport's camera along the axis to a station.
    ViewportTravel(f32),
    /// Frame a part in the viewport.
    ViewportFocus(PartId),

    // Chrome.
    /// Open the configuration editor on a particular motor mount.
    ChromeEditConfig(ConfigId, PartId),
    /// Open or close the configuration menu.
    ChromeToggleConfigMenu,
    /// Select an issue (its part and field).
    ChromeSelectIssue(Option<PartId>, Option<bowshock_sim::from_model::Target>),

    // Overlays.
    /// Open Preferences on a section.
    PrefsOpen(crate::menu::PrefsSection),
    /// Open Preferences where it was left.
    PrefsShow,
    /// Open the Scale overlay on the whole rocket.
    ScaleOpenWhole,
    /// Open the 3D model export dialog.
    ExportModel,
    /// Export the rocket as an OpenRocket `.ork` (shows the save dialog).
    ExportOrk,
    /// Export the rocket as a RASAero II `.CDX1` (shows the save dialog).
    ExportCdx1,
    /// Open the print dialog.
    PrintOpen,
    /// Open the print dialog on the cutouts of the selected parts.
    PrintSelection,

    // Requested by analyze/ (add here).

    // Requested by build/, viewport/, export/ (add here).

    // Requested by simulate/ (add here).

    // Requested by chrome/, prefs/, print/ (add here).
    /// What the app's own title bar asks of the window.
    Window(WindowRequest),
    /// Redo the last undone step.
    Redo,
    /// Fly every flight in the list (the Run button, F5).
    Run,
    /// Open a document (shows the file dialog).
    Open,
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
    /// Open the in-app Bug Report modal.
    ReportBug,
    /// Download, verify, and install the available update, then restart.
    InstallUpdate,
}

/// What the app's own title bar asks of its window (the OS draws none of this when the decorations are off).
#[derive(Debug, Clone, Copy)]
pub enum WindowRequest {
    /// Start moving the window with the pointer.
    Drag,
    /// Maximize the window, or restore it when it is.
    ToggleMaximize,
    /// Minimize the window.
    Minimize,
    /// Close the window, as the OS's close button would.
    Close,
    /// Open the OS's window menu at the pointer.
    SystemMenu,
    /// Start resizing from this edge or corner.
    Resize(iced::window::Direction),
}

/// A screen's task output: its own message, or a request the router turns into an app message.
#[derive(Debug, Clone)]
pub enum Action<M> {
    /// The screen's own message.
    Own(M),
    /// Something for the app or another screen.
    Request(Request),
}
