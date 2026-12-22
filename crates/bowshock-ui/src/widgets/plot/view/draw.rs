use super::*;
use crate::widgets::plot::RightAxis;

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
        let cx = PanelCtx { t, layout, plot, ylo, yhi };
        self.draw_y_grid(f, &cx);
        self.draw_x_ticks(f, &cx, panel);
        if ylo < 0.0 && yhi > 0.0 {
            let y = crisp(cx.ymap(0.0));
            line(f, Point::new(plot.x, y), Point::new(cx.right(), y), t.line_200, 1.0, LineStyle::Solid);
        }
        let bands = self.draw_envelope_bands(f, &cx, panel);
        if panel.is_stacked() {
            self.draw_stacked_fills(f, &cx, panel, &bands);
        }
        self.draw_event_lines(f, &cx, panel, lit);
        let hline_labels = draw_hlines(f, &cx, panel, names);
        self.draw_series_lines(f, &cx, panel);
        if let (Some(axis), Some(rrange)) = (&panel.right, rrange) {
            self.draw_right_axis(f, &cx, axis, rrange);
        }
        self.draw_direct_labels(f, &cx, panel, hline_labels, names);
    }

    fn draw_y_grid(&self, f: &mut Frame, cx: &PanelCtx) {
        match self.group.y_ticks {
            YTicks::Nice => {
                let y_target = ((cx.plot.height / 30.0) as usize).clamp(2, 8);
                let ydec = decimals_for(nice_step(cx.yhi - cx.ylo, y_target));
                for v in nice_ticks(cx.ylo, cx.yhi, y_target) {
                    let y = crisp(cx.ymap(v));
                    line(f, Point::new(cx.plot.x, y), Point::new(cx.right(), y), cx.t.line_100, 1.0, LineStyle::Solid);
                    put(f, &fmt_fixed(v, ydec), Point::new(cx.plot.x - 6.0, y), cx.t.ink_faint, FONT_TICK, Alignment::Right, alignment::Vertical::Center, MONO);
                }
            }
            YTicks::Even(n) => {
                let (ticks, ydec) = even_ticks(cx.ylo, cx.yhi, even_count(n, cx.plot.height));
                for v in ticks {
                    let y = crisp(cx.ymap(v));
                    line(f, Point::new(cx.plot.x, y), Point::new(cx.right(), y), cx.t.line_100, 1.0, LineStyle::Solid);
                    // Left-aligned in the gutter, nudged inside the panel at the very top and bottom.
                    let at = y.clamp(cx.plot.y + 6.0, cx.bottom() - 6.0);
                    put(f, &fmt_fixed(v, ydec), Point::new(6.0, at), cx.t.ink_faint, FONT_TICK, Alignment::Left, alignment::Vertical::Center, MONO);
                }
            }
        }
    }

    fn draw_x_ticks(&self, f: &mut Frame, cx: &PanelCtx, panel: &Panel) {
        let (w0, w1) = cx.layout.window;
        let x_target = ((cx.plot.width / 80.0) as usize).clamp(2, 12);
        let xdec = decimals_for(nice_step(w1 - w0, x_target));
        let shared_last = !self.opts.shared_x || self.group.panels.last().is_some_and(|p| std::ptr::eq(p, panel));
        for v in nice_ticks(w0, w1, x_target) {
            let x = crisp(cx.layout.px(v));
            line(f, Point::new(x, cx.bottom()), Point::new(x, cx.bottom() + 3.0), cx.t.line_200, 1.0, LineStyle::Solid);
            if shared_last {
                put(f, &fmt_fixed(v, xdec), Point::new(x, cx.bottom() + 4.0), cx.t.ink_faint, FONT_TICK, Alignment::Center, alignment::Vertical::Top, MONO);
            }
        }
    }

    /// Shaded x ranges: `before` runs from the axis start to its value, `beyond` from its value to the end.
    fn draw_envelope_bands(&self, f: &mut Frame, cx: &PanelCtx, panel: &Panel) -> Vec<EnvelopeBand> {
        let (w0, w1) = cx.layout.window;
        let is_first = self.group.panels.first().is_some_and(|p| std::ptr::eq(p, panel));
        let is_last = self.group.panels.last().is_some_and(|p| std::ptr::eq(p, panel));
        let mut bands: Vec<(EnvelopeBand, &str, bool)> = Vec::new();
        if let Some((to, label)) = &self.group.before {
            if *to > w0 {
                let xb = cx.layout.px(to.min(w1)).min(cx.right());
                bands.push((EnvelopeBand { x0: cx.plot.x, x1: xb, edge: xb }, label, is_last));
            }
        }
        if let Some((from, label)) = &self.group.beyond {
            if *from < w1 {
                let xa = cx.layout.px(from.max(w0)).max(cx.plot.x);
                bands.push((EnvelopeBand { x0: xa, x1: cx.right(), edge: xa }, label, is_first));
            }
        }
        for &(b, label, labelled) in &bands {
            let alpha = if cx.t.bg_200.r > 0.5 { 0.07 } else { 0.16 };
            f.fill_rectangle(Point::new(b.x0, cx.plot.y), Size::new((b.x1 - b.x0).max(0.0), cx.plot.height), Color { a: alpha, ..cx.t.ink_muted });
            // The label sits on a backing at the band's top, or at its bottom when a curve crosses the top spot.
            if labelled && !label.is_empty() {
                let upper = label.to_uppercase();
                let text = ellipsize_mono(&upper, (b.x1 - b.x0 - 12.0).max(0.0), FONT_SMALL);
                if !text.is_empty() {
                    let size = Size::new(mono_width(text.chars().count(), FONT_SMALL) + 8.0, 14.0);
                    let x = b.x0 + 2.0;
                    let curves = cx.curve_boxes(panel, x, x + size.width);
                    let spots = [cx.plot.y + 2.0, cx.bottom() - 2.0 - size.height].map(|y| Rectangle::new(Point::new(x, y), size));
                    let rect = spots.into_iter().find(|s| !curves.iter().any(|c| c.intersects(s))).unwrap_or(spots[0]);
                    f.fill_rectangle(rect.position(), size, cx.t.bg_200);
                    put(f, &text, Point::new(x + 4.0, rect.center_y()), cx.t.ink_muted, FONT_SMALL, Alignment::Left, alignment::Vertical::Center, MONO);
                }
            }
        }
        bands.into_iter().map(|(b, ..)| b).collect()
    }

    /// Stacked area fills, bottom layer first, each edged so neighbours stay separate, then band fade overlays.
    fn draw_stacked_fills(&self, f: &mut Frame, cx: &PanelCtx, panel: &Panel, bands: &[EnvelopeBand]) {
        let (w0, w1) = cx.layout.window;
        let xs = panel.stack_xs(w0, w1);
        for (i, run) in panel.stack_layers(&xs) {
            let s = &panel.series[i];
            // On the light surface the fills are pastel (about 90 % over white), as the kit draws them.
            let pastel = if cx.t.bg_200.r > 0.5 { 0.9 } else { 1.0 };
            let alpha = s.fill.map_or(1.0, |fill| fill.alpha) * pastel;
            if run.len() < 2 {
                continue;
            }
            let shape = Path::new(|b| {
                b.move_to(cx.pt(run[0].0, run[0].2));
                for &(x, _, hi) in &run[1..] {
                    b.line_to(cx.pt(x, hi));
                }
                for &(x, lo, _) in run.iter().rev() {
                    b.line_to(cx.pt(x, lo));
                }
                b.close();
            });
            f.fill(&shape, Color { a: alpha, ..s.color.resolve(cx.t) });
            let edge = Path::new(|b| {
                for (k, &(x, _, hi)) in run.iter().enumerate() {
                    if k == 0 {
                        b.move_to(cx.pt(x, hi));
                    } else {
                        b.line_to(cx.pt(x, hi));
                    }
                }
            });
            f.stroke(&edge, Stroke::default().with_color(cx.t.bg_200).with_width(1.0));
        }
        // The bands over stacked fills (which would hide a band drawn under them): the fills fade there.
        for b in bands {
            f.fill_rectangle(Point::new(b.x0, cx.plot.y), Size::new((b.x1 - b.x0).max(0.0), cx.plot.height), Color { a: 0.28, ..cx.t.bg_200 });
            line(f, Point::new(crisp(b.edge), cx.plot.y), Point::new(crisp(b.edge), cx.bottom()), cx.t.ink_faint, 1.0, LineStyle::Dotted);
        }
    }

    fn draw_event_lines(&self, f: &mut Frame, cx: &PanelCtx, panel: &Panel, lit: &[usize]) {
        let (w0, w1) = cx.layout.window;
        // Event lines in each event's colour and stroke (the hot ones solid and heavier); the first panel's reach up to the tags.
        let top = if cx.layout.tags_h > 0.0 && self.group.panels.first().is_some_and(|p| std::ptr::eq(p, panel)) {
            cx.plot.y - cx.layout.tags_h - 1.0
        } else {
            cx.plot.y
        };
        for (i, e) in self.group.events.iter().enumerate().filter(|(_, e)| e.x >= w0 && e.x <= w1) {
            let x = crisp(cx.layout.px(e.x));
            let color = e.role.color().resolve(cx.t);
            if lit.contains(&i) {
                line(f, Point::new(x, top), Point::new(x, cx.bottom()), color, 2.0, LineStyle::Solid);
            } else {
                line(f, Point::new(x, top), Point::new(x, cx.bottom()), Color { a: 0.9, ..color }, 1.0, e.role.style());
            }
        }
    }

    fn draw_series_lines(&self, f: &mut Frame, cx: &PanelCtx, panel: &Panel) {
        for s in panel.series.iter().filter(|s| s.fill.is_none()) {
            stroke_series(f, cx.layout, cx.plot, |y| cx.ymap(y), s, s.color.resolve(cx.t), 1.5);
        }
    }

    /// The right axis: its lines against its own y, tick labels and vertical axis label in the right gutter.
    fn draw_right_axis(&self, f: &mut Frame, cx: &PanelCtx, axis: &RightAxis, (rlo, rhi): (f64, f64)) {
        let rmap = |y: f64| cx.bottom() - ((y - rlo) / (rhi - rlo)) as f32 * cx.plot.height;
        for s in &axis.series {
            stroke_series(f, cx.layout, cx.plot, rmap, s, s.color.resolve(cx.t), 1.5);
        }
        let y_target = ((cx.plot.height / 30.0) as usize).clamp(2, 8);
        let rdec = decimals_for(nice_step(rhi - rlo, y_target));
        for v in nice_ticks(rlo, rhi, y_target) {
            let y = crisp(rmap(v));
            put(
                f,
                &fmt_fixed(v, rdec),
                Point::new(cx.right() + RIGHT_GUTTER - 4.0, y),
                cx.t.ink_faint,
                FONT_TICK,
                Alignment::Right,
                alignment::Vertical::Center,
                MONO,
            );
        }
        let name = if axis.unit.is_empty() { axis.title.to_uppercase() } else { format!("{} ({})", axis.title.to_uppercase(), axis.unit) };
        let r_room = (cx.plot.width * 0.5 + RIGHT_GUTTER - 10.0).max(0.0);
        put(
            f,
            &ellipsize_mono(&name, r_room, FONT_SMALL),
            Point::new(cx.right() + RIGHT_GUTTER - 4.0, cx.plot.y - 4.0),
            cx.t.ink_muted,
            FONT_SMALL,
            Alignment::Right,
            alignment::Vertical::Bottom,
            MONO,
        );
    }

    /// Direct labels: margin labels (de-overlapped), inside + hline labels (spread together), and end labels.
    fn draw_direct_labels(&self, f: &mut Frame, cx: &PanelCtx, panel: &Panel, hline_labels: Vec<(f32, String, Color)>, names: bool) {
        let (w0, w1) = cx.layout.window;
        let (right, bottom) = (cx.right(), cx.bottom());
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
                LabelAt::Margin => margin.push((cx.ymap(y_end), text, s.color.resolve(cx.t))),
                LabelAt::End => end_candidates.push((cx.layout.px(x_end), cx.ymap(y_end), text)),
                LabelAt::Inside => {
                    let x_label = (w1 - (w1 - w0) * 40.0 / f64::from(cx.plot.width)).max(w0);
                    let y = s.value_at(x_label.min(x_end)).unwrap_or(y_end);
                    inside.push((cx.ymap(y) - 5.0, text, cx.t.ink_muted));
                }
            }
        }
        // Right-aligned hline and inside labels stack instead of printing over each other, and reserve space from end labels.
        let mut ends: Vec<Rectangle> = Vec::new();
        let mut ys: Vec<f32> = inside.iter().map(|l| l.0).collect();
        let order = spread(&mut ys, INSIDE_LABEL_GAP, cx.plot.y + INSIDE_LABEL_GAP, bottom);
        for (&k, y) in order.iter().zip(&ys) {
            let (_, ref text, color) = inside[k];
            let w = mono_width(text.chars().count(), FONT_SMALL);
            let rect = Rectangle::new(Point::new(right - 6.0 - w, *y - 12.0), Size::new(w, 12.0));
            // Fades a curve passing behind the text, without hiding it.
            f.fill_rectangle(rect.position(), rect.size(), Color { a: 0.75, ..cx.t.bg_200 });
            put(f, text, Point::new(right - 6.0, *y), color, FONT_SMALL, Alignment::Right, alignment::Vertical::Bottom, MONO);
            ends.push(rect);
        }
        for (px, py, text) in end_candidates {
            let w = mono_width(text.chars().count(), FONT_SMALL);
            let (x, ax) = if px + 6.0 + w <= right { (px + 6.0, Alignment::Left) } else { ((px - 6.0).max(cx.plot.x + w + 2.0), Alignment::Right) };
            let y0 = if py - 12.0 < cx.plot.y + 22.0 { (py + 12.0).min(bottom - 4.0) } else { py - 8.0 };
            let x0 = if matches!(ax, Alignment::Left) { x } else { x - w };
            let mut occupied = cx.curve_boxes(panel, x0, x0 + w);
            occupied.extend_from_slice(&ends);
            let (lo, hi) = (cx.plot.y + 8.0, bottom - 8.0);
            // With no spot clear of every curve, keeping off the other labels matters more.
            let (y, rect) = place_end_label(&occupied, x, ax, w, y0, lo, hi)
                .or_else(|| place_end_label(&ends, x, ax, w, y0, lo, hi))
                .unwrap_or_else(|| end_label_at(x, ax, w, y0));
            ends.push(rect);
            put(f, &text, Point::new(x, y), cx.t.ink_muted, FONT_SMALL, ax, alignment::Vertical::Center, MONO);
        }
        let mut ys: Vec<f32> = margin.iter().map(|l| l.0).collect();
        let order = spread(&mut ys, MARGIN_LABEL_GAP, cx.plot.y + 4.0, bottom - 4.0);
        let room = self.group.right_margin + PAD_R - 18.0 - 2.0;
        for (&k, y) in order.iter().zip(&ys) {
            let (_, name, color) = &margin[k];
            f.fill_rectangle(Point::new(right + 6.0, y - 4.0), Size::new(8.0, 8.0), *color);
            put(
                f,
                &ellipsize(name, room, FONT_TICK),
                Point::new(right + 18.0, *y),
                cx.t.ink_muted,
                FONT_TICK,
                Alignment::Left,
                alignment::Vertical::Center,
                SANS,
            );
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
        let names = !self.names_on_hover || hot.is_some_and(|p| layout.in_plots(p));
        for (((panel, plot), &(ylo, yhi)), &rrange) in self.group.panels.iter().zip(&layout.plots).zip(ranges).zip(rights) {
            let bottom = plot.y + plot.height;
            let ymap = |y: f64| bottom - ((y - ylo) / (yhi - ylo)) as f32 * plot.height;
            let header = self.header(panel, *plot, hot, names);
            let avoid = header.as_ref().map(PanelHeader::occupied);
            let top = avoid.filter(|r| cx >= r.x && cx < r.x + r.width).map_or(plot.y, |r| r.y + r.height);
            line(f, Point::new(cx, top), Point::new(cx, bottom), Color { a: 0.75, ..t.ink_muted }, 1.0, LineStyle::Solid);
            let dot = |f: &mut Frame, at: Point, color: Color| {
                let bounds = Rectangle::new(Point::new(at.x - 5.0, at.y - 5.0), Size::new(10.0, 10.0));
                if !avoid.is_some_and(|r| r.intersects(&bounds)) {
                    f.fill(&Path::circle(at, 5.0), t.bg_200);
                    f.fill(&Path::circle(at, 3.5), color);
                }
            };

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

            // Right-axis lines: values with the right unit and their pixel y.
            let mut right_rows: Vec<(&Series, String, f32)> = Vec::new();
            if let (Some(axis), Some((rlo, rhi))) = (&panel.right, rrange) {
                let rmap = |y: f64| bottom - ((y - rlo) / (rhi - rlo)) as f32 * plot.height;
                let rdec = hover_decimals(rlo, rhi);
                let suffix = if axis.unit.is_empty() { String::new() } else { format!(" {}", axis.unit) };
                for s in &axis.series {
                    if let Some(y) = s.value_at(hx) {
                        right_rows.push((s, format!("{}{suffix}", fmt_fixed(y, rdec)), rmap(y)));
                    }
                }
            }

            let nearest = (rows.len() + right_rows.len() > 1).then(|| hot.filter(|p| plot.contains(*p))).flatten().and_then(|p| {
                rows.iter()
                    .map(|&(_, y)| ymap(y))
                    .chain(right_rows.iter().map(|r| r.2))
                    .enumerate()
                    .min_by(|a, b| (a.1 - p.y).abs().total_cmp(&(b.1 - p.y).abs()))
                    .map(|(k, _)| k)
            });
            if let Some(k) = nearest {
                if let Some(&(i, _)) = rows.get(k) {
                    let s = &panel.series[i];
                    stroke_series(f, layout, *plot, ymap, s, s.color.resolve(t), 2.75);
                } else if let (Some((s, _, _)), Some((rlo, rhi))) = (right_rows.get(k - rows.len()), rrange) {
                    let rmap = |y: f64| bottom - ((y - rlo) / (rhi - rlo)) as f32 * plot.height;
                    stroke_series(f, layout, *plot, rmap, s, s.color.resolve(t), 2.75);
                }
            }
            let ring = |f: &mut Frame, at: Point, color: Color| {
                let bounds = Rectangle::new(Point::new(at.x - 7.0, at.y - 7.0), Size::new(14.0, 14.0));
                if !avoid.is_some_and(|r| r.intersects(&bounds)) {
                    f.stroke(&Path::circle(at, 6.0), Stroke::default().with_color(color).with_width(1.5));
                }
            };
            for (k, &(i, y)) in rows.iter().enumerate() {
                let (at, color) = (Point::new(cx, ymap(y)), panel.series[i].color.resolve(t));
                dot(f, at, color);
                if nearest == Some(k) {
                    ring(f, at, color);
                }
            }
            if let Some(y) = total {
                dot(f, Point::new(cx, ymap(y)), t.ink);
            }
            for (j, &(s, _, py)) in right_rows.iter().enumerate() {
                let (at, color) = (Point::new(cx, py), s.color.resolve(t));
                dot(f, at, color);
                if nearest == Some(rows.len() + j) {
                    ring(f, at, color);
                }
            }

            let xs = self.group.x.format(hx);
            // Where the value is written: every panel, the one under the pointer, or none (the dots stay).
            let shown = match self.readout {
                Readout::Each => true,
                Readout::Off => false,
                Readout::Hovered => hot.is_some_and(|p| p.x >= plot.x && p.x <= plot.x + plot.width && p.y >= plot.y - PANEL_TOP && p.y <= bottom + TICK_H),
            };
            let popup = hot.is_some_and(|p| header.as_ref().is_some_and(|h| h.has_popup_at(p)));
            match if shown && !popup { panel.tag } else { Tag::Off } {
                Tag::Off => {}
                Tag::Only(i) => {
                    if let Some(&(_, y)) = rows.iter().find(|(k, _)| *k == i) {
                        let text = format!("{} {}{}", panel.series[i].name, fmt_fixed(y, dec), unit_suffix(panel));
                        draw_tag(f, t, *plot, avoid, Point::new(cx, ymap(y)), &text);
                    }
                }
                Tag::Auto => match (rows.len(), total, right_rows.len()) {
                    (1, None, 0) => {
                        let y = rows[0].1;
                        let text = format!("{}{} @ {xs}", fmt_fixed(y, dec), unit_suffix(panel));
                        draw_tag(f, t, *plot, avoid, Point::new(cx, ymap(y)), &text);
                    }
                    (0, Some(y), 0) => {
                        let text = format!("{}{} @ {xs}", fmt_fixed(y, dec), unit_suffix(panel));
                        draw_tag(f, t, *plot, avoid, Point::new(cx, ymap(y)), &text);
                    }
                    (0, None, 1) => {
                        let (_, value, y) = &right_rows[0];
                        draw_tag(f, t, *plot, avoid, Point::new(cx, *y), &format!("{value} @ {xs}"));
                    }
                    (n, _, m) if n + m > 1 => {
                        let mut all: Vec<(&Series, String)> =
                            rows.iter().map(|&(i, y)| (&panel.series[i], format!("{}{}", fmt_fixed(y, dec), unit_suffix(panel)))).collect();
                        all.extend(right_rows.into_iter().map(|(s, v, _)| (s, v)));
                        draw_tooltip(f, t, *plot, cx, &xs, avoid, &all, nearest);
                    }
                    _ => {}
                },
            }
        }
    }
}

