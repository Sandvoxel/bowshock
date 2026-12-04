//! The parts bin: the rail of seven categories, the ruled rows of each (silhouette, name, default size), the search across every
//! category, "size to selection" and the symmetry footer (design/components/PartsBin, Symmetry).
//!
//! Module contract (see `ARCHITECTURE.md`): [`State`] is this module's state, [`Message`] its messages; the app calls
//! [`State::update`], [`State::view`] and [`State::on_key`] with the shared [`Ctx`].
//!
//! * A press on a row that moves past [`DRAG_SLOP`] starts a drag (axial, radial and internal rows) through `crate::app::drag`;
//!   one that does not is a click: it attaches the part aft of the selection or at the best node ([`items`]). A second click on
//!   the same row within [`DOUBLE_CLICK`] does not add another part: it focuses the inspector's first field
//!   ([`INSPECTOR_FIRST_FIELD`]).
//! * Motor rows list the motors that fit the selected (else first) motor mount that ThrustCurve.org still lists, ranked by what
//!   the search text matches (`bowshock_motors::search`); a click sets the active configuration's motor. Every other filter, the
//!   other sizes and the motor's curve and numbers are in the motor chooser, which the tab's *Open motor chooser…* button opens.
//!   Preset rows add a saved assembly ([`presets`]); a right click on a user preset deletes it.
//! * Keys: `/` focuses search, `X` / `Shift+X` cycle the symmetry count, and `1` to `7` switch category **only while the cursor is
//!   over the bin**, so the viewport keeps `1` to `4` for its inside views everywhere else.

pub mod items;
pub mod presets;
mod rows;
pub mod shelf;

use std::time::{Duration, Instant};

use bowshock_model::{AssemblyId, InternalKind, PartKind};
use bowshock_motors::search::{self as motor_search, Filter, Query, Sort};
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{button, canvas as canvas_widget, checkbox, column, container, mouse_area, row, scrollable, stack, text, text_input, Space};
use iced::{keyboard, mouse, Background, Element, Fill, Point, Rectangle, Renderer, Task, Theme, Widget};

// Re-exported for the surfaces that add parts elsewhere (Station Lanes menus).
use items::Item;
#[allow(unused_imports)]
pub use items::{airframe_items, axial_catalogue, internal_catalogue, mass_catalogue, radial_catalogue, recovery_catalogue, sized, structure_catalogue, RowId};
use presets::PresetEntry;
use rows::{RowState, RowView};

use crate::app::ui::{label, len, len_unit, radial_size_label, size_label};
use crate::app::{self, assembly, drag, Ctx};
use crate::theme::{self, MONO};
use crate::tokens::{RAIL_W, SPACE_1, SPACE_2, TEXT_BODY, TEXT_LABEL};
use crate::units::{num_scaled, with_unit_scaled, Quantity, UnitSystem};
use crate::widgets::icons::{rail_button, RailIcon};
use crate::widgets::segmented::{segmented_dense, Dense};

/// Movement in px after pressing a row beyond which the press is a drag rather than a click.
const DRAG_SLOP: f32 = 4.0;
/// Two clicks on a row this close together are a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// The id the inspector gives its first field so a double click on a bin row can focus it (`iced::widget::operation::focus`).
pub const INSPECTOR_FIRST_FIELD: &str = "inspector-first-field";
/// The id of the search field.
const SEARCH_ID: &str = "parts-search";

/// Symmetry counts for radial parts (design/components/Symmetry).
pub const SYMMETRY: [(u8, &str); 6] = [(1, "1"), (2, "2"), (3, "3"), (4, "4"), (6, "6"), (8, "8")];

/// Angle snap choices for radial parts, in degrees.
pub const ANGLE_SNAP: [(u8, &str); 3] = [(0, "off"), (15, "15°"), (45, "45°")];

/// The cue over the bin: letting go deletes a part picked up off the rocket, or discards one from the catalogue.
pub const DROP_TO_DELETE: &str = "Drop to delete";

/// The cue over the saved shelf: a carried part or instance is saved there.
pub const DROP_TO_SAVE: &str = "Drop to save";

/// The rail's categories.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// Nose, tubes, transitions, couplers.
    Airframe,
    /// Fin sets, lugs, rail buttons.
    Fins,
    /// Inner tubes, rings, bulkheads.
    Internal,
    /// Parachutes, streamers, shock cord.
    Recovery,
    /// Avionics, payload, ballast.
    Mass,
    /// Motors.
    Motors,
    /// Saved assemblies.
    Presets,
}

impl Category {
    /// Every category, in rail order.
    pub const ALL: [Category; 7] =
        [Category::Airframe, Category::Fins, Category::Internal, Category::Recovery, Category::Mass, Category::Motors, Category::Presets];

    /// The uppercase header label.
    pub fn label(self) -> &'static str {
        match self {
            Category::Airframe => "AIRFRAME",
            Category::Fins => "FINS & GUIDES",
            Category::Internal => "INTERNAL",
            Category::Recovery => "RECOVERY",
            Category::Mass => "MASS",
            Category::Motors => "MOTORS",
            Category::Presets => "PRESETS",
        }
    }

    fn icon(self) -> RailIcon {
        match self {
            Category::Airframe => RailIcon::Airframe,
            Category::Fins => RailIcon::FinsGuides,
            Category::Internal => RailIcon::Internal,
            Category::Recovery => RailIcon::Recovery,
            Category::Mass => RailIcon::Mass,
            Category::Motors => RailIcon::Motors,
            Category::Presets => RailIcon::Presets,
        }
    }
}

