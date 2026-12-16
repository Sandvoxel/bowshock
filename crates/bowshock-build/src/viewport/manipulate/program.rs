//! Canvas program for [`Overlay`]: pointer/keyboard input handling and selection/handle rendering.

use super::super::assembly::tag;
use super::super::carry::Carry;
use super::super::handles;
use super::super::labels::Request;
use super::super::pick::{self, Pick};
use super::super::Message;
use super::paint::{brackets, dashed, drag_verb, draw_note, handle_shape, label, label_in};
use super::{Carried, Drag, Edit, Hover, Live, Overlay, Press, Selection, State, DOUBLE, SLOP};
use bowshock_model::Dim;
use bowshock_ui::theme;
use bowshock_ui::tokens::TEXT_LABEL;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Stroke};
use iced::{keyboard, mouse, Point, Rectangle, Renderer, Theme};
use std::time::Instant;

/// How near (px) a carried coupler must come to one of its snap points for Shift to catch it.
const COUPLER_SNAP_PX: f32 = 12.0;

fn edit(e: Edit) -> Option<Action<Message>> {
    Some(Action::publish(Message::Edit(e)).and_capture())
}

impl Overlay<'_> {
    /// Forgets a carry once the app has put it back (Esc, or the parts bin).
    fn sync_carry(&self, state: &mut State) {
        if let Some(carried) = state.carry.as_mut() {
            if self.hand.lifted == Some(carried.carry.id) {
                carried.confirmed = true;
            } else if carried.confirmed {
                state.carry = None;
            }
        }
    }

    /// Tracks right-button press/release in place to open a part's context menu without capturing orbit drags.
    fn track_right_click(&self, state: &mut State, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                state.right = cursor
                    .position_in(bounds)
                    .filter(|_| state.drag.is_none() && state.carry.is_none())
                    .map(|at| Press { at, target: pick::pick_inside(self.rocket, &self.camera, at, bounds.size(), self.shown_inside()) });
                None
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let (Some(press), Some(at)) = (&state.right, cursor.position_in(bounds)) {
                    if at.distance(press.at) > SLOP {
                        state.right = None;
                    }
                }
                None
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)) => {
                state.right.take().and_then(|p| p.target).map(|pick| Action::publish(Message::PartMenu(pick)))
            }
            _ => None,
        }
    }

    fn handle_modifiers(&self, state: &mut State, modifiers: keyboard::Modifiers, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        state.modifiers = Some(modifiers);
        // Alt and Shift change what shows; re-run a live drag so the snap follows the key.
        if let Some(mut drag) = state.drag.take() {
            let at = cursor.position().map(|p| Point::new(p.x - bounds.x, p.y - bounds.y));
            let out = at.and_then(|at| self.drag_to(&mut drag, at, modifiers));
            state.drag = Some(drag);
            return Some(out.map_or_else(Action::request_redraw, |e| Action::publish(Message::Edit(e))));
        }
        Some(Action::request_redraw())
    }

    fn handle_key(&self, state: &mut State, key: &keyboard::Key, text: Option<&str>) -> Option<Action<Message>> {
        use keyboard::key::Named;
        if matches!(key, keyboard::Key::Named(Named::Escape)) && state.carry.is_some() {
            state.carry = None;
            return edit(Edit::Cancel);
        }
        let drag = state.drag.as_mut()?;
        match key {
            keyboard::Key::Named(Named::Escape) => {
                state.drag = None;
                edit(Edit::Cancel)
            }
            keyboard::Key::Named(Named::Enter) => {
                let (id, dim) = (drag.id, drag.placed.spec.dim);
                let value = self.parse(dim, &drag.typed);
                state.drag = None;
                match value {
                    Some(v) => edit(Edit::Commit(id, dim, v)),
                    None => edit(Edit::End),
                }
            }
            keyboard::Key::Named(Named::Backspace) => {
                drag.typed.pop();
                Some(Action::request_redraw().and_capture())
            }
            _ => {
                let typed = text.unwrap_or("");
                if !matches!(drag.placed.spec.dim, Dim::Vertex(_)) && typed.chars().all(|c| c.is_ascii_digit() || ".-+*/ ".contains(c)) && !typed.is_empty() {
                    drag.typed.push_str(typed);
                    return Some(Action::request_redraw().and_capture());
                }
                None
            }
        }
    }

    fn handle_press(&self, state: &mut State, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        let size = bounds.size();
        let at = cursor.position_in(bounds)?;
        // A part held with no button down (click to place) is put down where it is by a left press.
        if self.hand.click && state.carry.take().is_some() {
            return edit(Edit::End);
        }
        let modifiers = state.modifiers.unwrap_or(self.drive_modifiers);
        let vis = self.visible(size, modifiers);
        if let Some(h) = self.handle_at(at, size, modifiers) {
            let id = self.selected?;
            let now = Instant::now();
            let dim = h.spec.dim;
            if state.last_handle.is_some_and(|(t, i, d)| i == id && d == dim && now.duration_since(t) < DOUBLE) {
                state.last_handle = None;
                state.drag = None;
                return match dim {
                    Dim::Vertex(i) => edit(Edit::RemoveVertex(id, i)),
                    _ => edit(Edit::Focus(dim)),
                };
            }
            state.last_handle = Some((now, id, dim));
            let base = self.rocket.instance_dim(id, self.instance, dim).unwrap_or(0.0);
            let base_vertex = if let Dim::Vertex(i) = dim { self.rocket.vertex(id, i).unwrap_or((0.0, 0.0)) } else { (0.0, 0.0) };
            state.drag = Some(Drag {
                id,
                placed: h,
                base,
                base_vertex,
                from: at,
                targets: self.rocket.snap_targets(id, dim),
                typed: String::new(),
                last: None,
                live: Live { value: base, caught: None, limit: None },
            });
            let nose = self.rocket.part(id).is_some_and(|p| p.kind.name() == "Nose cone");
            return edit(Edit::Begin(id, drag_verb(dim, nose)));
        }
        // A double-click on an edge of the selected freeform fin adds a vertex there.
        if let Some((id, after, (z, h))) = self.edge_at(at, &vis) {
            let now = Instant::now();
            if state.last_edge.is_some_and(|(t, i, a)| i == id && a == after && now.duration_since(t) < DOUBLE) {
                state.last_edge = None;
                return edit(Edit::AddVertex(id, after, z, h));
            }
            state.last_edge = Some((now, id, after));
        }
        if let Some((pod, chip, _)) = self.pod_chip(size) {
            if chip.contains(at) {
                return Some(Action::publish(Message::Select(Some(Pick::Radial { id: pod, instance: 0 }))).and_capture());
            }
        }
        let target = pick::pick_inside(self.rocket, &self.camera, at, size, self.shown_inside());
        state.press = Some(Press { at, target });
        // An airframe part of the core pressed here is held where it was pressed if the press becomes a pick-up.
        let held = match target {
            Some(Pick::Axial(id)) if self.rocket.pod_of(id).is_none() => {
                pick::axis_station(&self.camera, at, size).zip(self.rocket.part_station(id)).map(|(z, fore)| (id, z - fore))
            }
            _ => None,
        };
        Some(match held {
            Some((id, hold)) => Action::publish(Message::Held(id, hold)).and_capture(),
            None => Action::capture(),
        })
    }

    fn handle_move(&self, state: &mut State, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        let size = bounds.size();
        let at = cursor.position().map(|p| Point::new(p.x - bounds.x, p.y - bounds.y))?;
        let modifiers = state.modifiers.unwrap_or(self.drive_modifiers);
        if let Some(mut drag) = state.drag.take() {
            let out = if drag.typed.is_empty() { self.drag_to(&mut drag, at, modifiers) } else { None };
            state.drag = Some(drag);
            return Some(out.map_or_else(|| Action::request_redraw().and_capture(), |e| Action::publish(Message::Edit(e)).and_capture()));
        }
        if let Some(carried) = state.carry.as_mut() {
            let step = pick::step(modifiers, self.snap_step);
            let mut landing = pick::axis_station(&self.camera, at, size).and_then(|z| carried.carry.landing(self.rocket, z, step));
            // Shift snaps a motor mount flush with an end of its tube, or a coupler 50/50 / centred within 12 px.
            if modifiers.shift() {
                let tolerance = f64::from(COUPLER_SNAP_PX / self.camera.scale.max(1e-3));
                landing = landing.map(|l| carried.carry.snap_shift(self.rocket, l, tolerance));
            }
            let place = landing.filter(|l| l.fits).map(|l| (carried.carry.id, l.parent, l.offset)).filter(|p| carried.placed != Some(*p));
            carried.landing = landing;
            return Some(match place {
                Some(p) => {
                    carried.placed = Some(p);
                    Action::publish(Message::Edit(Edit::Place(p.0, p.1, p.2)))
                }
                None => Action::request_redraw(),
            });
        }
        if let Some(press) = &state.press {
            if at.distance(press.at) <= SLOP {
                return None;
            }
            let (target, from) = (press.target, press.at);
            state.press = None;
            return match target? {
                Pick::Internal(id) => {
                    let carry = Carry::new(self.rocket, id, pick::axis_station(&self.camera, from, size)?)?;
                    state.carry = Some(Carried { carry, landing: None, placed: None, confirmed: false });
                    let copy = modifiers.command();
                    Some(Action::publish(Message::Edit(if copy { Edit::CarryCopy(id) } else { Edit::Carry(id) })))
                }
                pick if modifiers.command() => Some(Action::publish(Message::GrabCopy(pick)).and_capture()),
                pick => Some(Action::publish(Message::Grab(pick)).and_capture()),
            };
        }
        let hover = cursor.position_in(bounds).map_or(Hover::None, |p| self.hover_at(p, size, modifiers));
        (hover != self.hover).then(|| Action::publish(Message::Hover(hover)))
    }

    fn handle_release(&self, state: &mut State) -> Option<Action<Message>> {
        if state.drag.take().is_some() {
            return edit(Edit::End);
        }
        if state.carry.is_some() {
            // Placing by clicking, the part stays in hand after the release: the next press puts it down.
            if self.hand.click {
                return None;
            }
            state.carry = None;
            return edit(Edit::End);
        }
        let press = state.press.take()?;
        let modifiers = state.modifiers.unwrap_or(self.drive_modifiers);
        let message = match press.target {
            Some(pick) if modifiers.shift() || modifiers.command() || modifiers.control() => Message::Toggle(pick),
            target => Message::Select(target),
        };
        Some(Action::publish(message).and_capture())
    }

    /// Dashed brackets on radial siblings and other pod copies, plus the pod-selection chip.
    fn draw_siblings(&self, frame: &mut Frame, t: &bowshock_ui::tokens::Tokens, id: bowshock_model::PartId, selection: &Option<Selection>, size: iced::Size) {
        if let Some(Selection::Radial { radial, .. }) = selection {
            let (rocket, camera) = self.selected.and_then(|id| self.frame_of(id)).unwrap_or((self.rocket, &self.camera));
            let own = self.instance.min(radial.angles().len() - 1);
            for i in (0..radial.angles().len()).filter(|i| *i != own) {
                if let Some(sibling) = pick::placement(rocket, radial, i) {
                    brackets(frame, pick::radial_bounds(camera, size, &radial.effective(i).kind, sibling), t.accent.scale_alpha(0.7), true);
                }
            }
        }
        if let Some(view) = self.pod.as_ref().filter(|v| self.rocket.pod_of(id).is_some_and(|p| p.id == v.pod)) {
            for k in 1..view.cameras.len() {
                if let Some(b) = self.bounds_in(&view.sub, &view.cameras[k], id, size) {
                    brackets(frame, b, t.accent.scale_alpha(0.7), true);
                }
            }
            if let Some((_, chip, text)) = self.pod_chip(size) {
                frame.fill_rectangle(chip.position(), chip.size(), t.bg_000);
                frame.stroke_rectangle(chip.position(), chip.size(), Stroke::default().with_color(t.accent).with_width(1.0));
                label(frame, &text, Point::new(chip.x + 6.0, chip.y + 4.0 + TEXT_LABEL), t.accent, t.bg_000);
            }
        }
    }
}

