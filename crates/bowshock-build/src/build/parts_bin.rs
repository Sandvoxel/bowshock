//! The parts bin: the rail of six categories, a grid of labelled tiles for the parts of each (default size on hover, the reason a
//! part cannot be added in its tooltip), the search across every category, the "size to rocket" toggle, a one-line `SAVED` shelf and, only
//! while a radial part is being placed, the copies and angle snap for the next part (design/components/PartsBin, Symmetry).
//! Presets stay ruled rows: their names are what tells them apart. Motors are chosen in the configuration picker, not here.
//!
//! Module contract (see `ARCHITECTURE.md`): [`State`] is this module's state, [`Message`] its messages; the app calls
//! [`State::update`], [`State::view`] and [`State::on_key`] with the shared [`Ctx`].
//!
//! * A press on a row that moves past [`DRAG_SLOP`] starts a drag (axial, radial and internal rows) through `crate::drag`;
//!   one that does not is a click: it attaches the part aft of the selection or at the best node ([`items`]). A second click on
//!   the same row within [`DOUBLE_CLICK`] does not add another part: it focuses the inspector's first field
//!   ([`INSPECTOR_FIRST_FIELD`]).
//! * Motor rows list the motors that fit the selected (else first) motor mount that ThrustCurve.org still lists, ranked by what
//!   the search text matches (`bowshock_motors::search`); a click sets the active configuration's motor. Every other filter, the
//!   other sizes and the motor's curve and numbers are in the motor chooser, which the tab's *Open motor chooser…* button opens.
//!   Preset rows add a saved assembly ([`presets`]); a right click on a user preset deletes it.
//! * The copies count and the angle snap are for the next part placed: they never change a part that is already on the rocket (its
//!   own count is in the Inspector).
//! * Something picked up off the rocket and carried over the bin is deleted on release (a thin strip at the bin's foot says so, and
//!   the shelf's head says `Drop to save`); a part from the bin let go there is discarded without a word.
//! * Keys: `/` focuses search, `X` / `Shift+X` cycle the copies count, and `1` to `6` switch category **only while the cursor is
//!   over the bin**, so the viewport keeps `1` to `4` for its inside views everywhere else.

pub mod items;
pub mod presets;
mod rows;
pub mod shelf;
pub mod tiles;

use std::time::{Duration, Instant};

use bowshock_model::{AssemblyId, InternalKind, PartKind};
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke};
use iced::widget::{button, canvas as canvas_widget, column, container, mouse_area, row, scrollable, stack, text, text_input, Space};
use iced::{keyboard, mouse, Background, Element, Fill, Point, Rectangle, Renderer, Task, Theme, Widget};

// Re-exported for the surfaces that add parts elsewhere (Station Lanes menus).
use items::Item;
#[allow(unused_imports)]
pub use items::{airframe_items, axial_catalogue, internal_catalogue, mass_catalogue, radial_catalogue, recovery_catalogue, sized, structure_catalogue, RowId};
use presets::PresetEntry;
use rows::{RowState, RowView};

use crate::build::{BuildCtx, BuildRef};
use crate::{assembly, drag};
use bowshock_app_core::{Action, Ctx};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{RAIL_W, SPACE_1, SPACE_2, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui::{label, len, len_unit, radial_size_label, size_label};
use bowshock_ui::units::{with_unit_scaled, Quantity, UnitSystem};
use bowshock_ui::widgets::icons::{rail_button, RailIcon};
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};
use bowshock_ui::widgets::target;
use bowshock_ui::widgets::tip::{self, Tip};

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
    /// Saved assemblies.
    Presets,
}

impl Category {
    /// Every category, in rail order.
    pub const ALL: [Category; 6] = [Category::Airframe, Category::Fins, Category::Internal, Category::Recovery, Category::Mass, Category::Presets];

    /// The uppercase header label.
    pub fn label(self) -> &'static str {
        match self {
            Category::Airframe => "AIRFRAME",
            Category::Fins => "FINS & GUIDES",
            Category::Internal => "INTERNAL",
            Category::Recovery => "RECOVERY",
            Category::Mass => "MASS",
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
            Category::Presets => RailIcon::Presets,
        }
    }
}

