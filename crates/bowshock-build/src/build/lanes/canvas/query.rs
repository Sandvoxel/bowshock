//! What is under the cursor in the lanes canvas: hover tips, hit-testing and the drive-script targets.

use iced::{widget, Color, Point, Rectangle, Size};

use super::paint::clipped;
use super::{Interaction, Lanes, Over};
use super::{LINE_GRIP, MARK_GRIP};
use crate::build::lanes::geometry::{self, Axis, LaneBox, Zone, FOOT, LABEL_W, RULER_H};
use crate::build::lanes::pods::{self, PodLayout};
use crate::build::lanes::scene::{describe, BarKey};
use bowshock_app_core::Selection;
use bowshock_ui::theme::{SANS, SANS_MEDIUM};
use bowshock_ui::tokens::{Tokens, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::target;
use bowshock_ui::widgets::tip::Tip as HoverTip;

impl Lanes<'_> {
    /// The axis in force for a canvas `width` px wide.
    pub fn axis(&self, width: f32) -> Axis {
        let len = if self.scene.length > 0.0 { self.scene.length } else { 1.0 };
        self.framing.axis(width, len)
    }

    /// The pod brackets and their tags for this axis (which may add a row to a lane for a tag with nowhere else to go).
    pub(super) fn pod_layout(&self, axis: &Axis, width: f32) -> PodLayout<'_> {
        if self.collapsed {
            return PodLayout { lanes: Vec::new(), pods: Vec::new() };
        }
        pods::layout(&self.scene, axis, width)
    }

    pub(super) fn rows(&self, pods: &PodLayout, height: f32) -> Vec<LaneBox> {
        if self.collapsed {
            Vec::new()
        } else {
            geometry::rows(&pods.lanes, height, self.lane_h)
        }
    }

    /// The colour of the margin readout: ok, marginal or unstable.
    pub(super) fn margin_color(&self, t: &Tokens, margin: f64) -> Color {
        let bands = self.rocket.stability_bands();
        if margin >= bands.stable {
            t.ok
        } else if margin >= bands.marginal {
            t.warn
        } else {
            t.err
        }
    }

    pub(super) fn separation_at(&self, axis: &Axis, p: Point, tracks_end: f32) -> Option<usize> {
        if p.x < LABEL_W || p.y > tracks_end {
            return None;
        }
        self.scene.seps.iter().find(|s| (axis.px(s.station) - p.x).abs() <= 4.0).map(|s| s.stage)
    }

    /// Whether the mass shading is on: while something is dragged, on the CG, or pinned.
    pub(super) fn shading(&self, state: &Interaction) -> bool {
        self.pinned || self.carry.is_some() || state.dragging() || state.over == Some(Over::Cg)
    }

    /// The part under the cursor: its bar is outlined.
    pub(super) fn hot_key(state: &Interaction) -> Option<BarKey> {
        match state.over {
            Some(Over::Bar(hit)) => Some(hit.key),
            _ => None,
        }
    }

    /// The name of the selection, for the strip above the nose: the part, `N parts`, or the separation.
    pub(super) fn selection_name(&self) -> Option<String> {
        if self.parts.len() > 1 {
            return Some(format!("{} parts", self.parts.len()));
        }
        match self.selection {
            Selection::Part(id) => self.scene.part_bar(id).map(|b| b.name.clone()),
            Selection::Separation(_) => Some("Separation".to_string()),
            Selection::Parked(_) => None,
            Selection::None => None,
        }
    }

    /// What the cursor is over, as a hover tip: the name and what the thing is, with its numbers. A canvas tip does not wrap, so
    /// every line the document supplies is cut to `room` px (the panel is narrow).
    pub(super) fn hover_tip(&self, state: &Interaction, pods: &PodLayout, room: f32) -> Option<HoverTip> {
        let len = |metres: f64| ui::with_unit(metres, Quantity::Length, self.units);
        let title = |text: &str| clipped(text, room, TEXT_BODY, SANS_MEDIUM);
        let line = |text: &str| clipped(text, room, TEXT_LABEL, SANS);
        Some(match state.over? {
            Over::Bar(hit) => {
                let bar = self.scene.bar(hit.key)?;
                let d = describe(bar, self.rocket);
                let mut tip = HoverTip::new(title(&d.name)).line(line(&d.what));
                if let Some(group) = self.scene.groups.iter().find(|g| g.members.contains(&bar.part())) {
                    tip = tip.line(line(&format!("In {}", group.label())));
                }
                tip
            }
            Over::Pod(id) => {
                let (span, _) = pods.pods.iter().find(|(s, _)| s.id == id)?;
                HoverTip::new(title(span.label)).line("Click to select the set")
            }
            Over::Separation(stage) => {
                let sep = self.scene.seps.iter().find(|s| s.stage == stage)?;
                HoverTip::new("Stage separation").line(line(&format!("{} | {}", sep.upper, sep.lower))).row("Station", len(sep.station))
            }
            Over::Joint(i) => {
                let joint = self.scene.joints.get(i)?;
                let tip = HoverTip::new("Separates").row("When", joint.when.clone());
                let tip = match &joint.by {
                    Some(by) => tip.row("By", by.clone()),
                    None => tip,
                };
                tip.line(if joint.tethered { "Tied by a cord" } else { "Not tied" })
            }
            Over::Cg => HoverTip::new("Centre of gravity").row("Station", len(self.scene.marks?.cg)),
            Over::Cp => HoverTip::new("Centre of pressure").row("Station", len(self.scene.marks?.cp)),
            Over::Margin => HoverTip::new("Static margin").row("Margin", format!("{:.2} cal", self.scene.marks?.margin)),
            Over::CgTick(i) => {
                let other = self.scene.other_cgs.get(i)?;
                HoverTip::new(title(&other.name)).line("Its centre of gravity").row("Station", len(other.cg))
            }
        })
    }

    /// What the cursor at `p` is over in the foot, the strip below the tracks where the CG and the CP stand as markers (with the
    /// margin between them) and the other configurations' CGs as ticks.
    pub(super) fn foot_at(&self, axis: &Axis, tracks: f32, p: Point) -> Option<Over> {
        if p.y > tracks + FOOT {
            return None;
        }
        if let Some(i) = self.scene.other_cgs.iter().position(|o| (axis.px(o.cg) - p.x).abs() <= 3.0) {
            return Some(Over::CgTick(i));
        }
        let marks = self.scene.marks?;
        let (cg, cp) = (axis.px(marks.cg), axis.px(marks.cp));
        let (to_cg, to_cp) = ((cg - p.x).abs(), (cp - p.x).abs());
        match (to_cg <= MARK_GRIP, to_cp <= MARK_GRIP) {
            (true, true) => Some(if to_cg <= to_cp { Over::Cg } else { Over::Cp }),
            (true, false) => Some(Over::Cg),
            (false, true) => Some(Over::Cp),
            _ => (p.x > cg.min(cp) && p.x < cg.max(cp)).then_some(Over::Margin),
        }
    }

    /// The CG or CP line through the tracks under `p`, where no bar is in the way.
    pub(super) fn line_at(&self, axis: &Axis, p: Point) -> Option<Over> {
        let marks = self.scene.marks?;
        if p.x < LABEL_W || p.y < RULER_H {
            return None;
        }
        let (to_cg, to_cp) = ((axis.px(marks.cg) - p.x).abs(), (axis.px(marks.cp) - p.x).abs());
        match (to_cg <= LINE_GRIP, to_cp <= LINE_GRIP) {
            (true, true) => Some(if to_cg <= to_cp { Over::Cg } else { Over::Cp }),
            (true, false) => Some(Over::Cg),
            (false, true) => Some(Over::Cp),
            _ => None,
        }
    }

    pub(super) fn over(&self, axis: &Axis, rows: &[LaneBox], pods: &PodLayout, p: Point) -> Option<Over> {
        if self.collapsed || rows.is_empty() {
            return None;
        }
        let tracks = geometry::tracks_end(rows);
        if p.y >= tracks {
            return self.foot_at(axis, tracks, p);
        }
        if let Some(hit) = geometry::hit(&self.scene, rows, axis, p) {
            return Some(Over::Bar(hit));
        }
        if let Some(id) = pods.hit(rows, p) {
            return Some(Over::Pod(id));
        }
        if let Some(stage) = self.separation_at(axis, p, tracks) {
            return Some(Over::Separation(stage));
        }
        if p.x >= LABEL_W {
            if let Some(i) = self.scene.joints.iter().position(|j| (axis.px(j.station) - p.x).abs() <= 4.0) {
                return Some(Over::Joint(i));
            }
        }
        self.line_at(axis, p)
    }

    /// The bars as drive targets (`click lane "Body tube"`) in a `screen`-sized canvas: names lose count and copies (`Fin set ×3 (A, C)` is
    /// `Fin set`), repeats are `#2`, resize edges `:fore` / `:aft`. A target is the middle of the bar or the nearest spot no other bar covers.
    pub fn drive_targets(&self, screen: Size) -> Vec<(widget::Id, Rectangle)> {
        // Lane space: the panel laid on its side.
        let (width, height) = (screen.height, screen.width);
        let axis = self.axis(width);
        let pods = self.pod_layout(&axis, width);
        let rows = self.rows(&pods, height);
        // A spot of `rect` (lane space) at `along` of its length, as the 1 px wide screen rectangle a press there is at.
        let spot = |rect: Rectangle, along: f32| {
            let at = Point::new(rect.x + rect.width * along, rect.y + rect.height / 2.0);
            (at, Rectangle { x: rect.y, y: at.x - 0.5, width: rect.height, height: 1.0 })
        };
        let lands = |at: Point, key: BarKey, zone: Zone| geometry::hit(&self.scene, &rows, &axis, at).is_some_and(|h| h.key == key && h.zone == zone);
        let mut seen: Vec<(&str, usize)> = Vec::new();
        let mut out = Vec::new();
        for bar in &self.scene.bars {
            let Some(rect) = geometry::bar_rect(bar, &rows, &axis) else { continue };
            let name = bar.name.split(" ×").next().unwrap_or(&bar.name);
            let nth = match seen.iter_mut().find(|(n, _)| *n == name) {
                Some((_, n)) => {
                    *n += 1;
                    *n
                }
                None => {
                    seen.push((name, 1));
                    1
                }
            };
            let named = if nth == 1 { name.to_string() } else { format!("{name}#{nth}") };
            let mut push = |suffix: &str, zone: Zone, spots: &[(Rectangle, f32)]| {
                let found = spots.iter().map(|&(r, along)| spot(r, along)).find(|&(at, _)| lands(at, bar.key, zone));
                if let Some((_, screen_rect)) = found {
                    out.push((target::id(target::LANE, &format!("{named}{suffix}")), screen_rect));
                }
            };
            push("", Zone::Body, &[0.5, 0.3, 0.7, 0.15, 0.85, 0.05, 0.95].map(|along| (rect, along)));
            if rect.width >= 20.0 {
                // The zones `geometry::hit` finds: the left edge is the fore end unless the axis is flipped.
                let edge = geometry::EDGE_W.min(rect.width / 3.0);
                let (left, right) = if axis.ppm < 0.0 { (Zone::Aft, Zone::Fore) } else { (Zone::Fore, Zone::Aft) };
                let name_of = |zone| if zone == Zone::Fore { ":fore" } else { ":aft" };
                if bar.edit.resize_fore {
                    push(name_of(left), left, &[(Rectangle { width: edge, ..rect }, 0.5)]);
                }
                if bar.edit.resize_aft {
                    push(name_of(right), right, &[(Rectangle { x: rect.x + rect.width - edge, width: edge, ..rect }, 0.5)]);
                }
            }
        }
        out
    }
}
