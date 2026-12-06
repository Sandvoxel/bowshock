//! Station Lanes: the column beside the viewport that lines every part up with the model by station (design/components/
//! StationLanes), upright like the rocket: the nose at the top, stations running down. One lane (a column) per system, every part
//! a bar at its real position, the CG and CP through all of them and as markers in the foot. Nothing is labelled at rest: hovering
//! names a part, a joint, the CG, the CP or the margin (with its numbers) and the selection's name stands above the nose. The
//! panel is blank until the rocket has a part.
//!
//! Module contract (see `ARCHITECTURE.md`): [`State`] is this module's state, [`Message`] its messages; the app calls
//! [`State::update`], [`State::view`] and [`State::on_key`] with the shared [`Ctx`]. Layout of the module:
//!
//! * `scene`: the rocket as bars in stations (sub-rows, stages, mass profile, what a hover says of a bar, unit-tested);
//! * `geometry`: stations to pixels (fit, zoom/pan), ruler ticks, hit-testing, all in lane space (the panel on its side);
//! * `pen`: the transposition from lane space to the upright screen;
//! * `edit`: the document edits (move, resize, landing targets, snapping);
//! * `canvas`: drawing and mouse input;
//! * `pods`: the `Pod ×N` brackets of a pod's parts and their tags (never dropped: beside the ends, along the bracket, in another
//!   row, or in a row the lane gains);
//! * `menu`: the "Add here…" menu.
//!
//! Edits go through `ctx.doc` like every other surface's: moves and resizes merge into one undo step per drag, a part from the
//! bin or an airframe part picked up in the lanes is a `Drags` drag finished with the shared `app::drag` functions.

mod canvas;
mod edit;
mod geometry;
mod menu;
mod pen;
mod pods;
mod scene;
pub(crate) use scene::remaining_copies;

use std::cell::RefCell;

use bowshock_model::{PartId, System};
use bowshock_sim::from_model::{self, Phase};
use iced::widget::{canvas as canvas_widget, container, stack};
use iced::{keyboard, Element, Fill, Point, Size, Task, Widget};

use super::rail;
use crate::app::drag;
use crate::app::physics::BALANCE_MACH;
use crate::app::symmetry::Rejoin;
use crate::app::{self, Ctx, Selection};
use crate::build::parts_bin::items;
use crate::chrome;
use crate::viewport;
use crate::viewport::pick::{Pick, SurfaceTarget};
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
    /// A carried part (from the bin, or picked up here) is over the lanes with its fore edge at this station.
    CarryAt(f64),
    /// The button was released: lands a carried part, or ends a move or resize.
    EditEnd,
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
}

/// The cached CGs of the other configurations.
#[derive(Debug, Default)]
struct OtherCache {
    key: Option<(u64, Phase, u64)>,
    cgs: Vec<OtherCg>,
}

/// Station Lanes' state.
#[derive(Debug, Default)]
pub struct State {
    collapsed: bool,
    pinned: bool,
    /// What the lanes show: the user's zoom and pan of the whole-rocket fit, or the stretch of the rocket the viewport shows.
    framing: Framing,
    /// The viewport's camera and size the lanes last followed ([`State::follow`]).
    followed: Option<(viewport::Camera, Size)>,
    /// The camera's next move is the lanes' own travel: take it as followed rather than reframing to it (which would undo the
    /// lanes' zoom when it differs from the viewport's).
    led: bool,
    menu: Option<menu::Open>,
    others: RefCell<OtherCache>,
}

impl State {
    /// An empty lanes state: the whole rocket, expanded.
    pub fn new() -> Self {
        State::default()
    }

