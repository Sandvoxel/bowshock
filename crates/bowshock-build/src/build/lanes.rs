//! Station Lanes: the upright column beside the viewport that lines every part up by station, one lane per system, with the CG and CP
//! through all of them. Edits go through `ctx.doc` (one undo step per drag); [`State`] and [`Message`] follow `ARCHITECTURE.md`.

mod canvas;
pub mod edit;
pub mod geometry;
pub mod menu;
mod parked;
mod pen;
mod pods;
mod scene;
pub(crate) use scene::remaining_copies;

use crate::build::{BuildCtx, BuildRef};
use std::cell::RefCell;

use bowshock_model::{ParkedId, PartId, System};
use bowshock_sim::from_model::{self, Phase};
use iced::widget::{canvas as canvas_widget, column, container, stack};
use iced::{keyboard, Element, Fill, Point, Size, Task, Widget};

use super::rail;
use crate::drag;
use crate::viewport;
use crate::viewport::pick::{Pick, SurfaceTarget};
use bowshock_app_core::physics::BALANCE_MACH;
use bowshock_app_core::symmetry::Rejoin;
use bowshock_app_core::{Action, Ctx, Request, Selection};
use bowshock_ui::widgets::target;
use canvas::{Carry, Lanes};
pub use edit::End;
use geometry::{Framing, Zoom};
pub use scene::BarKey;
use scene::{Inputs, Marks, OtherCg, Scene};

/// The lanes pane's width when the Build screen opens (the user can drag it).
pub const DEFAULT_W: f32 = 160.0;

/// Station Lanes' messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// A click: select the part of a bar (a motor selects its mount), or nothing.
    Select(Option<BarKey>),
    /// A Shift-click or Cmd/Ctrl-click on a bar: add its part to the selection, or take it out.
    Toggle(BarKey),
    /// A click on a separation line.
    SelectSeparation(usize),
    /// A separation line dragged: it now sits at the joint just aft of this airframe part. The first one opens the drag's one
    /// undo step.
    SeparationTo(usize, Option<PartId>),
    /// The separation line was released (`true`: keep it as one undo step) or Esc was pressed (`false`: put it back).
    SeparationEnd(bool),
    /// Right-click on a bar: select its part (unless it is already selected) and open the part's context menu.
    PartMenu(BarKey),
    /// A click on the current configuration's motor bar: open the configuration menu.
    OpenConfigMenu,
    /// A double click: select and focus the viewport on the part.
    Focus(PartId),
    /// A bar dragged along the length: its fore edge is now at `start` (station, metres).
    MoveTo {
        /// The part.
        id: PartId,
        /// Station of its fore edge.
        start: f64,
    },
    /// One end of a bar dragged to `station`.
    ResizeTo {
        /// The part.
        id: PartId,
        /// Which end.
        end: End,
        /// Where it is now.
        station: f64,
    },
    /// An airframe part picked up by dragging its bar, grabbed this many metres behind its fore edge.
    GrabAxial(PartId, f64),
    /// The same with Ctrl/Cmd held: a copy of the part is picked up and the part stays.
    GrabAxialCopy(PartId, f64),
    /// A carried part (from the bin, or picked up here) is over the lanes with its fore edge at this station.
    CarryAt(f64),
    /// The button was released: lands a carried part, or ends a move or resize.
    EditEnd,
    /// Escape during an ordinary move or resize: restore the rocket.
    EditCancel,
    /// The button was pressed over the lanes with a part held and no button down (click to place): puts it down on its landing.
    Place,
    /// A free part was released on a symmetry group's bar: offer to rejoin it (the inspector asks whose settings win).
    DropOnGroup {
        /// The free part.
        part: PartId,
        /// The group whose bar it was dropped on.
        group: PartId,
    },
    /// The user zoomed or panned the lanes (the new zoom of the whole-rocket fit). It stays until the viewport's camera next moves.
    SetZoom(Zoom),
    /// The wheel travelled the zoomed lanes along the rocket: their new zoom, and how far (metres, positive towards the tail) the
    /// view moved, which the viewport's camera follows.
    Travel(Zoom, f64),
    /// Back to the whole rocket.
    ResetView,
    /// Right click on empty lane space: open the add menu there.
    Menu {
        /// Where, in the pane (on the screen).
        at: Point,
        /// The lane.
        system: System,
        /// The station clicked.
        station: f64,
        /// Size of the pane, so the menu stays inside it.
        size: Size,
    },
    /// An entry of the add menu.
    Add(usize),
    /// `L`: collapse to the ruler / expand.
    ToggleCollapsed,
    /// `M`: pin the mass shading.
    TogglePinned,
    /// A press on a parked section's ghost bar in the Parked strip: a drag past the slop carries it back, a click selects it.
    ParkedPress(ParkedId),
}

