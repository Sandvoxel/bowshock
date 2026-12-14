//! The Station Lanes canvas: draws the ruler, lanes, bars, balance marks and drag feedback, and turns mouse input into [`Message`]s.
//! It works in lane space (see `geometry`) and draws through a [`Pen`]; nothing here edits the document.

mod draw;
mod feedback;
mod input;
mod paint;
mod query;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use bowshock_model::{PartClass, PartId, Rocket, System};
use iced::advanced::text::Alignment;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry};
use iced::{alignment, keyboard, mouse, Point, Rectangle, Renderer, Size, Theme};

use super::edit::End;
use super::geometry::{self, Axis, Framing, Hit, Zone, Zoom, LABEL_W, MAX_ZOOM, RULER_H};
use super::pen::{swap, Pen};
use super::scene::{BarKey, Scene};
use super::Message;
use crate::build::rail::Tip;
use bowshock_app_core::Selection;
use bowshock_ui::theme::{self, MONO, SANS};
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::tip::place as place_tip;
use input::{travel, WHEEL_LINE_PX};
use paint::clipped;

const TEXT_BAR: f32 = 11.5;
const TEXT_SMALL: f32 = 10.5;
/// Movement before a press becomes a drag, px.
const DRAG_SLOP: f32 = 3.0;
/// Two presses this close in time are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// Tallest mass bar in the ruler, px.
const MASS_H: f32 = 16.0;
/// Length of the collapse caret's hit area at the aft end of the ruler.
const CARET_W: f32 = 24.0;
/// Room one line of text (a ruler number) takes along the axis; also the least a carried part's ghost is long, so a 6 mm ring shows.
const LINE_H: f32 = 13.0;
/// Radius of the CG and CP markers in the foot, px, and how far below the tracks their centres are.
const MARK_R: f32 = 3.5;
const MARK_AT: f32 = 9.0;
/// Breadth of the margin bar between the markers, px.
const MARGIN_BAR: f32 = 3.0;
/// How near (along the axis, px) the cursor must be to a marker, or to the CG / CP line through the tracks, to hover it.
const MARK_GRIP: f32 = 6.0;
const LINE_GRIP: f32 = 3.0;
/// What a hover tip's box takes of the panel's breadth besides its text (padding and air), px.
const TIP_ROOM: f32 = 20.0;

/// A part being carried over the lanes (from the parts bin, or an airframe part picked up in the lanes): the ghost bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Carry {
    /// What it is called (`Centering ring`).
    pub name: String,
    /// The lane it belongs in: the ghost is drawn there whatever lane the cursor is over.
    pub system: System,
    /// Length along the axis, metres.
    pub extent: f64,
    /// Whether it is a motor mount: Shift sets its ends flush with the tube's before any other face.
    pub mount: bool,
    /// Station of its fore edge where it would land, if it would.
    pub landing: Option<f64>,
    /// The margin of the rocket as it would be if released here, calibers.
    pub margin: Option<f64>,
    /// The rail-button guidance for where it would land, when it is a rail button.
    pub rail: Option<Tip>,
    /// The stations to aim a rail button at (marked in every lane while it is carried); empty for any other part.
    pub aims: Vec<f64>,
}