    /// Handles one of the lanes' messages. Edits go through `ctx.doc`; selection through `ctx.selection`.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<app::Message> {
        if !matches!(message, Message::Menu { .. } | Message::Add(_)) {
            self.menu = None;
        }
        match message {
            Message::Select(key) => ctx.select_one(key.map(BarKey::part)),
            Message::Toggle(key) => ctx.toggle_part(key.part()),
            Message::SelectSeparation(stage) => ctx.selection = Selection::Separation(stage),
            Message::OpenConfigMenu => return Task::done(app::Message::Chrome(chrome::Message::ToggleConfigMenu)),
            // A double click selects the part and turns the viewport square-on to it.
            Message::Focus(id) => return Task::done(app::Message::Viewport(viewport::Message::Focus(id))),
            Message::MoveTo { id, .. } | Message::ResizeTo { id, .. } | Message::GrabAxial(id, _) if app::assembly::refuse_member(ctx, id) => {}
            Message::MoveTo { id, start } => match edit::refusal(ctx.doc.rocket(), id, start) {
                Some(reason) => ctx.notify(reason),
                None => {
                    ctx.doc.edit_merging("Move part", &format!("move:{id}"), |r| edit::move_part(r, id, start));
                }
            },
            Message::ResizeTo { id, end, station } => {
                ctx.doc.edit_merging("Resize part", &format!("resize:{id}"), |r| edit::resize_part(r, id, end, station));
            }
            Message::GrabAxial(id, grab) => drag::grab(ctx, Pick::Axial(id), Some(grab)),
            Message::CarryAt(start) => carry_at(ctx, start),
            Message::SeparationTo(stage, joint) => drag::move_separation(ctx, stage, joint),
            Message::SeparationEnd(commit) => drag::finish_separation(ctx, commit),
            Message::EditEnd => {
                // A release over the parts bin (a bar can be released anywhere) is the bin drop; else it ends the carry over the lanes.
                drag::end_carry(ctx, drag::Gesture::Release, if ctx.over_bin { drag::Over::Bin } else { drag::Over::Surface });
                ctx.doc.seal();
            }
            Message::Place => drag::end_carry(ctx, drag::Gesture::Press, drag::Over::Surface),
            Message::DropOnGroup { part, group } => {
                // The move ended on a group's bar: seal it, then ask (in the inspector) whose settings win.
                ctx.doc.seal();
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
                    return Task::done(app::Message::Viewport(viewport::Message::Travel(along as f32)));
                }
            }
            Message::ResetView => self.framing = Framing::default(),
            Message::PartMenu(key) => {
                let part = key.part();
                if !ctx.selected_parts().contains(&part) {
                    ctx.select_one(Some(part));
                    ctx.symmetry.instance = None;
                }
                return Task::done(app::Message::OpenPartMenu(part));
            }
            Message::Menu { at, system, station, size } => self.menu = Some(menu::Open { at, system, station, size }),
            Message::Add(index) => {
                if let Some(open) = self.menu.take() {
                    menu::add(ctx, open.system, open.station, index);
                }
            }
            Message::ToggleCollapsed => self.collapsed = !self.collapsed,
            Message::TogglePinned => self.pinned = !self.pinned,
        }
        Task::none()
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

    /// Follows the viewport's zoom and pan: when its camera or size changed since the last call, the lanes show the stretch of
    /// the rocket's axis the viewport shows (the whole rocket while the viewport frames it as a fit left it). A view looking
    /// nearly along the axis shows no stretch of it and leaves the lanes as they are, as does a camera that has not moved, so a
    /// zoom of the lanes' own stays until the viewport's camera next moves. The app calls this after every message.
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
    #[cfg(test)]
    pub fn debug_names(&self, ctx: &Ctx) -> Vec<String> {
        self.scene(ctx, None).bars.iter().map(|b| b.name.clone()).collect()
    }

    /// The scene on show: the document's bars with the physics cache's marks.
    fn scene(&self, ctx: &Ctx, carry: Option<&Carry>) -> Scene {
        let rocket = ctx.doc.rocket();
        let mut scene = Scene::build(&Inputs {
            rocket,
            stages: ctx.physics.stages(),
            phase: ctx.physics.phase(),
            motors: ctx.physics.motors(),
            units: ctx.units,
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
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let carry = carry_of(ctx);
        let scene = self.scene(ctx, carry.as_ref());
        let lanes = Lanes {
            scene,
            rocket: ctx.doc.rocket(),
            framing: self.framing,
            units: ctx.units,
            selection: ctx.selection,
            parts: ctx.selected_parts(),
            flash: ctx.flash_levels().map(|(id, level, _)| (id, level)),
            carry,
            pinned: self.pinned,
            collapsed: self.collapsed,
            lane_h: geometry::TRACK_H,
            drive_modifiers: ctx.env.drive_modifiers,
        };
        let lanes = std::rc::Rc::new(lanes);
        let targets = std::rc::Rc::clone(&lanes);
        let drawing = canvas_widget(canvas::Shared(lanes)).width(Fill).height(Fill).boxed();
        let drawing = target::over(drawing, move |size| targets.drive_targets(size));
        let body: Element<'a, Message> = match (&self.menu, self.collapsed) {
            (Some(open), false) => stack![drawing, menu::view(open, ctx)].boxed(),
            _ => drawing.boxed(),
        };
        container(body).width(Fill).height(Fill).boxed()
    }
}