/// The parts bin's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// A rail category was picked.
    Category(Category),
    /// Symmetry count for new radial parts.
    Symmetry(u8),
    /// Angle snap for radial parts, degrees (0 for none).
    AngleSnap(u8),
    /// The search text changed.
    Search(String),
    /// The Motors tab's *Open motor chooser…* button: the chooser on the active configuration.
    OpenChooser,
    /// `/`: focus the search field.
    FocusSearch,
    /// "Size to selection" toggled.
    SizeToSelection(bool),
    /// Left button pressed on a row.
    RowPress(RowId),
    /// Left button pressed on the bin while a part is held (click to place; the bin only reports it then).
    BinPress,
    /// The cursor entered or left a row.
    RowHover(Option<RowId>),
    /// The cursor entered or left the bin (the rail keys `1`..`7` only work while it is over).
    Hover(bool),
    /// The cursor moved (sent by the app for every move, so a press can turn into a drag).
    CursorMoved,
    /// Left button released anywhere nothing took it: a press that never became a drag is a click.
    Released,
    /// Escape: forget the press.
    Cancel,
    /// `X` / `Shift+X`: the next (or previous) symmetry count.
    CycleSymmetry(bool),
    /// Save the selected part (with what it carries) as a user preset.
    SavePreset,
    /// Delete user preset `n` (index into the bin's presets).
    DeletePreset(usize),
    /// A press on a `This rocket` shelf tile.
    TilePress(AssemblyId),
    /// A right click on a `This rocket` tile.
    TileMenu(AssemblyId),
    /// The cursor entered a `This rocket` tile.
    TileEnter(AssemblyId),
    /// The cursor left a `This rocket` tile.
    TileLeave(AssemblyId),
    /// A right click on a `Library` tile.
    LibraryTileMenu(AssemblyId),
    /// The cursor entered a `Library` tile.
    LibraryTileEnter(AssemblyId),
    /// The cursor left a `Library` tile.
    LibraryTileLeave(AssemblyId),
    /// An entry of the tile menu.
    MenuAction(shelf::MenuAction),
    /// The tile's name being typed.
    RenameInput(String),
    /// Enter in the rename field.
    RenameCommit,
    /// `Update all` on the shelf.
    UpdateAll,
    /// The cursor entered or left the shelf.
    ShelfHover(bool),
}

/// A pressed row that has not yet become a click or a drag.
#[derive(Debug)]
struct Press {
    row: RowId,
    origin: Option<Point>,
}

/// The parts bin's state.
pub struct State {
    category: Category,
    search: String,
    size_to_selection: bool,
    /// The row under the cursor.
    row_hover: Option<RowId>,
    press: Option<Press>,
    /// The row a drag in progress came from.
    dragging: Option<RowId>,
    /// The cursor is over the bin.
    hovered: bool,
    last_click: Option<(RowId, Instant)>,
    presets: Vec<PresetEntry>,
    shelf: shelf::State,
}

impl State {
    /// The saved shelf.
    pub fn shelf(&self) -> &shelf::State {
        &self.shelf
    }

    /// Drops what the shelf holds of assemblies that are gone (called after every update).
    pub fn sync_shelf(&mut self, ctx: &Ctx) {
        self.shelf.sync(ctx);
    }

    /// The bin on the airframe list, with the built-in presets and the user's from `env.presets_dir` loaded.
    pub fn from_env(env: &crate::app::env::Env) -> Self {
        let presets_dir = env.presets_dir.as_deref();
        State {
            category: Category::Airframe,
            search: String::new(),
            size_to_selection: true,
            row_hover: None,
            press: None,
            dragging: None,
            hovered: false,
            last_click: None,
            presets: presets::load_all(presets_dir),
            shelf: shelf::State::new(),
        }
    }

    /// The reference diameter new parts are sized to, when "size to selection" is on.
    fn sizing(&self, ctx: &Ctx) -> Option<f64> {
        self.size_to_selection.then(|| ctx.doc.rocket().reference_diameter()).flatten()
    }

