//! Hover tips for every surface: one look (`bg-200` in a 1 px `line-200` frame, 13 px / 11 px type, numbers mono) and one
//! placement rule, whether the tip is drawn into a canvas frame (Station Lanes, plots, the viewport overlays, the ground track)
//! or wraps an ordinary widget.
//!
//! A canvas cannot draw outside its own bounds, so [`Tip::draw`] places the box with [`place`]: beside the anchor, flipped to the
//! other side where it would run out, and finally clamped inside the `bounds` it is given. Ordinary widgets use [`Tip::over`] /
//! [`hover`], which ride on iced's tooltip (already kept inside the window).
//!
//! ```ignore
//! // In a canvas Program::draw, with `at` the hovered marker and `frame.size()` the canvas:
//! Tip::new("CG").row("Station", "704.0 mm").row("From nose", "61.6 %")
//!     .draw(&mut frame, t, at, Rectangle::with_size(frame.size()));
//! // Around a normal widget:
//! tip::hover(icon_button(..), "Undo the last edit")
//! Tip::new("Fin set").line("Three fins, linked").over(content, tooltip::Position::Right)
//! ```

use iced::advanced::text::{self as typeset, Alignment, Paragraph as _};
use iced::widget::canvas::{Frame, Stroke, Text};
use iced::widget::{column, container, row, text, tooltip, Space};
use iced::{alignment, Element, Pixels, Point, Rectangle, Renderer, Size, Theme, Widget};

use crate::theme::{self, MONO, SANS, SANS_MEDIUM};
use crate::tokens::{Tokens, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};

/// Distance from the anchor (the hovered point) to the box.
pub const GAP: f32 = SPACE_3;
/// The widest a tip gets: wider paragraphs wrap (in a widget), and a canvas tip never grows past it either.
pub const MAX_W: f32 = 320.0;
const PAD_X: f32 = SPACE_2;
const PAD_Y: f32 = SPACE_1 + 2.0;
/// Space between a row's label and its value.
const ROW_GAP: f32 = SPACE_3;

#[derive(Debug, Clone, PartialEq)]
enum Line {
    /// The name of what is hovered: `ink`, 13 px, weight 500.
    Title(String),
    /// A sentence: `ink`, 13 px.
    Body(String),
    /// A secondary line: `ink-muted`, 11 px.
    Detail(String),
    /// `label` in `ink-muted` and a mono `ink` value.
    Row(String, String),
}

/// What a hover tip says: lines of text, built once and drawn by [`Tip::draw`] (canvas) or [`Tip::over`] / [`Tip::view`] (widget).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tip {
    lines: Vec<Line>,
}

impl Tip {
    /// A tip headed by `title` (the name of the hovered thing).
    pub fn new(title: impl Into<String>) -> Self {
        Tip { lines: vec![Line::Title(title.into())] }
    }

    /// A tip that is one plain sentence, no title.
    pub fn text(sentence: impl Into<String>) -> Self {
        Tip { lines: vec![Line::Body(sentence.into())] }
    }

    /// Adds a sentence in `ink`.
    pub fn body(mut self, sentence: impl Into<String>) -> Self {
        self.lines.push(Line::Body(sentence.into()));
        self
    }

    /// Adds a secondary line in `ink-muted`.
    pub fn line(mut self, detail: impl Into<String>) -> Self {
        self.lines.push(Line::Detail(detail.into()));
        self
    }

    /// Adds a `label  value` row; the value is mono (`Station  704.0 mm`).
    pub fn row(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.lines.push(Line::Row(label.into(), value.into()));
        self
    }