/// The part carried over the lanes (from the parts bin, or picked up here), as the ghost needs it.
fn carry_of(ctx: &Ctx) -> Option<Carry> {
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
        let (rail, aims) = rail_of(ctx, &d.kind, landing);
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
    (landing.map(|at| rail::Tip::new(&site, at + kind.extent() / 2.0, ctx.units)), site.aims())
}

/// A carried part is over the lanes with its fore edge at `start`: sets where it would land.
fn carry_at(ctx: &mut Ctx, start: f64) {
    let rocket = ctx.doc.rocket();
    if let Some(d) = &ctx.drag.axial {
        let node = edit::nearest_node(rocket, &d.kind, start).map(|(i, _)| i);
        if let Some(d) = ctx.drag.axial.as_mut() {
            d.snap = node;
        }
    } else if let Some(d) = &ctx.drag.radial {
        let angle = d.origin.as_ref().map(|o| o.angle).or(d.target.map(|t| t.angle)).unwrap_or(0.0);
        let target = edit::radial_landing(rocket, &d.kind, start).map(|(parent, offset)| SurfaceTarget { parent, offset, angle, copy: 0 });
        if let Some(d) = ctx.drag.radial.as_mut() {
            d.target = target;
        }
    } else if let Some(d) = &ctx.drag.internal {
        let landing = if d.name == items::EBAY_NAME {
            items::ebay_landing(rocket, d.kind.extent(), start + d.kind.extent() / 2.0)
        } else {
            edit::internal_landing(rocket, &d.kind, start)
        };
        let target = landing.map(|(parent, offset)| drag::InternalTarget { parent, offset });
        if let Some(d) = ctx.drag.internal.as_mut() {
            d.target = target;
        }
    }
}

#[cfg(test)]
#[allow(unused_must_use)] // The tests drive `update` directly and have no runtime to hand its tasks to.
mod tests {
    use super::*;
    use crate::app::{App, Message as App_};
    use bowshock_model::{InternalKind, MassRole, PartKind};
    use geometry::Axis;

    fn lanes(app: &mut App, message: Message) {
        app.update(App_::Lanes(message));
    }

    /// The example with the first ballast / mass component's id.
    fn example() -> (App, PartId) {
        let app = App::with_example();
        let id = app
            .ctx()
            .doc
            .rocket()
            .internals()
            .iter()
            .find(|p| matches!(p.kind, InternalKind::MassComponent { role: MassRole::Ballast, .. }))
            .expect("the example has ballast")
            .id;
        (app, id)
    }

