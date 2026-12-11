//! Screen-space drawing helpers: tags, edge markers and the clipped, cleared polylines of the paths.

use bowshock_ui::theme::MONO;
use bowshock_ui::tokens::{Tokens, TEXT_LABEL};
use iced::widget::canvas::{Frame, Path, Text};
use iced::{alignment, Color, Point, Rectangle, Size};

/// Size (px) of an off-screen flight's edge marker.
const EDGE_PX: f32 = 7.0;
/// Height (px) kept clear at the top of the view (the readout) by the edge markers.
const EDGE_TOP: f32 = 48.0;
/// Height (px) kept clear at the bottom of the view (the playback bar) by the edge markers.
const EDGE_BOTTOM: f32 = 48.0;
/// Horizontal padding (px) of a tag's backing pill.
const TAG_PAD: f32 = 4.0;
/// Height (px) of a tag's backing pill, the step a crowded event label moves down by.
const TAG_H: f32 = TEXT_LABEL + 4.0;
/// Advance of one character of the tags' monospaced text, as a share of its size.
const MONO_ADVANCE: f32 = 0.6;
/// Opacity of a tag's backing pill.
const TAG_BACKING: f32 = 0.78;

/// A marker on the edge of a view of `size` pointing towards `p` (off the view), with `name` tagged beside it on the inside.
pub(super) fn draw_edge_marker(f: &mut Frame, size: Size, p: Point, name: String, colour: Color, t: &Tokens) {
    let c = Point::new(size.width / 2.0, size.height / 2.0);
    let (dx, dy) = (p.x - c.x, p.y - c.y);
    let len = dx.hypot(dy);
    if !(len.is_finite() && len > 0.0) {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    // Clear of the readout at the top and the playback bar at the bottom.
    let inset = 2.0 * EDGE_PX + 4.0;
    let room = |before: f32, after: f32, d: f32| {
        let space = if d < 0.0 { before } else { after };
        if d.abs() < 1e-6 {
            f32::INFINITY
        } else {
            (space - inset).max(0.0) / d.abs()
        }
    };
    let k = room(c.x, size.width - c.x, ux).min(room(c.y - EDGE_TOP, size.height - c.y - EDGE_BOTTOM, uy));
    let at = Point::new(c.x + ux * k, c.y + uy * k);
    let arrow = Path::new(|b| {
        b.move_to(Point::new(at.x + ux * EDGE_PX, at.y + uy * EDGE_PX));
        b.line_to(Point::new(at.x - ux * EDGE_PX - uy * EDGE_PX * 0.7, at.y - uy * EDGE_PX + ux * EDGE_PX * 0.7));
        b.line_to(Point::new(at.x - ux * EDGE_PX + uy * EDGE_PX * 0.7, at.y - uy * EDGE_PX - ux * EDGE_PX * 0.7));
        b.close();
    });
    f.fill(&arrow, colour);
    let position = Point::new(at.x - ux * (EDGE_PX + 4.0) - ux.signum() * 4.0, at.y - uy * (EDGE_PX + 4.0));
    // The tag ends at `position` when the marker is on the right, starts there when on the left.
    let mut rect = tag_rect(position, &name);
    if ux > 0.0 {
        rect.x = position.x + TAG_PAD - rect.width;
    }
    draw_tag(f, rect, name, colour, t);
}

/// The pill a tag reading `content` takes with its text starting at `at` (the text's left end and vertical centre).
pub(super) fn tag_rect(at: Point, content: &str) -> Rectangle {
    let width = content.chars().count() as f32 * MONO_ADVANCE * TEXT_LABEL + 2.0 * TAG_PAD;
    Rectangle::new(Point::new(at.x - TAG_PAD, at.y - TAG_H / 2.0), Size::new(width, TAG_H))
}

/// A tag: `content` in `ink` on a translucent pill of the view's background colour, so it reads over the sky, the ground and the
/// paths alike. `rect` comes from [`tag_rect`].
pub(super) fn draw_tag(f: &mut Frame, rect: Rectangle, content: String, ink: Color, t: &Tokens) {
    f.fill(&Path::rounded_rectangle(rect.position(), rect.size(), (TAG_H / 2.0).into()), Color { a: TAG_BACKING, ..t.bg_000 });
    let position = Point::new(rect.x + TAG_PAD, rect.center_y());
    f.fill_text(Text { content, position, color: ink, size: TEXT_LABEL.into(), font: MONO, align_y: alignment::Vertical::Center, ..Text::default() });
}

/// Whether `p` lies inside a view of `size`.
pub(super) fn bounds_contain(size: Size, p: Point) -> bool {
    p.x >= 0.0 && p.y >= 0.0 && p.x <= size.width && p.y <= size.height
}

/// A path through `points` in order, keeping only the parts inside `clip` (each segment cut to it; the path breaks where it
/// leaves and picks up where it comes back).
pub(super) fn polyline(points: impl Iterator<Item = Point>, clip: Rectangle) -> Path {
    Path::new(|b| {
        let mut prev: Option<Point> = None;
        let mut pen: Option<Point> = None;
        for p in points {
            if let Some(a) = prev {
                match clip_segment(a, p, clip) {
                    Some((s, e)) => {
                        if pen.is_none_or(|q| q != s) {
                            b.move_to(s);
                        }
                        b.line_to(e);
                        pen = Some(e);
                    }
                    None => pen = None,
                }
            }
            prev = Some(p);
        }
    })
}

/// The part of segment `a`–`b` inside `r` (Liang–Barsky), `None` when it misses `r` or is not finite.
fn clip_segment(a: Point, b: Point, r: Rectangle) -> Option<(Point, Point)> {
    if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
        return None;
    }
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-dx, a.x - r.x), (dx, r.x + r.width - a.x), (-dy, a.y - r.y), (dy, r.y + r.height - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let u = q / p;
            if p < 0.0 {
                t0 = t0.max(u);
            } else {
                t1 = t1.min(u);
            }
        }
    }
    (t0 <= t1).then(|| (Point::new(a.x + t0 * dx, a.y + t0 * dy), Point::new(a.x + t1 * dx, a.y + t1 * dy)))
}

/// The path `points` led on towards `centre` at its `end` (else its start) but stopping `r` px short of it: points within `r`
/// are dropped and the path ends on that circle, on the line to the last point outside it.
pub(super) fn clear_of(mut points: Vec<Point>, centre: Point, r: f32, end: bool) -> Vec<Point> {
    if !end {
        points.reverse();
    }
    while points.last().is_some_and(|p| p.distance(centre) < r) {
        points.pop();
    }
    if let Some(&last) = points.last() {
        let d = last.distance(centre);
        if d > 0.0 {
            let k = r / d;
            points.push(Point::new(centre.x + (last.x - centre.x) * k, centre.y + (last.y - centre.y) * k));
        }
    }
    if !end {
        points.reverse();
    }
    points
}

/// `rect` moved down past every tag already `placed`, then added to them.
pub(super) fn place(placed: &mut Vec<Rectangle>, mut rect: Rectangle) -> Rectangle {
    while placed.iter().any(|q| q.intersection(&rect).is_some()) {
        rect.y += TAG_H + 1.0;
    }
    placed.push(rect);
    rect
}
