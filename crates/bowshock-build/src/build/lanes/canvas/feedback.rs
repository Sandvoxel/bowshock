//! Drag feedback drawn over the lanes: the move tag, rail-button guidance and the carried part's ghost.

use bowshock_model::RadialKind;
use iced::{Color, Rectangle};

use super::paint::{dashed, dotted, outline, tag, vline};
use super::LINE_H;
use super::{Carry, Interaction, Lanes};
use crate::build::lanes::geometry::{lane_of, Axis, LaneBox, LABEL_W, RULER_H};
use crate::build::lanes::pen::Pen;
use crate::build::lanes::scene::Bar;
use crate::build::rail::{Site, Tip};
use bowshock_ui::tokens::Tokens;
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;

impl Lanes<'_> {
    /// The accent tags of a part being moved, hung above its fore end: where it is from the tip, and from the nearest face of
    /// what it sits in.
    pub(super) fn draw_move_tag(&self, f: &mut Pen, t: &Tokens, bar: &Bar, x: f32, across: f32) {
        let text = self.move_tag_text(bar);
        let tip = self.rail_tip(bar);
        let mut lines: Vec<TagLine> = tip.iter().flat_map(|(tip, _)| tip_lines(t, tip)).collect();
        lines.extend(text.split(" · ").map(|s| (s, t.accent_ink, t.accent, None)));
        hang_tags(f, across, x, &lines);
    }

    /// The rail-button guidance for `bar` when it is a rail button of the core: the tip for where it is now and the stations to
    /// aim at, which the lanes mark while it moves.
    pub(super) fn rail_tip(&self, bar: &Bar) -> Option<(Tip, Vec<f64>)> {
        let id = bar.part();
        if bar.pod.is_some() || !matches!(self.rocket.radial(id)?.kind, RadialKind::RailButton { .. }) {
            return None;
        }
        let site = Site::of(self.rocket, self.scene.marks.map(|m| m.cg), Some(id))?;
        Some((Tip::new(&site, (bar.start + bar.end) / 2.0, self.units), site.aims()))
    }

    /// Faint dotted lines through every lane at the stations to aim for, while a rail button is placed or moved.
    pub(super) fn draw_rail_aims(&self, f: &mut Pen, t: &Tokens, axis: &Axis, foot: f32, aims: &[f64]) {
        for &aim in aims {
            vline(f, axis.px(aim), RULER_H, foot, dotted(t.ok.scale_alpha(0.55)));
        }
    }

    pub(super) fn move_tag_text(&self, bar: &Bar) -> String {
        let len = |m: f64| ui::with_unit(m, Quantity::Length, self.units);
        let mut text = format!("{} from tip", len(bar.start));
        if let Some((fore, aft)) = bar.container {
            let (to_fore, to_aft) = (bar.start - fore, aft - bar.end);
            if bar.fin {
                text = format!("{text} · {} from aft", len(to_aft));
            } else if to_fore <= to_aft {
                text = format!("{text} · {} from {} front", len(to_fore), bar.container_word);
            } else {
                text = format!("{text} · {} from {} aft", len(to_aft), bar.container_word);
            }
        }
        text
    }

    /// Where the carried part's ghost is drawn: in its own lane's first sub-row, at the landing station (or under the cursor),
    /// at least two such lines long.
    pub(super) fn ghost_rect(&self, carry: &Carry, axis: &Axis, rows: &[LaneBox], state: &Interaction) -> Option<Rectangle> {
        let lane = lane_of(rows, carry.system)?;
        let start = match (carry.landing, state.cursor) {
            (Some(s), _) => s,
            (None, Some(p)) => axis.station(p.x) - carry.extent / 2.0,
            (None, None) => return None,
        };
        let (y, h) = lane.row(0);
        let (x0, x1) = axis.span(start, start + carry.extent);
        let x1 = x1.max(x0 + 2.0 * LINE_H + 2.0);
        Some(Rectangle { x: x0, y, width: x1 - x0, height: h })
    }

    /// The dashed accent ghost of a carried part in its own lane, with its station tag above it.
    pub(super) fn draw_ghost(&self, f: &mut Pen, t: &Tokens, carry: &Carry, axis: &Axis, rows: &[LaneBox], state: &Interaction) {
        let Some(rect) = self.ghost_rect(carry, axis, rows, state) else { return };
        f.fill_rectangle(rect.position(), rect.size(), t.bg_200);
        f.fill_rectangle(rect.position(), rect.size(), t.accent_soft);
        outline(f, rect, dashed(t.accent));
        // A ghost that starts before the plot (a negative station) keeps its tag clear of the lane-name header.
        let x = rect.x.max(LABEL_W);
        let busy = carry.landing.is_some();
        let text = self.ghost_tag_text(carry, axis, rect);
        let station = (text.as_str(), if busy { t.accent_ink } else { t.ink_faint }, if busy { t.accent } else { t.bg_300 }, None);
        let mut lines: Vec<TagLine> = carry.rail.iter().flat_map(|tip| tip_lines(t, tip)).collect();
        lines.push(station);
        hang_tags(f, rect.y, x, &lines);
    }

    /// The ghost's station tag: its station and, where the landing is known, the margin it would give.
    pub(super) fn ghost_tag_text(&self, carry: &Carry, axis: &Axis, rect: Rectangle) -> String {
        let start = carry.landing.unwrap_or_else(|| axis.station(rect.x));
        let station = ui::with_unit(start, Quantity::Length, self.units);
        match carry.margin {
            Some(margin) => format!("{station} · {margin:.2} cal"),
            None => station,
        }
    }
}

/// One line of a stack of tags: its text, ink, fill and optional edge.
type TagLine<'a> = (&'a str, Color, Color, Option<Color>);

/// The three short lines of the rail-button guidance (where it is, what to do, the aim), edged in `ok` for a good placement and
/// `warn` otherwise: short enough for the narrow lanes pane.
fn tip_lines<'a>(t: &Tokens, tip: &'a Tip) -> [TagLine<'a>; 3] {
    let edge = Some(if tip.good { t.ok } else { t.warn });
    [(&tip.place, t.ink, t.bg_200, edge), (&tip.say, if tip.good { t.ok } else { t.warn }, t.bg_200, edge), (&tip.detail, t.ink_muted, t.bg_200, edge)]
}

/// Tags stacked above `along` (the pixel row of a bar's fore end), left edge at `across`: a live readout beside what is being
/// dragged. Kept below the lane-name header.
fn hang_tags(f: &mut Pen, across: f32, along: f32, lines: &[TagLine]) {
    let n = lines.len();
    for (i, (text, fg, bg, edge)) in lines.iter().enumerate() {
        let y = (along - 11.0 - 16.0 * (n - 1 - i) as f32).max(LABEL_W + 9.0 + 16.0 * i as f32);
        tag(f.screen(), across, y, text, *fg, *bg, *edge, false);
    }
}