    #[test]
    fn a_click_selects_a_part_a_motor_selects_its_mount_and_empty_space_deselects() {
        let (mut app, ballast) = example();
        lanes(&mut app, Message::Select(Some(BarKey::Part(ballast))));
        assert_eq!(app.ctx().selection, Selection::Part(ballast));
        let mount = app.ctx().doc.rocket().motor_mounts()[0].id;
        let config = app.ctx().doc.rocket().active_config_id();
        lanes(&mut app, Message::Select(Some(BarKey::Motor { mount, config })));
        assert_eq!(app.ctx().selection, Selection::Part(mount));
        lanes(&mut app, Message::SelectSeparation(1));
        // No separation in a one-stage rocket: the selection is dropped by the app.
        assert_eq!(app.ctx().selection, Selection::None);
        lanes(&mut app, Message::Select(None));
        assert_eq!(app.ctx().selection, Selection::None);
    }

    #[test]
    fn moving_a_bar_is_one_undo_step_and_stops_at_the_tube_walls() {
        let (mut app, ballast) = example();
        let before = app.ctx().doc.rocket().clone();
        for start in [0.30, 0.35, 0.40] {
            lanes(&mut app, Message::MoveTo { id: ballast, start });
        }
        assert!((app.ctx().doc.rocket().part_station(ballast).unwrap() - 0.40).abs() < 1e-9);
        // Far past the tube's aft wall: it stops there.
        lanes(&mut app, Message::MoveTo { id: ballast, start: 5.0 });
        let rocket = app.ctx().doc.rocket();
        let (parent, extent) = (rocket.internal(ballast).unwrap().parent, rocket.internal(ballast).unwrap().kind.extent());
        assert!((rocket.part_span(ballast).unwrap().1 - rocket.part_span(parent).unwrap().1).abs() < 1e-9 && extent > 0.0);
        lanes(&mut app, Message::EditEnd);
        app.update(App_::Undo);
        assert_eq!(app.ctx().doc.rocket(), &before);
    }

    #[test]
    fn dragging_an_end_changes_the_length_in_one_step() {
        let (mut app, ballast) = example();
        let before = app.ctx().doc.rocket().clone();
        let (fore, aft) = app.ctx().doc.rocket().part_span(ballast).unwrap();
        for station in [aft + 0.01, aft + 0.02, aft + 0.03] {
            lanes(&mut app, Message::ResizeTo { id: ballast, end: edit::End::Aft, station });
        }
        lanes(&mut app, Message::EditEnd);
        let (f, a) = app.ctx().doc.rocket().part_span(ballast).unwrap();
        assert!((f - fore).abs() < 1e-9 && (a - (aft + 0.03)).abs() < 1e-9);
        app.update(App_::Undo);
        assert_eq!(app.ctx().doc.rocket(), &before);
    }

    #[test]
    fn a_right_click_on_a_bar_selects_its_part_unless_it_is_already_selected() {
        let (mut app, ballast) = example();
        lanes(&mut app, Message::PartMenu(BarKey::Part(ballast)));
        assert_eq!(app.ctx().selection, Selection::Part(ballast));
        // Right-clicking another bar moves the selection to it.
        let mount = app.ctx().doc.rocket().motor_mounts()[0].id;
        lanes(&mut app, Message::PartMenu(BarKey::Part(mount)));
        assert_eq!(app.ctx().selection, Selection::Part(mount));
    }

    #[test]
    fn the_add_menu_adds_that_systems_part_at_the_station_clicked_and_selects_it() {
        let (mut app, _) = example();
        let before = app.ctx().doc.rocket().internals().len();
        let entries = menu::entries(System::Avionics);
        assert!(!entries.is_empty() && entries.iter().all(|e| matches!(e, menu::Entry::Internal(_, k) if k.system() == System::Avionics)));
        let battery = entries.iter().position(|e| e.name() == "Battery").unwrap();
        lanes(&mut app, Message::Menu { at: Point::new(300.0, 100.0), system: System::Avionics, station: 0.4, size: Size::new(380.0, 700.0) });
        lanes(&mut app, Message::Add(battery));
        let rocket = app.ctx().doc.rocket();
        assert_eq!(rocket.internals().len(), before + 1);
        let added = rocket.internals().last().unwrap();
        assert_eq!(app.ctx().selection, Selection::Part(added.id));
        // Centred on the station clicked.
        let (fore, aft) = rocket.part_span(added.id).unwrap();
        assert!(((fore + aft) / 2.0 - 0.4).abs() < 1e-9);
        // The structure lane offers airframe parts too, the aero lane fins.
        assert!(menu::entries(System::Structure).iter().any(|e| matches!(e, menu::Entry::Axial(..))));
        assert!(menu::entries(System::Aero).iter().any(|e| matches!(e, menu::Entry::Radial(..))));
    }