/// What the cursor is over.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    Bar(Hit),
    Pod(PartId),
    Separation(usize),
    /// A recovery joint (an index into the scene's joints), by its line or its name.
    Joint(usize),
    /// The CG: its dotted line, or its marker in the foot.
    Cg,
    /// The CP, likewise.
    Cp,
    /// The bar between the CG and CP markers in the foot.
    Margin,
    /// Another configuration's CG (an index into the scene's `other_cgs`).
    CgTick(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Mode {
    #[default]
    Idle,
    /// Button down on a bar, not moved far enough to be a drag.
    Pressed { hit: Hit, at: Point, grab: f64 },
    /// Dragging a part along the length.
    Moving { id: PartId, grab: f64 },
    /// Dragging one end of a part.
    Resizing { id: PartId, end: End },
    /// Button down on a separation line, not moved far enough to be a drag.
    SepPressed { stage: usize, at: Point },
    /// Dragging a separation line along the joints it can take; `last` is the joint (the part just aft of it) it was last put at.
    Separating { stage: usize, last: Option<PartId> },
    /// An airframe part picked up by its bar.
    Carrying { grab: f64 },
    /// Middle button: panning.
    Panning { last: f32 },
}

/// The canvas's own interaction state.
#[derive(Debug, Default)]
pub struct Interaction {
    mode: Mode,
    over: Option<Over>,
    cursor: Option<Point>,
    /// The held modifiers, once the window has reported them (until then the drive script's).
    modifiers: Option<keyboard::Modifiers>,
    gesture_epoch: u64,
    last_click: Option<(Instant, Option<BarKey>)>,
}

impl Interaction {
    /// A drag of the lanes' own is in progress.
    fn dragging(&self) -> bool {
        matches!(self.mode, Mode::Moving { .. } | Mode::Resizing { .. } | Mode::Separating { .. })
    }
}

/// What the canvas draws and reacts to. Built by the lanes' `view` from the document each frame.
pub struct Lanes<'a> {
    /// The bars and marks.
    pub scene: Scene,
    /// The document (for the drag tag's container and the hover tag).
    pub rocket: &'a Rocket,
    /// The user's zoom and pan, or the stretch the viewport shows.
    pub framing: Framing,
    /// The display unit system.
    pub units: UnitSystem,
    /// What is selected (a separation, or the primary part).
    pub selection: Selection,
    /// Every selected part (several in a multi-selection): each bar of one is bracketed.
    pub parts: Vec<PartId>,
    /// The part just dropped or edited and how strong its flash still is (0 to 1).
    pub flash: Option<(PartId, f32)>,
    /// A part carried over the lanes.
    pub carry: Option<Carry>,
    /// The part picked up or carried is a copy (the copy cursor shows).
    pub copy: bool,
    /// Mass shading pinned on with `M`.
    pub pinned: bool,
    /// Only the ruler.
    pub collapsed: bool,
    /// Lane height (28 px at full size).
    pub lane_h: f32,
    /// Modifiers a drive script holds before the window reports any.
    pub drive_modifiers: keyboard::Modifiers,
    pub gesture_epoch: u64,
}

/// Whether `p` is inside the panel `bounds` (lane space, origin at the corner).
fn within(p: Point, bounds: Rectangle) -> bool {
    p.x >= 0.0 && p.y >= 0.0 && p.x <= bounds.width && p.y <= bounds.height
}

/// The lanes behind a shared pointer, so the drive targets can be worked out from the same data the canvas draws.
pub struct Shared<'a>(pub std::rc::Rc<Lanes<'a>>);

impl canvas::Program<Message> for Shared<'_> {
    type State = Interaction;

    fn update(&self, state: &mut Interaction, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        self.0.update(state, event, bounds, cursor)
    }

    fn draw(&self, state: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        self.0.draw(state, renderer, theme, bounds, cursor)
    }

    fn mouse_interaction(&self, state: &Interaction, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        self.0.mouse_interaction(state, bounds, cursor)
    }
}