/// Movement (px) before a press on a parked ghost bar becomes a carry.
const PARKED_SLOP: f32 = 4.0;

/// The cached CGs of the other configurations.
#[derive(Debug, Default)]
struct OtherCache {
    key: Option<(u64, Phase, u64)>,
    cgs: Vec<OtherCg>,
}

/// Station Lanes' state.
#[derive(Debug, Default)]
pub struct State {
    pub collapsed: bool,
    pub pinned: bool,
    /// What the lanes show: the user's zoom and pan of the whole-rocket fit, or the stretch of the rocket the viewport shows.
    pub framing: Framing,
    /// The viewport's camera and size the lanes last followed ([`State::follow`]).
    followed: Option<(viewport::Camera, Size)>,
    /// The camera's next move is the lanes' own travel: take it as followed rather than reframing to it (which would undo the
    /// lanes' zoom when it differs from the viewport's).
    led: bool,
    editing: bool,
    gesture_epoch: u64,
    menu: Option<menu::Open>,
    others: RefCell<OtherCache>,
    /// The parked ghost bar pressed and where, until it turns into a carry or a click.
    parked_press: Option<(ParkedId, Option<Point>)>,
}

impl State {
    /// An empty lanes state: the whole rocket, expanded.
    pub fn new() -> Self {
        State::default()
    }

    /// Handles one of the lanes' messages. Edits go through `ctx.doc`; selection through `ctx.selection`.
    pub fn update(&mut self, message: Message, ctx: &mut BuildCtx<'_>) -> Task<Action<Message>> {
        if !matches!(message, Message::Menu { .. } | Message::Add(_)) {
            self.menu = None;
        }
        match message {
            Message::Select(key) => ctx.select_one(key.map(BarKey::part)),
            Message::Toggle(key) => ctx.toggle_part(key.part()),
            Message::SelectSeparation(stage) => ctx.selection = Selection::Separation(stage),
            Message::OpenConfigMenu => return Task::done(Action::Request(Request::ChromeToggleConfigMenu)),
            // A double click selects the part and turns the viewport square-on to it.
            Message::Focus(id) => return Task::done(Action::Request(Request::ViewportFocus(id))),
            Message::MoveTo { id, .. } | Message::ResizeTo { id, .. } | Message::GrabAxial(id, _) | Message::GrabAxialCopy(id, _)
                if crate::assembly::refuse_member(ctx, id) => {}
            Message::MoveTo { id, start } => match edit::refusal(ctx.doc.rocket(), id, start) {
                Some(reason) => ctx.notify(reason),
                None => self.edit_part(ctx, "Move part", |r| edit::move_part(r, id, start)),
            },
            Message::ResizeTo { id, end, station } => self.edit_part(ctx, "Resize part", |r| edit::resize_part(r, id, end, station)),
            Message::GrabAxial(id, grab) => drag::grab(ctx, Pick::Axial(id), Some(grab), false),
            Message::GrabAxialCopy(id, grab) => drag::grab(ctx, Pick::Axial(id), Some(grab), true),
            Message::CarryAt(start) => carry_at(ctx, start),
            Message::SeparationTo(stage, joint) => drag::move_separation(ctx, stage, joint),
            Message::SeparationEnd(commit) => drag::finish_separation(ctx, commit),
            Message::EditEnd => {
                if !self.end_edit(ctx, true) {
                    // A release over the parts bin (a bar can be released anywhere) is the bin drop; else it ends the carry over the lanes.
                    drag::end_carry(ctx, drag::Gesture::Release, if ctx.drag.over_bin { drag::Over::Bin } else { drag::Over::Surface });
                    ctx.doc.seal();
                }
            }
            Message::EditCancel => {
                self.cancel_edit(ctx);
            }
            Message::Place => drag::end_carry(ctx, drag::Gesture::Press, drag::Over::Surface),
            Message::DropOnGroup { part, group } => {
                // The move ended on a group's bar: commit it, then ask (in the inspector) whose settings win.
                self.end_edit(ctx, true);
                if ctx.doc.rocket().can_rejoin(part, group) {
                    ctx.selection = Selection::Part(part);
                    ctx.symmetry.instance = None;
                    ctx.symmetry.rejoin = Some(Rejoin { part, group });
                }
            }
            Message::SetZoom(zoom) => self.framing = Framing::Zoom(zoom),
            Message::Travel(zoom, along) => {
                self.framing = Framing::Zoom(zoom);
                if along != 0.0 {
                    self.led = true;
                    return Task::done(Action::Request(Request::ViewportTravel(along as f32)));
                }
            }
            Message::ResetView => self.framing = Framing::default(),
            Message::PartMenu(key) => {
                let part = key.part();
                if !ctx.selected_parts().contains(&part) {
                    ctx.select_one(Some(part));
                    ctx.symmetry.instance = None;
                }
                return Task::done(Action::Request(Request::OpenPartMenu(part)));
            }
            Message::Menu { at, system, station, size } => self.menu = Some(menu::Open { at, system, station, size }),
            Message::Add(index) => {
                if let Some(open) = self.menu.take() {
                    menu::add(ctx, open.system, open.station, index);
                }
            }
            Message::ToggleCollapsed => self.collapsed = !self.collapsed,
            Message::TogglePinned => self.pinned = !self.pinned,
            Message::ParkedPress(id) => {
                if !ctx.drag.in_hand() {
                    self.parked_press = Some((id, ctx.cursor));
                }
            }
        }
        Task::none()
    }