impl canvas::Program<Message> for Overlay<'_> {
    type State = State;

    fn update(&self, state: &mut State, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        self.sync_carry(state);
        if let Some(action) = self.track_right_click(state, event, bounds, cursor) {
            return Some(action);
        }
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => self.handle_modifiers(state, *modifiers, bounds, cursor),
            Event::Keyboard(keyboard::Event::KeyPressed { key, text, .. }) => self.handle_key(state, key, text.as_deref()),
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => self.handle_press(state, bounds, cursor),
            Event::Mouse(mouse::Event::CursorMoved { .. }) => self.handle_move(state, bounds, cursor),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => self.handle_release(state),
            _ => None,
        }
    }

    fn draw(&self, state: &State, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let size = bounds.size();
        let mut frame = Frame::new(renderer, size);
        let cursor =
            self.cursor.map(|c| Point::new(c.x - bounds.x, c.y - bounds.y)).filter(|c| (0.0..=size.width).contains(&c.x) && (0.0..=size.height).contains(&c.y));
        let modifiers = state.modifiers.unwrap_or(self.drive_modifiers);
        let all = modifiers.alt() || self.profile;
        if let (Some(carried), Some(at)) = (&state.carry, cursor) {
            self.draw_carry(&mut frame, t, carried, at);
        }

        let selection = self.selection();
        let Some(id) = self.selected else {
            self.draw_hover(&mut frame, t, cursor);
            return vec![frame.into_geometry()];
        };
        if !self.also.is_empty() {
            self.draw_multi(&mut frame, t, size);
            self.draw_hover(&mut frame, t, cursor);
            return vec![frame.into_geometry()];
        }
        let tag_text = self.tag_text(id, &selection);
        self.draw_siblings(&mut frame, t, id, &selection, size);
        let Some(b) = self.bounds_of_selection(size) else {
            return vec![frame.into_geometry()];
        };
        brackets(&mut frame, b, t.accent, false);
        if state.carry.is_some() {
            return vec![frame.into_geometry()];
        }

        let vis = self.visible(size, modifiers);
        let hovered = self.hover.handle().filter(|dim| state.drag.is_none() && vis.placed.iter().any(|p| p.spec.dim == *dim));
        let plan = self.plan(id, &tag_text, b, size, &vis, hovered);
        let engaged = state.drag.is_some() || self.hover.handle().is_some() || self.hover.part() == Some(id) || cursor.is_some_and(|c| b.contains(c));
        if engaged {
            label_in(&mut frame, t, &tag_text, plan.tag, t.accent);
        }
        let inset = vis.inset.as_ref().filter(|ins| engaged || modifiers.alt() || cursor.is_some_and(|c| ins.panel.contains(c)));
        if let Some(ins) = inset {
            self.draw_inset(&mut frame, t, id, ins, &vis, &plan.inset);
        }
        let active = state.drag.as_ref().map(|d| d.placed.spec.dim);
        for p in vis.placed.iter().filter(|p| inset.is_some() || !handles::in_inset(&p.spec)) {
            let live = active == Some(p.spec.dim);
            handle_shape(&mut frame, t, p, live, self.hover.handle() == Some(p.spec.dim));
        }
        for l in &plan.side {
            if let Some((from, to)) = Request::leader(vis.placed[l.handle].at, l.rect) {
                dashed(&mut frame, from, to, t.line_200, true);
            }
            label_in(&mut frame, t, &l.text, l.rect, t.ink_muted);
        }
        if state.drag.is_none() && !all && self.rocket.radial(id).is_some_and(|r| r.kind.is_fin()) {
            draw_note(&mut frame, t, size, "Hold Alt for the aft view · fin cant", "Hold Alt for aft view");
        }

        if let Some(drag) = &state.drag {
            self.draw_drag(&mut frame, t, drag, &vis, modifiers);
        } else if let (Some(dim), Some(c)) = (self.hover.handle(), cursor) {
            let labelled = plan.side.iter().chain(&plan.inset).any(|l| vis.placed[l.handle].spec.dim == dim);
            if let (Some(v), true, false) = (self.rocket.instance_dim(id, self.instance, dim), vis.placed.iter().any(|p| p.spec.dim == dim), labelled) {
                let name = self.rocket.dim_label(id, dim);
                tag(&mut frame, c, 0.0, &format!("{name} · {}", self.with_unit(dim, v)), t.ink, t.line_200, t.bg_200);
            }
        } else {
            self.draw_hover(&mut frame, t, cursor);
        }
        vec![frame.into_geometry()]
    }

    // No `mouse_interaction`: a layer that reports a cursor hides the mouse from the layers below it (see
    // `scene::Scene::interaction`), and the model underneath needs the middle button and the wheel.
}
