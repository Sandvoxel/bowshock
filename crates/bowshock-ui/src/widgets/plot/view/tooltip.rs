use super::*;

/// ` m/s`: the unit written after a value in a hover tag. A panel's `unit` is used when it is a single word; a
/// description (`mm from tip`, `stacked by source`) needs an explicit [`Panel::value_unit`].
pub(super) fn unit_suffix(panel: &Panel) -> String {
    let unit = match &panel.value_unit {
        Some(u) => u.as_str(),
        None if panel.unit.contains(' ') => "",
        None => panel.unit.as_str(),
    };
    if unit.is_empty() {
        String::new()
    } else {
        format!(" {unit}")
    }
}

/// Where a value tag goes: above-right by default, on the other side or below to keep the header clear.
pub(super) fn tag_position(plot: Rectangle, avoid: Option<Rectangle>, at: Point, w: f32) -> Option<Point> {
    if w > plot.width || TAG_H > plot.height {
        return None;
    }
    let right = plot.x + plot.width;
    let bottom = plot.y + plot.height;
    let near = at.x + 10.0;
    let far = at.x - 10.0 - w;
    let (x_first, x_second) = if near + w > right { (far, near) } else { (near, far) };
    let above = at.y - TAG_H - 8.0;
    let below = at.y + 8.0;
    let (y_first, y_second) = if above < plot.y { (below, above) } else { (above, below) };
    let place = |x: f32, y: f32| Point::new(x.round().clamp(plot.x, right - w), y.round().clamp(plot.y, bottom - TAG_H));
    let candidates =
        [(x_first, y_first), (x_first, y_second), (x_second, y_first), (x_second, y_second)].into_iter().filter(|&(x, _)| x >= plot.x && x + w <= right);
    let under = avoid.map_or(y_first, |r| r.y + r.height + 2.0);
    candidates
        .chain([(x_first, under), (x_second, under)])
        .map(|(x, y)| place(x, y))
        .find(|&origin| !avoid.is_some_and(|r| r.intersects(&Rectangle::new(origin, Size::new(w, TAG_H)))))
}

pub(super) fn draw_tag(f: &mut Frame, t: &Tokens, plot: Rectangle, avoid: Option<Rectangle>, at: Point, text: &str) {
    let text = ellipsize_mono(text, plot.width - 2.0 * TAG_PAD, FONT_TICK);
    if text.is_empty() {
        return;
    }
    let w = mono_width(text.chars().count(), FONT_TICK) + 2.0 * TAG_PAD;
    let Some(origin) = tag_position(plot, avoid, at, w) else { return };
    f.fill_rectangle(origin, Size::new(w, TAG_H), t.bg_200);
    f.stroke_rectangle(Point::new(origin.x + 0.5, origin.y + 0.5), Size::new(w - 1.0, TAG_H - 1.0), Stroke::default().with_color(t.line_200).with_width(1.0));
    put(f, &text, Point::new(origin.x + TAG_PAD, origin.y + TAG_H / 2.0), t.ink, FONT_TICK, Alignment::Left, alignment::Vertical::Center, MONO);
}

/// Locate a multi-series readout beside the crosshair, below the header and within this plot.
pub(super) fn readout_position(plot: Rectangle, avoid: Option<Rectangle>, cx: f32, size: Size) -> Option<Point> {
    let right = plot.x + plot.width;
    let y = avoid.map_or(plot.y + 6.0, |r| (r.y + r.height + 2.0).max(plot.y + 6.0)).ceil();
    if size.width > plot.width || y + size.height + 4.0 > plot.y + plot.height {
        return None;
    }
    let x = if cx + 12.0 + size.width > right { cx - 12.0 - size.width } else { cx + 12.0 };
    Some(Point::new(x.round().clamp(plot.x, right - size.width), y))
}