    /// The size of the drawn box (what [`Tip::draw`] occupies), from the real glyph widths. Never wider than [`MAX_W`].
    pub fn size(&self) -> Size {
        let mut w = 0.0f32;
        let mut h = 2.0 * PAD_Y;
        for line in &self.lines {
            let (lw, size) = match line {
                Line::Title(s) => (text_w(s, TEXT_BODY, SANS_MEDIUM), TEXT_BODY),
                Line::Body(s) => (text_w(s, TEXT_BODY, SANS), TEXT_BODY),
                Line::Detail(s) => (text_w(s, TEXT_LABEL, SANS), TEXT_LABEL),
                Line::Row(l, v) => (text_w(l, TEXT_LABEL, SANS) + ROW_GAP + text_w(v, TEXT_LABEL, MONO), TEXT_LABEL),
            };
            w = w.max(lw);
            h += line_h(size);
        }
        Size::new((w + 2.0 * PAD_X).min(MAX_W).ceil(), h)
    }

    /// Draws the tip into `frame` next to `anchor` (the hovered point, in the frame's coordinates), kept inside `bounds` (the
    /// frame's own rectangle, or a smaller area such as the plot rectangle). Lines do not wrap in a canvas: keep them short.
    /// Returns the rectangle it took, so a caller can keep other marks out of it.
    pub fn draw(&self, frame: &mut Frame, t: &Tokens, anchor: Point, bounds: Rectangle) -> Rectangle {
        let rect = place(anchor, self.size(), bounds);
        frame.fill_rectangle(rect.position(), rect.size(), t.bg_200);
        frame.stroke_rectangle(
            Point::new(rect.x + 0.5, rect.y + 0.5),
            Size::new(rect.width - 1.0, rect.height - 1.0),
            Stroke::default().with_color(t.line_200).with_width(1.0),
        );
        let mut y = rect.y + PAD_Y;
        for line in &self.lines {
            let (size, h) = match line {
                Line::Title(_) | Line::Body(_) => (TEXT_BODY, line_h(TEXT_BODY)),
                Line::Detail(_) | Line::Row(..) => (TEXT_LABEL, line_h(TEXT_LABEL)),
            };
            let mid = y + h / 2.0;
            let left = rect.x + PAD_X;
            match line {
                Line::Title(s) => put(frame, s, Point::new(left, mid), t.ink, size, SANS_MEDIUM, Alignment::Left),
                Line::Body(s) => put(frame, s, Point::new(left, mid), t.ink, size, SANS, Alignment::Left),
                Line::Detail(s) => put(frame, s, Point::new(left, mid), t.ink_muted, size, SANS, Alignment::Left),
                Line::Row(l, v) => {
                    put(frame, l, Point::new(left, mid), t.ink_muted, size, SANS, Alignment::Left);
                    put(frame, v, Point::new(rect.x + rect.width - PAD_X, mid), t.ink, size, MONO, Alignment::Right);
                }
            }
            y += h;
        }
        rect
    }

    /// The tip as a widget bubble (wraps at [`MAX_W`]), for places that build their own overlay.
    pub fn view<'a, M: 'a>(&self) -> Element<'a, M> {
        let lines: Vec<Element<'a, M>> = self
            .lines
            .iter()
            .map(|line| match line {
                Line::Title(s) => text(s.clone()).font(SANS_MEDIUM).size(TEXT_BODY).style(theme::ink).boxed(),
                Line::Body(s) => text(s.clone()).size(TEXT_BODY).style(theme::ink).boxed(),
                Line::Detail(s) => text(s.clone()).size(TEXT_LABEL).style(theme::muted).boxed(),
                Line::Row(l, v) => row![
                    text(l.clone()).size(TEXT_LABEL).style(theme::muted),
                    Space::new().width(ROW_GAP),
                    text(v.clone()).font(MONO).size(TEXT_LABEL).style(theme::ink)
                ]
                .boxed(),
            })
            .collect();
        container(column(lines)).padding([PAD_Y, PAD_X]).width(self.size().width).style(|t: &Theme| theme::tooltip(t)).boxed()
    }

    /// Shows the tip over `content` while the cursor is on it, on the `position` side (the window keeps it on screen).
    pub fn over<'a, M: 'a>(&self, content: impl Into<Element<'a, M>>, position: tooltip::Position) -> Element<'a, M> {
        tooltip(content.into(), self.view()).position(position).gap(SPACE_1).boxed()
    }
}