/// The parts bin's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// A rail category was picked.
    Category(Category),
    /// Copies for the next radial part placed.
    Symmetry(u8),
    /// Angle snap for radial parts, degrees (0 for none).
    AngleSnap(u8),
    /// The search text changed.
    Search(String),
    /// `/`: focus the search field.
    FocusSearch,
    /// "Size to rocket" toggled.
    SizeToRocket(bool),
    /// The `SAVED` head was pressed: open or close the shelf.
    ToggleShelf,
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
    size_to_rocket: bool,
    /// The saved shelf shows its body (it opens on a press of its head).
    shelf_open: bool,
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
    pub fn sync_shelf(&mut self, ctx: BuildRef<'_>) {
        self.shelf.sync(ctx);
    }

    /// The bin on the airframe list, with the built-in presets and the user's from `env.presets_dir` loaded.
    pub fn from_env(env: &bowshock_app_core::env::Env) -> Self {
        let presets_dir = env.presets_dir.as_deref();
        State {
            category: Category::Airframe,
            search: String::new(),
            size_to_rocket: true,
            shelf_open: false,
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
        self.size_to_rocket.then(|| ctx.doc.rocket().reference_diameter()).flatten()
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
            Category::Presets => (0..self.presets.len()).map(Item::Preset).collect(),
        }
    }

    fn item(&self, id: RowId, ctx: &Ctx) -> Option<Item> {
        self.items(id.category, ctx).into_iter().nth(id.index)
    }

    fn name_of(&self, item: &Item) -> String {
        match item {
            Item::Axial(n, _) | Item::Radial(n, _) | Item::Internal(n, _) => (*n).to_string(),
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
                if *name == items::BAY_NAME && !items::has_body_tube(rocket) {
                    return Some(items::BAY_NEEDS_TUBE.into());
                }
                (*name == "Payload bay" && !rocket.internals().iter().any(|i| matches!(i.kind, InternalKind::Coupler { .. })))
                    .then(|| "Payload bay needs a coupler above it".into())
            }
            Item::Radial(..) => rocket.parts().is_empty().then(|| "Needs an airframe part to attach to".into()),
            Item::Internal(_, kind) => items::host_for(rocket, ctx.selection, items::zone_of(kind)).is_none().then(|| "Needs a body tube to go in".into()),
            Item::Preset(i) => self.presets[*i].preset.unavailable(rocket, ctx.selection).map(Into::into),
        }
    }

    /// Why row `id` is unavailable, `None` when it can be added (for the app's tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn row_unavailable(&self, id: RowId, ctx: &Ctx) -> Option<String> {
        self.item(id, ctx).and_then(|item| self.unavailable(&item, ctx))
    }

    /// Starts dragging row `id`, if it can be dragged and placed.
    fn start_drag(&mut self, id: RowId, ctx: &mut BuildCtx<'_>) {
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
            Item::Preset(_) => return,
        }
        self.dragging = Some(id);
    }

    /// Adds `item` by a click. Returns whether something was added.
    fn click(&mut self, item: Item, ctx: &mut BuildCtx<'_>) -> bool {
        match item {
            Item::Axial(name, kind) => {
                let kind = sized(&kind, self.sizing(ctx));
                items::attach_axial(ctx, name, kind).is_some()
            }
            Item::Radial(name, kind) => items::attach_radial(ctx, name, kind).is_some(),
            Item::Internal(name, kind) => items::attach_internal(ctx, name, kind).is_some(),
            Item::Preset(i) => self.presets[i].preset.clone().apply(ctx).is_some(),
        }
    }

    fn reload_presets(&mut self, ctx: &Ctx) {
        self.presets = presets::load_all(ctx.env.presets_dir.as_deref());
    }

    /// Handles one of the bin's messages.
    pub fn update(&mut self, message: Message, ctx: &mut BuildCtx<'_>) -> Task<Action<Message>> {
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
                // A group pulled free of the rocket is a new one again: it takes the count as it lands.
                if let Some(drag) = ctx.drag.radial.as_mut().filter(|d| d.detached) {
                    drag.count = n;
                }
            }
            Message::AngleSnap(degrees) => ctx.drag.angle_snap = degrees,
            Message::Search(s) => self.search = s,
            Message::FocusSearch => return iced::widget::operation::focus(SEARCH_ID),
            Message::SizeToRocket(on) => self.size_to_rocket = on,
            Message::ToggleShelf => self.shelf_open = !self.shelf_open,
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
    fn row_view(&self, id: RowId, item: &Item, ctx: BuildRef<'_>) -> RowView {
        let rocket = ctx.doc.rocket();
        let reason = self.unavailable(item, ctx.core);
        let (size, sil, deletable) = match item {
            Item::Axial(name, kind) => {
                let kind = sized(kind, self.sizing(ctx.core));
                let sil = if *name == items::BAY_NAME { rows::bay_outline() } else { rows::Sil::fill(rows::axial_outline(&kind)) };
                (size_label(&kind, ctx.units), sil, None)
            }
            Item::Radial(_, kind) => (radial_size_label(kind, ctx.units), rows::Sil::fill(rows::radial_outline(kind)), None),
            Item::Internal(_, kind) => {
                let inner = items::host_for(rocket, ctx.selection, items::zone_of(kind)).and_then(|h| items::host_inner(rocket, h));
                (internal_size(kind, inner, ctx.units), rows::internal_outline(kind), None)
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
            Item::Preset(_) => None,
        };
        let state = if reason.is_some() {
            RowState::Unavailable
        } else if carried == Some(id.index) && self.dragging.is_some_and(|d| d.category == id.category) {
            RowState::Dragging
        } else if !active && self.row_hover == Some(id) {
            RowState::Hovered
        } else {
            RowState::Idle
        };
        let name = self.name_of(item);
        // On an empty rocket the one part that can start it is marked.
        let start = reason.is_none() && rocket.ids().is_empty() && matches!(item, Item::Axial(_, PartKind::NoseCone { .. }));
        RowView { id, name, size, sil, state, reason: reason.unwrap_or_default(), deletable, start }
    }

    /// The rows to list: the category's, or with a search text every category's rows whose name matches.
    fn listed(&self, ctx: &Ctx) -> Vec<(RowId, Item)> {
        let needle = self.search.trim().to_lowercase();
        // A search spans every category.
        let categories: &[Category] = if needle.is_empty() { std::slice::from_ref(&self.category) } else { &Category::ALL };
        categories
            .iter()
            .flat_map(|&c| self.items(c, ctx).into_iter().enumerate().map(move |(i, item)| (RowId::new(c, i), item)))
            .filter(|(_, item)| needle.is_empty() || self.found_by(item, &needle))
            .collect()
    }

    /// Whether `item` is found by the lower-case search text `needle`: by its name, or by what else it is called (its aliases in
    /// `builder/items.toml`: the disc tile is also a centering ring and an e-bay bulkhead).
    fn found_by(&self, item: &Item, needle: &str) -> bool {
        let aliases = match item {
            Item::Axial(name, _) | Item::Radial(name, _) | Item::Internal(name, _) => items::aliases(name),
            Item::Preset(_) => &[],
        };
        self.name_of(item).to_lowercase().contains(needle) || aliases.iter().any(|a| a.contains(needle))
    }

    /// The noun of what category `c` lists, for the count in the header's tooltip.
    fn noun(c: Category, n: usize) -> &'static str {
        match (c, n == 1) {
            (Category::Presets, true) => "preset",
            (Category::Presets, false) => "presets",
            (_, true) => "part",
            (_, false) => "parts",
        }
    }

    /// The `Ø` toggle of the header: new airframe parts start at the rocket's reference diameter (on), or at their own default.
    fn size_toggle<'a>(&self, ctx: &'a Ctx) -> Element<'a, Message> {
        let on = self.size_to_rocket;
        let toggle =
            button(text("Ø").font(MONO).size(TEXT_LABEL)).padding([1.0, 6.0]).on_press(Message::SizeToRocket(!on)).style(move |theme: &Theme, status| {
                let t = theme::tokens(theme);
                let mut style = theme::ghost(theme, status);
                style.text_color = if on { t.accent } else { t.ink_muted };
                style.border = theme::frame(if on { t.accent } else { t.line_100 });
                style
            });
        let mut tip = Tip::new(if on { "New parts take the rocket's Ø" } else { "New parts keep their own Ø" })
            .body("A part let go between two others still takes their diameter, so it can differ from this one.");
        if let Some(d) = ctx.doc.rocket().reference_diameter() {
            tip = tip.row("Rocket Ø", format!("{} {}", len(d, ctx.units), len_unit(ctx.units)));
        }
        tip.over(toggle.boxed(), iced::widget::tooltip::Position::Bottom)
    }

    /// Whether the copies and angle snap show: only while a radial part is being placed (the Fins tab is open, or one is carried).
    fn shows_copies(&self, ctx: BuildRef<'_>) -> bool {
        ctx.drag.radial.is_some() || (self.category == Category::Fins && self.search.trim().is_empty())
    }

    /// The bin: rail, header, the list, the shelf, and what is only there for the moment (the copies, the delete strip).
    pub fn view<'a>(&'a self, ctx: BuildRef<'a>) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        let rail = column(Category::ALL.iter().map(|&c| {
            let button = rail_button(c.icon(), c == self.category && self.search.trim().is_empty(), Message::Category(c));
            target::mark(button, target::id(target::RAIL, c.icon().name()))
        }))
        .width(RAIL_W);
        let rail = container(rail)
            .height(Fill)
            .style(|theme: &Theme| container::Style { background: Some(Background::Color(theme::tokens(theme).bg_100)), ..container::Style::default() });

        let listed = self.listed(ctx.core);
        let searching = !self.search.trim().is_empty();
        let title = if searching { "RESULTS" } else { self.category.label() };
        let count = format!("{} {}", listed.len(), Self::noun(self.category, listed.len()));
        let mut head_cells: Vec<Element<'_, Message>> = vec![tip::hover(label(title), count), Space::new().width(Fill).boxed()];
        if self.category == Category::Airframe && !searching && rocket.reference_diameter().is_some() {
            head_cells.push(self.size_toggle(ctx.core));
        }
        let header = container(row(head_cells).align_y(iced::Center)).padding([SPACE_1, theme::PAD_PANEL]).width(Fill);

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
        let controls = container(search).padding([SPACE_1, theme::PAD_PANEL]);

        let mut list: Vec<Element<'_, Message>> = Vec::new();
        if self.category == Category::Presets && !searching {
            let can_save = ctx.selection.part().is_some();
            list.push(
                container(
                    button(text("Save selection as preset").size(TEXT_LABEL)).style(theme::ghost).on_press_maybe(can_save.then_some(Message::SavePreset)),
                )
                .padding([SPACE_1, theme::PAD_PANEL])
                .boxed(),
            );
        }
        let empty = listed.is_empty().then(|| match self.category {
            _ if searching => "No part matches".to_string(),
            _ => String::new(),
        });
        // Parts are an icon grid; presets stay rows (their names tell them apart).
        let (mut tiles, mut rows_) = (Vec::new(), Vec::new());
        for (id, item) in &listed {
            let view = self.row_view(*id, item, ctx);
            if matches!(item, Item::Preset(_)) {
                rows_.push(rows::entry(view));
            } else {
                tiles.push(rows::tile(view));
            }
        }
        if !tiles.is_empty() {
            list.push(container(rows::grid(tiles)).padding([SPACE_2, SPACE_2]).width(Fill).boxed());
        }
        list.extend(rows_);
        if let Some(message) = empty.filter(|m| !m.is_empty()) {
            list.push(container(text(message).size(TEXT_LABEL).style(theme::faint)).padding(theme::PAD_PANEL).boxed());
        }
        let list = scrollable(column(list).width(Fill)).height(Fill).direction(theme::thin_scrollbar()).style(theme::scroll);

        let rule = || container(Space::new()).width(Fill).height(1).style(theme::hairline);
        let mut body = column![header, rule(), controls, rule(), list].width(Fill).height(Fill);
        // Something picked up off the rocket in hand: its shelf head says `Drop to save`, and a strip at the foot says `Drop to delete`.
        let picked = ctx.drag.in_hand() && Self::picked(ctx);
        let save_zone = picked && ctx.assembly_doc.is_none();
        // An empty rocket with nothing saved has nothing to show here yet.
        if !rocket.ids().is_empty() || self.shelf.count(ctx.core) > 0 {
            let shelf = self.shelf.view(ctx, self.shelf_open);
            let shelf = if save_zone { stack![shelf, slim_zone(DROP_TO_SAVE, ZoneTone::Save, ctx.over_shelf)].boxed() } else { shelf };
            body = body.push(rule().boxed()).push(shelf);
        }
        if self.shows_copies(ctx) {
            body = body.push(rule().boxed()).push(copies_block(ctx));
        }
        if picked {
            let active = ctx.over_bin && !(save_zone && ctx.over_shelf);
            body =
                body.push(container(slim_zone(DROP_TO_DELETE, ZoneTone::Delete, active)).height(DELETE_STRIP_H).padding([SPACE_1, theme::PAD_PANEL]).boxed());
        }
        let content = container(row![rail, body]).height(Fill).style(theme::panel);
        let mut area = mouse_area(content).on_enter(Message::Hover(true)).on_exit(Message::Hover(false));
        // Click to place: with a part in hand, a press on the bin (that no row or button took) puts it back or deletes it.
        if ctx.click_to_place && ctx.drag.in_hand() {
            area = area.on_press(Message::BinPress);
        }
        // Always a stack, so the bin's hover state survives the strip coming and going.
        stack![area, shelf::probe(&ctx.core.bin_bounds)].boxed()
    }

    /// What a carried part over the bin is told: `Drop to save` over the shelf for one picked up off the rocket, else `Drop to delete`
    /// (letting go deletes it), with whether it is the deleting one. `None` while nothing is carried, the cursor is elsewhere, or the
    /// part came from the bin (letting go on the bin only puts it back, which needs no cue).
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn cue_words(&self, ctx: BuildRef<'_>) -> Option<(&'static str, bool)> {
        if !ctx.over_bin || !ctx.drag.in_hand() || !Self::picked(ctx) {
            return None;
        }
        // Over the shelf (inside the bin) a carried part from the rocket or an instance is saved.
        if ctx.over_shelf && ctx.assembly_doc.is_none() {
            return Some((DROP_TO_SAVE, false));
        }
        Some((DROP_TO_DELETE, true))
    }

    /// Whether what is in hand was picked up off the rocket (or is an instance), rather than pulled from the bin.
    fn picked(ctx: BuildRef<'_>) -> bool {
        ctx.drag.instance.as_ref().is_some_and(|c| c.moving.is_some())
            || ctx.drag.axial.as_ref().is_some_and(|d| d.origin.is_some())
            || ctx.drag.radial.as_ref().is_some_and(|d| d.origin.is_some())
            || ctx.drag.internal.as_ref().is_some_and(|d| d.origin.is_some())
            || ctx.drag.lifted.is_some()
    }
}