/// The compare tooltip: the x on top, then one row per line (stroke sample, name, formatted value) in legend order.
pub(super) fn draw_tooltip(
    f: &mut Frame,
    t: &Tokens,
    plot: Rectangle,
    cx: f32,
    xs: &str,
    avoid: Option<Rectangle>,
    rows: &[(&Series, String)],
    nearest: Option<usize>,
) {
    let name_w = rows.iter().map(|(s, _)| s.name.chars().count()).max().unwrap_or(0);
    let value_w = rows.iter().map(|(_, v)| v.chars().count()).max().unwrap_or(0);
    let row_h = 16.0;
    let padding = 2.0 * TAG_PAD + 14.0;
    let min_w = padding + mono_width(3 + value_w, FONT_TICK);
    if min_w > plot.width {
        return;
    }
    let w = (padding + mono_width(name_w + 2 + value_w, FONT_TICK).max(mono_width(xs.chars().count(), FONT_SMALL))).min(plot.width);
    let h = 2.0 * 5.0 + row_h * (rows.len() as f32 + 1.0);
    let Some(origin) = readout_position(plot, avoid, cx, Size::new(w, h)) else { return };
    f.fill_rectangle(origin, Size::new(w, h), t.bg_200);
    f.stroke_rectangle(Point::new(origin.x + 0.5, origin.y + 0.5), Size::new(w - 1.0, h - 1.0), Stroke::default().with_color(t.line_200).with_width(1.0));
    let left = Alignment::Left;
    let mid = alignment::Vertical::Center;
    let xs = ellipsize_mono(xs, w - 2.0 * TAG_PAD, FONT_SMALL);
    put(f, &xs, Point::new(origin.x + TAG_PAD, origin.y + 5.0 + row_h / 2.0), t.ink_faint, FONT_SMALL, left, mid, MONO);
    for (k, (s, value)) in rows.iter().enumerate() {
        let y = origin.y + 5.0 + row_h * (k as f32 + 1.5);
        let hot = nearest == Some(k);
        if hot {
            f.fill_rectangle(Point::new(origin.x + 1.0, y - row_h / 2.0), Size::new(w - 2.0, row_h), t.bg_300);
        }
        let (sw, ink) = match nearest {
            Some(_) if hot => (3.0, t.ink),
            Some(_) => (2.0, t.ink_muted),
            None => (2.0, t.ink),
        };
        line(f, Point::new(origin.x + TAG_PAD, y), Point::new(origin.x + TAG_PAD + 10.0, y), s.color.resolve(t), sw, s.style);
        let name = ellipsize_mono(&s.name, w - padding - mono_width(2 + value_w, FONT_TICK), FONT_TICK);
        put(f, &name, Point::new(origin.x + TAG_PAD + 14.0, y), ink, FONT_TICK, left, mid, MONO);
        put(f, value, Point::new(origin.x + w - TAG_PAD, y), ink, FONT_TICK, Alignment::Right, mid, MONO);
    }
}

/// Hover value precision for a plot whose y spans `[ylo, yhi]`.
pub(super) fn hover_decimals(ylo: f64, yhi: f64) -> usize {
    let span = yhi - ylo;
    let floor = if span < 1.0 {
        3
    } else if span < 10.0 {
        2
    } else {
        0
    };
    (decimals_for(nice_step(span, 4)) + 1).max(floor)
}

/// Where one tag sits in a row `x0..x1`: the line's x, the tag's width and whether the event is a key one (apogee), whose
/// tag is never folded into a count chip.
pub(super) type TagWant = (f32, f32, bool);

/// One tag over the first panel: a single event's short name, or a count chip for several that would not fit side by side.
/// `members` index the `wants` given to [`layout_event_tags`]; `x` is the left edge and `row` the stagger row (0 is the top).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct EventTag {
    pub(super) members: Vec<usize>,
    pub(super) x: f32,
    pub(super) w: f32,
    pub(super) row: usize,
    /// Sits left of its line.
    pub(super) flipped: bool,
    pub(super) key: bool,
}

/// Lays out the tags of `wants` (`(line x, tag width, key)`, ascending) in `rows` staggered rows over `x0..x1`: key events first,
/// each in the top row, else the next, else flipped left. A tag that fits nowhere folds into the nearest non-key tag as a count chip.
pub(super) fn layout_event_tags(wants: &[TagWant], x0: f32, x1: f32, rows: usize) -> Vec<EventTag> {
    let mut tags: Vec<EventTag> = Vec::new();
    // A line on the last pixel column sits half a pixel past the row's end (lines are drawn on pixel centres): still inside.
    let free = |tags: &[EventTag], x: f32, w: f32, row: usize| {
        x >= x0 - 1.0 && x + w <= x1 + 1.0 && tags.iter().filter(|t| t.row == row).all(|t| x >= t.x + t.w + TAG_GAP || x + w + TAG_GAP <= t.x)
    };
    let mut order: Vec<usize> = (0..wants.len()).collect();
    order.sort_by_key(|&i| !wants[i].2);
    for i in order {
        let (px, w, key) = wants[i];
        let spot = [false, true].into_iter().flat_map(|flipped| (0..rows).map(move |row| (flipped, row))).find_map(|(flipped, row)| {
            let x = if flipped { px - w } else { px };
            free(&tags, x, w, row).then_some((x, row, flipped))
        });
        if let Some((x, row, flipped)) = spot {
            tags.push(EventTag { members: vec![i], x, w, row, flipped, key });
            continue;
        }
        let centre = |t: &EventTag| (t.x + t.w / 2.0 - px).abs();
        let nearest = |only_plain: bool| {
            tags.iter().enumerate().filter(|(_, t)| !(only_plain && t.key)).min_by(|a, b| centre(a.1).total_cmp(&centre(b.1))).map(|(k, _)| k)
        };
        match nearest(true).or_else(|| nearest(false)) {
            Some(k) => {
                let t = &mut tags[k];
                if t.members.len() == 1 {
                    // The chip keeps the side of its line the single tag was on.
                    t.x = if t.flipped { t.x + t.w - COUNT_CHIP_W } else { t.x };
                    t.w = COUNT_CHIP_W;
                }
                t.members.push(i);
                t.members.sort_unstable();
            }
            None => tags.push(EventTag { members: vec![i], x: px.clamp(x0, (x1 - w).max(x0)), w, row: 0, flipped: false, key }),
        }
    }
    tags.sort_by(|a, b| a.x.total_cmp(&b.x));
    tags
}