    /// The rows of `category` (the full list, whatever the search says).
    fn items(&self, category: Category, ctx: &Ctx) -> Vec<Item> {
        let from = |list: Vec<(&'static str, InternalKind)>| list.into_iter().map(|(n, k)| Item::Internal(n, k)).collect();
        match category {
            // The pod row shows the body it would carry for this rocket.
            Category::Airframe => airframe_items()
                .into_iter()
                .map(|item| match item {
                    Item::Radial(name, kind) if kind.is_pod() => Item::Radial(name, ctx.doc.rocket().default_pod()),
                    other => other,
                })
                .collect(),
            Category::Fins => radial_catalogue().into_iter().map(|(n, k)| Item::Radial(n, k)).collect(),
            Category::Internal => from(structure_catalogue()),
            Category::Recovery => from(recovery_catalogue()),
            Category::Mass => from(mass_catalogue()),
            Category::Motors => self.motors(ctx).into_iter().map(Item::Motor).collect(),
            Category::Presets => (0..self.presets.len()).map(Item::Preset).collect(),
        }
    }

    /// The motors of the Motors tab, best match of the search text first: the ones of the mount's bore that are still in production,
    /// by impulse. (A search from another tab lists them the same way.)
    fn motors(&self, ctx: &Ctx) -> Vec<usize> {
        let Some(mount) = items::motor_mount(ctx.doc.rocket(), ctx.selection) else {
            return Vec::new();
        };
        let db = ctx.physics.motors();
        let candidates = items::candidate_motors(db, &mount, false);
        let filter = Filter { hide_discontinued: true, ..Filter::default() };
        motor_search::search(&db.motors, candidates, &Query::parse(&self.search), &filter, Sort::Impulse, |_| 0)
    }

    fn item(&self, id: RowId, ctx: &Ctx) -> Option<Item> {
        self.items(id.category, ctx).into_iter().nth(id.index)
    }

    fn name_of(&self, item: &Item, ctx: &Ctx) -> String {
        match item {
            Item::Axial(n, _) | Item::Radial(n, _) | Item::Internal(n, _) => (*n).to_string(),
            Item::Motor(i) => ctx.physics.motors().motors[*i].designation.clone(),
            Item::Preset(i) => self.presets[*i].preset.name.clone(),
        }
    }

    /// Why `item` cannot be added right now, if it cannot.
    fn unavailable(&self, item: &Item, ctx: &Ctx) -> Option<String> {
        let rocket = ctx.doc.rocket();
        match item {
            Item::Axial(name, kind) => {
                let kind = sized(kind, self.sizing(ctx));
                if rocket.nodes_for(&kind).is_empty() && rocket.pod_targets(&kind).is_empty() {
                    return Some(if matches!(kind, PartKind::NoseCone { .. }) {
                        "Every body has a nose cone, at its fore end".into()
                    } else {
                        "Nothing in the stack to attach it to".into()
                    });
                }
                (*name == "Payload bay" && !rocket.internals().iter().any(|i| matches!(i.kind, InternalKind::Coupler { .. })))
                    .then(|| "Payload bay needs a coupler above it".into())
            }
            Item::Radial(..) => rocket.parts().is_empty().then(|| "Needs an airframe part to attach to".into()),
            Item::Internal(_, kind) => items::host_for(rocket, ctx.selection, items::zone_of(kind)).is_none().then(|| "Needs a body tube to go in".into()),
            Item::Motor(i) => {
                items::motor_mount(rocket, ctx.selection).and_then(|mount| items::motor_problem(&ctx.physics.motors().motors[*i], &mount)).map(Into::into)
            }
            Item::Preset(i) => self.presets[*i].preset.unavailable(rocket, ctx.selection).map(Into::into),
        }
    }

    /// Why row `id` is unavailable, `None` when it can be added (for the app's tests).
    #[cfg(test)]
    pub(crate) fn row_unavailable(&self, id: RowId, ctx: &Ctx) -> Option<String> {
        self.item(id, ctx).and_then(|item| self.unavailable(&item, ctx))
    }

    /// Starts dragging row `id`, if it can be dragged and placed.
    fn start_drag(&mut self, id: RowId, ctx: &mut Ctx) {
        let Some(item) = self.item(id, ctx) else {
            return;
        };
        if self.unavailable(&item, ctx).is_some() {
            return;
        }
        match item {
            Item::Axial(name, kind) => drag::start_axial(ctx, id.index, name, sized(&kind, self.sizing(ctx))),
            Item::Radial(_, kind) => drag::start_radial(ctx, id.index, kind),
            Item::Internal(name, kind) => {
                let rocket = ctx.doc.rocket();
                let kind = match items::host_for(rocket, ctx.selection, items::zone_of(&kind)).and_then(|h| items::host_inner(rocket, h)) {
                    Some(inner) => items::fitted(&kind, inner),
                    None => kind,
                };
                drag::start_internal(ctx, Some(id.index), name, kind);
            }
            Item::Motor(_) | Item::Preset(_) => return,
        }
        self.dragging = Some(id);
    }

    /// Adds `item` by a click. Returns whether something was added.
    fn click(&mut self, item: Item, ctx: &mut Ctx) -> bool {
        match item {
            Item::Axial(_, kind) => items::attach_axial(ctx, sized(&kind, self.sizing(ctx))).is_some(),
            Item::Radial(name, kind) => items::attach_radial(ctx, name, kind).is_some(),
            Item::Internal(name, kind) => items::attach_internal(ctx, name, kind).is_some(),
            Item::Motor(i) => items::motor_mount(ctx.doc.rocket(), ctx.selection).is_some_and(|m| items::set_motor(ctx, m.id, i)),
            Item::Preset(i) => self.presets[i].preset.clone().apply(ctx).is_some(),
        }
    }

    fn reload_presets(&mut self, ctx: &Ctx) {
        self.presets = presets::load_all(ctx.env.presets_dir.as_deref());
    }

    /// Handles one of the bin's messages.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<app::Message> {
        // Anything but the rename field's own messages (and the pointer plumbing) ends a rename in progress.
        if !matches!(
            message,
            Message::RenameInput(_)
                | Message::RenameCommit
                | Message::CursorMoved
                | Message::Released
                | Message::Hover(_)
                | Message::ShelfHover(_)
                | Message::RowHover(_)
                | Message::TileEnter(_)
                | Message::TileLeave(_)
                | Message::LibraryTileEnter(_)
                | Message::LibraryTileLeave(_)
                | Message::MenuAction(_)
                | Message::TileMenu(_)
                | Message::LibraryTileMenu(_)
        ) {
            self.shelf.stop_rename();
        }
        match message {
            Message::Category(c) => self.category = c,
            Message::Symmetry(n) => {
                ctx.drag.symmetry = n;
                if let Some(drag) = ctx.drag.radial.as_mut().filter(|d| d.detached) {
                    drag.count = n;
                } else if !ctx.drag.active() && !refuse_selected_member(ctx) {
                    recount_selection(ctx, n);
                }
            }
            Message::AngleSnap(degrees) => {
                ctx.drag.angle_snap = degrees;
                if degrees != 0 && !ctx.drag.active() && !refuse_selected_member(ctx) {
                    snap_selection(ctx, degrees);
                }
            }
            Message::Search(s) => self.search = s,
            Message::OpenChooser => return Task::done(app::Message::Chrome(crate::chrome::Message::EditConfig(ctx.doc.rocket().active_config_id()))),
            Message::FocusSearch => return iced::widget::operation::focus(SEARCH_ID),
            Message::SizeToSelection(on) => self.size_to_selection = on,
            Message::RowPress(_) | Message::BinPress if ctx.click_to_place && ctx.drag.in_hand() => {
                // Click to place: a click on the bin with a part in hand puts it back (a part from the bin) or deletes it (one
                // picked up off the rocket). The row is not pressed.
                drag::end_carry(ctx, drag::Gesture::Press, drag::Over::Bin);
            }
            Message::RowPress(row) => self.press = Some(Press { row, origin: ctx.cursor }),
            Message::RowHover(row) => self.row_hover = row,
            Message::Hover(on) => {
                self.hovered = on;
                // The laid-out bounds win over hover messages, which can arrive in any order; they decide once recorded.
                if ctx.bin_bounds.get().is_none() {
                    ctx.over_bin = on;
                    if !on {
                        ctx.over_shelf = false;
                    }
                } else {
                    ctx.refresh_over();
                }
            }
            Message::ShelfHover(on) => {
                if ctx.bin_bounds.get().is_none() {
                    ctx.over_shelf = on;
                    if on {
                        ctx.over_bin = true;
                    }
                } else {
                    ctx.refresh_over();
                }
            }
            Message::TilePress(id) => self.shelf.press(ctx, id),
            Message::TileMenu(id) => self.shelf.open_menu(ctx, shelf::Side::Rocket, id),
            Message::TileEnter(id) => self.shelf.enter(shelf::Side::Rocket, id),
            Message::TileLeave(id) => self.shelf.leave(shelf::Side::Rocket, &id),
            Message::LibraryTileMenu(id) => self.shelf.open_menu(ctx, shelf::Side::Library, id),
            Message::LibraryTileEnter(id) => self.shelf.enter(shelf::Side::Library, id),
            Message::LibraryTileLeave(id) => self.shelf.leave(shelf::Side::Library, &id),
            Message::MenuAction(action) => return self.shelf.menu_action(ctx, action),
            Message::RenameInput(text) => self.shelf.rename_input(text),
            Message::RenameCommit => self.shelf.rename_commit(ctx),
            Message::UpdateAll => assembly::update_all(ctx),
            Message::BinPress => {}
            Message::CursorMoved => {
                self.shelf.cursor_moved(ctx, DRAG_SLOP);
                let at = ctx.cursor;
                let started = self.press.as_ref().filter(|p| matches!((p.origin, at), (Some(o), Some(at)) if o.distance(at) > DRAG_SLOP)).map(|p| p.row);
                if let (Some(row), false) = (started, ctx.drag.active()) {
                    self.press = None;
                    self.start_drag(row, ctx);
                }
            }
            Message::Released => {
                self.shelf.released(ctx);
                // A part in hand (click to place) keeps its row marked while it is carried.
                if !(ctx.click_to_place && ctx.drag.active()) {
                    self.dragging = None;
                }
                if let Some(press) = self.press.take() {
                    let Some(item) = self.item(press.row, ctx).filter(|i| self.unavailable(i, ctx).is_none()) else {
                        return Task::none();
                    };
                    // Click to place: a click on a row that can be carried picks the part up, as a drag out of the row does.
                    if ctx.click_to_place && matches!(item, Item::Axial(..) | Item::Radial(..) | Item::Internal(..)) {
                        if !ctx.drag.active() {
                            self.start_drag(press.row, ctx);
                        }
                        return Task::none();
                    }
                    let now = Instant::now();
                    if self.last_click.is_some_and(|(row, at)| row == press.row && now.duration_since(at) < DOUBLE_CLICK) {
                        // The first click already added the part: the second only moves on to editing it.
                        self.last_click = None;
                        return iced::widget::operation::focus(INSPECTOR_FIRST_FIELD);
                    }
                    if self.click(item, ctx) {
                        self.last_click = Some((press.row, now));
                    }
                }
            }
            Message::Cancel => {
                self.shelf.cancel();
                self.press = None;
                self.dragging = None;
            }
            Message::CycleSymmetry(forward) => cycle_symmetry(ctx, forward),
            Message::SavePreset => {
                let captured = ctx.selection.part().and_then(|id| presets::Preset::capture(ctx.doc.rocket(), id));
                match captured {
                    Some(preset) => match presets::save(&preset, ctx.env.presets_dir.as_deref()) {
                        Ok(_) => {
                            ctx.notify(format!("Saved preset {}", preset.name));
                            self.reload_presets(ctx);
                        }
                        Err(e) => ctx.notify(format!("Could not save the preset: {e}")),
                    },
                    None => ctx.notify("Select a part to save as a preset"),
                }
            }
            Message::DeletePreset(i) => {
                if let Some(file) = self.presets.get(i).and_then(|p| p.file.clone()) {
                    let _ = std::fs::remove_file(file);
                    self.reload_presets(ctx);
                }
            }
        }
        Task::none()
    }

