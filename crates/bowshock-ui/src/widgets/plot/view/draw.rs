use super::*;

/// A coordinate on a pixel centre, so 1 px lines are crisp at scale 1.
pub(super) fn crisp(v: f32) -> f32 {
    v.floor() + 0.5
}

pub(super) fn put(frame: &mut Frame, content: &str, at: Point, color: Color, size: f32, ax: Alignment, ay: alignment::Vertical, font: Font) {
    frame.fill_text(Text { content: content.to_string(), position: at, color, size: Pixels(size), font, align_x: ax, align_y: ay, ..Text::default() });
}

pub(super) fn stroke<'a>(color: Color, width: f32, style: LineStyle) -> Stroke<'a> {
    let s = Stroke::default().with_color(color).with_width(width).with_line_join(LineJoin::Round);
    match style {
        LineStyle::Solid => s,
        LineStyle::Dashed => Stroke { line_dash: LineDash { segments: &[6.0, 4.0], offset: 0 }, ..s },
        LineStyle::Dotted => Stroke { line_dash: LineDash { segments: &[1.5, 3.0], offset: 0 }, ..s },
        LineStyle::DashDot => Stroke { line_dash: LineDash { segments: &[6.0, 3.0, 1.5, 3.0], offset: 0 }, ..s },
    }
}

pub(super) fn line(frame: &mut Frame, a: Point, b: Point, color: Color, width: f32, style: LineStyle) {
    frame.stroke(&Path::line(a, b), stroke(color, width, style));
}

/// An event label to place on the strip: the x of its tick, its text width, and whether it is the accented (apogee) event.
#[derive(Clone, Copy)]
pub(super) struct LabelWant {
    pub(super) px: f32,
    pub(super) width: f32,
    pub(super) accent: bool,
}

/// Places each label in row 0 (above the bar) or 1 (below), right of its tick or else left: the accented one first, then the
/// rest in order. `None` for a label with no free spot; returns `(start x, row)` within `[x0, x1]`, at least 6 px from row neighbours.
pub(super) fn place_event_labels(wants: &[LabelWant], x0: f32, x1: f32) -> Vec<Option<(f32, usize)>> {
    let mut taken: [Vec<(f32, f32)>; 2] = [Vec::new(), Vec::new()];
    let mut out = vec![None; wants.len()];
    let free = |row: &Vec<(f32, f32)>, a: f32, b: f32| a >= x0 && b <= x1 && row.iter().all(|(s, e)| a >= e + 6.0 || b + 6.0 <= *s);
    let order = (0..wants.len()).filter(|i| wants[*i].accent).chain((0..wants.len()).filter(|i| !wants[*i].accent));
    for (n, i) in order.enumerate() {
        let w = wants[i];
        let rows = if w.accent { [0, 1] } else { [n % 2, (n + 1) % 2] };
        let sides = [(w.px + 3.0).min(x1 - w.width), (w.px - 3.0 - w.width).max(x0)];
        let spot = rows.into_iter().flat_map(|r| sides.into_iter().map(move |s| (r, s))).find(|(r, s)| free(&taken[*r], *s, *s + w.width));
        if let Some((r, s)) = spot {
            taken[r].push((s, s + w.width));
            out[i] = Some((s, r));
        }
    }
    out
}

/// Vertical room of a margin label (a tick-sized line plus air).
pub(super) const MARGIN_LABEL_GAP: f32 = 14.0;
/// Vertical room of an inside label (a small-text line).
pub(super) const INSIDE_LABEL_GAP: f32 = 13.0;
/// Average advance of the proportional label font, in ems (a generous mean, so a fitted label never overruns).
pub(super) const SANS_EM: f32 = 0.56;

/// Moves label positions `ys` (px, y down) the least that leaves `gap` between neighbours and keeps them in `lo..=hi`.
/// Returns, per sorted place, the entry index of the label that now sits there.
pub(crate) fn spread(ys: &mut [f32], gap: f32, lo: f32, hi: f32) -> Vec<usize> {
    let mut order: Vec<usize> = (0..ys.len()).collect();
    order.sort_by(|&a, &b| ys[a].total_cmp(&ys[b]));
    let sorted: Vec<f32> = order.iter().map(|&k| ys[k]).collect();
    ys.copy_from_slice(&sorted);
    for k in 0..ys.len() {
        ys[k] = ys[k].max(lo);
        if k > 0 && ys[k] < ys[k - 1] + gap {
            ys[k] = ys[k - 1] + gap;
        }
    }
    // Past the bottom: push the run back up so the last one sits on `hi`.
    for k in (0..ys.len()).rev() {
        let limit = if k + 1 < ys.len() { ys[k + 1] - gap } else { hi };
        if ys[k] > limit {
            ys[k] = limit;
        }
    }
    order
}

