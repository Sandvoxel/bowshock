use super::*;

pub(super) fn text_w(s: &str, size: f32) -> f32 {
    s.chars().count() as f32 * size * GLYPH_EM
}

/// Metres without trailing zeros: `100`, `2500`, `0.5`.
pub(super) fn fmt_m(m: f64) -> String {
    if (m - m.round()).abs() < 1e-9 {
        format!("{m:.0}")
    } else {
        format!("{m}")
    }
}

pub(super) fn put(f: &mut Frame, content: &str, at: Point, color: Color, size: f32, ax: Alignment, ay: alignment::Vertical) {
    f.fill_text(Text { content: content.to_string(), position: at, color, size: Pixels(size), font: MONO, align_x: ax, align_y: ay, ..Text::default() });
}

/// Strokes `path` with `stroke`, on a solid `halo` colour [`HALO_PX`] wider when there is one (marks over imagery).
pub(super) fn stroke_haloed(f: &mut Frame, path: &Path, stroke: Stroke, halo: Option<Color>) {
    if let Some(h) = halo {
        f.stroke(path, Stroke::default().with_color(h).with_width(stroke.width + HALO_PX).with_line_cap(stroke.line_cap));
    }
    f.stroke(path, stroke);
}

pub(super) fn tooltip(f: &mut Frame, t: &Tokens, size: Size, at: Point, text: &str) {
    let w = text_w(text, TEXT_LABEL) + 12.0;
    let h = 20.0;
    let x = if at.x + 12.0 + w > size.width { at.x - 12.0 - w } else { at.x + 12.0 };
    let y = (at.y - h - 8.0).max(2.0);
    let origin = Point::new(x.round().max(2.0), y.round());
    f.fill_rectangle(origin, Size::new(w, h), t.bg_200);
    f.stroke_rectangle(Point::new(origin.x + 0.5, origin.y + 0.5), Size::new(w - 1.0, h - 1.0), Stroke::default().with_color(t.line_200).with_width(1.0));
    put(f, text, Point::new(origin.x + 6.0, origin.y + h / 2.0), t.ink, TEXT_LABEL, Alignment::Left, alignment::Vertical::Center);
}

/// The corners the marks of `corner_marks` own: the wind block (top left), the north arrow (top right), the scale bar (bottom
/// right) and the field-radius key (bottom left). Landing labels keep out of them.
pub(super) fn corner_rects(size: Size, wind: Option<Wind>, field: Option<&str>, speed_symbol: &str) -> Vec<Rectangle> {
    let mut out = vec![
        Rectangle::new(Point::new(size.width - 36.0, 0.0), Size::new(36.0, 52.0)),
        Rectangle::new(Point::new(size.width - 140.0, size.height - 30.0), Size::new(140.0, 30.0)),
    ];
    if wind.is_some() {
        let w = text_w(&format!("0.0 {speed_symbol} · 000°"), TEXT_LABEL).max(60.0) + 20.0;
        out.push(Rectangle::new(Point::ORIGIN, Size::new(w, 70.0)));
    }
    if let Some(label) = field {
        out.push(Rectangle::new(Point::new(0.0, size.height - 24.0), Size::new(text_w(label, 10.0) + 38.0, 24.0)));
    }
    out
}

/// The pad's own marks, which landing labels keep out of: the `PAD` label above left of the cross, and the cross itself.
pub(super) fn pad_rects(pad: Point) -> [Rectangle; 2] {
    let pad_w = text_w("PAD", 10.0);
    [
        Rectangle::new(Point::new(pad.x - 3.0 - pad_w - 2.0, pad.y - 7.0 - 12.0), Size::new(pad_w + 4.0, 14.0)),
        Rectangle::new(Point::new(pad.x - 7.0, pad.y - 7.0), Size::new(14.0, 14.0)),
    ]
}