    /// `/` focuses search, `X` / `Shift+X` cycle the symmetry count, and `1` to `7` pick a category while the cursor is over
    /// the bin. Only called for keys no widget handled.
    pub fn on_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, _ctx: &Ctx) -> Option<Message> {
        let keyboard::Key::Character(c) = key else {
            return None;
        };
        let plain = modifiers.is_empty();
        match c.as_str() {
            "/" if plain => Some(Message::FocusSearch),
            c if (plain || modifiers == keyboard::Modifiers::SHIFT) && c.eq_ignore_ascii_case("x") => Some(Message::CycleSymmetry(!modifiers.shift())),
            digit if plain && self.hovered => {
                let n: usize = digit.parse().ok()?;
                (1..=Category::ALL.len()).contains(&n).then(|| Message::Category(Category::ALL[n - 1]))
            }
            _ => None,
        }
    }

    /// The row of `item`.
    fn row_view(&self, id: RowId, item: &Item, ctx: &Ctx) -> RowView {
        let rocket = ctx.doc.rocket();
        let reason = self.unavailable(item, ctx);
        let mut current = false;
        let (size, sil, deletable) = match item {
            Item::Axial(_, kind) => {
                let kind = sized(kind, self.sizing(ctx));
                let size = match &kind {
                    PartKind::NoseCone { shape: bowshock_model::NoseShape::TangentOgive, .. } => format!("Ogive · {}", size_label(&kind, ctx.units)),
                    _ => size_label(&kind, ctx.units),
                };
                (size, rows::Sil::fill(rows::axial_outline(&kind)), None)
            }
            Item::Radial(_, kind) => (radial_size_label(kind, ctx.units), rows::Sil::fill(rows::radial_outline(kind)), None),
            Item::Internal(_, kind) => {
                let inner = items::host_for(rocket, ctx.selection, items::zone_of(kind)).and_then(|h| items::host_inner(rocket, h));
                (internal_size(kind, inner, ctx.units), rows::internal_outline(kind), None)
            }
            Item::Motor(i) => {
                let m = &ctx.physics.motors().motors[*i];
                current = items::motor_mount(rocket, ctx.selection)
                    .and_then(|mount| rocket.active_configuration().slot(mount.id).and_then(|s| s.motor.as_ref()))
                    .is_some_and(|r| bowshock_sim::from_model::find_motor_index(ctx.physics.motors(), r) == Some(*i));
                let impulse = with_unit_scaled(m.total_impulse(), Quantity::Impulse, ctx.units, 0);
                let thrust = with_unit_scaled(m.average_thrust(), Quantity::Force, ctx.units, 0);
                let mut line = format!("{impulse} · {thrust} · {:.1} s", m.burn_time());
                // A motor not of the mount's bore (the tab lists every size, or a search found it) says what it is.
                if items::motor_mount(rocket, ctx.selection).is_some_and(|mount| (m.diameter - mount.inner_diameter).abs() > 0.0006) {
                    line = format!("Ø{} · {line}", num_scaled(m.diameter, Quantity::Length, ctx.units, 0).0);
                }
                (line, rows::motor_outline(), None)
            }
            Item::Preset(i) => {
                let entry = &self.presets[*i];
                (entry.preset.summary(), rows::preset_outline(&entry.preset), (!entry.builtin).then_some(*i))
            }
        };
        let active = ctx.drag.active();
        let carried = match item {
            Item::Axial(..) => ctx.drag.axial.as_ref().and_then(|d| d.row),
            Item::Radial(..) => ctx.drag.radial.as_ref().and_then(|d| d.row),
            Item::Internal(..) => ctx.drag.internal.as_ref().and_then(|d| d.row),
            Item::Motor(_) | Item::Preset(_) => None,
        };
        let state = if reason.is_some() {
            RowState::Unavailable
        } else if carried == Some(id.index) && self.dragging.is_some_and(|d| d.category == id.category) {
            RowState::Dragging
        } else if current {
            RowState::Current
        } else if !active && self.row_hover == Some(id) {
            RowState::Hovered
        } else {
            RowState::Idle
        };
        let name = match item {
            Item::Motor(i) => {
                let m = &ctx.physics.motors().motors[*i];
                format!("{} · {}", m.designation, m.manufacturer)
            }
            _ => self.name_of(item, ctx),
        };
        RowView { id, name, size, sil, state, reason: reason.unwrap_or_default(), deletable }
    }

    /// The rows to list: the category's, or with a search text every category's rows whose name matches.
    fn listed(&self, ctx: &Ctx) -> Vec<(RowId, Item)> {
        let needle = self.search.trim().to_lowercase();
        let categories: &[Category] = if needle.is_empty() { std::slice::from_ref(&self.category) } else { &Category::ALL };
        categories
            .iter()
            .flat_map(|&c| self.items(c, ctx).into_iter().enumerate().map(move |(i, item)| (RowId::new(c, i), item)))
            // Motors were matched (and ranked) by the motor search already.
            .filter(|(_, item)| needle.is_empty() || matches!(item, Item::Motor(_)) || self.name_of(item, ctx).to_lowercase().contains(&needle))
            .collect()
    }

    /// The Motors tab's one control under the search field: the button that opens the motor chooser (every filter, size and curve).
    fn motor_controls<'a>() -> Element<'a, Message> {
        button(text("Open motor chooser…").size(TEXT_LABEL).style(theme::colored(|t| t.accent))).padding([2.0, 0.0]).style(theme::ghost).on_press(Message::OpenChooser).boxed()
    }

    /// The bin: rail, header, the list, symmetry footer.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        let rail = column(Category::ALL.iter().map(|&c| rail_button(c.icon(), c == self.category && self.search.trim().is_empty(), Message::Category(c))))
            .width(RAIL_W);
        let rail = container(rail)
            .height(Fill)
            .style(|theme: &Theme| container::Style { background: Some(Background::Color(theme::tokens(theme).bg_100)), ..container::Style::default() });

        let listed = self.listed(ctx);
        let searching = !self.search.trim().is_empty();
        let title = if searching { "RESULTS" } else { self.category.label() };
        let header = container(row![label(title), Space::new().width(Fill), label(listed.len().to_string())].align_y(iced::Center))
            .padding([SPACE_1, theme::PAD_PANEL])
            .width(Fill);

        let search = stack![
            text_input("Search parts", &self.search)
                .id(SEARCH_ID)
                .on_input(Message::Search)
                .size(TEXT_BODY)
                .padding([4.0, SPACE_2])
                .padding(iced::Padding { left: 26.0, right: 24.0, top: 4.0, bottom: 4.0 })
                .style(theme::input),
            container(canvas_widget(Magnifier).width(14).height(14)).padding(iced::Padding { left: 8.0, top: 8.0, ..iced::Padding::ZERO }),
            container(container(text("/").font(MONO).size(TEXT_LABEL)).padding([0.0, 4.0]).style(theme::keycap)).align_right(Fill).padding(iced::Padding {
                right: 6.0,
                top: 6.0,
                ..iced::Padding::ZERO
            }),
        ];
        let size_row = row![
            checkbox(self.size_to_selection)
                .label("Size to selection")
                .size(12)
                .text_size(TEXT_LABEL)
                .spacing(6)
                .style(theme::check)
                .on_toggle(Message::SizeToSelection),
            text(rocket.reference_diameter().map(|d| format!("Ø{}", len(d, ctx.units))).unwrap_or_default()).font(MONO).size(TEXT_LABEL),
        ]
        .spacing(SPACE_1)
        .align_y(iced::Center);
        let sizing: Element<'_, Message> = if self.category == Category::Motors { Self::motor_controls() } else { size_row.boxed() };
        let controls = container(column![search, sizing].spacing(SPACE_2)).padding([SPACE_1, theme::PAD_PANEL]);

        let mut rows: Vec<Element<'_, Message>> = Vec::new();
        if self.category == Category::Presets && !searching {
            let can_save = ctx.selection.part().is_some();
            rows.push(
                container(
                    button(text("Save selection as preset").size(TEXT_LABEL)).style(theme::ghost).on_press_maybe(can_save.then_some(Message::SavePreset)),
                )
                .padding([SPACE_1, theme::PAD_PANEL])
                .boxed(),
            );
        }
        let empty = listed.is_empty().then(|| match self.category {
            Category::Motors if items::motor_mount(rocket, ctx.selection).is_none() => "No motor mount. Add one under Internal.".to_string(),
            _ if searching => "No part matches".to_string(),
            Category::Motors => match items::motor_mount(rocket, ctx.selection) {
                Some(m) => format!("No motor of Ø{} {} matches. The motor chooser lists other sizes.", len(m.inner_diameter, ctx.units), len_unit(ctx.units)),
                None => String::new(),
            },
            _ => String::new(),
        });
        rows.extend(listed.iter().map(|(id, item)| rows::entry(self.row_view(*id, item, ctx))));
        if let Some(message) = empty.filter(|m| !m.is_empty()) {
            rows.push(container(text(message).size(TEXT_LABEL).style(theme::faint)).padding(theme::PAD_PANEL).boxed());
        }
        let list = scrollable(column(rows).width(Fill)).height(Fill).direction(theme::thin_scrollbar()).style(theme::scroll);

        let rule = || container(Space::new()).width(Fill).height(1).style(theme::hairline);
        let zones = self.zones(ctx);
        // A part from the catalogue in hand: the list and the shelf are one zone (letting go anywhere on them deletes it).
        let lower: Element<'_, Message> = match zones {
            Some(Zones::Whole(zone)) => stack![column![list, rule(), self.shelf.view(ctx)], zone].boxed(),
            Some(Zones::Split(delete, save)) => {
                let shelf = match save {
                    Some(save) => stack![self.shelf.view(ctx), save].boxed(),
                    None => self.shelf.view(ctx),
                };
                column![stack![list, delete], rule(), shelf].boxed()
            }
            None => column![list, rule(), self.shelf.view(ctx)].boxed(),
        };
        let body = column![header, rule(), controls, rule(), lower, rule(), symmetry_footer(ctx)].width(Fill).height(Fill);
        let content = container(row![rail, body]).height(Fill).style(theme::panel);
        let mut area = mouse_area(content).on_enter(Message::Hover(true)).on_exit(Message::Hover(false));
        // Click to place: with a part in hand, a press on the bin (that no row or button took) puts it back or deletes it.
        if ctx.click_to_place && ctx.drag.in_hand() {
            area = area.on_press(Message::BinPress);
        }
        // Always a stack, the cue or nothing over the bin, so the bin's hover state survives the cue coming and going.
        stack![area, shelf::probe(&ctx.bin_bounds)].boxed()
    }

    /// What a carried part over the bin is told: `Drop to save` over the shelf for one picked up off the rocket, else `Drop to delete`
    /// (letting go deletes it, or discards one from the catalogue), with whether it is the deleting one. `None` while nothing is carried or the
    /// cursor is elsewhere.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn cue_words(&self, ctx: &Ctx) -> Option<(&'static str, bool)> {
        if !ctx.over_bin || !ctx.drag.in_hand() {
            return None;
        }
        let picked = Self::picked(ctx);
        // A part from the catalogue is deleted wherever it is let go in the bin; over the shelf (inside the bin) a carried part from
        // the rocket or an instance is saved.
        if picked && ctx.over_shelf && ctx.assembly_doc.is_none() {
            return Some((DROP_TO_SAVE, false));
        }
        Some((DROP_TO_DELETE, true))
    }

    /// Whether what is in hand was picked up off the rocket (or is an instance), rather than pulled from the bin.
    fn picked(ctx: &Ctx) -> bool {
        ctx.drag.instance.as_ref().is_some_and(|c| c.moving.is_some())
            || ctx.drag.axial.as_ref().is_some_and(|d| d.origin.is_some())
            || ctx.drag.radial.as_ref().is_some_and(|d| d.origin.is_some())
            || ctx.drag.internal.as_ref().is_some_and(|d| d.origin.is_some())
            || ctx.drag.lifted.is_some()
    }

    /// While anything is in hand, the drop zones. A part from the catalogue gets one zone over the list and the shelf together,
    /// `Drop to delete` (it is discarded wherever it is let go in the bin). Something picked up off the rocket gets the list as
    /// `Drop to delete` and, outside an assembly document, the shelf as `Drop to save`. Muted (dashed outline, centred words) until
    /// the cursor is over one, then highlighted: `err` for delete, `accent` for save. Stacked layers, so no size changes.
    fn zones<'a>(&self, ctx: &Ctx) -> Option<Zones<'a>> {
        if !ctx.drag.in_hand() {
            return None;
        }
        if !Self::picked(ctx) {
            return Some(Zones::Whole(drop_zone(DROP_TO_DELETE, ZoneTone::Delete, ctx.over_bin)));
        }
        let save_zone = ctx.assembly_doc.is_none();
        let on_shelf = save_zone && ctx.over_shelf;
        let on_list = ctx.over_bin && !on_shelf;
        let list = drop_zone(DROP_TO_DELETE, ZoneTone::Delete, on_list);
        let shelf = save_zone.then(|| drop_zone(DROP_TO_SAVE, ZoneTone::Save, on_shelf));
        Some(Zones::Split(list, shelf))
    }
}

