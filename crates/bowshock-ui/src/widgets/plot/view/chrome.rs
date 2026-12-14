use super::*;

/// Height of a panel chip.
pub(super) const CHIP_H: f32 = FONT_TICK + 7.0;
/// Width of a square icon chip.
pub(super) const ICON_W: f32 = 20.0;
/// Width of the chevron after an editable panel's title.
pub(super) const CHEVRON_W: f32 = 14.0;

const TITLE_PAD: f32 = 8.0;
const HEADER_GAP: f32 = 12.0;

pub(super) fn ellipsize_mono(text: &str, room: f32, size: f32) -> std::borrow::Cow<'_, str> {
    // Adding and then subtracting the chip padding can lose a fraction of a pixel. An exact-fit title must not lose its last glyph.
    let room = room + 0.001;
    if mono_width(text.chars().count(), size) <= room {
        return text.into();
    }
    let fit = (room / (size * GLYPH_EM)).floor().max(0.0) as usize;
    if fit == 0 {
        return "".into();
    }
    let mut cut: String = text.chars().take(fit - 1).collect();
    cut.push('…');
    cut.into()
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

/// The same header geometry drives drawing, hover and clicks. Only controls that are visible and fit get a rectangle.
pub(super) struct PanelHeader<'a> {
    pub(super) title: Rectangle,
    controls: [Option<Chip>; 5],
    legend: Option<HeaderLegend<'a>>,
    key: Option<Rectangle>,
    editable: bool,
}

impl<'a> PanelHeader<'a> {
    pub(super) fn new(panel: &'a Panel, plot: Rectangle, controls_visible: bool, names: bool) -> Option<Self> {
        let editor = panel.editor.as_ref();
        let editable = editor.is_some();
        let left = plot.x + if editable { 2.0 } else { 0.0 };
        let height = if editable { CHIP_H } else { FONT_TICK + 6.0 };
        let y = plot.y - height - 2.0;
        let inset = if editable { TITLE_PAD + CHEVRON_W } else { 10.0 };
        let title_chars = panel.title.chars().flat_map(char::to_uppercase).count() + if panel.unit.is_empty() { 0 } else { 3 + panel.unit.chars().count() };
        let wanted = mono_width(title_chars, FONT_TICK) + inset;
        let min_title = wanted.min(mono_width(6, FONT_TICK) + inset);
        let mut limit = plot.x + plot.width - 4.0;
        if plot.height < height + 1.0 || limit - left < inset {
            return None;
        }

        let source_legend = editor.filter(|e| e.legend.len() > 1).map(|e| e.legend.as_slice());
        let items = source_legend.or_else(|| (names && !panel.legend.is_empty()).then_some(panel.legend.as_slice()));
        let font = if source_legend.is_some() { FONT_SMALL } else { LEGEND_FONT };
        let badge_room = items.map_or(0.0, |items| HEADER_GAP + 4.0 + count_width(items.len(), font));
        let reserve = if limit - left >= min_title + badge_room { badge_room } else { 0.0 };
        let mut controls = [None; 5];
        if let Some(editor) = editor.filter(|_| controls_visible) {
            let actions = [
                (PanelAction::Remove, ICON_W, editor.can_remove, 2.0),
                (PanelAction::MoveDown, ICON_W, editor.can_down, 2.0),
                (PanelAction::MoveUp, ICON_W, editor.can_up, 6.0),
                (PanelAction::AddSeries, mono_width("+ series".len(), FONT_TICK) + 14.0, editor.can_add, 2.0),
                (PanelAction::AddRight, mono_width("+ right axis".len(), FONT_TICK) + 14.0, editor.can_add_right, 4.0),
            ];
            for (slot, (action, w, enabled, gap)) in controls.iter_mut().zip(actions) {
                let x = limit - w;
                if x - gap < left + min_title + reserve {
                    break;
                }
                *slot = Some(Chip { action, rect: Rectangle::new(Point::new(x, y), Size::new(w, height)), enabled });
                limit = x - gap;
            }
        }

        let title = Rectangle::new(Point::new(left, y), Size::new(wanted.min(limit - left - reserve), height));
        let after_title = left + title.width + HEADER_GAP;
        let legend = items.and_then(|items| HeaderLegend::new(items, title, after_title, limit - 4.0, source_legend.is_some()));
        let key = (items.is_none() && !panel.key.is_empty())
            .then(|| {
                let w = panel.key.iter().map(|(_, word)| legend_item_w(word) + LEGEND_GAP).sum::<f32>() - LEGEND_GAP;
                Rectangle::new(Point::new(after_title - 4.0, y), Size::new(w + 8.0, height))
            })
            .filter(|r| r.x + r.width <= limit);
        Some(Self { title, controls, legend, key, editable })
    }