fn stroke_series(f: &mut Frame, layout: &Layout, plot: Rectangle, ymap: impl Fn(f64) -> f32, s: &Series, color: Color, width: f32) {
    let (w0, w1) = layout.window;
    let pts = decimate(window_points(&s.points, w0, w1), w0, w1, plot.width as usize);
    if pts.len() < 2 {
        return;
    }
    let path = Path::new(|b| {
        for (k, p) in pts.iter().enumerate() {
            let at = Point::new(layout.px(p.0), ymap(p.1));
            if k == 0 {
                b.move_to(at);
            } else {
                b.line_to(at);
            }
        }
    });
    f.stroke(&path, stroke(color, width, s.style));
}

struct PanelCtx<'a> {
    t: &'a Tokens,
    layout: &'a Layout,
    plot: Rectangle,
    ylo: f64,
    yhi: f64,
}

impl PanelCtx<'_> {
    fn bottom(&self) -> f32 {
        self.plot.y + self.plot.height
    }

    fn right(&self) -> f32 {
        self.plot.x + self.plot.width
    }

    fn ymap(&self, y: f64) -> f32 {
        self.bottom() - ((y - self.ylo) / (self.yhi - self.ylo)) as f32 * self.plot.height
    }

    fn pt(&self, x: f64, y: f64) -> Point {
        Point::new(self.layout.px(x), self.ymap(y))
    }

    /// The curves of `panel` between `x0` and `x1` px as small boxes, for a label there to keep off.
    fn curve_boxes(&self, panel: &Panel, x0: f32, x1: f32) -> Vec<Rectangle> {
        const STEPS: u16 = 8;
        let (w0, w1) = self.layout.window;
        let xs = (0..=STEPS).map(|i| x0 + (x1 - x0) * f32::from(i) / f32::from(STEPS));
        let lines = panel.series.iter().filter(|s| s.fill.is_none());
        lines
            .flat_map(|s| {
                xs.clone().filter_map(move |px| {
                    let x = w0 + f64::from((px - self.plot.x) / self.plot.width) * (w1 - w0);
                    s.value_at(x).map(|v| Rectangle::new(Point::new(px - 1.0, self.ymap(v) - 1.0), Size::new(2.0, 2.0)))
                })
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
struct EnvelopeBand {
    x0: f32,
    x1: f32,
    edge: f32,
}

fn draw_hlines(f: &mut Frame, cx: &PanelCtx, panel: &Panel, names: bool) -> Vec<(f32, String, Color)> {
    let mut labels = Vec::new();
    for l in &panel.hlines {
        let color = l.color.resolve(cx.t);
        let y = crisp(cx.ymap(l.y));
        line(f, Point::new(cx.plot.x, y), Point::new(cx.right(), y), color, 1.0, l.style);
        if names && !l.label.is_empty() {
            labels.push((y - 3.0, l.label.to_uppercase(), color));
        }
    }
    labels
}

/// An end label centred on `y` and its box.
fn end_label_at(x: f32, ax: Alignment, w: f32, y: f32) -> (f32, Rectangle) {
    (y, Rectangle::new(Point::new(if matches!(ax, Alignment::Left) { x } else { x - w }, y - 6.0), Size::new(w, 12.0)))
}

/// The vertical slot nearest `y0` where an end label overlaps none of the `occupied` boxes, if there is one.
fn place_end_label(occupied: &[Rectangle], x: f32, ax: Alignment, w: f32, y0: f32, lo: f32, hi: f32) -> Option<(f32, Rectangle)> {
    [0.0, 14.0, -14.0, 28.0, -28.0, 42.0, -42.0]
        .into_iter()
        .map(|d| end_label_at(x, ax, w, (y0 + d).clamp(lo, hi)))
        .find(|(_, spot)| occupied.iter().all(|r| !r.intersects(spot)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hline_box_shifts_colliding_right_end_label_only() {
        let right = 400.0;
        let w = mono_width("1.0 CAL".chars().count(), FONT_SMALL);
        let hline = Rectangle::new(Point::new(right - 6.0 - w, 100.0 - 12.0), Size::new(w, 12.0));
        let (y_right, r_right) = place_end_label(&[hline], right - 6.0, Alignment::Right, w, 96.0, 10.0, 200.0).unwrap();
        assert!(!r_right.intersects(&hline));
        assert!((y_right - 110.0).abs() < 1e-3);
        // A left-side end label at the same y is unaffected.
        let (y_left, _) = place_end_label(&[hline], 20.0, Alignment::Left, w, 96.0, 10.0, 200.0).unwrap();
        assert!((y_left - 96.0).abs() < 1e-3);
    }
}
