//! The window controls of the app's own title bar (Windows and Linux): Minimize, Maximize / Restore and Close at the bar's right end,
//! and the frame that lets the bar move the window and its edges resize it. macOS keeps its native title bar.

use iced::widget::{button, column, container, hover, row, Space};
use iced::{Background, Element, Fill, Theme, Widget};

use super::Message;
use bowshock_app_core::{Ctx, Request, WindowRequest};
use bowshock_ui::theme;
use bowshock_ui::tokens::TOPBAR_H;
use bowshock_ui::widgets::glyph::{icon, Mark, Tone};
use bowshock_ui::widgets::tip;
use bowshock_ui::widgets::window_frame::{drag_area, resize_edges};

/// Whether the top bar is the window's title bar: the OS draws no decorations on Windows and Linux.
pub const OWN_TITLE_BAR: bool = cfg!(not(target_os = "macos"));
/// Width of one window control, px.
const BUTTON_W: f32 = 40.0;
/// Width the three controls take at the bar's right end, px (none where the OS draws them).
pub const WINDOW_CONTROLS_W: f32 = if OWN_TITLE_BAR { 3.0 * BUTTON_W } else { 0.0 };
/// Size of a control's glyph, px.
const GLYPH: f32 = 10.0;

/// One flat control: transparent at rest, `bg-400` when hovered; `danger` turns the hover `err` with a white glyph.
fn control<'a>(mark: Mark, label: &'static str, request: WindowRequest, danger: bool) -> Element<'a, Message> {
    let rest = container(icon(mark, Tone::Ink, GLYPH)).center(Fill);
    let face: Element<'a, Message> = if danger { hover(rest, container(icon(mark, Tone::Light, GLYPH)).center(Fill)).boxed() } else { rest.boxed() };
    let press =
        button(face).width(BUTTON_W).height(TOPBAR_H).padding(0).on_press(Message::Request(Request::Window(request))).style(move |theme: &Theme, status| {
            let t = theme::tokens(theme);
            let fill = match status {
                button::Status::Hovered | button::Status::Pressed if danger => Some(t.err),
                button::Status::Hovered | button::Status::Pressed => Some(t.bg_400),
                button::Status::Active | button::Status::Disabled => None,
            };
            button::Style { background: fill.map(Background::Color), text_color: t.ink, ..button::Style::default() }
        });
    tip::hover(press.boxed(), label)
}

/// Minimize, Maximize or Restore, Close, flush.
fn window_controls(ctx: &Ctx) -> Element<'_, Message> {
    let (mark, label) = if ctx.window_maximized { (Mark::Restore, "Restore") } else { (Mark::Maximize, "Maximize") };
    row![
        control(Mark::Minimize, "Minimize", WindowRequest::Minimize, false),
        control(mark, label, WindowRequest::ToggleMaximize, false),
        control(Mark::Close, "Close", WindowRequest::Close, true),
    ]
    .boxed()
}

/// The layer over the whole window that makes the top bar a title bar: the window controls at its right end and resize edges all
/// round. `modal`: a modal blocks the bar underneath, so the strip left of the controls moves the window itself. `None` where the OS
/// draws the title bar.
pub fn window_frame(ctx: &Ctx, modal: bool) -> Option<Element<'_, Message>> {
    if !OWN_TITLE_BAR {
        return None;
    }
    let strip: Element<'_, Message> = if modal {
        drag_area(Space::new().width(Fill).height(Fill).boxed())
            .on_drag(Message::Request(Request::Window(WindowRequest::Drag)))
            .on_double_click(Message::Request(Request::Window(WindowRequest::ToggleMaximize)))
            .on_right_click(Message::Request(Request::Window(WindowRequest::SystemMenu)))
            .boxed()
    } else {
        Space::new().width(Fill).boxed()
    };
    let page = column![row![strip, window_controls(ctx)].height(TOPBAR_H), Space::new().height(Fill)].width(Fill).height(Fill);
    Some(resize_edges(page.boxed(), |direction| Message::Request(Request::Window(WindowRequest::Resize(direction)))).enabled(!ctx.window_maximized).boxed())
}
