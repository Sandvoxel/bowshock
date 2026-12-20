//! Preferences > Editor: how a part is put down in Build (drag and drop or click to place, the starting symmetry and angle snap) and
//! how the Build view starts.

use iced::Element;

use super::{card, group, setting, Message};
use bowshock_app_core::render::scene::InsideView;
use bowshock_app_core::settings::{Placement, StartView};
use bowshock_app_core::Ctx;
use bowshock_ui::widgets::segmented::segmented;

/// What the setting's note says.
pub const PLACING_NOTE: &str = "Click to place keeps a part in hand after you let go; click to put it down, Esc to put it back.";

/// What the symmetry setting's note says.
pub const SYMMETRY_NOTE: &str = "Copies a new fin set gets at start-up. Rail buttons and lugs always go on one at a time.";

/// The placing settings: how a part is put down, and the symmetry and angle snap Build starts with.
pub fn placing(ctx: &Ctx) -> Element<'_, Message> {
    let control = segmented(&[(false, "Drag and drop"), (true, "Click to place")], ctx.settings.click_to_place, Message::Placing);
    let p = ctx.settings.placement;
    let symmetry = segmented(&Placement::SYMMETRY, p.symmetry, move |symmetry| Message::Placement(Placement { symmetry, ..p }));
    let snap = segmented(&Placement::ANGLE_SNAP, p.angle_snap, move |angle_snap| Message::Placement(Placement { angle_snap, ..p }));
    group(
        "BUILD",
        card(vec![
            setting("Placing parts", Some(PLACING_NOTE), control),
            setting("Symmetry", Some(SYMMETRY_NOTE), symmetry),
            setting("Angle snap", None, snap),
        ]),
        None,
    )
}

/// What the start view setting's note says.
pub const START_VIEW_NOTE: &str = "How the Build view opens when Bowshock starts. The toolbar still switches it any time.";

/// The start view setting: 2D or 3D, and the shell view.
pub fn start_view(ctx: &Ctx) -> Element<'_, Message> {
    let start = ctx.settings.start_view;
    let projection = segmented(&[(false, "2D"), (true, "3D")], start.three_d, move |three_d| Message::StartView(StartView { three_d, ..start }));
    let shells = [(InsideView::Solid, "Solid"), (InsideView::Cutaway, "Cutaway"), (InsideView::XRay, "X-ray")];
    let shell = segmented(&shells, start.shell, move |shell| Message::StartView(StartView { shell, ..start }));
    group("BUILD VIEW", card(vec![setting("Start in", Some(START_VIEW_NOTE), projection), setting("Shell", None, shell)]), None)
}