/// A plain sentence in a tip under `content` (the common case: the name or reason for a control).
pub fn hover<'a, M: 'a>(content: impl Into<Element<'a, M>>, sentence: impl Into<String>) -> Element<'a, M> {
    Tip::text(sentence).over(content, tooltip::Position::Bottom)
}

/// Where a tip of `size` goes for a hover at `anchor`: below right of it, flipped to the left / above where that side would run
/// past `bounds`, and then clamped so that it lies inside `bounds` (a tip larger than `bounds` is pinned to its top left corner).
/// Whole pixels, so the frame stays crisp.
pub fn place(anchor: Point, size: Size, bounds: Rectangle) -> Rectangle {
    let mut x = anchor.x + GAP;
    if x + size.width > bounds.x + bounds.width {
        x = anchor.x - GAP - size.width;
    }
    let mut y = anchor.y + GAP;
    if y + size.height > bounds.y + bounds.height {
        y = anchor.y - GAP - size.height;
    }
    let x = x.min(bounds.x + bounds.width - size.width).max(bounds.x);
    let y = y.min(bounds.y + bounds.height - size.height).max(bounds.y);
    Rectangle::new(Point::new(x.round(), y.round()), size)
}

fn line_h(size: f32) -> f32 {
    (size * 1.4).ceil()
}

/// The width of `content` set in `font` at `size`, as the renderer lays it out.
fn text_w(content: &str, size: f32, font: iced::Font) -> f32 {
    <Renderer as typeset::Renderer>::Paragraph::with_text(typeset::Text {
        content,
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
    })
    .min_width()
}

fn put(frame: &mut Frame, content: &str, at: Point, color: iced::Color, size: f32, font: iced::Font, align_x: Alignment) {
    frame.fill_text(Text {
        content: content.to_string(),
        position: at,
        color,
        size: Pixels(size),
        font,
        align_x,
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Rectangle = Rectangle { x: 10.0, y: 20.0, width: 300.0, height: 200.0 };
    const SIZE: Size = Size { width: 100.0, height: 40.0 };

    fn inside(r: Rectangle) -> bool {
        r.x >= BOUNDS.x && r.y >= BOUNDS.y && r.x + r.width <= BOUNDS.x + BOUNDS.width && r.y + r.height <= BOUNDS.y + BOUNDS.height
    }

    #[test]
    fn a_tip_sits_below_right_of_the_anchor_when_it_fits() {
        let r = place(Point::new(50.0, 60.0), SIZE, BOUNDS);
        assert_eq!((r.x, r.y), (50.0 + GAP, 60.0 + GAP));
        assert!(inside(r));
    }

    #[test]
    fn a_tip_flips_left_and_up_at_the_far_corner() {
        let r = place(Point::new(300.0, 210.0), SIZE, BOUNDS);
        assert!(r.x + r.width <= 300.0 - GAP + 1.0 && r.y + r.height <= 210.0 - GAP + 1.0, "{r:?}");
        assert!(inside(r));
    }

    #[test]
    fn an_anchor_outside_the_bounds_still_gets_a_tip_inside_them() {
        for anchor in [Point::new(-50.0, -50.0), Point::new(900.0, 900.0), Point::new(5.0, 215.0), Point::new(305.0, 25.0)] {
            assert!(inside(place(anchor, SIZE, BOUNDS)), "{anchor:?}");
        }
    }

    #[test]
    fn a_tip_larger_than_the_bounds_is_pinned_to_the_top_left() {
        let r = place(Point::new(100.0, 100.0), Size::new(400.0, 300.0), BOUNDS);
        assert_eq!((r.x, r.y), (BOUNDS.x, BOUNDS.y));
    }
}