    pub(super) fn chips(&self) -> impl Iterator<Item = Chip> + '_ {
        self.editable
            .then_some(Chip { action: PanelAction::Pick, rect: self.title, enabled: true })
            .into_iter()
            .chain(self.controls.iter().rev().flatten().copied())
    }

    pub(super) fn title_text<'t>(&self, text: &'t str) -> std::borrow::Cow<'t, str> {
        let inset = if self.editable { TITLE_PAD + CHEVRON_W } else { 10.0 };
        ellipsize_mono(text, self.title.width - inset, FONT_TICK)
    }

    pub(super) fn occupied(&self) -> Rectangle {
        self.controls
            .iter()
            .flatten()
            .map(|c| c.rect)
            .chain(self.legend.as_ref().map(|l| l.rect))
            .chain(self.key)
            .fold(self.title, |area, rect| area.union(&rect))
    }

    pub(super) fn blocks_event_hover(&self, p: Point) -> bool {
        self.has_popup_at(p) || self.chips().any(|c| c.rect.contains(p))
    }

    pub(super) fn has_popup_at(&self, p: Point) -> bool {
        (self.editable && self.title.contains(p)) || self.legend.as_ref().is_some_and(|l| l.inline && l.hidden() > 0 && l.rect.contains(p))
    }
}

impl PlotView<'_> {
    pub(super) fn header<'a>(&self, panel: &'a Panel, plot: Rectangle, hot: Option<Point>, names: bool) -> Option<PanelHeader<'a>> {
        let band = Rectangle::new(Point::new(plot.x, plot.y - PANEL_TOP), Size::new(plot.width, plot.height + PANEL_TOP));
        PanelHeader::new(panel, plot, self.pinned || hot.is_some_and(|p| band.contains(p)), names)
    }

    pub(super) fn header_at(&self, layout: &Layout, p: Point) -> Option<(usize, PanelHeader<'_>)> {
        let (i, (panel, plot)) = self
            .group
            .panels
            .iter()
            .zip(&layout.plots)
            .enumerate()
            .find(|(_, (_, plot))| Rectangle::new(Point::new(plot.x, plot.y - PANEL_TOP), Size::new(plot.width, plot.height + PANEL_TOP)).contains(p))?;
        let names = !self.names_on_hover || layout.in_plots(p);
        self.header(panel, *plot, Some(p), names).map(|header| (i, header))
    }

    /// The editable panel chip under `p`, with its panel's index.
    pub(super) fn chip_at(&self, layout: &Layout, p: Point) -> Option<(usize, Chip)> {
        let (i, header) = self.header_at(layout, p)?;
        let chip = header.chips().find(|c| c.rect.contains(p))?;
        Some((i, chip))
    }

    /// A panel's title, legend and any editing controls, over the lines.
    pub(super) fn draw_chrome(&self, f: &mut Frame, t: &Tokens, panel: &Panel, plot: Rectangle, hot: Option<Point>, names: bool) {
        let Some(header) = self.header(panel, plot, hot, names) else { return };
        let title = panel_title(panel);
        let mid = alignment::Vertical::Center;
        if !header.editable {
            let r = header.title;
            // From the plot's edge, so no sliver of a line shows left of the title.
            f.fill_rectangle(r.position(), r.size(), t.bg_200);
            let shown = header.title_text(&title);
            put(f, &shown, Point::new(r.x + 6.0, r.y + 2.0), t.ink_faint, FONT_TICK, Alignment::Left, alignment::Vertical::Top, MONO);
        }
        for chip in header.chips() {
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
                    let shown = header.title_text(&title);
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

        if let Some(legend) = header.legend {
            legend.draw(f, t);
        }
        if let Some(r) = header.key {
            let y = r.y + r.height / 2.0;
            f.fill_rectangle(r.position(), r.size(), t.bg_200);
            let mut x = r.x + 4.0;
            for (style, word) in &panel.key {
                line(f, Point::new(x, y), Point::new(x + 16.0, y), t.ink_muted, 1.5, *style);
                put(f, word, Point::new(x + 20.0, y), t.ink_muted, FONT_SMALL, Alignment::Left, mid, MONO);
                x += legend_item_w(word) + LEGEND_GAP;
            }
        }
    }

    /// An editable panel's popups, drawn in the layer over the plots and their hover tooltips: the title button's tooltip under
    /// the pointer, and every source listed while the pointer is over a header legend that folded some into `+N`.
    pub(super) fn draw_chrome_tips(&self, f: &mut Frame, t: &Tokens, panel: &Panel, plot: Rectangle, hot: Option<Point>) {
        let (Some(p), true) = (hot, panel.editor.is_some()) else { return };
        let Some(header) = self.header(panel, plot, hot, true) else { return };
        let mid = alignment::Vertical::Center;
        let frame_box = |f: &mut Frame, origin: Point, size: Size| {
            f.fill_rectangle(origin, size, t.bg_200);
            f.stroke_rectangle(
                Point::new(origin.x + 0.5, origin.y + 0.5),
                Size::new(size.width - 1.0, size.height - 1.0),
                Stroke::default().with_color(t.line_200).with_width(1.0),
            );
        };
        let right = plot.x + plot.width;
        let origin = |r: Rectangle, w: f32| Point::new(r.x.min(right - w), r.y + r.height + 4.0);
        if header.title.contains(p) {
            let title = panel_title(panel);
            let tip = if header.title_text(&title) == title.as_str() { "Choose what this plot shows" } else { &title };
            let w = (mono_width(tip.chars().count(), FONT_SMALL) + 2.0 * TAG_PAD).min(plot.width);
            let tip = ellipsize_mono(tip, w - 2.0 * TAG_PAD, FONT_SMALL);
            let origin = origin(header.title, w);
            frame_box(f, origin, Size::new(w, 20.0));
            put(f, &tip, Point::new(origin.x + TAG_PAD, origin.y + 10.0), t.ink, FONT_SMALL, Alignment::Left, mid, MONO);
        }
        if let Some(legend) = header.legend.filter(|l| l.inline && l.hidden() > 0 && l.rect.contains(p)) {
            let w = (12.0 + legend.items.iter().map(|i| legend_item_w(&i.text)).fold(0.0, f32::max)).min(plot.width);
            let h = 8.0 + 16.0 * legend.items.len() as f32;
            let origin = origin(legend.rect, w);
            frame_box(f, origin, Size::new(w, h));
            for (k, item) in legend.items.iter().enumerate() {
                let ly = origin.y + 4.0 + 16.0 * (k as f32 + 0.5);
                let name = ellipsize_mono(&item.text, w - 32.0, FONT_SMALL);
                line(f, Point::new(origin.x + 6.0, ly), Point::new(origin.x + 22.0, ly), item.color.resolve(t), 2.0, item.style);
                put(f, &name, Point::new(origin.x + 26.0, ly), t.ink, FONT_SMALL, Alignment::Left, mid, MONO);
            }
        }
    }
}