/// The drop zones over the bin while something is in hand (see `State::zones`).
enum Zones<'a> {
    /// One zone over the list and the shelf.
    Whole(Element<'a, Message>),
    /// The list's zone, and the shelf's when there is one.
    Split(Element<'a, Message>, Option<Element<'a, Message>>),
}

#[derive(Clone, Copy)]
enum ZoneTone {
    Delete,
    Save,
}

impl ZoneTone {
    fn color(self, t: &crate::tokens::Tokens) -> iced::Color {
        match self {
            Self::Delete => t.err,
            Self::Save => t.accent,
        }
    }
}

/// One drop zone: a dashed outline (solid and tinted when `active`) with its words centred, as a layer over what it covers.
fn drop_zone<'a>(words: &'static str, tone: ZoneTone, active: bool) -> Element<'a, Message> {
    let ground = container(Space::new()).width(Fill).height(Fill).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        let color = if active { tone.color(t).scale_alpha(0.16) } else { t.bg_100.scale_alpha(0.55) };
        let border = if active { theme::frame(tone.color(t)) } else { iced::Border::default() };
        container::Style { background: Some(Background::Color(color)), border, ..container::Style::default() }
    });
    let inset = container(if active { Space::new().boxed() } else { crate::widgets::dashed::frame(|t| t.line_200) }).padding(3).width(Fill).height(Fill);
    let words = container(text(words).font(MONO).size(TEXT_BODY).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        text::Style { color: Some(if active { tone.color(t) } else { t.ink_muted }), ..text::Style::default() }
    }))
    .padding([SPACE_1, theme::PAD_PANEL])
    .style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        container::Style {
            background: Some(Background::Color(t.bg_300)),
            border: theme::frame(if active { tone.color(t) } else { t.line_200 }),
            ..container::Style::default()
        }
    });
    let words = container(words).center(Fill);
    stack![ground, inset, words].boxed()
}

