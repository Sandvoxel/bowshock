//! Marks drawn on canvases: the selection's corner brackets and the CG and CP glyphs. Shared by the Build viewport and the Source
//! profile, so a selection and a balance read the same everywhere.

use std::f32::consts::{FRAC_PI_2, PI};

use iced::widget::canvas::{Frame, LineDash, Path, Stroke};
use iced::{Color, Point, Rectangle, Size};

use crate::tokens::BRACKET;

/// Gap between a selected thing's box and its brackets, px.
pub const BRACKET_GAP: f32 = 4.0;
/// Radius of the CG and CP glyphs, px.
pub const GLYPH_R: f32 = 6.5;

/// Corner brackets round `b` (the kit's selection), or a dashed outline for a linked copy.
pub fn brackets(frame: &mut Frame, b: Rectangle, color: Color, dashed: bool) {
    let (x0, y0, x1, y1) = (b.x - BRACKET_GAP, b.y - BRACKET_GAP, b.x + b.width + BRACKET_GAP, b.y + b.height + BRACKET_GAP);
    if dashed {
        let outline = Path::rectangle(Point::new(x0, y0), Size::new(x1 - x0, y1 - y0));
        let stroke = Stroke { line_dash: LineDash { segments: &[4.0, 3.0], offset: 0 }, ..Stroke::default().with_color(color).with_width(1.0) };
        frame.stroke(&outline, stroke);
        return;
    }
    let corners = Path::new(|p| {
        for (x, y, sx, sy) in [(x0, y0, 1.0, 1.0), (x1, y0, -1.0, 1.0), (x1, y1, -1.0, -1.0), (x0, y1, 1.0, -1.0)] {
            p.move_to(Point::new(x + sx * BRACKET, y));
            p.line_to(Point::new(x, y));
            p.line_to(Point::new(x, y + sy * BRACKET));
        }
    });
    frame.stroke(&corners, Stroke::default().with_color(color).with_width(1.5));
}

/// The CG glyph at `c`: a ring with its top-left and bottom-right quadrants filled, on a disc of `bg`.
pub fn cg_glyph(frame: &mut Frame, c: Point, color: Color, bg: Color) {
    frame.fill(&Path::circle(c, GLYPH_R), bg);
    // Top-left and bottom-right quadrants (screen y is down), as polygons sampled along the arc.
    for start in [PI, 0.0] {
        let quadrant = Path::new(|b| {
            b.move_to(c);
            for i in 0..=12 {
                let a = start + FRAC_PI_2 * i as f32 / 12.0;
                b.line_to(Point::new(c.x + GLYPH_R * a.cos(), c.y + GLYPH_R * a.sin()));
            }
            b.close();
        });
        frame.fill(&quadrant, color);
    }
    frame.stroke(&Path::circle(c, GLYPH_R), Stroke::default().with_color(color).with_width(1.5));
}

/// The CP glyph at `c`: a ring with a centred dot, on a disc of `bg`.
pub fn cp_glyph(frame: &mut Frame, c: Point, color: Color, bg: Color) {
    frame.fill(&Path::circle(c, GLYPH_R), bg);
    frame.stroke(&Path::circle(c, GLYPH_R), Stroke::default().with_color(color).with_width(1.5));
    frame.fill(&Path::circle(c, 2.4), color);
}