/// Height of the strip at the bin's foot that says `Drop to delete`, px.
const DELETE_STRIP_H: f32 = 36.0;

#[derive(Clone, Copy)]
enum ZoneTone {
    Delete,
    Save,
}

impl ZoneTone {
    fn color(self, t: &bowshock_ui::tokens::Tokens) -> iced::Color {
        match self {
            Self::Delete => t.err,
            Self::Save => t.accent,
        }
    }
}

/// One slim drop zone: a dashed outline (solid and tinted when `active`) with its words centred, as a layer over what it covers (the
/// shelf's head) or a strip of its own (the bin's foot).
fn slim_zone<'a>(words: &'static str, tone: ZoneTone, active: bool) -> Element<'a, Message> {
    let ground = container(Space::new()).width(Fill).height(Fill).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        let color = if active { tone.color(t).scale_alpha(0.16) } else { t.bg_100 };
        let border = if active { theme::frame(tone.color(t)) } else { iced::Border::default() };
        container::Style { background: Some(Background::Color(color)), border, ..container::Style::default() }
    });
    let inset = container(if active { Space::new().boxed() } else { bowshock_ui::widgets::dashed::frame(|t| t.line_200) }).padding(2).width(Fill).height(Fill);
    let words = container(text(words).font(MONO).size(TEXT_LABEL).style(move |theme: &Theme| {
        let t = theme::tokens(theme);
        text::Style { color: Some(if active { tone.color(t) } else { t.ink_muted }), ..text::Style::default() }
    }))
    .center(Fill);
    stack![ground, inset, words].boxed()
}