/// `X` / `Shift+X` / the mouse wheel mid-drag: the next (or previous) symmetry count. A radial group in the air takes it as its
/// own count (a group from the bin also sets the count for the next one; a picked-up group keeps its own); otherwise it is the
/// bin's count.
pub fn cycle_symmetry(ctx: &mut Ctx, forward: bool) {
    let step = |n: u8| {
        let at = SYMMETRY.iter().position(|(c, _)| *c == n).unwrap_or(0);
        SYMMETRY[(at + if forward { 1 } else { SYMMETRY.len() - 1 }) % SYMMETRY.len()].0
    };
    // A part carried over a tube's side (it would become a pod) takes the count as its copies.
    if let Some(drag) = ctx.drag.axial.as_mut() {
        drag.count = step(drag.count);
        if drag.origin.is_none() {
            ctx.drag.symmetry = drag.count;
        }
        return;
    }
    match ctx.drag.radial.as_mut() {
        Some(drag) => {
            drag.count = step(drag.count);
            // A group from the bin, or one pulled free of the rocket, makes the count the Symmetry selection too.
            if drag.origin.is_none() || drag.detached {
                ctx.drag.symmetry = drag.count;
            }
        }
        None => {
            // Nothing carried: a selected radial group (fins, lugs, buttons, a pod set) steps its own count in place.
            let selected = ctx.selection.part().and_then(|id| ctx.doc.rocket().radial(id)).map(|r| r.count);
            ctx.drag.symmetry = step(selected.unwrap_or(ctx.drag.symmetry));
            if selected.is_some() {
                recount_selection(ctx, ctx.drag.symmetry);
            }
        }
    }
}

