use super::*;

/// Height of a panel chip.
pub(super) const CHIP_H: f32 = FONT_TICK + 7.0;
/// Width of a square icon chip.
pub(super) const ICON_W: f32 = 20.0;
/// Width of the chevron after an editable panel's title.
pub(super) const CHEVRON_W: f32 = 14.0;

/// Where `panel`'s title sits in `plot` (the inset behind the text, or an editable panel's title chip): the rectangle hover tags
/// keep clear of.
pub(super) fn title_rect(panel: &Panel, plot: Rectangle) -> Rectangle {
    if panel.editor.is_some() {
        let w = chips(plot, panel).first().map_or(0.0, |c| c.rect.width);
        Rectangle::new(Point::new(plot.x + 2.0, plot.y), Size::new(w, CHIP_H))
    } else {
        let text_w = mono_width(panel_title(panel).chars().count(), FONT_TICK);
        Rectangle::new(Point::new(plot.x, plot.y + 1.0), Size::new(text_w + 10.0, FONT_TICK + 6.0))
    }
}

fn ellipsize_mono(text: &str, room: f32, size: f32) -> String {
    let fit = (room / (size * GLYPH_EM)).floor().max(0.0) as usize;
    if fit == 0 {
        return String::new();
    }
    if text.chars().count() <= fit {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(fit.saturating_sub(1)).collect();
    cut.push('…');
    cut
}

/// `ALTITUDE · m`: a panel's title with its unit.
pub(super) fn panel_title(panel: &Panel) -> String {
    if panel.unit.is_empty() {
        panel.title.to_uppercase()
    } else {
        format!("{} · {}", panel.title.to_uppercase(), panel.unit)
    }
}

/// One clickable chip of an editable panel.
#[derive(Clone, Copy)]
pub(super) struct Chip {
    pub(super) action: PanelAction,
    pub(super) rect: Rectangle,
    pub(super) enabled: bool,
}

/// The chips of an editable panel drawn in `plot`: the title (left) and `+ right axis`, `+ series`, up, down, remove (right, in
/// that order).
pub(super) fn chips(plot: Rectangle, panel: &Panel) -> Vec<Chip> {
    let Some(editor) = &panel.editor else { return Vec::new() };
    let chip = |action, x: f32, w: f32, enabled| Chip { action, rect: Rectangle::new(Point::new(x, plot.y + 1.0), Size::new(w, CHIP_H)), enabled };
    let add_w = mono_width("+ series".len(), FONT_TICK) + 14.0;
    let right_w = mono_width("+ right axis".len(), FONT_TICK) + 14.0;
    let right = plot.x + plot.width - 4.0;
    let remove = right - ICON_W;
    let down = remove - 2.0 - ICON_W;
    let up = down - 2.0 - ICON_W;
    let add = up - 6.0 - add_w;
    let add_right = add - 2.0 - right_w;
    let max_title_w = (add_right - 4.0 - (plot.x + 2.0)).max(0.0);
    let title_w = (mono_width(panel_title(panel).chars().count(), FONT_TICK) + 8.0 + CHEVRON_W).min(max_title_w);
    vec![
        chip(PanelAction::Pick, plot.x + 2.0, title_w, true),
        chip(PanelAction::AddRight, add_right, right_w, editor.can_add_right),
        chip(PanelAction::AddSeries, add, add_w, editor.can_add),
        chip(PanelAction::MoveUp, up, ICON_W, editor.can_up),
        chip(PanelAction::MoveDown, down, ICON_W, editor.can_down),
        chip(PanelAction::Remove, remove, ICON_W, editor.can_remove),
    ]
}

impl PlotView<'_> {
    /// The editable panel chip under `p`, with its panel's index.
    pub(super) fn chip_at(&self, layout: &Layout, p: Point) -> Option<(usize, Chip)> {
        self.group
            .panels
            .iter()
            .zip(&layout.plots)
            .enumerate()
            .find_map(|(i, (panel, plot))| chips(*plot, panel).into_iter().find(|c| c.rect.contains(p)).map(|c| (i, c)))
    }

    /// An editable panel's title button, legend and controls, over the lines. Its popups are drawn over everything else, by
    /// [`PlotView::draw_chrome_tips`].
    pub(super) fn draw_chrome(&self, f: &mut Frame, t: &Tokens, panel: &Panel, plot: Rectangle, hot: Option<Point>) {
        let Some(editor) = &panel.editor else { return };
        let all = chips(plot, panel);
        let mid = alignment::Vertical::Center;
        // The title is always a button; `+ series`, up, down and remove show only while the pointer is over this panel (or a
        // picker is open).
        let controls = self.pinned || hot.is_some_and(|p| plot.contains(p));
        for chip in &all {
            if chip.action != PanelAction::Pick && !controls {
                continue;
            }
            let over = chip.enabled && hot.is_some_and(|p| chip.rect.contains(p));
            let r = chip.rect;
            let color = match (chip.enabled, over) {
                (false, _) => Color { a: 0.45, ..t.ink_faint },
                (true, true) => t.ink,
                (true, false) => t.ink_muted,
            };
            f.fill_rectangle(r.position(), r.size(), if over { t.bg_300 } else { t.bg_200 });
            let framed = chip.action != PanelAction::Pick || over;
            if framed {
                let edge = if over { t.line_200 } else { t.line_100 };
                f.stroke_rectangle(
                    Point::new(r.x + 0.5, r.y + 0.5),
                    Size::new(r.width - 1.0, r.height - 1.0),
                    Stroke::default().with_color(edge).with_width(1.0),
                );
            }
            let (cx, cy) = (r.x + r.width / 2.0, r.y + r.height / 2.0);
            let stroke = Stroke::default().with_color(color).with_width(1.5);
            let chevron = |f: &mut Frame, x: f32, y: f32, down: bool| {
                let d = if down { 2.0 } else { -2.0 };
                f.stroke(
                    &Path::new(|b| {
                        b.move_to(Point::new(x - 3.5, y - d));
                        b.line_to(Point::new(x, y + d));
                        b.line_to(Point::new(x + 3.5, y - d));
                    }),
                    stroke,
                );
            };
            match chip.action {
                PanelAction::Pick => {
                    let text_room = (r.width - 8.0 - CHEVRON_W).max(0.0);
                    let shown = ellipsize_mono(&panel_title(panel), text_room, FONT_TICK);
                    if !shown.is_empty() {
                        put(f, &shown, Point::new(r.x + 4.0, cy), color, FONT_TICK, Alignment::Left, mid, MONO);
                    }
                    if r.width >= CHEVRON_W {
                        chevron(f, r.x + r.width - CHEVRON_W / 2.0 - 1.0, cy, true);
                    }
                    if over && !shown.is_empty() {
                        // Affordance: an underline under the title (and a tooltip below it, in the layer above).
                        let text_w = mono_width(shown.chars().count(), FONT_TICK);
                        line(
                            f,
                            Point::new(r.x + 4.0, r.y + r.height - 2.5),
                            Point::new(r.x + 4.0 + text_w, r.y + r.height - 2.5),
                            t.ink,
                            1.0,
                            LineStyle::Solid,
                        );
                    }
                }
                PanelAction::AddSeries => put(f, "+ series", Point::new(cx, cy), color, FONT_TICK, Alignment::Center, mid, MONO),
                PanelAction::AddRight => put(f, "+ right axis", Point::new(cx, cy), color, FONT_TICK, Alignment::Center, mid, MONO),
                PanelAction::MoveUp => chevron(f, cx, cy, false),
                PanelAction::MoveDown => chevron(f, cx, cy, true),
                PanelAction::Remove => {
                    f.stroke(&Path::line(Point::new(cx - 3.5, cy - 3.5), Point::new(cx + 3.5, cy + 3.5)), stroke);
                    f.stroke(&Path::line(Point::new(cx - 3.5, cy + 3.5), Point::new(cx + 3.5, cy - 3.5)), stroke);
                }
            }
        }

        // The legend: the line style of each source and its name, inline after the title on the header line. What does not fit is
        // folded into `+N`; hovering the legend lists every source.
        if editor.legend.len() > 1 {
            let (first, shown, _) = legend_strip(&all, editor, plot);
            let top = plot.y + 1.0;
            let y = top + CHIP_H / 2.0;
            let mut x = first;
            for item in editor.legend.iter().take(shown) {
                let w = legend_item_w(&item.text);
                f.fill_rectangle(Point::new(x - 3.0, top), Size::new(w + 6.0, CHIP_H), t.bg_200);
                line(f, Point::new(x, y), Point::new(x + 16.0, y), item.color.resolve(t), 2.0, item.style);
                put(f, &item.text, Point::new(x + 20.0, y), t.ink_muted, FONT_SMALL, Alignment::Left, mid, MONO);
                x += w + 12.0;
            }
            let hidden = editor.legend.len() - shown;
            if hidden > 0 {
                put(f, &format!("+{hidden}"), Point::new(x, y), t.ink_muted, FONT_SMALL, Alignment::Left, mid, MONO);
            }
        }
    }

    /// An editable panel's popups, drawn in the layer over the plots and their hover tooltips: the title button's tooltip under
    /// the pointer, and every source listed while the pointer is over a header legend that folded some into `+N`.
    pub(super) fn draw_chrome_tips(&self, f: &mut Frame, t: &Tokens, panel: &Panel, plot: Rectangle, hot: Option<Point>) {
        let (Some(editor), Some(p)) = (&panel.editor, hot) else { return };
        let all = chips(plot, panel);
        let mid = alignment::Vertical::Center;
        let frame_box = |f: &mut Frame, origin: Point, size: Size| {
            f.fill_rectangle(origin, size, t.bg_200);
            f.stroke_rectangle(
                Point::new(origin.x + 0.5, origin.y + 0.5),
                Size::new(size.width - 1.0, size.height - 1.0),
                Stroke::default().with_color(t.line_200).with_width(1.0),
            );
        };
        if let Some(r) = all.iter().find(|c| c.action == PanelAction::Pick && c.enabled && c.rect.contains(p)).map(|c| c.rect) {
            let tip = "Choose what this plot shows";
            let w = mono_width(tip.chars().count(), FONT_SMALL) + 2.0 * TAG_PAD;
            let origin = Point::new(r.x.round(), (r.y + r.height + 4.0).round());
            frame_box(f, origin, Size::new(w, 20.0));
            put(f, tip, Point::new(origin.x + TAG_PAD, origin.y + 10.0), t.ink, FONT_SMALL, Alignment::Left, mid, MONO);
        }
        if editor.legend.len() < 2 {
            return;
        }
        let (first, shown, strip) = legend_strip(&all, editor, plot);
        if shown < editor.legend.len() && strip.contains(p) {
            let w = 12.0 + editor.legend.iter().map(|i| 24.0 + mono_width(i.text.chars().count(), FONT_SMALL)).fold(0.0, f32::max);
            let h = 8.0 + 16.0 * editor.legend.len() as f32;
            let origin = Point::new(first.round(), (plot.y + 1.0 + CHIP_H + 2.0).round());
            frame_box(f, origin, Size::new(w, h));
            for (k, item) in editor.legend.iter().enumerate() {
                let ly = origin.y + 4.0 + 16.0 * (k as f32 + 0.5);
                line(f, Point::new(origin.x + 6.0, ly), Point::new(origin.x + 22.0, ly), item.color.resolve(t), 2.0, item.style);
                put(f, &item.text, Point::new(origin.x + 26.0, ly), t.ink, FONT_SMALL, Alignment::Left, mid, MONO);
            }
        }
    }
}

