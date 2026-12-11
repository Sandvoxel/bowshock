//! Mouse input of the lanes canvas: presses, drags, snapping and wheel travel.

use std::time::Instant;

use bowshock_model::{PartClass, PartId};
use iced::widget::canvas::Action;
use iced::{mouse, Point, Rectangle, Size};

use super::{Carry, Interaction, Lanes, Mode, Over};
use super::{CARET_W, DOUBLE_CLICK};
use crate::build::lanes::edit::{self, SNAP_PX};
use crate::build::lanes::geometry::{self, Axis, LaneBox, Zoom, LABEL_W, RULER_H};
use crate::build::lanes::pen::swap;
use crate::build::lanes::pods::PodLayout;
use crate::build::lanes::scene::BarKey;
use crate::build::lanes::Message;

/// Metres a Shift-snap reaches: `SNAP_PX` on the screen.
fn snap_tolerance(axis: &Axis) -> f64 {
    f64::from(SNAP_PX / axis.ppm.abs().max(1e-3))
}

/// Pixels the lanes travel per wheel notch when zoomed in.
pub(super) const WHEEL_LINE_PX: f32 = 48.0;

/// `axis` moved `dy` px along the rocket (positive: towards the nose), stopping where the nose or the tail reaches the edge the
/// whole-rocket `fit` puts it at, so the rocket never scrolls out of the panel.
pub(super) fn travel(axis: Axis, fit: Axis, length: f64, width: f32, dy: f32) -> Axis {
    let ends = |a: &Axis| {
        let (n, t) = (a.px(0.0), a.px(length));
        (n.min(t), n.max(t))
    };
    let (lo, hi) = ends(&fit);
    let (lo, hi) = (lo.min(width), hi.max(0.0));
    let next = axis.panned(dy);
    let (a, b) = ends(&next);
    // The rocket's first pixel may not come below the fit's, nor its last above the fit's.
    let fix = if a > lo {
        lo - a
    } else if b < hi {
        hi - b
    } else {
        0.0
    };
    next.panned(fix)
}