/// Whether a selected part is a member of an assembly instance: the status strip says why its edit does not happen.
fn refuse_selected_member(ctx: &mut Ctx) -> bool {
    match ctx.selected_parts().into_iter().find(|&id| ctx.is_member(id)) {
        Some(id) => assembly::refuse_member(ctx, id),
        None => false,
    }
}

/// Gives the selected radial group (if one is selected) `count` copies in place, as one undo step.
fn recount_selection(ctx: &mut Ctx, count: u8) {
    let Some(id) = ctx.selection.part() else { return };
    let Some(radial) = ctx.doc.rocket().radial(id).filter(|r| r.count != count) else { return };
    let (kind, label) = (radial.kind.clone(), if ctx.doc.rocket().is_pod(id) { "Set pod count" } else { "Set fin count" });
    ctx.doc.edit(label, |r| r.set_radial(id, kind, count));
}

/// Rounds the selected radial group's start angle (if one is selected) to a multiple of `degrees`, as one undo step. The copies
/// of an unevenly spaced group turn with it.
fn snap_selection(ctx: &mut Ctx, degrees: u8) {
    let Some(id) = ctx.selection.part() else { return };
    let Some(radial) = ctx.doc.rocket().radial(id) else { return };
    let (parent, offset) = (radial.parent, radial.offset);
    let start = radial.angles().first().copied().unwrap_or(radial.angle);
    // The same rounding the viewport's radial drop applies (see `pick::surface_target`).
    let step = f64::from(degrees).to_radians();
    let snapped = ((start / step).round() * step).rem_euclid(std::f64::consts::TAU);
    let off = (snapped - start).rem_euclid(std::f64::consts::TAU);
    if off < 1e-9 || std::f64::consts::TAU - off < 1e-9 {
        return;
    }
    ctx.doc.edit("Snap angle", |r| {
        let _ = r.move_radial(id, parent, offset, snapped);
    });
}

/// The footer pinned at the bin's foot: the symmetry count (with the `X` key that cycles it) and the angle snap. With a radial
/// group selected and nothing carried, a count re-counts it and a snap step rounds its start angle, each as one undo step.
fn symmetry_footer<'a>(ctx: &'a Ctx) -> Element<'a, Message> {
    let key = button(container(text("X").font(MONO).size(TEXT_LABEL)).padding([0.0, 4.0]).style(theme::keycap))
        .padding(0)
        .style(|_, _| button::Style::default())
        .on_press(Message::CycleSymmetry(true));
    let head = row![label("SYMMETRY"), Space::new().width(Fill), key].align_y(iced::Center);
    // With a radial group selected (and nothing carried) the footer shows, and sets, that group's count.
    let shown = (!ctx.drag.active()).then(|| ctx.selection.part().and_then(|id| ctx.doc.rocket().radial(id)).map(|r| r.count)).flatten();
    let shown = shown.unwrap_or(ctx.drag.symmetry);
    let count = row![
        canvas_widget(SymmetryGlyph { count: shown }).width(22).height(22),
        segmented_dense(&SYMMETRY, shown, Message::Symmetry, Dense { height: 26.0, pad: 7.0, size: 12.0 }, true)
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center);
    let snap = row![
        text("Angle snap").size(TEXT_BODY).style(theme::muted),
        Space::new().width(Fill),
        segmented_dense(&ANGLE_SNAP, ctx.drag.angle_snap, Message::AngleSnap, Dense { height: 22.0, pad: 6.0, size: 11.0 }, false)
    ]
    .align_y(iced::Center);
    container(column![head, count, snap].spacing(SPACE_2)).padding(theme::PAD_PANEL).width(Fill).boxed()
}

/// The size line of an internal part, in the unit set's units. Diameters that follow the part it goes in (`inner`, its bore) are
/// shown resolved.
fn internal_size(kind: &InternalKind, inner: Option<f64>, u: UnitSystem) -> String {
    let dia = |v: Option<f64>| v.or(inner).map_or("Ø auto".to_string(), |d| format!("Ø{}", len(d, u)));
    match *kind {
        InternalKind::InnerTube { outer_diameter, length, .. } => format!("Ø{} × {}", len(outer_diameter, u), len(length, u)),
        InternalKind::CenteringRing { outer_diameter, thickness, .. } => format!("{} × {}", dia(outer_diameter), len(thickness, u)),
        InternalKind::Bulkhead { diameter, thickness } => format!("{} × {}", dia(diameter), len(thickness, u)),
        InternalKind::Coupler { outer_diameter, length, .. } => format!("{} × {}", dia(outer_diameter), len(length, u)),
        InternalKind::Parachute { diameter, line_count, .. } => format!("Ø{} · {line_count} lines", len(diameter, u)),
        InternalKind::Streamer { length, width, .. } => format!("{} × {}", len(width, u), len(length, u)),
        InternalKind::ShockCord { length, .. } => format!("{} long", len(length, u)),
        InternalKind::MassComponent { mass, length, .. } => format!("{} · {}", with_unit_scaled(mass, Quantity::Mass, u, 0), len(length, u)),
        InternalKind::EjectionCharge { ref setup } => {
            let charge = setup.charge.map_or("auto".to_string(), |c| with_unit_scaled(c, Quantity::Mass, u, 1));
            format!("{charge} · {}", setup.role.name().to_lowercase())
        }
    }
}

/// The magnifier in the search field.
struct Magnifier;

impl<M> canvas::Program<M> for Magnifier {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let stroke = Stroke::default().with_color(theme::tokens(theme).ink_faint).with_width(1.25);
        frame.stroke(&Path::circle(Point::new(5.5, 5.5), 4.0), stroke);
        frame.stroke(&Path::line(Point::new(8.5, 8.5), Point::new(12.5, 12.5)), stroke);
        vec![frame.into_geometry()]
    }
}