    #[test]
    fn a_part_carried_from_the_bin_lands_where_the_lanes_say_and_goes_back_with_no_landing() {
        let (mut app, _) = example();
        let rings = app.ctx().doc.rocket().internals().len();
        let ring = InternalKind::CenteringRing { outer_diameter: None, inner_diameter: None, thickness: 0.006 };
        drag::start_internal(app.ctx_mut(), Some(0), "Centering ring", ring);
        lanes(&mut app, Message::CarryAt(0.45));
        let carry = carry_of(app.ctx()).expect("a carried part");
        assert_eq!((carry.system, carry.landing), (System::Structure, Some(0.45)));
        lanes(&mut app, Message::EditEnd);
        assert_eq!(app.ctx().doc.rocket().internals().len(), rings + 1);
        assert!(app.ctx().drag.internal.is_none());

        // A fin set carried over the lanes lands on the tube under its station.
        let radials = app.ctx().doc.rocket().radials().len();
        let fins = bowshock_model::RadialKind::LaunchLug { length: 0.05, diameter: 0.01 };
        drag::start_radial(app.ctx_mut(), 0, fins);
        lanes(&mut app, Message::CarryAt(0.5));
        lanes(&mut app, Message::EditEnd);
        assert_eq!(app.ctx().doc.rocket().radials().len(), radials + 1);

        // Released over the lanes before it ever had a landing: nothing is added.
        let before = app.ctx().doc.rocket().clone();
        let ring = InternalKind::Bulkhead { diameter: None, thickness: 0.006 };
        drag::start_internal(app.ctx_mut(), Some(1), "Bulkhead", ring);
        lanes(&mut app, Message::EditEnd);
        assert_eq!(app.ctx().doc.rocket(), &before);
    }

    #[test]
    fn an_airframe_part_picked_up_by_its_bar_reorders_through_the_viewport_drag_path() {
        let mut app = App::new();
        for (i, kind) in [
            PartKind::NoseCone { shape: bowshock_model::NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 },
            PartKind::BodyTube { length: 0.5, diameter: 0.1 },
            PartKind::Transition { length: 0.1, fore_diameter: 0.1, aft_diameter: 0.06 },
        ]
        .into_iter()
        .enumerate()
        {
            drag::place(app.ctx_mut(), i, kind);
        }
        app.sync();
        let [nose, tube, transition] = [0, 1, 2].map(|i| app.ctx().doc.rocket().parts()[i].id);
        let _ = nose;
        lanes(&mut app, Message::GrabAxial(transition, 0.05));
        assert!(app.ctx().drag.axial.is_some() && app.ctx().doc.rocket().part(transition).is_none());
        // Carried to the fore end of the tube (station 0.2): the node between nose and tube.
        lanes(&mut app, Message::CarryAt(0.2));
        lanes(&mut app, Message::EditEnd);
        let rocket = app.ctx().doc.rocket();
        assert_eq!((rocket.index_of(transition), rocket.index_of(tube)), (Some(1), Some(2)));
        // One undo step puts it back.
        app.update(App_::Undo);
        assert_eq!(app.ctx().doc.rocket().index_of(transition), Some(2));
    }

