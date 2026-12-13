//! The parts bin's small widgets: drop zones, the copies block, size lines and canvas glyphs.

use super::Message;
use crate::build::BuildRef;
use bowshock_app_core::settings::Placement;
use bowshock_model::InternalKind;
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{button, canvas as canvas_widget, column, container, row, stack, text, Space};
use iced::{mouse, Background, Element, Fill, Point, Rectangle, Renderer, Theme, Widget};

use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui::{label, len};
use bowshock_ui::units::{with_unit_scaled, Quantity, UnitSystem};
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};
use bowshock_ui::widgets::tip::Tip;

/// Height of the strip at the bin's foot that says `Drop to delete`, px.
pub(super) const DELETE_STRIP_H: f32 = 36.0;

#[derive(Clone, Copy)]
pub(super) enum ZoneTone {
    Delete,
    Save,
}

impl ZoneTone {
    fn color(self, t: &bowshock_ui::tokens::Tokens) -> iced::Color {
        match self {
            Self::Delete => t.err,
            Self::Save => t.accent,
        }
    }
}

/// One slim drop zone: a dashed outline (solid and tinted when `active`) with its words centred, as a layer over what it covers (the
/// shelf's head) or a strip of its own (the bin's foot).
pub(super) fn slim_zone<'a>(words: &'static str, tone: ZoneTone, active: bool) -> Element<'a, Message> {
    let ground = container(Space::new()).width(Fill).height(Fill).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        let color = if active { tone.color(t).scale_alpha(0.16) } else { t.bg_100 };
        let border = if active { theme::frame(tone.color(t)) } else { iced::Border::default() };
        container::Style { background: Some(Background::Color(color)), border, ..container::Style::default() }
    });
    let inset = container(if active { Space::new().boxed() } else { bowshock_ui::widgets::dashed::frame(|t| t.line_200) }).padding(2).width(Fill).height(Fill);
    let words = container(text(words).font(MONO).size(TEXT_LABEL).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        text::Style { color: Some(if active { tone.color(t) } else { t.ink_muted }), ..text::Style::default() }
    }))
    .center(Fill);
    stack![ground, inset, words].boxed()
}

/// The copies and angle snap for the next radial part, shown only while one is being placed (the Fins tab, or one in hand). They
/// never change a part already on the rocket: its own count is in the Inspector.
pub(super) fn copies_block<'a>(ctx: BuildRef<'a>) -> Element<'a, Message> {
    let key = button(container(text("X").font(MONO).size(TEXT_LABEL)).padding([0.0, 4.0]).style(theme::keycap))
        .padding(0)
        .style(|_, _| button::Style::default())
        .on_press(Message::CycleSymmetry(true));
    let help =
        Tip::new("Copies of the next part").body("Fins, lugs and pods you place next. A part already on the rocket keeps its own count, set in the Inspector.");
    let head = row![help.over(label("COPIES · NEXT PART"), iced::widget::tooltip::Position::Top), Space::new().width(Fill), key].align_y(iced::Center);
    // A group picked up off the rocket is shown with its own count; otherwise it is the count the next part gets.
    let shown = ctx.drag.radial.as_ref().map_or(ctx.drag.symmetry, |d| d.count);
    let count = row![
        canvas_widget(SymmetryGlyph { count: shown }).width(22).height(22),
        segmented_dense(&Placement::SYMMETRY, shown, Message::Symmetry, Dense { height: 26.0, pad: 7.0, size: 12.0 }, true)
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center);
    let snap = row![
        text("Angle snap").size(TEXT_BODY).style(theme::muted),
        Space::new().width(Fill),
        segmented_dense(&Placement::ANGLE_SNAP, ctx.drag.angle_snap, Message::AngleSnap, Dense { height: 22.0, pad: 6.0, size: 11.0 }, false)
    ]
    .align_y(iced::Center);
    container(column![head, count, snap].spacing(SPACE_2)).padding(theme::PAD_PANEL).width(Fill).boxed()
}

/// The size line of an internal part, in the unit set's units. Diameters that follow the part it goes in (`inner`, its bore) are
/// shown resolved.
pub(super) fn internal_size(kind: &InternalKind, inner: Option<f64>, u: UnitSystem) -> String {
    let dia = |v: Option<f64>| v.or(inner).map_or("Ø auto".to_string(), |d| format!("Ø{}", len(d, u)));
    match *kind {
        InternalKind::InnerTube { outer_diameter, length, .. } => format!("Ø{} × {}", len(outer_diameter, u), len(length, u)),
        InternalKind::Bulkhead(b) => format!("{} × {}", dia(b.outer_diameter), len(b.disc.thickness, u)),
        InternalKind::Coupler { outer_diameter, length, .. } => format!("{} × {}", dia(outer_diameter), len(length, u)),
        InternalKind::Parachute { diameter, line_count, .. } => format!("Ø{} · {line_count} lines", len(diameter, u)),
        InternalKind::Streamer { length, width, .. } => format!("{} × {}", len(width, u), len(length, u)),
        InternalKind::ShockCord { length, .. } => format!("{} long", len(length, u)),
        InternalKind::MassComponent { mass, length, .. } => format!("{} · {}", with_unit_scaled(mass, Quantity::Mass, u, 0), len(length, u)),
        InternalKind::EjectionCharge { ref setup } => {
            let charge = setup.charge.map_or("auto".to_string(), |c| with_unit_scaled(c, Quantity::Mass, u, 1));
            format!("{charge} · {}", setup.role.name().to_lowercase())
        }
    }
}

/// The magnifier in the search field.
pub(super) struct Magnifier;

impl<M> canvas::Program<M> for Magnifier {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let stroke = Stroke::default().with_color(theme::tokens(theme).ink_faint).with_width(1.25);
        frame.stroke(&Path::circle(Point::new(5.5, 5.5), 4.0), stroke);
        frame.stroke(&Path::line(Point::new(8.5, 8.5), Point::new(12.5, 12.5)), stroke);
        vec![frame.into_geometry()]
    }
}

/// The symmetry glyph: `count` spokes around a small ring, in `accent`.
struct SymmetryGlyph {
    count: u8,
}

impl<M> canvas::Program<M> for SymmetryGlyph {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let stroke = Stroke::default().with_color(theme::tokens(theme).accent).with_width(1.5);
        let c = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let r = bounds.width.min(bounds.height) / 2.0 - 1.0;
        for k in 0..self.count.max(1) {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * f32::from(k) / f32::from(self.count.max(1));
            frame.stroke(&Path::line(Point::new(c.x + a.cos() * r * 0.35, c.y + a.sin() * r * 0.35), Point::new(c.x + a.cos() * r, c.y + a.sin() * r)), stroke);
        }
        frame.stroke(&Path::circle(c, r * 0.3), stroke);
        vec![frame.into_geometry()]
    }
}