    /// The cursor moved: a pressed parked ghost bar that has gone past the slop is carried back to the rocket.
    pub fn cursor_moved(&mut self, ctx: &mut BuildCtx<'_>) {
        let at = ctx.cursor;
        let started = self.parked_press.filter(|(_, origin)| matches!((origin, at), (Some(o), Some(at)) if o.distance(at) > PARKED_SLOP)).map(|(id, _)| id);
        if let Some(id) = started {
            self.parked_press = None;
            if drag::start_parked(ctx, id, false) {
                ctx.select_one(None);
            }
        }
    }

    /// The button went up: a pressed parked ghost bar that never became a carry is a click, which selects it.
    pub fn released(&mut self, ctx: &mut BuildCtx<'_>) {
        if let Some((id, _)) = self.parked_press.take() {
            if !ctx.drag.in_hand() {
                ctx.select_one(None);
                ctx.selection = Selection::Parked(id);
            }
        }
    }

    /// Forgets a pressed parked ghost bar (Esc).
    pub fn forget_press(&mut self) {
        self.parked_press = None;
    }

    fn edit_part(&mut self, ctx: &mut Ctx, label: &str, edit: impl FnOnce(&mut bowshock_model::Rocket) -> bool) {
        if !self.editing {
            if ctx.doc.dragging() {
                return;
            }
            ctx.doc.begin_drag(label);
            self.editing = true;
        }
        ctx.doc.drag_update(edit);
    }

    fn end_edit(&mut self, ctx: &mut Ctx, commit: bool) -> bool {
        if !std::mem::take(&mut self.editing) {
            return false;
        }
        ctx.doc.end_drag(commit);
        true
    }

    /// Cancels a lane move or resize, without touching a carry or separation drag.
    pub fn cancel_edit(&mut self, ctx: &mut Ctx) -> bool {
        if !self.end_edit(ctx, false) {
            return false;
        }
        self.gesture_epoch += 1;
        true
    }