/// Where an editable panel's header legend sits after its title chip (the first of `all`): the x of its first item, how many
/// items fit before the `+ right axis` chip (or the plot's end), and the strip they and the `+N` of the rest take.
pub(super) fn legend_strip(all: &[Chip], editor: &PanelEditor, plot: Rectangle) -> (f32, usize, Rectangle) {
    let limit = all.iter().find(|c| c.action == PanelAction::AddRight).map_or(plot.x + plot.width, |c| c.rect.x);
    let first = all[0].rect.x + all[0].rect.width + 12.0;
    let widths: Vec<f32> = editor.legend.iter().map(|i| legend_item_w(&i.text)).collect();
    let shown = legend_fit(&widths, limit - 8.0 - first, mono_width(4, FONT_SMALL));
    let end = first + widths.iter().take(shown).map(|w| w + 12.0).sum::<f32>();
    let more = if shown < widths.len() { mono_width(4, FONT_SMALL) } else { 0.0 };
    (first, shown, Rectangle::new(Point::new(first - 3.0, plot.y + 1.0), Size::new((end - first + 6.0 + more).max(1.0), CHIP_H)))
}

/// Text size of a header legend.
pub(super) const LEGEND_FONT: f32 = 11.5;
/// Gap between header legend entries (`SPACE_3`).
pub(super) const LEGEND_GAP: f32 = 12.0;

