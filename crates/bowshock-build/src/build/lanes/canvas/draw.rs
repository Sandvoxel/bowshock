//! Painting the lanes canvas: ruler, tracks, bars, groups, pod brackets and the balance marks.

use bowshock_model::{PartClass, PartId, System};
use iced::advanced::text::Alignment;
use iced::widget::canvas::{Path, Stroke};
use iced::{alignment, Color, Point, Rectangle, Size};

use super::paint::{dashed, dotted, faded, glyph_bounds, lane_colors, link, outline, recovery_glyph, tag, vline};
use super::{Interaction, Lanes, Mode, Over};
use super::{CARET_W, LINE_H, MARGIN_BAR, MARK_AT, MARK_R, MASS_H, TEXT_SMALL};
use crate::build::lanes::geometry::{self, Axis, LaneBox, LABEL_W, RULER_H};
use crate::build::lanes::pen::{swap, Pen};
use crate::build::lanes::pods::{self, PodLayout};
use crate::build::lanes::scene::{Bar, BarKey, Group, MASS_BIN};
use bowshock_app_core::Selection;
use bowshock_ui::theme::MONO;
use bowshock_ui::tokens::Tokens;
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;

/// Right edge of the ruler's numbers: clear of the 3 px ticks, with room for four digits.
const NUMBER_RIGHT: f32 = RULER_H - 6.0;