impl Lanes<'_> {
    /// The cursor in lane space (transposed), if it is anywhere.
    pub(super) fn local(cursor: mouse::Cursor, bounds: Rectangle) -> Option<Point> {
        cursor.position().map(|p| swap(Point::new(p.x - bounds.x, p.y - bounds.y)))
    }

    /// The station of the fore edge a bar being dragged gets: the cursor minus where on the bar it was grabbed, snapped to faces
    /// with Shift (a motor mount first to the ends of its tube).
    pub(super) fn start_for(&self, key: Option<BarKey>, station: f64, grab: f64, axis: &Axis, shift: bool) -> f64 {
        let start = station - grab;
        let Some(bar) = key.and_then(|k| self.scene.bar(k)) else { return start };
        if !shift {
            return start;
        }
        let tolerance = snap_tolerance(axis);
        edit::snap_span(start, bar.extent(), &edit::flush_ends(self.rocket, bar.part()), &self.scene.faces(Some(bar.key)), tolerance)
    }

    pub(super) fn zoom_message(&self, bounds: Rectangle, next: Axis) -> Message {
        let fit = Axis::fit(bounds.width, self.scene.length);
        Message::SetZoom(Zoom::between(fit, next))
    }

    /// A separation line being dragged with the cursor at `p`: the nearest eligible joint, published when it changes.
    pub(super) fn slide_separation(&self, state: &mut Interaction, axis: &Axis, p: Point) -> Option<Action<Message>> {
        let Mode::Separating { stage, last } = state.mode else { return None };
        let nearest =
            self.rocket.separation_joints(stage).into_iter().min_by(|a, b| (axis.px(a.station) - p.x).abs().total_cmp(&(axis.px(b.station) - p.x).abs()))?;
        let aft = nearest.between.1;
        if last == Some(aft) {
            return Some(Action::capture());
        }
        state.mode = Mode::Separating { stage, last: Some(aft) };
        Some(Action::publish(Message::SeparationTo(stage, Some(aft))).and_capture())
    }

    /// The station an end being dragged lands on: the cursor, snapped to faces with Shift.
    pub(super) fn edge_station(&self, key: BarKey, station: f64, axis: &Axis, shift: bool) -> f64 {
        if !shift {
            return station;
        }
        let tolerance = snap_tolerance(axis);
        let flush = self.scene.bar(key).map(|b| edit::flush_ends(self.rocket, b.part())).unwrap_or_default();
        edit::snap_edge(station, &flush, &self.scene.faces(Some(key)), tolerance)
    }

    /// A carried part over the lanes: where it would land with the cursor here.
    pub(super) fn carry_at(&self, state: &mut Interaction, axis: &Axis, rows: &[LaneBox], p: Point, bounds: Rectangle) -> Option<Action<Message>> {
        let inside = p.x >= LABEL_W && p.x <= bounds.width && geometry::lane_at(rows, p.y).is_some();
        let carry = self.carry.as_ref()?;
        let start = self.carry_start(axis.station(p.x), carry, carry.extent / 2.0, axis, state.modifiers.unwrap_or(self.drive_modifiers).shift());
        inside.then(|| Action::publish(Message::CarryAt(start)))
    }

    /// Where a carried part's fore edge is with the cursor at `station` having grabbed it `grab` from its fore edge; Shift
    /// snaps either of its faces to a face of the rocket.
    pub(super) fn carry_start(&self, station: f64, carry: &Carry, grab: f64, axis: &Axis, shift: bool) -> f64 {
        let start = station - grab;
        if !shift {
            return start;
        }
        let tolerance = snap_tolerance(axis);
        let flush = if carry.mount { edit::flush_ends_at(self.rocket, carry.extent, start) } else { Vec::new() };
        edit::snap_span(start, carry.extent, &flush, &self.scene.faces(None), tolerance)
    }

    /// A left press: selects what is under the cursor and starts a possible drag.
    pub(super) fn press(&self, state: &mut Interaction, axis: &Axis, rows: &[LaneBox], pods: &PodLayout, p: Point, size: Size) -> Option<Action<Message>> {
        let (bounds_width, tracks) = (size.width, geometry::tracks_end(rows));
        let now = Instant::now();
        let double = |key: Option<BarKey>| state.last_click.is_some_and(|(at, k)| k == key && now.duration_since(at) <= DOUBLE_CLICK);
        if p.y < RULER_H && p.x >= bounds_width - CARET_W {
            return Some(Action::publish(Message::ToggleCollapsed).and_capture());
        }
        // The separation line is also taken in the ruler, where no bar is in the way.
        if p.y < RULER_H {
            if let Some(stage) = self.separation_at(axis, p, tracks) {
                state.last_click = None;
                state.mode = Mode::SepPressed { stage, at: p };
                return Some(Action::publish(Message::SelectSeparation(stage)).and_capture());
            }
        }
        if p.y < RULER_H {
            let was = double(None);
            state.last_click = Some((now, None));
            return was.then(|| Action::publish(Message::ResetView).and_capture());
        }
        if p.x < LABEL_W {
            return None;
        }
        // A pod's `Pod ×N` tag or its bracket selects the pod set.
        if let Some(id) = pods.hit(rows, p) {
            state.last_click = None;
            return Some(Action::publish(Message::Select(Some(BarKey::Part(id)))).and_capture());
        }
        match self.over(axis, rows, pods, p) {
            // The CG and CP markers only answer a hover.
            Some(Over::Cg | Over::Cp | Over::Margin | Over::CgTick(_)) => None,
            Some(Over::Bar(hit)) => {
                // Shift-click or Cmd/Ctrl-click adds the part to the selection (or removes it): no drag starts.
                let held = state.modifiers.unwrap_or(self.drive_modifiers);
                if held.shift() || held.command() || held.control() {
                    state.last_click = None;
                    return Some(Action::publish(Message::Toggle(hit.key)).and_capture());
                }
                let was = double(Some(hit.key));
                state.last_click = Some((now, Some(hit.key)));
                let bar = self.scene.bar(hit.key)?;
                let grab = axis.station(p.x) - bar.start;
                state.mode = Mode::Pressed { hit, at: p, grab };
                let message = if was { Message::Focus(bar.part()) } else { Message::Select(Some(hit.key)) };
                Some(Action::publish(message).and_capture())
            }
            Some(Over::Joint(i)) => {
                state.last_click = None;
                let part = self.scene.joints.get(i)?.select;
                Some(Action::publish(Message::Select(Some(BarKey::Part(part)))).and_capture())
            }
            Some(Over::Separation(stage)) => {
                state.last_click = None;
                state.mode = Mode::SepPressed { stage, at: p };
                Some(Action::publish(Message::SelectSeparation(stage)).and_capture())
            }
            _ => {
                state.last_click = None;
                Some(Action::publish(Message::Select(None)).and_capture())
            }
        }
    }

    /// The radial group a free part `part` dragged to `p` would rejoin: the bar of another radial part of the same family under
    /// the cursor (the dragged bar itself follows the cursor, so it is skipped).
    pub(super) fn rejoin_target(&self, axis: &Axis, rows: &[LaneBox], p: Point, part: PartId) -> Option<PartId> {
        self.scene.bars.iter().filter(|b| !b.alt).find_map(|b| {
            let BarKey::Part(group) = b.key else { return None };
            let candidate = group != part && b.class == Some(PartClass::Radial) && self.rocket.can_rejoin(part, group);
            (candidate && geometry::bar_rect(b, rows, axis)?.contains(p)).then_some(group)
        })
    }
}