impl canvas::Program<Message> for Lanes<'_> {
    type State = Interaction;

    fn update(&self, state: &mut Interaction, event: &Event, screen: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        // Lane space: the panel laid on its side.
        let bounds = Rectangle { x: 0.0, y: 0.0, width: screen.height, height: screen.width };
        let axis = self.axis(bounds.width);
        if state.gesture_epoch != self.gesture_epoch {
            state.gesture_epoch = self.gesture_epoch;
            state.mode = Mode::Idle;
            state.last_click = None;
        }
        let pods = self.pod_layout(&axis, bounds.width);
        let rows = self.rows(&pods, bounds.height);
        let local = Self::local(cursor, screen);
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.modifiers = Some(*m);
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.cursor = None;
                (state.over.take().is_some()).then(Action::request_redraw)
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let p = local?;
                state.cursor = Some(p);
                let shift = state.modifiers.unwrap_or(self.drive_modifiers).shift();
                match state.mode {
                    Mode::Idle => {
                        let over = if within(p, bounds) { self.over(&axis, &rows, &pods, p) } else { None };
                        if self.carry.is_some() {
                            return self.carry_at(state, &axis, &rows, p, bounds);
                        }
                        // A tip follows the cursor, so a cursor on something redraws at every step.
                        let changed = over != state.over || over.is_some();
                        state.over = over;
                        changed.then(Action::request_redraw)
                    }
                    Mode::Pressed { hit, at, grab } => {
                        if p.distance(at) < DRAG_SLOP {
                            return None;
                        }
                        let bar = self.scene.bar(hit.key)?;
                        let id = bar.part();
                        match hit.zone {
                            Zone::Body if bar.edit.movable => {
                                if bar.class == Some(PartClass::Axial) && bar.pod.is_none() {
                                    state.mode = Mode::Carrying { grab };
                                    let copy = state.modifiers.unwrap_or(self.drive_modifiers).command();
                                    return Some(Action::publish(if copy { Message::GrabAxialCopy(id, grab) } else { Message::GrabAxial(id, grab) }));
                                }
                                state.mode = Mode::Moving { id, grab };
                                let start = self.start_for(Some(hit.key), axis.station(p.x), grab, &axis, shift);
                                Some(Action::publish(Message::MoveTo { id, start }).and_capture())
                            }
                            Zone::Aft | Zone::Fore => {
                                let end = if hit.zone == Zone::Fore { End::Fore } else { End::Aft };
                                state.mode = Mode::Resizing { id, end };
                                let station = self.edge_station(hit.key, axis.station(p.x), &axis, shift);
                                Some(Action::publish(Message::ResizeTo { id, end, station }).and_capture())
                            }
                            Zone::Body => None,
                        }
                    }
                    Mode::Moving { id, grab } => {
                        let start = self.start_for(Some(BarKey::Part(id)), axis.station(p.x), grab, &axis, shift);
                        Some(Action::publish(Message::MoveTo { id, start }).and_capture())
                    }
                    Mode::Carrying { grab } => {
                        let start = self.carry_start(axis.station(p.x), self.carry.as_ref()?, grab, &axis, shift);
                        Some(Action::publish(Message::CarryAt(start)).and_capture())
                    }
                    Mode::Resizing { id, end } => {
                        let station = self.edge_station(BarKey::Part(id), axis.station(p.x), &axis, shift);
                        Some(Action::publish(Message::ResizeTo { id, end, station }).and_capture())
                    }
                    Mode::SepPressed { stage, at } => {
                        if p.distance(at) < DRAG_SLOP {
                            return None;
                        }
                        state.mode = Mode::Separating { stage, last: None };
                        self.slide_separation(state, &axis, p)
                    }
                    Mode::Separating { .. } => self.slide_separation(state, &axis, p),
                    Mode::Panning { last } => {
                        state.mode = Mode::Panning { last: p.x };
                        let next = axis.panned(p.x - last);
                        Some(Action::publish(self.zoom_message(bounds, next)).and_capture())
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(button)) => {
                let p = local.filter(|&p| within(p, bounds))?;
                if self.carry.is_some() {
                    // A part held with no button down (click to place) is put down by a left press over the lanes.
                    return (*button == mouse::Button::Left).then(|| Action::publish(Message::Place).and_capture());
                }
                match button {
                    mouse::Button::Left => self.press(state, &axis, &rows, &pods, p, bounds.size()),
                    mouse::Button::Right => {
                        let hit = geometry::hit(&self.scene, &rows, &axis, p).map(|h| h.key);
                        match (hit, geometry::lane_at(&rows, p.y)) {
                            (Some(key), _) => Some(Action::publish(Message::PartMenu(key)).and_capture()),
                            (None, Some(lane)) if p.x >= LABEL_W => Some(
                                Action::publish(Message::Menu { at: swap(p), system: lane.lane.system, station: axis.station(p.x), size: screen.size() })
                                    .and_capture(),
                            ),
                            _ => None,
                        }
                    }
                    mouse::Button::Middle => {
                        state.mode = Mode::Panning { last: p.x };
                        Some(Action::capture())
                    }
                    _ => None,
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. }) => {
                match std::mem::take(&mut state.mode) {
                    Mode::Moving { .. } | Mode::Resizing { .. } => {
                        state.last_click = None;
                        Some(Action::publish(Message::EditCancel).and_capture())
                    }
                    Mode::Separating { .. } => Some(Action::publish(Message::SeparationEnd(false)).and_capture()),
                    Mode::Pressed { .. } => {
                        state.last_click = None;
                        Some(Action::capture())
                    }
                    _ => None,
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(button)) => match (button, state.mode) {
                (mouse::Button::Left, Mode::Separating { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::publish(Message::SeparationEnd(true)).and_capture())
                }
                (mouse::Button::Left, Mode::SepPressed { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::capture())
                }
                (mouse::Button::Left, Mode::Moving { id, .. }) => {
                    state.mode = Mode::Idle;
                    // A free fin released on a group's bar asks to rejoin it; anywhere else the move just ends.
                    let group = local.and_then(|p| self.rejoin_target(&axis, &rows, p, id));
                    let message = group.map_or(Message::EditEnd, |group| Message::DropOnGroup { part: id, group });
                    Some(Action::publish(message).and_capture())
                }
                (mouse::Button::Left, Mode::Resizing { .. } | Mode::Carrying { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::publish(Message::EditEnd).and_capture())
                }
                (mouse::Button::Left, Mode::Pressed { hit, .. }) => {
                    state.mode = Mode::Idle;
                    matches!(hit.key, BarKey::Motor { config, .. } if self.rocket.active_config_id() == config)
                        .then(|| Action::publish(Message::OpenConfigMenu).and_capture())
                }
                (mouse::Button::Left, Mode::Idle) if self.carry.is_some() => {
                    // A part from the bin released over the lanes lands (or, with no landing, goes back).
                    local.filter(|&p| within(p, bounds)).map(|_| Action::publish(Message::EditEnd).and_capture())
                }
                (mouse::Button::Middle, Mode::Panning { .. }) => {
                    state.mode = Mode::Idle;
                    Some(Action::capture())
                }
                _ => None,
            },
            Event::Mouse(mouse::Event::WheelScrolled { .. } | mouse::Event::PinchGesture { .. }) => {
                if self.scene.bars.is_empty() {
                    return None;
                }
                let p = local.filter(|&p| within(p, bounds))?;
                let fit = Axis::fit(bounds.width, self.scene.length);
                let zoomed = axis.ppm.abs() > fit.ppm.abs() * 1.001;
                let held = state.modifiers.unwrap_or(self.drive_modifiers);
                // Zoomed in, the wheel (or a two-finger scroll) travels along the rocket; a pinch, or the wheel with Ctrl / ⌘, zooms.
                // At the whole-rocket fit there is nowhere to travel, so the wheel zooms in from there.
                let k = match event {
                    Event::Mouse(mouse::Event::PinchGesture { delta, .. }) => bowshock_ui::widgets::pinch::factor(*delta),
                    Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                        let (y, px) = match delta {
                            mouse::ScrollDelta::Lines { y, .. } => (*y, *y * WHEEL_LINE_PX),
                            mouse::ScrollDelta::Pixels { y, .. } => (*y / 40.0, *y),
                        };
                        if y == 0.0 {
                            return None;
                        }
                        if zoomed && !held.control() && !held.logo() {
                            let next = travel(axis, fit, self.scene.length, bounds.width, px);
                            // The 3D view travels the same stretch of the rocket.
                            let along = next.station(0.0) - axis.station(0.0);
                            return Some(Action::publish(Message::Travel(Zoom::between(fit, next), along)).and_capture());
                        }
                        1.15f32.powf(y)
                    }
                    _ => return None,
                };
                // Zoom the axis in force about the cursor; the lanes do not zoom out past the whole rocket.
                let min = fit.ppm.abs();
                let next = axis.zoomed(k, p.x, min, fit.ppm.abs() * MAX_ZOOM);
                Some(Action::publish(self.zoom_message(bounds, next)).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, state: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let screen = bounds.size();
        // Lane space: the panel laid on its side.
        let size = Size::new(screen.height, screen.width);
        // Text is drawn over all the shapes of its geometry layer, so what must cover text (short bars, the lane-name header over
        // bars that scrolled under it) is a layer of its own.
        let (mut base_frame, mut thin_frame, mut over_frame, mut column_frame) =
            (Frame::new(renderer, screen), Frame::new(renderer, screen), Frame::new(renderer, screen), Frame::new(renderer, screen));
        let (mut base, mut thin, mut over, mut column) = (Pen(&mut base_frame), Pen(&mut thin_frame), Pen(&mut over_frame), Pen(&mut column_frame));
        let axis = self.axis(size.width);
        let pods = self.pod_layout(&axis, size.width);
        let rows = self.rows(&pods, size.height);
        let unit = *Quantity::Length.unit_for(self.units);
        let busy = self.shading(state);

        // The hover tip is placed first: text of a lower layer shows through a shape of a higher one, so the ruler's numbers keep
        // out of its box, and the box keeps out of the strip above the nose.
        let below_header = Rectangle { x: 0.0, y: LABEL_W, width: screen.width, height: (screen.height - LABEL_W).max(1.0) };
        let hover = match (self.hover_tip(state, &pods, screen.width - TIP_ROOM), state.cursor) {
            (Some(tip), Some(p)) if !(state.dragging() || self.carry.is_some()) => {
                let at = swap(p);
                Some((place_tip(at, tip.size(), below_header), at, tip))
            }
            _ => None,
        };

        // Background: the panel, the ruler strip and the foot.
        base.fill_rectangle(Point::ORIGIN, size, t.bg_200);
        base.fill_rectangle(Point::ORIGIN, Size::new(size.width, RULER_H), t.bg_100);
        self.draw_ruler(&mut base, t, &axis, &unit, size, busy, hover.as_ref().map(|(rect, ..)| *rect));
        if self.scene.bars.is_empty() && self.carry.is_none() {
            if !self.collapsed {
                let mid = Point::new(LABEL_W + (size.width - LABEL_W) * 0.5, RULER_H + (size.height - RULER_H) * 0.5);
                base.text("No parts yet", mid, t.ink_faint, 11.0, SANS, Alignment::Center, alignment::Vertical::Center);
            }
        } else if !self.collapsed {
            self.draw_lanes(&mut base, &mut thin, &mut over, t, &axis, &rows, &pods, state, size);
        }

        // The collapse caret at the aft end of the ruler: pointing out while the lanes are open, in when only the ruler shows.
        let (cx, cy) = (size.width - CARET_W / 2.0, RULER_H / 2.0);
        let tip = if self.collapsed { -2.0 } else { 2.0 };
        // The kit's panel has no caret at rest: it appears while the cursor is over the lanes (or the lanes are collapsed).
        if self.collapsed || cursor.is_over(bounds) {
            column.fill_polygon(&[Point::new(cx - 4.0, cy - tip), Point::new(cx + 4.0, cy - tip), Point::new(cx, cy + tip)], t.ink_faint);
        }

        // The strip above the nose sits over everything that scrolled under it: the unit, and the name of the selection.
        column.fill_rectangle(Point::ORIGIN, Size::new(LABEL_W, size.height), t.bg_100);
        column.fill_rectangle(Point::new(LABEL_W - 1.0, 0.0), Size::new(1.0, size.height), t.line_100);
        column.fill_rectangle(Point::new(0.0, RULER_H - 1.0), Size::new(size.width, 1.0), t.line_100);
        let heading = unit.symbol.to_uppercase();
        column.text(&heading, Point::new(LABEL_W / 2.0, RULER_H / 2.0), t.ink_faint, 10.0, MONO, Alignment::Center, alignment::Vertical::Center);
        if let Some(name) = self.selection_name() {
            let room = size.height - RULER_H - 8.0;
            column.text(
                &clipped(&name, room, TEXT_BAR, SANS),
                Point::new(LABEL_W / 2.0, RULER_H + 6.0),
                t.ink,
                TEXT_BAR,
                SANS,
                Alignment::Left,
                alignment::Vertical::Center,
            );
        }
        // The hover tip is the last thing drawn: it covers every layer and stays inside the panel.
        if let Some((_, at, tip)) = hover {
            tip.draw(column.screen(), t, at, below_header);
        }
        vec![base_frame.into_geometry(), thin_frame.into_geometry(), over_frame.into_geometry(), column_frame.into_geometry()]
    }

    fn mouse_interaction(&self, state: &Interaction, _bounds: Rectangle, _cursor: mouse::Cursor) -> mouse::Interaction {
        match (state.mode, state.over) {
            (Mode::Carrying { .. }, _) if self.copy => mouse::Interaction::Copy,
            _ if self.copy && self.carry.is_some() => mouse::Interaction::Copy,
            (Mode::Moving { .. } | Mode::Carrying { .. } | Mode::Separating { .. }, _) => mouse::Interaction::Grabbing,
            (Mode::Resizing { .. }, _) => mouse::Interaction::ResizingHorizontally,
            (Mode::Panning { .. }, _) => mouse::Interaction::Grabbing,
            _ if self.carry.is_some() => mouse::Interaction::Grabbing,
            (_, Some(Over::Bar(Hit { zone: Zone::Fore | Zone::Aft, .. }))) => mouse::Interaction::ResizingHorizontally,
            (_, Some(Over::Bar(_))) => mouse::Interaction::Grab,
            (_, Some(Over::Separation(_))) => mouse::Interaction::Grab,
            (_, Some(Over::Joint(_) | Over::Pod(_))) => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}