    #[test]
    fn the_lanes_show_the_whole_rocket_until_zoomed_and_a_reset_returns_to_it() {
        let mut state = State::new();
        let mut app = App::with_example();
        let scene = state.scene(app.ctx(), None);
        let fit = Axis::fit(700.0, scene.length);
        assert!(scene.length >= app.ctx().doc.rocket().length());
        let axis_of = |state: &State| state.framing.axis(700.0, scene.length);
        assert_eq!(axis_of(&state), fit);
        let zoomed = Zoom::between(fit, fit.zoomed(2.0, 300.0, fit.ppm, fit.ppm * 40.0));
        state.update(Message::SetZoom(zoomed), app.ctx_mut());
        assert_eq!(state.framing, Framing::Zoom(zoomed));
        assert!(axis_of(&state).ppm > fit.ppm);
        state.update(Message::ResetView, app.ctx_mut());
        assert_eq!(state.framing, Framing::default());
        assert_eq!(axis_of(&state), fit);
        state.update(Message::ToggleCollapsed, app.ctx_mut());
        assert!(state.collapsed);
        state.update(Message::TogglePinned, app.ctx_mut());
        assert!(state.pinned);
    }

    #[test]
    fn the_lanes_follow_the_viewports_zoom_and_pan_until_they_are_zoomed_themselves() {
        use crate::viewport::Message as Vp;
        use iced::{Rectangle, Vector};
        let mut app = App::with_example();
        let size = Size::new(450.0, 724.0);
        app.update(App_::Viewport(Vp::Resized(Rectangle::new(Point::ORIGIN, size))));
        let length = app.lanes().scene(app.ctx(), None).length;
        let fit = Axis::fit(size.height, length);
        let axis_of = |app: &App| app.lanes().framing.axis(size.height, length);
        // The fitted viewport shows the whole rocket, and so do the lanes.
        assert_eq!(app.lanes().framing, Framing::default());
        // Zoomed 2× on the middle: the lanes zoom in about as far, on the middle of the rocket.
        app.update(App_::Viewport(Vp::Zoom { factor: 2.0, offset: Vector::ZERO }));
        let Framing::Stations { fore, aft } = app.lanes().framing else { panic!("the lanes follow: {:?}", app.lanes().framing) };
        assert!(fore > 0.0 && aft < length && fore < aft, "{fore}..{aft} of {length}");
        let k = axis_of(&app).ppm / fit.ppm;
        assert!((1.6..2.5).contains(&k), "zoomed {k}×");
        // The lanes' own zoom stays while the camera does not move, then the viewport's next move takes over again.
        let own = Zoom { factor: 5.0, offset: -1000.0 };
        app.update(App_::Lanes(Message::SetZoom(own)));
        app.update(App_::Lanes(Message::TogglePinned));
        assert_eq!(app.lanes().framing, Framing::Zoom(own));
        app.update(App_::Viewport(Vp::Pan(Vector::new(0.0, 60.0))));
        let Framing::Stations { fore: panned, .. } = app.lanes().framing else { panic!("the pan is followed") };
        assert!(panned < fore, "panning the model down shows stations further forward");
        // Fit (the animation landed): the whole rocket again.
        app.update(App_::Viewport(Vp::Fit(size)));
        app.update(App_::Frame(std::time::Instant::now() + std::time::Duration::from_secs(5)));
        assert_eq!(app.lanes().framing, Framing::default());
    }

    #[test]
    fn the_lanes_own_travel_moves_the_viewport_without_undoing_the_lanes_zoom() {
        use crate::viewport::Message as Vp;
        use iced::{Rectangle, Vector};
        let mut app = App::with_example();
        let size = Size::new(450.0, 724.0);
        app.update(App_::Viewport(Vp::Resized(Rectangle::new(Point::ORIGIN, size))));
        let own = Zoom { factor: 4.0, offset: -900.0 };
        // The travel keeps the lanes' zoom and asks the viewport to follow (the task carries `Vp::Travel`, delivered here by hand).
        app.update(App_::Lanes(Message::Travel(own, 0.05)));
        assert_eq!(app.lanes().framing, Framing::Zoom(own));
        app.update(App_::Viewport(Vp::Travel(0.05)));
        assert_eq!(app.lanes().framing, Framing::Zoom(own), "the camera move the lanes led is not reframed to");
        // A move of the viewport's own is followed again.
        app.update(App_::Viewport(Vp::Pan(Vector::new(0.0, 60.0))));
        assert!(matches!(app.lanes().framing, Framing::Stations { .. }));
    }