/// Places a label `(marker, width)` per landing, `height` tall, inside `size`: at the first position around its marker clear of
/// `samples`, `reserved` and earlier labels, else in a column beside it avoiding only reserved rectangles and labels.
pub(super) fn place_landing_labels(size: Size, items: &[(Point, f32)], height: f32, samples: &[Point], reserved: &[Rectangle]) -> Vec<Rectangle> {
    let mut taken: Vec<Rectangle> = reserved.to_vec();
    // Every landing marker is an obstacle too, so no label covers another flight's square.
    taken.extend(items.iter().map(|(at, _)| Rectangle::new(Point::new(at.x - 6.0, at.y - 6.0), Size::new(12.0, 12.0))));
    let mut out: Vec<Rectangle> = Vec::new();
    for &(at, w) in items {
        let clamp =
            |x: f32, y: f32| Rectangle::new(Point::new(x.min(size.width - w - 2.0).max(2.0), y.min(size.height - height - 2.0).max(2.0)), Size::new(w, height));
        let near = [
            (at.x + 12.0, at.y - 12.0 - height),
            (at.x - 12.0 - w, at.y - 12.0 - height),
            (at.x + 12.0, at.y + 12.0),
            (at.x - 12.0 - w, at.y + 12.0),
            (at.x + 12.0, at.y - height / 2.0),
            (at.x - 12.0 - w, at.y - height / 2.0),
            (at.x - w / 2.0, at.y + 12.0),
            (at.x - w / 2.0, at.y - 12.0 - height),
            (at.x - 12.0 - w, at.y - 12.0 - height * 2.0 - 6.0),
            (at.x - w / 2.0, at.y - 12.0 - height * 2.0 - 6.0),
            (at.x - 12.0 - w, at.y + 12.0 + height + 6.0),
        ];
        let rows = (0..10).flat_map(|k| {
            let dy = k as f32 * (height + 6.0);
            [
                (at.x + 16.0, at.y + 12.0 + dy),
                (at.x - 16.0 - w, at.y + 12.0 + dy),
                (at.x + 16.0, at.y - 12.0 - height - dy),
                (at.x - 16.0 - w, at.y - 12.0 - height - dy),
            ]
        });
        let clear = |r: &Rectangle, avoid_tracks: bool| {
            let grown = Rectangle::new(Point::new(r.x - 5.0, r.y - 5.0), Size::new(r.width + 10.0, r.height + 10.0));
            r.x >= 0.0
                && r.y >= 0.0
                && r.x + r.width <= size.width
                && r.y + r.height <= size.height
                && !(avoid_tracks && samples.iter().any(|p| grown.contains(*p)))
                && !taken.iter().any(|o| o.intersects(&grown))
        };
        let exact = |x: f32, y: f32| Rectangle::new(Point::new(x, y), Size::new(w, height));
        // Positions that fit as they are come first; a clamped position (pushed in from an edge, so over its own marker's side)
        // is the fallback.
        let rect = near
            .iter()
            .map(|&(x, y)| exact(x, y))
            .find(|r| clear(r, true))
            .or_else(|| near.iter().map(|&(x, y)| clamp(x, y)).find(|r| clear(r, true)))
            .or_else(|| near.iter().map(|&(x, y)| exact(x, y)).find(|r| clear(r, false)))
            .or_else(|| rows.clone().map(|(x, y)| exact(x, y)).find(|r| clear(r, false)))
            .or_else(|| rows.map(|(x, y)| clamp(x, y)).find(|r| clear(r, false)))
            .unwrap_or_else(|| clamp(near[0].0, near[0].1));
        taken.push(rect);
        out.push(rect);
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spoke {
    South,
    East,
    West,
    North,
}

/// Places the range-ring labels `(radius_px, text)` along the clearest cardinal spoke from `pad` (`South` first, matching the
/// design kit, then `East`, `West`, `North` when a track or dispersion cloud runs south).
pub(super) fn place_ring_labels(
    size: Size,
    pad: Point,
    rings: &[(f32, String)],
    obstacles: &[Point],
    reserved: &[Rectangle],
) -> (Spoke, Vec<(Rectangle, String)>) {
    const SPOKES: [Spoke; 4] = [Spoke::South, Spoke::East, Spoke::West, Spoke::North];
    let h = 12.0;
    let candidate = |spoke: Spoke| -> Vec<(Rectangle, String)> {
        rings
            .iter()
            .filter_map(|(r, label)| {
                let w = text_w(label, 10.0) + 4.0;
                let origin = match spoke {
                    Spoke::South => Point::new(pad.x + 3.0, pad.y + r + 2.0),
                    Spoke::East => Point::new(pad.x + r + 3.0, pad.y + 3.0),
                    Spoke::West => Point::new(pad.x - r - 3.0 - w, pad.y + 3.0),
                    Spoke::North => Point::new(pad.x + 3.0, pad.y - r - 2.0 - h),
                };
                let rect = Rectangle::new(origin, Size::new(w, h));
                let inside = rect.x >= 2.0 && rect.y >= 2.0 && rect.x + rect.width <= size.width - 2.0 && rect.y + rect.height <= size.height - 2.0;
                (inside && !reserved.iter().any(|c| c.intersects(&rect))).then(|| (rect, label.clone()))
            })
            .collect()
    };
    SPOKES
        .into_iter()
        .enumerate()
        .map(|(order, spoke)| {
            let placed = candidate(spoke);
            let mut hit_labels = 0usize;
            let mut hit_points = 0usize;
            for (rect, _) in &placed {
                let grown = Rectangle::new(Point::new(rect.x - 4.0, rect.y - 4.0), Size::new(rect.width + 8.0, rect.height + 8.0));
                let hits = obstacles.iter().filter(|p| grown.contains(**p)).count();
                if hits > 0 {
                    hit_labels += 1;
                    hit_points += hits;
                }
            }
            ((placed.is_empty(), hit_labels, hit_points, order), (spoke, placed))
        })
        .min_by_key(|(score, _)| *score)
        .map_or((Spoke::South, Vec::new()), |(_, best)| best)
}

/// Wind readout (top left), north arrow (top right), field-radius key (bottom left) and scale bar (bottom right); `cased`
/// (over imagery) puts every corner on a backing and sets its text in a stronger ink.
#[allow(clippy::too_many_arguments)]
pub(super) fn corner_marks(
    f: &mut Frame,
    t: &Tokens,
    size: Size,
    wind: Option<Wind>,
    field: Option<&str>,
    px_per_m: f32,
    dist: &Unit,
    speed: &Unit,
    cased: bool,
    marks: Marks,
) {
    // Only the text corners get a backing, so a ring or the field circle never strikes through them; over imagery all do.
    let faint = if cased { t.ink_muted } else { t.ink_faint };
    let corners = corner_rects(size, wind.filter(|_| marks.wind_note), field, speed.symbol);
    for r in corners.into_iter().skip(if cased { 0 } else { 2 }) {
        f.fill_rectangle(r.position(), r.size(), Color { a: 0.85, ..t.bg_200 });
    }
    if let Some(label) = field {
        let y = size.height - 12.0;
        f.stroke(
            &Path::line(Point::new(10.0, y), Point::new(30.0, y)),
            Stroke { line_dash: LineDash { segments: &[6.0, 4.0], offset: 0 }, ..Stroke::default().with_color(t.warn).with_width(1.0) },
        );
        put(f, label, Point::new(36.0, y), t.warn, 10.0, Alignment::Left, alignment::Vertical::Center);
    }
    if let Some(w) = wind {
        if marks.wind_note {
            put(f, "WIND", Point::new(10.0, 8.0), faint, 10.0, Alignment::Left, alignment::Vertical::Top);
            put(
                f,
                &format!("{:.1} {} · {:03.0}°", speed.from_si(w.speed), speed.symbol, w.from_deg.rem_euclid(360.0)),
                Point::new(10.0, 21.0),
                t.ink,
                TEXT_LABEL,
                Alignment::Left,
                alignment::Vertical::Top,
            );
        }
        // An arrow pointing the way the wind blows.
        let (e, n) = w.toward();
        let (dx, dy) = (e as f32, -(n as f32));
        let mid = if marks.wind_note { Point::new(28.0, 50.0) } else { Point::new(28.0, 28.0) };
        let (tail, head) = (Point::new(mid.x - dx * 14.0, mid.y - dy * 14.0), Point::new(mid.x + dx * 14.0, mid.y + dy * 14.0));
        let stroke = || Stroke::default().with_color(t.ink_muted).with_width(1.5);
        f.stroke(&Path::line(tail, head), stroke());
        for side in [-1.0f32, 1.0] {
            let (c, s) = (0.866f32, 0.5f32 * side);
            let (bx, by) = (-dx * c + dy * s, -dx * s - dy * c);
            f.stroke(&Path::line(head, Point::new(head.x + bx * 6.0, head.y + by * 6.0)), stroke());
        }
    }
    // North arrow.
    let n = Point::new(size.width - 18.0, 26.0);
    f.stroke(&Path::line(Point::new(n.x, n.y + 10.0), Point::new(n.x, n.y - 10.0)), Stroke::default().with_color(t.ink_muted).with_width(1.5));
    f.fill(
        &Path::new(|b| {
            b.move_to(Point::new(n.x, n.y - 12.0));
            b.line_to(Point::new(n.x - 4.0, n.y - 4.0));
            b.line_to(Point::new(n.x + 4.0, n.y - 4.0));
            b.close();
        }),
        t.ink_muted,
    );
    put(f, "N", Point::new(n.x, n.y + 13.0), faint, 10.0, Alignment::Center, alignment::Vertical::Top);

    // Scale bar: the longest 1-2-5 length that fits in 50–120 px.
    let px_per_unit = px_per_m * dist.to_si as f32;
    let spacing = ring_spacing(px_per_unit, 50.0);
    let px = spacing as f32 * px_per_unit;
    if marks.scale_bar && px <= 120.0 * 1.25 {
        let (x1, y) = (size.width - 12.0, size.height - 14.0);
        let x0 = x1 - px;
        let s = || Stroke::default().with_color(t.ink_muted).with_width(1.0);
        f.stroke(&Path::line(Point::new(x0, y), Point::new(x1, y)), s());
        for x in [x0, x1] {
            f.stroke(&Path::line(Point::new(x, y - 3.0), Point::new(x, y + 3.0)), s());
        }
        put(f, &format!("{} {}", fmt_m(spacing), dist.symbol), Point::new(x1, y - 6.0), faint, 10.0, Alignment::Right, alignment::Vertical::Bottom);
    }
}