/// `text` cut with an ellipsis so that it fits `room` px in a proportional font of `size`.
pub(crate) fn ellipsize(text: &str, room: f32, size: f32) -> String {
    let fit = (room / (size * SANS_EM)).floor().max(1.0) as usize;
    if text.chars().count() <= fit {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(fit.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

pub(super) fn mono_width(chars: usize, size: f32) -> f32 {
    chars as f32 * size * GLYPH_EM
}

/// Thins `points` to at most four samples (first, min, max, last) per pixel column so long series stay cheap and keep
/// their peaks. Series already sparser than that pass through.
pub(super) fn decimate(points: Vec<(f64, f64)>, w0: f64, w1: f64, columns: usize) -> Vec<(f64, f64)> {
    if points.len() <= columns.max(1) * 4 {
        return points;
    }
    let scale = columns as f64 / (w1 - w0);
    let col = |x: f64| ((x - w0) * scale).floor().clamp(0.0, columns as f64 - 1.0) as usize;
    let mut out = Vec::with_capacity(columns * 4);
    let mut i = 0;
    while i < points.len() {
        let c = col(points[i].0);
        let mut j = i;
        while j < points.len() && col(points[j].0) == c {
            j += 1;
        }
        let run = &points[i..j];
        let min = run.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or(run[0]);
        let max = run.iter().copied().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or(run[0]);
        let mut pick = [run[0], min, max, run[run.len() - 1]];
        pick.sort_by(|a, b| a.0.total_cmp(&b.0));
        for p in pick {
            if out.last() != Some(&p) {
                out.push(p);
            }
        }
        i = j;
    }
    out
}

impl PlotView<'_> {
    pub(super) fn draw_strip(&self, f: &mut Frame, t: &Tokens, layout: &Layout, rect: Rectangle, kind: StripKind, lit: &[usize]) {
        let (ink_faint, left) = (t.ink_faint, Alignment::Left);
        let zoomed = self.state.is_zoomed();
        match kind {
            StripKind::Timeline => {
                put(f, "EVENTS", Point::new(6.0, 19.0), ink_faint, FONT_SMALL, left, alignment::Vertical::Center, MONO);
                let bar = (rect.y + 17.0, 4.0);
                f.fill_rectangle(Point::new(rect.x, bar.0), Size::new(rect.width, bar.1), t.line_200);
                for ph in &self.group.phases {
                    let (a, b) = (layout.strip_px(ph.from).max(rect.x), layout.strip_px(ph.to).min(rect.x + rect.width));
                    if b > a {
                        f.fill_rectangle(Point::new(a, bar.0), Size::new(b - a, bar.1), ph.color.resolve(t));
                    }
                }
                // Event ticks in each event's colour; labels sit above and below the bar, the key event (apogee) always shown and
                // the others shifted to the other row or the other side of their tick to avoid it.
                for l in self.strip_labels(layout, rect) {
                    let color = self.group.events[l.event].role.color().resolve(t);
                    let is_lit = lit.contains(&l.event);
                    line(f, Point::new(l.px, rect.y + 13.0), Point::new(l.px, rect.y + 27.0), color, if is_lit { 2.0 } else { 1.0 }, LineStyle::Solid);
                    let Some((start, row)) = l.at else { continue };
                    let (y, ay) = if row == 0 { (rect.y + 11.0, alignment::Vertical::Bottom) } else { (rect.y + 29.0, alignment::Vertical::Top) };
                    if is_lit {
                        f.fill_rectangle(Point::new(start - 3.0, if row == 0 { rect.y } else { rect.y + 28.0 }), Size::new(l.width + 6.0, 12.0), t.bg_400);
                    }
                    put(f, &l.text, Point::new(start, y), color, FONT_SMALL, left, ay, MONO);
                }
            }
            StripKind::Mini => {
                put(f, "ALL", Point::new(6.0, rect.y + rect.height / 2.0), ink_faint, FONT_SMALL, left, alignment::Vertical::Center, MONO);
                f.fill_rectangle(rect.position(), rect.size(), t.bg_100);
                if let Some(s) = self.group.panels.iter().flat_map(|p| &p.series).find(|s| s.fill.is_none() && s.points.len() > 1) {
                    let (lo, hi) = s.points.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
                    let span = (hi - lo).max(1e-12);
                    let pts = decimate(s.points.clone(), layout.full.0, layout.full.1, rect.width as usize);
                    let path = Path::new(|b| {
                        for (i, p) in pts.iter().enumerate() {
                            let at = Point::new(layout.strip_px(p.0), rect.y + rect.height - 3.0 - ((p.1 - lo) / span) as f32 * (rect.height - 6.0));
                            if i == 0 {
                                b.move_to(at);
                            } else {
                                b.line_to(at);
                            }
                        }
                    });
                    f.stroke(&path, Stroke::default().with_color(t.ink_faint).with_width(1.0));
                }
            }
        }
        if zoomed {
            // The window framed in accent, the rest dimmed.
            let (a, b) = (layout.strip_px(layout.window.0).max(rect.x), layout.strip_px(layout.window.1).min(rect.x + rect.width));
            let dim = Color { a: 0.55, ..t.bg_100 };
            if a > rect.x {
                f.fill_rectangle(rect.position(), Size::new(a - rect.x, rect.height), dim);
            }
            if b < rect.x + rect.width {
                f.fill_rectangle(Point::new(b, rect.y), Size::new(rect.x + rect.width - b, rect.height), dim);
            }
            let w = (b - a).max(3.0);
            f.stroke_rectangle(Point::new(a, rect.y + 0.75), Size::new(w, rect.height - 1.5), Stroke::default().with_color(t.accent).with_width(1.5));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_panel(
        &self,
        f: &mut Frame,
        t: &Tokens,
        layout: &Layout,
        panel: &Panel,
        plot: Rectangle,
        (ylo, yhi): (f64, f64),
        rrange: Option<(f64, f64)>,
        lit: &[usize],
        names: bool,
    ) {
        let (w0, w1) = layout.window;
        let bottom = plot.y + plot.height;
        let right = plot.x + plot.width;
        let ymap = |y: f64| bottom - ((y - ylo) / (yhi - ylo)) as f32 * plot.height;
        let pt = |x: f64, y: f64| Point::new(layout.px(x), ymap(y));
        let center = Alignment::Center;

        // Grid and tick labels.
        match self.group.y_ticks {
            YTicks::Nice => {
                let y_target = ((plot.height / 30.0) as usize).clamp(2, 8);
                let ydec = decimals_for(nice_step(yhi - ylo, y_target));
                for v in nice_ticks(ylo, yhi, y_target) {
                    let y = crisp(ymap(v));
                    line(f, Point::new(plot.x, y), Point::new(right, y), t.line_100, 1.0, LineStyle::Solid);
                    put(f, &fmt_fixed(v, ydec), Point::new(plot.x - 6.0, y), t.ink_faint, FONT_TICK, Alignment::Right, alignment::Vertical::Center, MONO);
                }
            }
            YTicks::Even(n) => {
                let (ticks, ydec) = even_ticks(ylo, yhi, n);
                for v in ticks {
                    let y = crisp(ymap(v));
                    line(f, Point::new(plot.x, y), Point::new(right, y), t.line_100, 1.0, LineStyle::Solid);
                    // Left-aligned in the gutter, nudged inside the panel at the very top and bottom.
                    let at = y.clamp(plot.y + 6.0, bottom - 6.0);
                    put(f, &fmt_fixed(v, ydec), Point::new(6.0, at), t.ink_faint, FONT_TICK, Alignment::Left, alignment::Vertical::Center, MONO);
                }
            }
        }
        let x_target = ((plot.width / 80.0) as usize).clamp(2, 12);
        let xdec = decimals_for(nice_step(w1 - w0, x_target));
        let shared_last = !self.opts.shared_x || self.group.panels.last().is_some_and(|p| std::ptr::eq(p, panel));
        for v in nice_ticks(w0, w1, x_target) {
            let x = crisp(layout.px(v));
            line(f, Point::new(x, bottom), Point::new(x, bottom + 3.0), t.line_200, 1.0, LineStyle::Solid);
            if shared_last {
                put(f, &fmt_fixed(v, xdec), Point::new(x, bottom + 4.0), t.ink_faint, FONT_TICK, center, alignment::Vertical::Top, MONO);
            }
        }
        if ylo < 0.0 && yhi > 0.0 {
            let y = crisp(ymap(0.0));
            line(f, Point::new(plot.x, y), Point::new(right, y), t.line_200, 1.0, LineStyle::Solid);
        }

        // Shaded x ranges: `before` runs from the axis start to its value, `beyond` from its value to the end. Labels sit at the
        // bottom-left of the band, `beyond`'s in the first panel and `before`'s in the last so they never meet.
        let is_first = self.group.panels.first().is_some_and(|p| std::ptr::eq(p, panel));
        let is_last = self.group.panels.last().is_some_and(|p| std::ptr::eq(p, panel));
        let mut bands: Vec<(f32, f32, f32, &String, bool)> = Vec::new();
        if let Some((to, label)) = &self.group.before {
            if *to > w0 {
                let xb = layout.px(to.min(w1)).min(right);
                bands.push((plot.x, xb, xb, label, is_last));
            }
        }
        if let Some((from, label)) = &self.group.beyond {
            if *from < w1 {
                let xa = layout.px(from.max(w0)).max(plot.x);
                bands.push((xa, right, xa, label, is_first));
            }
        }
        for &(x0, x1, _, label, labelled) in &bands {
            let band = if t.bg_200.r > 0.5 { 0.07 } else { 0.16 };
            f.fill_rectangle(Point::new(x0, plot.y), Size::new((x1 - x0).max(0.0), plot.height), Color { a: band, ..t.ink_muted });
            if labelled {
                put(f, &label.to_uppercase(), Point::new(x0 + 6.0, bottom - 3.0), t.ink_muted, FONT_SMALL, Alignment::Left, alignment::Vertical::Bottom, MONO);
            }
        }

        // Stacked area fills, bottom layer first, each edged so neighbours stay separate.
        if panel.is_stacked() {
            let xs = panel.stack_xs(w0, w1);
            for (i, run) in panel.stack_layers(&xs) {
                let s = &panel.series[i];
                // On the light surface the fills are pastel (about 90 % over white), as the kit draws them.
                let pastel = if t.bg_200.r > 0.5 { 0.9 } else { 1.0 };
                let alpha = s.fill.map_or(1.0, |fill| fill.alpha) * pastel;
                if run.len() < 2 {
                    continue;
                }
                let shape = Path::new(|b| {
                    b.move_to(pt(run[0].0, run[0].2));
                    for &(x, _, hi) in &run[1..] {
                        b.line_to(pt(x, hi));
                    }
                    for &(x, lo, _) in run.iter().rev() {
                        b.line_to(pt(x, lo));
                    }
                    b.close();
                });
                f.fill(&shape, Color { a: alpha, ..s.color.resolve(t) });
                let edge = Path::new(|b| {
                    for (k, &(x, _, hi)) in run.iter().enumerate() {
                        if k == 0 {
                            b.move_to(pt(x, hi));
                        } else {
                            b.line_to(pt(x, hi));
                        }
                    }
                });
                f.stroke(&edge, Stroke::default().with_color(t.bg_200).with_width(1.0));
            }
        }

        // The bands over stacked fills (which would hide a band drawn under them): the fills fade there.
        if panel.is_stacked() {
            for &(x0, x1, edge, _, _) in &bands {
                f.fill_rectangle(Point::new(x0, plot.y), Size::new((x1 - x0).max(0.0), plot.height), Color { a: 0.28, ..t.bg_200 });
                line(f, Point::new(crisp(edge), plot.y), Point::new(crisp(edge), bottom), t.ink_faint, 1.0, LineStyle::Dotted);
            }
        }

        // Event lines in each event's colour and stroke (the hot ones solid and heavier); the first panel's reach up to the tags.
        let top = if layout.tags_h > 0.0 && self.group.panels.first().is_some_and(|p| std::ptr::eq(p, panel)) { plot.y - layout.tags_h - 1.0 } else { plot.y };
        for (i, e) in self.group.events.iter().enumerate().filter(|(_, e)| e.x >= w0 && e.x <= w1) {
            let x = crisp(layout.px(e.x));
            let color = e.role.color().resolve(t);
            if lit.contains(&i) {
                line(f, Point::new(x, top), Point::new(x, bottom), color, 2.0, LineStyle::Solid);
            } else {
                line(f, Point::new(x, top), Point::new(x, bottom), Color { a: 0.9, ..color }, 1.0, e.role.style());
            }
        }

        // Reference lines (labels are spread alongside right-aligned inside labels below).
        let mut hline_labels: Vec<(f32, String, Color)> = Vec::new();
        for l in &panel.hlines {
            let color = l.color.resolve(t);
            let y = crisp(ymap(l.y));
            line(f, Point::new(plot.x, y), Point::new(right, y), color, 1.0, l.style);
            if names && !l.label.is_empty() {
                hline_labels.push((y - 3.0, l.label.to_uppercase(), color));
            }
        }

        // Lines.
        let columns = plot.width as usize;
        for s in panel.series.iter().filter(|s| s.fill.is_none()) {
            let pts = decimate(window_points(&s.points, w0, w1), w0, w1, columns);
            if pts.len() < 2 {
                continue;
            }
            let path = Path::new(|b| {
                for (k, p) in pts.iter().enumerate() {
                    if k == 0 {
                        b.move_to(pt(p.0, p.1));
                    } else {
                        b.line_to(pt(p.0, p.1));
                    }
                }
            });
            f.stroke(&path, stroke(s.color.resolve(t), 1.5, s.style));
        }

        // The right axis: its lines against its own y, tick labels in the right gutter, its name at the bottom right.
        if let (Some(axis), Some((rlo, rhi))) = (&panel.right, rrange) {
            let rmap = |y: f64| bottom - ((y - rlo) / (rhi - rlo)) as f32 * plot.height;
            for s in &axis.series {
                let pts = decimate(window_points(&s.points, w0, w1), w0, w1, columns);
                if pts.len() < 2 {
                    continue;
                }
                let path = Path::new(|b| {
                    for (k, p) in pts.iter().enumerate() {
                        let at = Point::new(layout.px(p.0), rmap(p.1));
                        if k == 0 {
                            b.move_to(at);
                        } else {
                            b.line_to(at);
                        }
                    }
                });
                f.stroke(&path, stroke(s.color.resolve(t), 1.5, s.style));
            }
            let y_target = ((plot.height / 30.0) as usize).clamp(2, 8);
            let rdec = decimals_for(nice_step(rhi - rlo, y_target));
            for v in nice_ticks(rlo, rhi, y_target) {
                let y = crisp(rmap(v));
                put(
                    f,
                    &fmt_fixed(v, rdec),
                    Point::new(right + RIGHT_GUTTER - 4.0, y),
                    t.ink_faint,
                    FONT_TICK,
                    Alignment::Right,
                    alignment::Vertical::Center,
                    MONO,
                );
            }
            let name = if axis.unit.is_empty() { axis.title.to_uppercase() } else { format!("{} · {}", axis.title.to_uppercase(), axis.unit) };
            put(f, &name, Point::new(right - 6.0, bottom - 4.0), t.ink_faint, FONT_SMALL, Alignment::Right, alignment::Vertical::Bottom, MONO);
        }

        // Title, top left inside the plot, on a clear inset (drawn over the curves) so no line or grid strikes through it. An
        // editable panel draws its title as a button after the lines (`draw_chrome`).
        if panel.editor.is_none() {
            let title = panel_title(panel);
            let inset = Size::new(mono_width(title.chars().count(), FONT_TICK) + 8.0 + 2.0, FONT_TICK + 6.0);
            // From the plot's edge, so no sliver of a line (a dashed reference line at the title's height) shows left of it.
            f.fill_rectangle(Point::new(plot.x, plot.y + 1.0), inset, t.bg_200);
            put(f, &title, Point::new(plot.x + 6.0, plot.y + 3.0), t.ink_faint, FONT_TICK, Alignment::Left, alignment::Vertical::Top, MONO);
        }

        // Direct labels: margin labels (de-overlapped), inside + hline labels (spread together), and end labels.
        let mut margin: Vec<(f32, String, Color)> = Vec::new();
        let mut inside: Vec<(f32, String, Color)> = hline_labels;
        let mut end_candidates: Vec<(f32, f32, String)> = Vec::new();
        let xs = panel.stack_xs(w0, w1);
        let layers = panel.stack_layers(&xs);
        for (i, s) in panel.series.iter().enumerate() {
            let Some(at) = s.label.filter(|_| names) else { continue };
            let x_end = s.points.last().map_or(w1, |p| p.0.min(w1));
            let y_end = if s.fill.is_some() {
                layers.iter().find(|(k, _)| *k == i).and_then(|(_, run)| run.last()).map(|&(_, lo, hi)| (lo + hi) / 2.0)
            } else {
                s.value_at(x_end)
            };
            let Some(y_end) = y_end else { continue };
            let text = s.label_text.clone().unwrap_or_else(|| s.name.clone());
            match at {
                LabelAt::Margin => margin.push((ymap(y_end), text, s.color.resolve(t))),
                LabelAt::End => end_candidates.push((layout.px(x_end), ymap(y_end), text)),
                LabelAt::Inside => {
                    let x_label = (w1 - (w1 - w0) * 40.0 / f64::from(plot.width)).max(w0);
                    let y = s.value_at(x_label.min(x_end)).unwrap_or(y_end);
                    inside.push((ymap(y) - 5.0, text, t.ink_muted));
                }
            }
        }
        // Right-aligned hline and inside labels stack instead of printing over each other, and reserve space from end labels.
        let mut ends: Vec<Rectangle> = Vec::new();
        let mut ys: Vec<f32> = inside.iter().map(|l| l.0).collect();
        let order = spread(&mut ys, INSIDE_LABEL_GAP, plot.y + INSIDE_LABEL_GAP, bottom);
        for (&k, y) in order.iter().zip(&ys) {
            let (_, ref text, color) = inside[k];
            put(f, text, Point::new(right - 6.0, *y), color, FONT_SMALL, Alignment::Right, alignment::Vertical::Bottom, MONO);
            let w = mono_width(text.chars().count(), FONT_SMALL);
            ends.push(Rectangle::new(Point::new(right - 6.0 - w, *y - 12.0), Size::new(w, 12.0)));
        }
        for (px, py, text) in end_candidates {
            let w = mono_width(text.chars().count(), FONT_SMALL);
            let (x, ax) = if px + 6.0 + w <= right { (px + 6.0, Alignment::Left) } else { ((px - 6.0).max(plot.x + w + 2.0), Alignment::Right) };
            let y0 = if py - 12.0 < plot.y + 22.0 { (py + 12.0).min(bottom - 4.0) } else { py - 8.0 };
            let (y, rect) = place_end_label(&ends, x, ax, w, y0, plot.y + 8.0, bottom - 8.0);
            ends.push(rect);
            put(f, &text, Point::new(x, y), t.ink_muted, FONT_SMALL, ax, alignment::Vertical::Center, MONO);
        }
        let mut ys: Vec<f32> = margin.iter().map(|l| l.0).collect();
        let order = spread(&mut ys, MARGIN_LABEL_GAP, plot.y + 4.0, bottom - 4.0);
        let room = self.group.right_margin + PAD_R - 18.0 - 2.0;
        for (&k, y) in order.iter().zip(&ys) {
            let (_, name, color) = &margin[k];
            f.fill_rectangle(Point::new(right + 6.0, y - 4.0), Size::new(8.0, 8.0), *color);
            put(f, &ellipsize(name, room, FONT_TICK), Point::new(right + 18.0, *y), t.ink_muted, FONT_TICK, Alignment::Left, alignment::Vertical::Center, SANS);
        }

        if names {
            self.draw_header_legend(f, t, panel, plot);
        }

        // Key of the line styles, in the title row after the title, on a backing so no line strikes through it.
        if !panel.key.is_empty() {
            let tr = title_rect(panel, plot);
            let y = tr.y + tr.height / 2.0;
            let total: f32 = panel.key.iter().map(|(_, w)| 16.0 + 4.0 + mono_width(w.chars().count(), FONT_SMALL) + 12.0).sum();
            let mut kx = tr.x + tr.width + 14.0;
            if kx + total <= right {
                f.fill_rectangle(Point::new(kx - 4.0, y - 8.0), Size::new(total, 16.0), t.bg_200);
                for (style, word) in &panel.key {
                    line(f, Point::new(kx, y), Point::new(kx + 16.0, y), t.ink_muted, 1.5, *style);
                    put(f, word, Point::new(kx + 20.0, y), t.ink_muted, FONT_SMALL, Alignment::Left, alignment::Vertical::Center, MONO);
                    kx += 16.0 + 4.0 + mono_width(word.chars().count(), FONT_SMALL) + 12.0;
                }
            }
        }
    }

    /// The panel's legend, right-aligned in the title row on a backing: a colour square per series (a stroke for a dashed one)
    /// and its name; what does not fit the room after the title folds into `+N`.
    pub(super) fn draw_header_legend(&self, f: &mut Frame, t: &Tokens, panel: &Panel, plot: Rectangle) {
        if panel.legend.is_empty() {
            return;
        }
        let tr = title_rect(panel, plot);
        let y = tr.y + tr.height / 2.0;
        let right = plot.x + plot.width - 6.0;
        let widths: Vec<f32> = panel.legend.iter().map(|i| legend_head_w(&i.text)).collect();
        let more = mono_width(4, LEGEND_FONT);
        let shown = legend_fit(&widths, (right - (tr.x + tr.width + 12.0)).max(0.0), more);
        let hidden = panel.legend.len() - shown;
        let used: f32 = widths.iter().take(shown).map(|w| w + LEGEND_GAP).sum::<f32>() + if hidden > 0 { more } else { 0.0 };
        let total = (used - if hidden > 0 { 0.0 } else { LEGEND_GAP }).max(0.0);
        let mut x = right - total;
        f.fill_rectangle(Point::new(x - 4.0, y - 8.0), Size::new(total + 8.0, 16.0), t.bg_200);
        let mid = alignment::Vertical::Center;
        for (item, &w) in panel.legend.iter().zip(&widths).take(shown) {
            let color = item.color.resolve(t);
            if item.style == LineStyle::Solid {
                f.fill_rectangle(Point::new(x, y - 4.0), Size::new(8.0, 8.0), color);
            } else {
                line(f, Point::new(x, y), Point::new(x + 8.0, y), color, 2.0, item.style);
            }
            put(f, &item.text, Point::new(x + 12.0, y), t.ink_muted, LEGEND_FONT, Alignment::Left, mid, MONO);
            x += w + LEGEND_GAP;
        }
        if hidden > 0 {
            put(f, &format!("+{hidden}"), Point::new(x, y), t.ink_muted, LEGEND_FONT, Alignment::Left, mid, MONO);
        }
    }

    pub(super) fn draw_band(&self, f: &mut Frame, t: &Tokens, layout: &Layout, (a, b): (f64, f64)) {
        let Some((top, bottom)) = layout.plots_span() else { return };
        let (xa, xb) = (layout.px(a).max(layout.x0), layout.px(b).min(layout.x1));
        if xb <= xa {
            return;
        }
        f.fill_rectangle(Point::new(xa, top), Size::new(xb - xa, bottom - top), t.accent_soft);
        for x in [xa, xb] {
            line(f, Point::new(x, top), Point::new(x, bottom), t.accent, 1.5, LineStyle::Solid);
        }
        // A grab handle on each edge, per panel.
        for plot in &layout.plots {
            let cy = plot.y + plot.height / 2.0;
            for x in [xa, xb] {
                let origin = Point::new(x - 3.0, cy - 8.0);
                f.fill_rectangle(origin, Size::new(6.0, 16.0), t.bg_100);
                f.stroke_rectangle(origin, Size::new(6.0, 16.0), Stroke::default().with_color(t.accent).with_width(1.5));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_hover(
        &self,
        f: &mut Frame,
        t: &Tokens,
        layout: &Layout,
        ranges: &[(f64, f64)],
        rights: &[Option<(f64, f64)>],
        hx: f64,
        hot: Option<Point>,
    ) {
        let cx = crisp(layout.px(hx));
        for (((panel, plot), &(ylo, yhi)), &rrange) in self.group.panels.iter().zip(&layout.plots).zip(ranges).zip(rights) {
            let bottom = plot.y + plot.height;
            let ymap = |y: f64| bottom - ((y - ylo) / (yhi - ylo)) as f32 * plot.height;
            // The crosshair stops short of the panel title when it passes through it.
            let tr = title_rect(panel, *plot);
            let top = if cx >= tr.x && cx <= tr.x + tr.width { tr.y + tr.height } else { plot.y };
            line(f, Point::new(cx, top), Point::new(cx, bottom), Color { a: 0.75, ..t.ink_muted }, 1.0, LineStyle::Solid);

            // Value precision follows the plot's own scale.
            let dec = hover_decimals(ylo, yhi);

            // One dot per line (and for the stacked total), at the snapped value.
            let mut rows: Vec<(usize, f64)> = Vec::new();
            for (i, s) in panel.series.iter().enumerate().filter(|(_, s)| s.fill.is_none()) {
                if let Some(y) = s.value_at(hx) {
                    rows.push((i, y));
                }
            }
            let total = panel.stack_total_at(hx);
            for &(i, y) in &rows {
                let at = Point::new(cx, ymap(y));
                f.fill(&Path::circle(at, 5.0), t.bg_200);
                f.fill(&Path::circle(at, 3.5), panel.series[i].color.resolve(t));
            }
            if let Some(y) = total {
                let at = Point::new(cx, ymap(y));
                f.fill(&Path::circle(at, 5.0), t.bg_200);
                f.fill(&Path::circle(at, 3.5), t.ink);
            }

            // Right-axis lines: dots at their own y, values with the right unit.
            let mut right_rows: Vec<(&Series, String, f32)> = Vec::new();
            if let (Some(axis), Some((rlo, rhi))) = (&panel.right, rrange) {
                let rmap = |y: f64| bottom - ((y - rlo) / (rhi - rlo)) as f32 * plot.height;
                let rdec = hover_decimals(rlo, rhi);
                let suffix = if axis.unit.is_empty() { String::new() } else { format!(" {}", axis.unit) };
                for s in &axis.series {
                    if let Some(y) = s.value_at(hx) {
                        let at = Point::new(cx, rmap(y));
                        f.fill(&Path::circle(at, 5.0), t.bg_200);
                        f.fill(&Path::circle(at, 3.5), s.color.resolve(t));
                        right_rows.push((s, format!("{}{suffix}", fmt_fixed(y, rdec)), at.y));
                    }
                }
            }

            let xs = self.group.x.format(hx);
            // Where the value is written: every panel, the one under the pointer, or none (the dots stay).
            let shown = match self.readout {
                Readout::Each => true,
                Readout::Off => false,
                Readout::Hovered => hot.is_some_and(|p| p.x >= plot.x && p.x <= plot.x + plot.width && p.y >= plot.y - PANEL_TOP && p.y <= bottom + TICK_H),
            };
            match if shown { panel.tag } else { Tag::Off } {
                Tag::Off => {}
                Tag::Only(i) => {
                    if let Some(&(_, y)) = rows.iter().find(|(k, _)| *k == i) {
                        let text = format!("{} {}{}", panel.series[i].name, fmt_fixed(y, dec), unit_suffix(panel));
                        draw_tag(f, t, *plot, title_rect(panel, *plot), Point::new(cx, ymap(y)), &text);
                    }
                }
                Tag::Auto => match (rows.len(), total, right_rows.len()) {
                    (1, None, 0) => {
                        let y = rows[0].1;
                        let text = format!("{}{} @ {xs}", fmt_fixed(y, dec), unit_suffix(panel));
                        draw_tag(f, t, *plot, title_rect(panel, *plot), Point::new(cx, ymap(y)), &text);
                    }
                    (0, Some(y), 0) => {
                        let text = format!("{}{} @ {xs}", fmt_fixed(y, dec), unit_suffix(panel));
                        draw_tag(f, t, *plot, title_rect(panel, *plot), Point::new(cx, ymap(y)), &text);
                    }
                    (0, None, 1) => {
                        let (_, value, y) = &right_rows[0];
                        draw_tag(f, t, *plot, title_rect(panel, *plot), Point::new(cx, *y), &format!("{value} @ {xs}"));
                    }
                    (n, _, m) if n + m > 1 => {
                        let mut all: Vec<(&Series, String)> =
                            rows.iter().map(|&(i, y)| (&panel.series[i], format!("{}{}", fmt_fixed(y, dec), unit_suffix(panel)))).collect();
                        all.extend(right_rows.into_iter().map(|(s, v, _)| (s, v)));
                        draw_tooltip(f, t, *plot, cx, &xs, panel, &all);
                    }
                    _ => {}
                },
            }
        }
    }
}

/// Finds the nearest non-overlapping vertical slot for an end label against `occupied` boxes.
fn place_end_label(occupied: &[Rectangle], x: f32, ax: Alignment, w: f32, y0: f32, lo: f32, hi: f32) -> (f32, Rectangle) {
    let spot = |y: f32| Rectangle::new(Point::new(if matches!(ax, Alignment::Left) { x } else { x - w }, y - 6.0), Size::new(w, 12.0));
    let y = [0.0, 14.0, -14.0, 28.0, -28.0, 42.0, -42.0]
        .into_iter()
        .map(|d| (y0 + d).clamp(lo, hi))
        .find(|&y| occupied.iter().all(|r| !r.intersects(&spot(y))))
        .unwrap_or(y0);
    (y, spot(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hline_box_shifts_colliding_right_end_label_only() {
        let right = 400.0;
        let w = mono_width("1.0 CAL".chars().count(), FONT_SMALL);
        let hline = Rectangle::new(Point::new(right - 6.0 - w, 100.0 - 12.0), Size::new(w, 12.0));
        let (y_right, r_right) = place_end_label(&[hline], right - 6.0, Alignment::Right, w, 96.0, 10.0, 200.0);
        assert!(!r_right.intersects(&hline));
        assert!((y_right - 110.0).abs() < 1e-3);
        // A left-side end label at the same y is unaffected.
        let (y_left, _) = place_end_label(&[hline], 20.0, Alignment::Left, w, 96.0, 10.0, 200.0);
        assert!((y_left - 96.0).abs() < 1e-3);
    }
}