struct HeaderLegend<'a> {
    items: &'a [super::super::LegendItem],
    rect: Rectangle,
    shown: usize,
    inline: bool,
}

impl<'a> HeaderLegend<'a> {
    fn new(items: &'a [super::super::LegendItem], title: Rectangle, left: f32, right: f32, inline: bool) -> Option<Self> {
        let font = if inline { FONT_SMALL } else { LEGEND_FONT };
        let width = if inline { legend_item_w } else { legend_head_w };
        let (shown, used) = legend_fit(items.iter().map(|item| width(&item.text)), right - left, count_width(items.len(), font))?;
        let x = if inline { left } else { right - used };
        let rect = Rectangle::new(Point::new(x - 4.0, title.y), Size::new(used + 8.0, title.height));
        Some(Self { items, rect, shown, inline })
    }

    fn hidden(&self) -> usize {
        self.items.len() - self.shown
    }

    fn draw(&self, f: &mut Frame, t: &Tokens) {
        let r = self.rect;
        let y = r.y + r.height / 2.0;
        let mut x = r.x + 4.0;
        let font = if self.inline { FONT_SMALL } else { LEGEND_FONT };
        let swatch = if self.inline { 16.0 } else { 8.0 };
        let width = if self.inline { legend_item_w } else { legend_head_w };
        let mid = alignment::Vertical::Center;
        f.fill_rectangle(r.position(), r.size(), t.bg_200);
        for item in self.items.iter().take(self.shown) {
            let color = item.color.resolve(t);
            if !self.inline && item.style == LineStyle::Solid {
                f.fill_rectangle(Point::new(x, y - 4.0), Size::new(swatch, 8.0), color);
            } else {
                line(f, Point::new(x, y), Point::new(x + swatch, y), color, 2.0, item.style);
            }
            put(f, &item.text, Point::new(x + swatch + 4.0, y), t.ink_muted, font, Alignment::Left, mid, MONO);
            x += width(&item.text) + LEGEND_GAP;
        }
        if self.hidden() > 0 {
            put(f, &format!("+{}", self.hidden()), Point::new(x, y), t.ink_muted, font, Alignment::Left, mid, MONO);
        }
    }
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

fn count_width(mut count: usize, font: f32) -> f32 {
    let mut chars = 2;
    while count >= 10 {
        count /= 10;
        chars += 1;
    }
    mono_width(chars, font)
}

/// How many entries fit, and their used width (including `+N` for any remainder). Not even `+N` may fit.
pub(super) fn legend_fit(widths: impl Iterator<Item = f32>, room: f32, more: f32) -> Option<(usize, f32)> {
    let mut folded = (more <= room).then_some((0, more));
    let mut used = 0.0;
    let mut widths = widths.peekable();
    let mut count = 0;
    while let Some(w) = widths.next() {
        used += w;
        count += 1;
        if used > room {
            break;
        }
        if widths.peek().is_none() {
            return Some((count, used));
        }
        used += LEGEND_GAP;
        if used + more <= room {
            folded = Some((count, used + more));
        }
    }
    folded
}

/// Headroom: `range` widened at the top so a panel's data never reaches its header strip (title, legend and controls).
pub(super) fn below_header(range: (f64, f64), plot_h: f32, editable: bool) -> (f64, f64) {
    let head = CHIP_H + 4.0;
    if !editable || plot_h < 3.0 * head {
        return range;
    }
    (range.0, range.0 + (range.1 - range.0) * f64::from(plot_h / (plot_h - head)))
}
