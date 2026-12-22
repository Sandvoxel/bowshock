//! Drawing helpers of the lanes canvas: colours, text measuring, tags, dashed strokes and glyphs.

use bowshock_model::System;
use iced::advanced::text::Alignment;
use iced::widget::canvas::{self, Frame, LineDash, Path, Stroke};
use iced::{alignment, Color, Pixels, Point, Rectangle, Renderer, Size};

use super::TEXT_SMALL;
use crate::build::lanes::geometry::RULER_H;
use crate::build::lanes::pen::{swap, Pen};
use bowshock_ui::theme::MONO;
use bowshock_ui::tokens::Tokens;

/// `c` as it is drawn for a part that has dropped away (30 %).
pub(super) fn faded(c: Color, dropped: bool) -> Color {
    if dropped {
        c.scale_alpha(0.3)
    } else {
        c
    }
}

pub(super) fn lane_colors(t: &Tokens, system: System) -> (Color, Color) {
    match system {
        System::Structure => (t.lane_structure, t.part_body),
        System::Aero => (t.lane_aero, t.sys_aero),
        System::Propulsion => (t.lane_propulsion, t.sys_propulsion),
        System::Recovery => (t.lane_recovery, t.sys_recovery),
        System::Avionics => (t.lane_avionics, t.sys_avionics),
    }
}

const MONO_EM: f32 = 0.6;

fn mono_w(chars: usize, size: f32) -> f32 {
    chars as f32 * size * MONO_EM
}

/// The width of `text` set in `font` at `size`, as the renderer lays it out.
pub(super) fn text_w(text: &str, size: f32, font: iced::Font) -> f32 {
    use iced::advanced::text::{self as typeset, Paragraph as _};
    let paragraph = <Renderer as typeset::Renderer>::Paragraph::with_text(typeset::Text {
        content: text,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: typeset::LineHeight::default(),
        font,
        align_x: Alignment::Left,
        align_y: alignment::Vertical::Top,
        shaping: typeset::Shaping::default(),
        wrapping: typeset::Wrapping::None,
        ellipsis: typeset::Ellipsis::None,
        hint_factor: None,
    });
    paragraph.min_width()
}

/// A filled framed tag, in screen space, with its text centred vertically on `y`, its left edge at `x` (or right edge with `right`).
pub(super) fn tag(frame: &mut Frame, x: f32, y: f32, text: &str, fg: Color, bg: Color, edge: Option<Color>, right: bool) -> Rectangle {
    let (w, h) = (mono_w(text.chars().count(), TEXT_SMALL) + 8.0, 15.0);
    let left = if right { x - w } else { x };
    let left = left.clamp(0.0, (frame.width() - w).max(0.0));
    let rect = Rectangle { x: left, y: y - h / 2.0, width: w, height: h };
    frame.fill_rectangle(rect.position(), rect.size(), bg);
    if let Some(edge) = edge {
        frame.stroke_rectangle(Point::new(rect.x + 0.5, rect.y + 0.5), Size::new(w - 1.0, h - 1.0), Stroke::default().with_color(edge).with_width(1.0));
    }
    let mut pen = Pen(frame);
    pen.text(text, swap(Point::new(left + 4.0, y)), fg, TEXT_SMALL, MONO, Alignment::Left, alignment::Vertical::Center);
    rect
}

pub(super) fn dotted<'a>(color: Color) -> Stroke<'a> {
    Stroke { line_dash: LineDash { segments: &[1.0, 2.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) }
}

pub(super) fn dashed<'a>(color: Color) -> Stroke<'a> {
    Stroke { line_dash: LineDash { segments: &[3.0, 2.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) }
}

/// A line across the lanes (`y0` to `y1`) at lane-space `x`: a horizontal line on screen.
pub(super) fn vline(pen: &mut Pen, x: f32, y0: f32, y1: f32, stroke: Stroke) {
    let x = x.floor() + 0.5;
    pen.line(Point::new(x, y0), Point::new(x, y1), stroke);
}

/// Outline of `r` inset by half a pixel, dashed or solid.
pub(super) fn outline(pen: &mut Pen, r: Rectangle, stroke: Stroke) {
    pen.stroke_rectangle(Point::new(r.x + 0.5, r.y + 0.5), Size::new((r.width - 1.0).max(1.0), (r.height - 1.0).max(1.0)), stroke);
}

/// The link glyph of a symmetry group: two interlocked links, 9 px wide (on the screen), `at` its top-left (lane space).
pub(super) fn link(pen: &mut Pen, at: Point, color: Color) {
    let stroke = Stroke::default().with_color(color).with_width(1.25);
    // Drawn in screen space: the glyph is not transposed.
    let at = swap(at);
    for (dx, dy) in [(0.0, 3.0), (3.5, 0.0)] {
        pen.screen().stroke_rectangle(Point::new(at.x + dx + 0.5, at.y + dy + 0.5), Size::new(5.0, 3.0), stroke);
    }
}

/// Centre of the recovery glyph across the ruler column.
const GLYPH_AT: f32 = RULER_H - 17.0;

/// The room [`recovery_glyph`] takes in the ruler column, on the screen.
pub(super) fn glyph_bounds(x: f32, tethered: bool) -> Rectangle {
    let below = if tethered { 13.0 } else { 7.0 };
    Rectangle { x: GLYPH_AT - 6.0, y: x - 6.0, width: 12.0, height: 6.0 + below }
}

/// The recovery joint's mark in the ruler column: a small canopy (half disc) with its lines, and a short cord below it when the
/// pieces stay tied. `x` is the joint's station in pixels (lane space).
pub(super) fn recovery_glyph(pen: &mut Pen, x: f32, color: Color, tethered: bool) {
    let c = swap(Point::new(x, GLYPH_AT));
    let canopy = Path::new(|b| {
        b.move_to(Point::new(c.x - 5.0, c.y));
        b.arc(canvas::path::Arc { center: c, radius: 5.0, start_angle: iced::Radians(std::f32::consts::PI), end_angle: iced::Radians(0.0) });
        b.close();
    });
    pen.screen().fill(&canopy, color);
    let stroke = Stroke::default().with_color(color).with_width(1.0);
    let cord = Path::new(|b| {
        b.move_to(Point::new(c.x - 5.0, c.y));
        b.line_to(Point::new(c.x, c.y + 6.0));
        b.line_to(Point::new(c.x + 5.0, c.y));
    });
    pen.screen().stroke(&cord, stroke);
    if tethered {
        // A short cord, as a zigzag, hung below the lines.
        let zig = Path::new(|b| {
            b.move_to(Point::new(c.x, c.y + 6.0));
            for (i, dx) in [2.0, -2.0, 2.0].iter().enumerate() {
                b.line_to(Point::new(c.x + dx, c.y + 8.0 + 2.0 * i as f32));
            }
        });
        pen.screen().stroke(&zig, stroke);
    }
}

/// `text` cut to `max` px with an ellipsis.
pub(super) fn clipped(text: &str, max: f32, size: f32, font: iced::Font) -> String {
    if text_w(text, size, font) <= max {
        return text.to_string();
    }
    let mut out: String = text.to_string();
    while !out.is_empty() && text_w(&format!("{out}…"), size, font) > max {
        out.pop();
    }
    format!("{}…", out.trim_end())
}