impl Lanes<'_> {
    /// The ruler down the left edge: a mass profile while shading is on, ticks (longer at the numbered ones) with their numbers
    /// hung below them. Stage names are not on it (they cannot be set across a ruler this narrow): hover a separation to read them.
    pub(super) fn draw_ruler(&self, f: &mut Pen, t: &Tokens, axis: &Axis, unit: &bowshock_ui::units::Unit, size: Size, busy: bool, avoid: Option<Rectangle>) {
        // Mass shading: a faint bar chart per 50 mm behind the ticks.
        if busy && !self.scene.mass.is_empty() {
            let max = self.scene.mass.iter().copied().fold(0.0f32, f32::max).max(1e-6);
            for (i, &m) in self.scene.mass.iter().enumerate() {
                let (a, b) = (axis.px(i as f64 * MASS_BIN), axis.px((i + 1) as f64 * MASS_BIN));
                let (left, right) = (a.min(b), a.max(b));
                let h = (m / max * MASS_H).max(if m > 0.0 { 1.0 } else { 0.0 });
                f.fill_rectangle(Point::new(left + 1.0, RULER_H - 1.0 - h), Size::new((right - left - 1.0).max(1.0), h), t.ink_muted.scale_alpha(0.28));
            }
        }
        for tick in geometry::ticks(axis, LABEL_W, size.width, unit) {
            let x = tick.x.floor();
            f.fill_rectangle(Point::new(x, RULER_H - 1.0 - tick.height), Size::new(1.0, tick.height), t.ink_faint);
            if let Some(label) = &tick.label {
                // The number hangs below its tick, right-aligned in the ruler column (on the screen: `x` runs down).
                let number = Rectangle { x: 0.0, y: x + 2.0, width: NUMBER_RIGHT, height: LINE_H };
                let under_glyph = self.scene.joints.iter().any(|j| glyph_bounds(axis.px(j.station), j.tethered).intersects(&number));
                if x + 2.0 + LINE_H < size.width - CARET_W && !under_glyph && !avoid.is_some_and(|a| a.intersects(&number)) {
                    f.text(label, Point::new(x + 2.0, NUMBER_RIGHT), t.ink_muted, TEXT_SMALL, MONO, Alignment::Right, alignment::Vertical::Top);
                }
            }
        }
    }

    pub(super) fn draw_lanes<'a>(
        &self,
        base: &mut Pen<'a>,
        thin: &mut Pen<'a>,
        over: &mut Pen<'a>,
        t: &Tokens,
        axis: &Axis,
        rows: &[LaneBox],
        pods: &PodLayout,
        state: &Interaction,
        size: Size,
    ) {
        let foot = geometry::tracks_end(rows);
        let f = &mut *base;

        // The tracks: a faint wash of each system's colour with a hairline under it.
        for lane in rows {
            let (_, edge) = lane_colors(t, lane.lane.system);
            let wash = edge.scale_alpha(0.07);
            f.fill_rectangle(Point::new(LABEL_W, lane.y), Size::new(size.width - LABEL_W, lane.h), wash);
            f.fill_rectangle(Point::new(LABEL_W, lane.y + lane.h - 1.0), Size::new(size.width - LABEL_W, 1.0), t.line_100);
        }

        // Faint dotted rules between sub-rows.
        for lane in rows {
            for sub in 1..lane.lane.subs {
                let y = lane.y + (geometry::BAR_GAP + geometry::SUB_PITCH * sub as f32) * lane.k - 1.0;
                f.line(Point::new(LABEL_W, y.floor() + 0.5), Point::new(size.width, y.floor() + 0.5), dotted(t.line_200));
            }
        }

        // Separation lines run through every lane (and the ruler); one can be selected but not dragged.
        for sep in &self.scene.seps {
            let selected = self.selection == Selection::Separation(sep.stage);
            let color = if selected { t.accent } else { t.line_200 };
            vline(f, axis.px(sep.station), 0.0, foot, dashed(color));
        }

        // Recovery joints: a dashed line in the recovery colour across the tracks, with a canopy over it in the ruler (and a cord
        // when the pieces stay tied).
        for (i, joint) in self.scene.joints.iter().enumerate() {
            let lit = state.over == Some(Over::Joint(i)) || self.parts.contains(&joint.select) || self.parts.contains(&joint.aft);
            let x = axis.px(joint.station);
            let color = if lit { t.sys_recovery } else { t.sys_recovery.scale_alpha(0.75) };
            vline(f, x.floor() + 0.5, RULER_H, foot, dashed(color));
            recovery_glyph(f, x.floor() + 0.5, color, joint.tethered);
        }

        // Harness lines, then bars: other configurations' motors, regular bars, then short ones on top.
        for h in &self.scene.harness {
            if let Some(lane) = geometry::lane_of(rows, System::Recovery) {
                let (y, bar_h) = lane.row(h.sub);
                let (a, b) = (axis.px(h.from), axis.px(h.to));
                let y = (y + bar_h / 2.0).floor() + 0.5;
                f.line(Point::new(a, y), Point::new(b, y), dotted(t.sys_recovery));
            }
        }
        self.draw_groups(f, t, rows, axis, state);
        self.draw_pod_lines(f, t, rows, pods);
        let moving = if let Mode::Moving { id, .. } | Mode::Resizing { id, .. } = state.mode { Some(id) } else { None };
        for i in geometry::paint_order(&self.scene) {
            let bar = &self.scene.bars[i];
            if let Some(rect) = geometry::bar_rect(bar, rows, axis) {
                let target: &mut Pen<'a> = if bar.thin { &mut *thin } else { &mut *f };
                self.draw_bar(target, t, moving, bar, rect);
            }
        }

        // Drag feedback.
        let f = over;
        self.draw_pod_labels(f, t, rows, pods);
        // The part under the cursor is outlined.
        if let Some(rect) = Self::hot_key(state).and_then(|k| self.scene.bar(k)).and_then(|b| geometry::bar_rect(b, rows, axis)) {
            let grown = Rectangle { x: rect.x - 1.0, y: rect.y - 1.0, width: rect.width + 2.0, height: rect.height + 2.0 };
            outline(f, grown, Stroke::default().with_color(t.ink).with_width(1.5));
        }
        let moving = match state.mode {
            Mode::Moving { id, .. } | Mode::Resizing { id, .. } => self.scene.part_bar(id),
            _ => None,
        };
        if let Some(bar) = moving {
            if matches!(state.mode, Mode::Moving { .. }) && bar.class == Some(PartClass::Internal) {
                if let Some((a, b)) = bar.container {
                    for wall in [a, b] {
                        vline(f, axis.px(wall), RULER_H, foot, dashed(t.ink_muted));
                    }
                }
            }
            if let Some(rect) = geometry::bar_rect(bar, rows, axis) {
                let x = rect.x;
                vline(f, x, RULER_H, rect.y, Stroke::default().with_color(t.accent).with_width(1.0));
                if let Some((_, aims)) = self.rail_tip(bar) {
                    self.draw_rail_aims(f, t, axis, foot, &aims);
                }
                self.draw_move_tag(f, t, bar, x, rect.y);
            }
        }
        if let Some(carry) = &self.carry {
            self.draw_rail_aims(f, t, axis, foot, &carry.aims);
            self.draw_ghost(f, t, carry, axis, rows, state);
        }

        // CG and CP run through every lane as dotted lines and stand in the foot as markers, a bar of the margin's colour between
        // them; their numbers are in the hover tips.
        if let Some(marks) = self.scene.marks {
            let (cg_x, cp_x) = (axis.px(marks.cg), axis.px(marks.cp));
            let (line_end, mid) = (foot + MARK_AT, foot + MARK_AT);
            // Where they were, faint, while a change is previewed.
            if let Some((was_cg, was_cp)) = self.scene.was {
                for (station, color) in [(was_cg, t.cg), (was_cp, t.cp)] {
                    vline(f, axis.px(station), RULER_H, line_end, dotted(color.scale_alpha(0.3)));
                }
            }
            vline(f, cg_x, RULER_H, line_end, dotted(t.cg));
            vline(f, cp_x, RULER_H, line_end, dotted(t.cp));
            let (left, right) = (cg_x.min(cp_x), cg_x.max(cp_x));
            let margin = if state.over == Some(Over::Margin) { MARGIN_BAR + 2.0 } else { MARGIN_BAR };
            // A margin that runs off the plot (a CP far aft or fore) stops at the plot's edges, clear of the name header.
            let (left, right) = (left.max(LABEL_W), right.min(size.width));
            f.fill_rectangle(Point::new(left, mid - margin / 2.0), Size::new((right - left).max(1.0), margin), self.margin_color(t, marks.margin));
            let size = |over: Over| if state.over == Some(over) { MARK_R + 1.5 } else { MARK_R };
            f.screen().fill(&Path::circle(swap(Point::new(cg_x, mid)), size(Over::Cg)), t.cg);
            let ring = Path::circle(swap(Point::new(cp_x, mid)), size(Over::Cp));
            f.screen().fill(&ring, t.bg_200);
            f.screen().stroke(&ring, Stroke::default().with_color(t.cp).with_width(1.5));
        }
        for other in &self.scene.other_cgs {
            vline(f, axis.px(other.cg), foot + 2.0, foot + MARK_AT * 2.0 - 2.0, Stroke::default().with_color(t.cg.scale_alpha(0.6)).with_width(1.0));
        }

        // Dragging a separation: every joint it can move to, and the live station.
        if let Mode::Separating { stage, .. } = state.mode {
            for joint in self.rocket.separation_joints(stage) {
                let x = axis.px(joint.station);
                vline(f, x, RULER_H, foot, dotted(t.accent.scale_alpha(0.6)));
                f.polygon_filled(
                    &[Point::new(x, RULER_H - 11.0), Point::new(x + 4.5, RULER_H - 6.5), Point::new(x, RULER_H - 2.0), Point::new(x - 4.5, RULER_H - 6.5)],
                    t.bg_100,
                    Stroke::default().with_color(t.accent).with_width(1.0),
                );
            }
            if let Some(sep) = self.scene.seps.iter().find(|s| s.stage == stage) {
                let words = format!("SEPARATION · {}", ui::bare(sep.station, Quantity::Length, self.units));
                tag(f.screen(), RULER_H + 6.0, axis.px(sep.station) + 12.0, &words, t.ink, t.bg_300, Some(t.accent), false);
            }
        }

        // A free part carried onto a group's bar: the bar it would rejoin is outlined and named.
        if let (Mode::Moving { id, .. }, Some(p)) = (state.mode, state.cursor) {
            let target = self.rejoin_target(axis, rows, p, id).and_then(|g| self.scene.bars.iter().find(|b| b.key == BarKey::Part(g)));
            if let Some((bar, rect)) = target.and_then(|b| geometry::bar_rect(b, rows, axis).map(|r| (b, r))) {
                outline(
                    f,
                    Rectangle { x: rect.x - 2.0, y: rect.y - 2.0, width: rect.width + 4.0, height: rect.height + 4.0 },
                    Stroke::default().with_color(t.accent).with_width(2.0),
                );
                let at = swap(p);
                tag(
                    f.screen(),
                    at.x + 10.0,
                    (at.y - 14.0).max(LABEL_W + 8.0),
                    &format!("Release to rejoin {}", bar.name),
                    t.ink,
                    t.bg_300,
                    Some(t.accent),
                    false,
                );
            }
        }
    }

    pub(super) fn draw_bar(&self, f: &mut Pen, t: &Tokens, moving: Option<PartId>, bar: &Bar, rect: Rectangle) {
        let dim = |c: Color| faded(c, bar.dropped);
        let (fill, edge) = lane_colors(t, bar.system);
        let selected = self.parts.contains(&bar.part()) && !bar.alt;
        let dragging = moving == Some(bar.part()) && !bar.alt;
        let edge_color = dim(if selected {
            t.accent
        } else if bar.alt {
            edge.scale_alpha(0.55)
        } else {
            edge
        });
        if dragging {
            // A part being moved: the dashed accent outline over a faint accent wash.
            f.fill_rectangle(rect.position(), rect.size(), t.bg_200);
            f.fill_rectangle(rect.position(), rect.size(), t.accent_soft);
            outline(f, rect, dashed(t.accent));
        } else if bar.alt || bar.dashed {
            // Another configuration's motor, or a shock cord: a dashed outline with no fill.
            outline(f, rect, dashed(edge_color));
        } else {
            f.fill_rectangle(rect.position(), rect.size(), dim(fill));
            outline(f, rect, Stroke::default().with_color(edge_color).with_width(1.0));
        }
        if let (Some(bay), false) = (self.rocket.bay(bar.part()), bar.alt) {
            // A bay's closed ends, as a bulkhead shows: a solid stripe at the end of the coupler, its plug's thickness (at least 3 px).
            let per_metre = rect.width / bar.extent().max(1e-9) as f32;
            for (end, at_fore) in [(bay.fore, true), (bay.aft, false)] {
                if !end.closed {
                    continue;
                }
                let w = (end.plug() as f32 * per_metre).clamp(3.0, rect.width / 2.0);
                let x = if at_fore { rect.x } else { rect.x + rect.width - w };
                f.fill_rectangle(Point::new(x, rect.y), Size::new(w, rect.height), dim(edge));
            }
        }
        if selected {
            // Corner brackets, never a fill.
            let (x0, x1, y0, y1) = (rect.x - 4.0, rect.x + rect.width + 4.0, rect.y - 4.0, rect.y + rect.height + 4.0);
            let s = Stroke::default().with_color(t.accent).with_width(2.0);
            for (x, dx) in [(x0 + 1.0, 6.0), (x1 - 1.0, -6.0)] {
                f.stroke_lines(&[Point::new(x + dx, y0 + 1.0), Point::new(x, y0 + 1.0), Point::new(x, y1 - 1.0), Point::new(x + dx, y1 - 1.0)], s);
            }
        }
        if let Some((_, level)) = self.flash.filter(|&(id, _)| bar.part() == id && !bar.alt) {
            // A part just dropped or edited: its bar flashes once, an accent wash and outline fading with the viewport's.
            f.fill_rectangle(rect.position(), rect.size(), t.accent_soft.scale_alpha(level));
            outline(f, rect, Stroke::default().with_color(t.accent.scale_alpha(level)).with_width(2.0));
        }
        if bar.warn {
            f.fill_rectangle(Point::new(rect.x + rect.width + 3.0, rect.y + rect.height / 2.0 - 3.0), Size::new(6.0, 6.0), dim(t.warn));
        }
    }
    /// The pixel box of a group: its members' bars across the lanes they stand in, a little outside them.
    pub(super) fn group_rect(&self, group: &Group, rows: &[LaneBox], axis: &Axis) -> Option<Rectangle> {
        let rects: Vec<Rectangle> = self
            .scene
            .bars
            .iter()
            .filter(|b| !b.alt && !b.shoulder && matches!(b.key, BarKey::Part(id) if group.members.contains(&id)))
            .filter_map(|b| geometry::bar_rect(b, rows, axis))
            .collect();
        let first = *rects.first()?;
        let (x0, y0, x1, y1) = rects.iter().fold((first.x, first.y, first.x + first.width, first.y + first.height), |a, r| {
            (a.0.min(r.x), a.1.min(r.y), a.2.max(r.x + r.width), a.3.max(r.y + r.height))
        });
        let x0 = (x0 - 3.0).max(LABEL_W);
        Some(Rectangle { x: x0, y: y0 - 3.0, width: (x1 + 3.0 - x0).max(1.0), height: y1 - y0 + 6.0 })
    }

    /// Whether the cursor is on a member of `group`.
    pub(super) fn group_hovered(&self, group: &Group, state: &Interaction) -> bool {
        matches!(state.over, Some(Over::Bar(hit)) if group.members.contains(&hit.key.part()))
    }

    /// The assembly instances: a soft rounded band behind the members' bars (hovering a member names it). The band is accent at a
    /// low alpha, stronger while the instance is selected or hovered.
    pub(super) fn draw_groups(&self, f: &mut Pen, t: &Tokens, rows: &[LaneBox], axis: &Axis, state: &Interaction) {
        for group in &self.scene.groups {
            let Some(rect) = self.group_rect(group, rows, axis) else { continue };
            let selected = group.members.iter().any(|m| self.parts.contains(m));
            let hot = selected || self.group_hovered(group, state);
            let dropped = self.scene.dropped_from.is_some_and(|from| group.start >= from - 1e-6);
            let band = Rectangle { x: rect.x + 0.5, y: rect.y + 0.5, width: (rect.width - 1.0).max(1.0), height: rect.height - 1.0 };
            let edge = if selected {
                t.accent
            } else if hot {
                t.accent.scale_alpha(0.6)
            } else {
                t.accent.scale_alpha(0.3)
            };
            f.rounded(
                band,
                4.0,
                faded(t.accent.scale_alpha(if hot { 0.12 } else { 0.06 }), dropped),
                Stroke::default().with_color(faded(edge, dropped)).with_width(1.0),
            );
        }
    }

    /// The bracket that ties a pod's parts in one lane together: a thin line beside their bars (on the lane's left) with a tick
    /// at each end, `accent` while the pod is selected.
    pub(super) fn draw_pod_lines(&self, f: &mut Pen, t: &Tokens, rows: &[LaneBox], pods: &PodLayout) {
        for (s, _) in &pods.pods {
            let Some(lane) = geometry::lane_of(rows, s.system) else { continue };
            let row_y = lane.row(s.row).0;
            let color = faded(if self.parts.contains(&s.id) { t.accent } else { t.ink_muted }, s.dropped);
            let y = (row_y - 2.0).floor() + 0.5;
            let stroke = Stroke::default().with_color(color).with_width(1.0);
            f.line(Point::new(s.x0.max(LABEL_W), y), Point::new(s.x1, y), stroke);
            for x in [s.x0, s.x1] {
                if x >= LABEL_W {
                    vline(f, x - 0.5, y, row_y + 2.0, stroke);
                }
            }
        }
    }

    /// The chip of each pod bracket (the link glyph; hovering it says `Pod ×2`), where [`pods::layout`] put it: beside the
    /// bracket's ends, or along it, or in another row of the lane; never left out.
    pub(super) fn draw_pod_labels(&self, f: &mut Pen, t: &Tokens, rows: &[LaneBox], pods: &PodLayout) {
        for (s, tag) in &pods.pods {
            let Some(lane) = geometry::lane_of(rows, s.system) else { continue };
            let (row_y, row_h) = lane.row(tag.row);
            let mid = row_y + row_h / 2.0;
            let ink = faded(if self.parts.contains(&s.id) { t.accent } else { t.ink_muted }, s.dropped);
            let rect = Rectangle { x: tag.x, y: mid - pods::TAG_H / 2.0, width: tag.w, height: pods::TAG_H };
            f.fill_rectangle(rect.position(), rect.size(), t.bg_200);
            outline(f, rect, Stroke::default().with_color(faded(t.line_200, s.dropped)).with_width(1.0));
            link(f, Point::new(tag.x + tag.w / 2.0 - 3.0, mid - 4.5), ink);
        }
    }
}