/// The index in `pxs` of the line nearest to `x` within `reach` px.
pub(super) fn nearest_line(pxs: &[f32], x: f32, reach: f32) -> Option<usize> {
    pxs.iter().enumerate().map(|(i, p)| (i, (p - x).abs())).filter(|&(_, d)| d <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
}

/// An event's short name for its tag: at most [`TAG_CHARS`] characters.
pub(super) fn tag_text(label: &str) -> String {
    if label.chars().count() <= TAG_CHARS {
        return label.to_string();
    }
    let mut s: String = label.chars().take(TAG_CHARS - 1).collect();
    s.push('…');
    s
}

/// `Apogee · 9.90 s · 629 m`: an event's tooltip row.
pub(super) fn event_tip(group: &PlotGroup, i: usize) -> String {
    let e = &group.events[i];
    let mut s = format!("{} · {}", e.label, group.x.format(e.x));
    if let Some(detail) = &e.detail {
        s.push_str(" · ");
        s.push_str(detail);
    }
    s
}

/// The tooltip of the events under the pointer: one row per event (swatch, name, x, other quantities), then the group's note
/// and `hint`. It follows the pointer, kept inside `size`.
pub(super) fn draw_event_tooltip(f: &mut Frame, t: &Tokens, group: &PlotGroup, size: Size, at: Point, lit: &[usize], hint: Option<&str>) {
    let rows: Vec<String> = lit.iter().map(|&i| event_tip(group, i)).collect();
    let notes: Vec<&str> = group.events_note.as_deref().into_iter().chain(hint).collect();
    let chars = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
    let notes_w = notes.iter().map(|n| mono_width(n.chars().count(), FONT_SMALL)).fold(0.0, f32::max);
    let w = 2.0 * TAG_PAD + 14.0 + mono_width(chars, FONT_TICK).max(notes_w);
    let h = 10.0 + 16.0 * (rows.len() + notes.len()) as f32;
    let x = if at.x + 12.0 + w > size.width - 2.0 { at.x - 12.0 - w } else { at.x + 12.0 }.max(2.0);
    let y = if at.y + 18.0 + h > size.height - 2.0 { at.y - 12.0 - h } else { at.y + 18.0 }.max(2.0);
    let origin = Point::new(x.round(), y.round());
    f.fill_rectangle(origin, Size::new(w, h), t.bg_200);
    f.stroke_rectangle(Point::new(origin.x + 0.5, origin.y + 0.5), Size::new(w - 1.0, h - 1.0), Stroke::default().with_color(t.line_200).with_width(1.0));
    let mid = alignment::Vertical::Center;
    for (k, (&i, row)) in lit.iter().zip(&rows).enumerate() {
        let e = &group.events[i];
        let cy = origin.y + 5.0 + 16.0 * (k as f32 + 0.5);
        line(f, Point::new(origin.x + TAG_PAD, cy), Point::new(origin.x + TAG_PAD + 10.0, cy), e.role.color().resolve(t), 2.0, e.role.style());
        put(f, row, Point::new(origin.x + TAG_PAD + 14.0, cy), t.ink, FONT_TICK, Alignment::Left, mid, MONO);
    }
    for (k, note) in notes.iter().enumerate() {
        let cy = origin.y + 5.0 + 16.0 * ((rows.len() + k) as f32 + 0.5);
        put(f, note, Point::new(origin.x + TAG_PAD, cy), t.ink_faint, FONT_SMALL, Alignment::Left, mid, MONO);
    }
}

/// The x range that shows the events at `xs` spread out: their span with a fifth of it as margin each side, and at least a
/// fiftieth of `window` wide (events at one instant), centred on them.
pub(super) fn cluster_window(xs: impl Iterator<Item = f64>, window: (f64, f64)) -> (f64, f64) {
    let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)));
    let span = (hi - lo).max((window.1 - window.0) / 50.0);
    let (mid, half) = ((lo + hi) / 2.0, span * 0.7);
    (mid - half, mid + half)
}