    /// The example with a pod set of two on its first body tube, 0.1 m along it: the app, the pod, its tube and its fins.
    fn example_with_pod() -> (App, PartId, PartId, PartId) {
        let mut app = App::with_example();
        let (pod, tube, fins) = {
            let doc = &mut app.ctx_mut().doc;
            let host = doc.rocket().parts().iter().find(|p| matches!(p.kind, PartKind::BodyTube { .. })).expect("the example has a tube").id;
            let kind = doc.rocket().default_pod();
            let pod = doc.edit("Add pod", |r| r.attach_radial(host, 0.1, 0.0, 2, kind).ok()).expect("a pod");
            let tube = doc.rocket().pods().find(|p| p.id == pod).and_then(|p| p.kind.pod_body()).and_then(|b| b.parts().last()).map(|p| p.id).unwrap();
            let fin = bowshock_model::RadialKind::FinSet { root_chord: 0.06, tip_chord: 0.03, span: 0.03, sweep: 0.02, thickness: 0.002 };
            let fins = doc.edit("Add fins", |r| r.attach_radial(tube, 0.05, 0.0, 3, fin).ok()).expect("fins on the pod");
            (pod, tube, fins)
        };
        (app, pod, tube, fins)
    }

    #[test]
    fn pod_parts_are_selected_and_edited_from_their_bars_and_a_drag_out_of_the_pod_is_refused() {
        let (mut app, pod, tube, fins) = example_with_pod();
        app.sync();
        // A click on the pod set's bar, or on a member's, selects that id.
        for id in [pod, tube, fins] {
            lanes(&mut app, Message::Select(Some(BarKey::Part(id))));
            assert_eq!(app.ctx().selection, Selection::Part(id));
        }
        // The pod set's bar moves it along its parent in one undo step.
        let before = app.ctx().doc.rocket().clone();
        let station = app.ctx().doc.rocket().part_station(pod).unwrap();
        for start in [station + 0.02, station + 0.04] {
            lanes(&mut app, Message::MoveTo { id: pod, start });
        }
        lanes(&mut app, Message::EditEnd);
        assert!((app.ctx().doc.rocket().part_station(pod).unwrap() - (station + 0.04)).abs() < 1e-9);
        app.update(App_::Undo);
        assert_eq!(app.ctx().doc.rocket(), &before);
        // A fin of the pod moves along the pod, and the pod's tube cannot be moved along the axis: refused with a notice.
        lanes(&mut app, Message::MoveTo { id: fins, start: station + 0.3 });
        assert!((app.ctx().doc.rocket().part_station(fins).unwrap() - (station + 0.3)).abs() < 1e-9);
        lanes(&mut app, Message::EditEnd);
        let before = app.ctx().doc.rocket().clone();
        app.ctx_mut().notice = None;
        lanes(&mut app, Message::MoveTo { id: tube, start: 0.0 });
        assert_eq!(app.ctx().doc.rocket(), &before);
        assert!(app.ctx().notice.is_some(), "the refusal is said in the status strip");
        // So is carrying a fin out of the pod.
        app.ctx_mut().notice = None;
        let aft = app.ctx().doc.rocket().part_span(pod).unwrap().1;
        lanes(&mut app, Message::MoveTo { id: fins, start: aft + 0.2 });
        assert_eq!(app.ctx().doc.rocket(), &before);
        assert!(app.ctx().notice.is_some());
        // The pod's tube resizes by its aft end.
        let (fore, tube_aft) = app.ctx().doc.rocket().part_span(tube).unwrap();
        lanes(&mut app, Message::ResizeTo { id: tube, end: End::Aft, station: tube_aft + 0.05 });
        lanes(&mut app, Message::EditEnd);
        let (f, a) = app.ctx().doc.rocket().part_span(tube).unwrap();
        assert!((f - fore).abs() < 1e-9 && (a - (tube_aft + 0.05)).abs() < 1e-9);
    }
}
