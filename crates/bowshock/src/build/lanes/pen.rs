//! The one place lane space meets the screen. The lanes are laid out (and hit-tested) in *lane space*, `x` along the stations
//! and `y` across the lanes; the panel shows them upright, so a [`Pen`] draws every shape of lane space transposed (`x`
//! becomes the pixel row, `y` the pixel column). Text is not rotated: [`Pen::text`] takes its anchor in lane space and its
//! alignment in screen terms, so labels stay horizontal.

use iced::advanced::text::Alignment;
use iced::widget::canvas::{Fill, Frame, Path, Stroke, Text};
use iced::{alignment, Color, Pixels, Point, Rectangle, Size};

/// `p` with its axes swapped (lane space to screen and back).
pub fn swap(p: Point) -> Point {
    Point::new(p.y, p.x)
}

/// `r` with its axes swapped.
pub fn flip(r: Rectangle) -> Rectangle {
    Rectangle { x: r.y, y: r.x, width: r.height, height: r.width }
}

/// A frame drawn into from lane space.
pub struct Pen<'a>(pub &'a mut Frame);

impl Pen<'_> {
    /// The frame, for what is drawn in screen space (tags and their text).
    pub fn screen(&mut self) -> &mut Frame {
        self.0
    }

    /// A filled rectangle.
    pub fn fill_rectangle(&mut self, at: Point, size: Size, color: Color) {
        self.0.fill_rectangle(swap(at), Size::new(size.height, size.width), color);
    }

    /// A stroked rectangle.
    pub fn stroke_rectangle(&mut self, at: Point, size: Size, stroke: Stroke) {
        self.0.stroke_rectangle(swap(at), Size::new(size.height, size.width), stroke);
    }

    /// A stroked line.
    pub fn line(&mut self, a: Point, b: Point, stroke: Stroke) {
        self.0.stroke(&Path::line(swap(a), swap(b)), stroke);
    }

    fn polygon(points: &[Point], close: bool) -> Path {
        Path::new(|b| {
            for (i, p) in points.iter().enumerate() {
                if i == 0 {
                    b.move_to(swap(*p));
                } else {
                    b.line_to(swap(*p));
                }
            }
            if close {
                b.close();
            }
        })
    }

    /// A polyline through `points`, stroked.
    pub fn stroke_lines(&mut self, points: &[Point], stroke: Stroke) {
        self.0.stroke(&Self::polygon(points, false), stroke);
    }

    /// A closed polygon, filled then outlined.
    pub fn polygon_filled(&mut self, points: &[Point], fill: Color, stroke: Stroke) {
        let path = Self::polygon(points, true);
        self.0.fill(&path, fill);
        self.0.stroke(&path, stroke);
    }

    /// A closed polygon, filled.
    pub fn fill_polygon(&mut self, points: &[Point], fill: impl Into<Fill>) {
        self.0.fill(&Self::polygon(points, true), fill);
    }

    /// A rounded rectangle, filled then outlined.
    pub fn rounded(&mut self, r: Rectangle, radius: f32, fill: Color, stroke: Stroke) {
        let path = Path::rounded_rectangle(swap(r.position()), Size::new(r.height, r.width), radius.into());
        self.0.fill(&path, fill);
        self.0.stroke(&path, stroke);
    }

    /// Text anchored at `at` (lane space), aligned on the screen: `ax` horizontally, `ay` vertically.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, content: &str, at: Point, color: Color, size: f32, font: iced::Font, ax: Alignment, ay: alignment::Vertical) {
        self.0.fill_text(Text {
            content: content.to_string(),
            position: swap(at),
            color,
            size: Pixels(size),
            font,
            align_x: ax,
            align_y: ay,
            ..Text::default()
        });
    }

    /// Draws into `region` (lane space) only.
    pub fn with_clip(&mut self, region: Rectangle, f: impl FnOnce(&mut Pen)) {
        self.0.with_clip(flip(region), |inner| f(&mut Pen(inner)));
    }
}