/// The symmetry glyph: `count` spokes around a small ring, in `accent`.
struct SymmetryGlyph {
    count: u8,
}

impl<M> canvas::Program<M> for SymmetryGlyph {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let stroke = Stroke::default().with_color(theme::tokens(theme).accent).with_width(1.5);
        let c = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let r = bounds.width.min(bounds.height) / 2.0 - 1.0;
        for k in 0..self.count.max(1) {
            let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * f32::from(k) / f32::from(self.count.max(1));
            frame.stroke(&Path::line(Point::new(c.x + a.cos() * r * 0.35, c.y + a.sin() * r * 0.35), Point::new(c.x + a.cos() * r, c.y + a.sin() * r)), stroke);
        }
        frame.stroke(&Path::circle(c, r * 0.3), stroke);
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::ui::size_label;
    use crate::units::UnitSystem;

    #[test]
    fn defaults_follow_the_reference_diameter() {
        let cat = axial_catalogue();
        let (nose, tube, transition) = (&cat[0].1, &cat[5].1, &cat[6].1);
        assert_eq!(size_label(tube, UnitSystem::MM_G_S), "Ø76.2 × 600.0");
        assert_eq!(size_label(transition, UnitSystem::MM_G_S), "Ø76.2 → Ø54.0 × 76.2");
        assert_eq!(sized(nose, Some(0.1)).fore_diameter().max(sized(nose, Some(0.1)).aft_diameter()), 0.1);
        // A transition keeps its ratio and its length.
        let big = sized(transition, Some(0.1524));
        assert_eq!(size_label(&big, UnitSystem::MM_G_S), "Ø152.4 → Ø108.0 × 76.2");
        assert_eq!(sized(tube, None), *tube);
    }

    #[test]
    fn size_lines_follow_the_kit() {
        let coupler = &structure_catalogue()[3].1;
        let u = UnitSystem::MM_G_S;
        assert_eq!(internal_size(coupler, None, u), "Ø auto × 152.4");
        assert_eq!(internal_size(&mass_catalogue()[4].1, None, u), "100 g · 30.0");
        // In a mixed set the lengths are inches and the mass kilograms in the same row.
        let mixed = u.with(crate::units::Family::Length, "in").with(crate::units::Family::Mass, "kg");
        assert_eq!(internal_size(&mass_catalogue()[4].1, None, mixed), "0.100 kg · 1.18");
        // A charge says its grams (or auto) and its role.
        let charge = recovery_catalogue().pop().unwrap().1;
        assert_eq!(internal_size(&charge, None, u), "auto · primary");
        let set = InternalKind::EjectionCharge { setup: bowshock_model::ChargeSetup { charge: Some(0.0026), ..Default::default() } };
        assert_eq!(internal_size(&set, None, u), "2.6 g · primary");
    }

    #[test]
    fn the_bin_offers_an_ejection_charge_that_goes_at_the_fore_end_of_the_forward_tube() {
        let (name, kind) = recovery_catalogue().into_iter().last().unwrap();
        assert_eq!(name, "Ejection charge");
        assert!(matches!(&kind, InternalKind::EjectionCharge { setup } if *setup == bowshock_model::ChargeSetup::default()));
        let mut r = bowshock_model::Rocket::default();
        r.insert(0, axial_catalogue()[0].1.clone()).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
        let host = items::host_for(&r, crate::app::Selection::None, items::zone_of(&kind)).unwrap();
        assert_eq!(host, tube);
        let first = items::default_offset(&r, host, &kind);
        assert_eq!(first, 0.0);
        let id = r.attach_internal(host, first, kind.clone()).unwrap();
        assert!(r.charge_setup(id).is_some());
        assert!((items::default_offset(&r, host, &kind) - (0.6 - bowshock_model::CHARGE_LENGTH)).abs() < 1e-9, "the second goes aft");
    }

    /// An app with a rocket with a 38 mm motor mount, and a bin on its Motors tab.
    fn motor_tab() -> (crate::app::App, State) {
        use bowshock_model::NoseShape;
        let mut app = crate::app::App::new();
        app.ctx_mut().doc.edit("Build", |r| {
            r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
            let tube = r.insert(1, PartKind::BodyTube { length: 0.9, diameter: 0.0762 }).unwrap();
            r.attach_internal(tube, 0.5, InternalKind::InnerTube { outer_diameter: 0.040, thickness: 0.001, length: 0.34, motor_mount: true, overhang: 0.0 })
                .unwrap();
        });
        app.sync();
        let mut bin = State::from_env(&app.ctx().env);
        let _ = bin.update(Message::Category(Category::Motors), app.ctx_mut());
        (app, bin)
    }

    #[test]
    fn the_motors_tab_ranks_a_search_and_lists_only_current_motors_of_the_bore() {
        let (mut app, mut bin) = motor_tab();
        let designations = |app: &crate::app::App, bin: &State| -> Vec<String> {
            let db = app.ctx().physics.motors();
            bin.motors(app.ctx()).into_iter().map(|i| db.motors[i].designation.clone()).collect()
        };
        assert!(!designations(&app, &bin).is_empty());
        // By impulse, only motors of the bore that are still made.
        let db = app.ctx().physics.motors().clone();
        let rows = bin.motors(app.ctx());
        assert!(rows.iter().all(|&i| (db.motors[i].diameter - 0.038).abs() < 0.001 && !db.motors[i].discontinued()));
        assert!(rows.windows(2).all(|w| db.motors[w[0]].total_impulse() <= db.motors[w[1]].total_impulse()));
        // A loosely typed designation of a motor of this bore is first; the 29 mm H128W does not fit a 38 mm bore.
        let _ = bin.update(Message::Search("at j350".into()), app.ctx_mut());
        assert_eq!(designations(&app, &bin).first().map(String::as_str), Some("J350W"));
        let _ = bin.update(Message::Search("h128".into()), app.ctx_mut());
        assert!(designations(&app, &bin).is_empty());
        // The chooser is one click away, on the active configuration.
        let active = app.ctx().doc.rocket().active_config_id();
        let _ = bin.update(Message::OpenChooser, app.ctx_mut());
        assert!(app.ctx().doc.rocket().configuration(active).is_some());
    }
}