    /// The shortcut `key` maps to while the lanes are on screen, if any. Only called for keys no widget handled.
    pub fn on_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, _ctx: &Ctx) -> Option<Message> {
        if !modifiers.is_empty() {
            return None;
        }
        let keyboard::Key::Character(c) = key else { return None };
        match c.as_str() {
            "l" | "L" => Some(Message::ToggleCollapsed),
            "m" | "M" => Some(Message::TogglePinned),
            _ => None,
        }
    }

    /// Follows the viewport: when its camera or size changed since the last call, the lanes show the stretch of the axis it shows (the
    /// whole rocket while it is framed as a fit). A view along the axis, or a camera that has not moved, leaves the lanes' own zoom alone.
    pub fn follow(&mut self, view: &viewport::View) {
        let key = (view.camera(), view.size());
        if self.followed.replace(key) == Some(key) {
            return;
        }
        if std::mem::take(&mut self.led) {
            return;
        }
        if view.framed() {
            self.framing = Framing::default();
        } else if let Some((fore, aft)) = key.0.axis_stations(key.1) {
            self.framing = Framing::Stations { fore, aft };
        }
    }

    /// The CG of every configuration but the current one, from the cache (recomputed when the document or phase changed).
    fn other_cgs(&self, ctx: &Ctx) -> Vec<OtherCg> {
        let rocket = ctx.doc.rocket();
        let key = (ctx.doc.revision(), ctx.physics.phase(), rocket.active_config_id());
        let mut cache = self.others.borrow_mut();
        if cache.key != Some(key) {
            cache.cgs = rocket
                .configurations()
                .iter()
                .filter(|c| c.id != rocket.active_config_id())
                .filter_map(|c| {
                    let mut copy = rocket.clone();
                    copy.select_configuration(c.id);
                    let balance = from_model::balance(&copy, ctx.physics.motors(), ctx.physics.phase(), BALANCE_MACH, 0.0, true).ok()?;
                    Some(OtherCg { name: rocket.configuration_name(c.id).unwrap_or_else(|| c.display_name()), cg: balance.cg })
                })
                .collect();
            cache.key = Some(key);
        }
        cache.cgs.clone()
    }

    /// The names of the bars the lanes would draw now (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn debug_names(&self, ctx: &Ctx) -> Vec<String> {
        self.scene(ctx, None).bars.iter().map(|b| b.name.clone()).collect()
    }

    /// The scene on show: the document's bars with the physics cache's marks.
    pub fn scene(&self, ctx: &Ctx, carry: Option<&Carry>) -> Scene {
        let rocket = ctx.doc.rocket();
        let mut scene = Scene::build(&Inputs {
            rocket,
            stages: ctx.physics.stages(),
            phase: ctx.physics.phase(),
            motors: ctx.physics.motors(),
            units: ctx.settings.units,
            compare: ctx.compare_configs,
        });
        let shown = ctx.shown();
        scene.marks = shown.now.map(|b| Marks { cg: b.cg, cp: b.cp, margin: b.margin_cal });
        scene.was = shown.committed.map(|b| (b.cg, b.cp));
        if ctx.compare_configs {
            scene.other_cgs = self.other_cgs(ctx);
        }
        if let Some(carry) = carry {
            scene.ensure_lane(carry.system);
        }
        scene
    }

    /// The lanes pane: the whole rocket (nose tip to aft end), the stretch of it the viewport shows, or the lanes' own zoom.
    pub fn view<'a>(&'a self, ctx: BuildRef<'a>) -> Element<'a, Message> {
        let carry = carry_of(ctx);
        let scene = self.scene(ctx.core, carry.as_ref());
        let lanes = Lanes {
            scene,
            rocket: ctx.core.doc.rocket(),
            framing: self.framing,
            units: ctx.settings.units,
            selection: ctx.selection,
            parts: ctx.selected_parts(),
            flash: ctx.flash_levels().map(|(id, level, _)| (id, level)),
            carry,
            copy: ctx.drag.copy,
            pinned: self.pinned,
            collapsed: self.collapsed,
            lane_h: geometry::TRACK_H,
            drive_modifiers: ctx.env.drive_modifiers,
            gesture_epoch: self.gesture_epoch,
        };
        let lanes = std::rc::Rc::new(lanes);
        let targets = std::rc::Rc::clone(&lanes);
        let drawing = canvas_widget(canvas::Shared(lanes)).width(Fill).height(Fill).boxed();
        let drawing = target::over(drawing, move |size| targets.drive_targets(size));
        let body: Element<'a, Message> = match (&self.menu, self.collapsed) {
            (Some(open), false) => stack![drawing, menu::view(open, ctx.core)].boxed(),
            _ => drawing.boxed(),
        };
        let body = match parked::strip(ctx) {
            Some(strip) if !self.collapsed => column![container(body).width(Fill).height(Fill), strip].boxed(),
            _ => body,
        };
        container(body).width(Fill).height(Fill).boxed()
    }
}