/// Width of one header legend entry: an 8 px swatch, a gap and the name.
pub(super) fn legend_head_w(text: &str) -> f32 {
    12.0 + mono_width(text.chars().count(), LEGEND_FONT)
}

/// Width of one legend entry: a 16 px stroke, a gap and the name.
pub(super) fn legend_item_w(text: &str) -> f32 {
    20.0 + mono_width(text.chars().count(), FONT_SMALL)
}

/// How many legend entries of `widths` (12 px apart) fit in `room`; when not all do, room for a `+N` of `more` px is kept.
pub(super) fn legend_fit(widths: &[f32], room: f32, more: f32) -> usize {
    let used = |n: usize| widths.iter().take(n).map(|w| w + 12.0).sum::<f32>();
    if used(widths.len()) <= room + 12.0 {
        return widths.len();
    }
    (0..widths.len()).rev().find(|&n| used(n) + more <= room).unwrap_or(0)
}

/// Headroom: `range` widened at the top so a panel's data never reaches its header strip (title, legend and controls).
pub(super) fn below_header(range: (f64, f64), plot_h: f32, editable: bool) -> (f64, f64) {
    let head = CHIP_H + 4.0;
    if !editable || plot_h < 3.0 * head {
        return range;
    }
    (range.0, range.0 + (range.1 - range.0) * f64::from(plot_h / (plot_h - head)))
}