/// `X` / `Shift+X` / the mouse wheel mid-drag: the next (or previous) copies count. A radial group in the air takes it as its
/// own count (a group from the bin also sets the count for the next one; a picked-up group keeps its own); otherwise it is the
/// count of the next part placed.
pub fn cycle_symmetry(ctx: &mut BuildCtx<'_>, forward: bool) {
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
        // Nothing carried: the count for the next part. A part already on the rocket keeps its own (the Inspector's).
        None => ctx.drag.symmetry = step(ctx.drag.symmetry),
    }
}

/// The copies and angle snap for the next radial part, shown only while one is being placed (the Fins tab, or one in hand). They
/// never change a part already on the rocket: its own count is in the Inspector.
fn copies_block<'a>(ctx: BuildRef<'a>) -> Element<'a, Message> {
    let key = button(container(text("X").font(MONO).size(TEXT_LABEL)).padding([0.0, 4.0]).style(theme::keycap))
        .padding(0)
        .style(|_, _| button::Style::default())
        .on_press(Message::CycleSymmetry(true));
    let help =
        Tip::new("Copies of the next part").body("Fins, lugs and pods you place next. A part already on the rocket keeps its own count, set in the Inspector.");
    let head = row![help.over(label("COPIES · NEXT PART"), iced::widget::tooltip::Position::Top), Space::new().width(Fill), key].align_y(iced::Center);
    // A group picked up off the rocket is shown with its own count; otherwise it is the count the next part gets.
    let shown = ctx.drag.radial.as_ref().map_or(ctx.drag.symmetry, |d| d.count);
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
        InternalKind::Bulkhead(b) => format!("{} × {}", dia(b.outer_diameter), len(b.disc.thickness, u)),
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
    use bowshock_ui::ui::size_label;
    use bowshock_ui::units::UnitSystem;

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
        let coupler = &structure_catalogue()[2].1;
        assert_eq!(internal_size(&structure_catalogue()[1].1, None, UnitSystem::MM_G_S), "Ø auto × 6.3");
        let u = UnitSystem::MM_G_S;
        assert_eq!(internal_size(coupler, None, u), "Ø auto × 152.4");
        assert_eq!(internal_size(&mass_catalogue()[4].1, None, u), "100 g · 30.0");
        // In a mixed set the lengths are inches and the mass kilograms in the same row.
        let mixed = u.with(bowshock_ui::units::Family::Length, "in").with(bowshock_ui::units::Family::Mass, "kg");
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
        let host = items::host_for(&r, bowshock_app_core::Selection::None, items::zone_of(&kind)).unwrap();
        assert_eq!(host, tube);
        let first = items::default_offset(&r, host, &kind);
        assert_eq!(first, 0.0);
        let id = r.attach_internal(host, first, kind.clone()).unwrap();
        assert!(r.charge_setup(id).is_some());
        assert!((items::default_offset(&r, host, &kind) - (0.6 - bowshock_model::CHARGE_LENGTH)).abs() < 1e-9, "the second goes aft");
    }
}