/// The part carried over the lanes (from the parts bin, or picked up here), as the ghost needs it.
pub fn carry_of(ctx: BuildRef<'_>) -> Option<Carry> {
    let rocket = ctx.doc.rocket();
    let drag = &ctx.drag;
    // The margin of the rocket as it would be if the part were released here.
    let margin = ctx.shown().now.map(|b| b.margin_cal).filter(|_| drag.landing().is_some());
    if let Some(d) = &drag.axial {
        let landing = d.snap.and_then(|n| rocket.stations().get(n).copied());
        return Some(Carry {
            name: d.name.to_string(),
            system: d.kind.system(),
            extent: d.kind.length(),
            mount: false,
            landing,
            margin,
            rail: None,
            aims: Vec::new(),
        });
    }
    if let Some(d) = &drag.radial {
        let landing = d.target.and_then(|t| Some(rocket.part_station(t.parent)? + t.offset));
        let (rail, aims) = rail_of(ctx.core, &d.kind, landing);
        return Some(Carry { name: d.kind.name().to_string(), system: d.kind.system(), extent: d.kind.extent(), mount: false, landing, margin, rail, aims });
    }
    if let Some(d) = &drag.internal {
        let landing = d.target.and_then(|t| Some(rocket.part_station(t.parent)? + t.offset));
        let mount = matches!(d.kind, bowshock_model::InternalKind::InnerTube { .. });
        return Some(Carry {
            name: d.name.to_string(),
            system: d.kind.system(),
            extent: d.kind.extent(),
            mount,
            landing,
            margin,
            rail: None,
            aims: Vec::new(),
        });
    }
    None
}

/// The rail-button guidance for a radial part of `kind` carried over the lanes with its fore edge at `landing` (if it would
/// land): the tip for that place and the stations to aim at. Nothing for any other kind of part.
fn rail_of(ctx: &Ctx, kind: &bowshock_model::RadialKind, landing: Option<f64>) -> (Option<rail::Tip>, Vec<f64>) {
    if !matches!(kind, bowshock_model::RadialKind::RailButton { .. }) {
        return (None, Vec::new());
    }
    let Some(site) = rail::Site::of(ctx.doc.rocket(), ctx.shown().now.map(|b| b.cg), None) else { return (None, Vec::new()) };
    (landing.map(|at| rail::Tip::new(&site, at + kind.extent() / 2.0, ctx.settings.units)), site.aims())
}

/// A carried part is over the lanes with its fore edge at `start`: sets where it would land.
fn carry_at(ctx: &mut BuildCtx<'_>, start: f64) {
    let rocket = ctx.doc.rocket();
    if let Some(d) = &ctx.drag.axial {
        let node = edit::nearest_node(rocket, &d.kind, start).map(|(i, _)| i);
        if let Some(d) = ctx.drag.axial.as_mut() {
            d.snap = node;
        }
    } else if let Some(d) = &ctx.drag.radial {
        let angle = rocket.rail_snapped(&d.kind, d.origin.as_ref().map(|o| o.angle).or(d.target.map(|t| t.angle)).unwrap_or(0.0));
        let target = edit::radial_landing(rocket, &d.kind, start).map(|(parent, offset)| SurfaceTarget { parent, offset, angle, copy: 0 });
        if let Some(d) = ctx.drag.radial.as_mut() {
            d.target = target;
        }
    } else if let Some(d) = &ctx.drag.internal {
        let landing = edit::internal_landing(rocket, &d.kind, start);
        let target = landing.map(|(parent, offset)| drag::InternalTarget { parent, offset });
        if let Some(d) = ctx.drag.internal.as_mut() {
            d.target = target;
        }
    }
}
