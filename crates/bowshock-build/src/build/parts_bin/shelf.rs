//! The saved shelf at the foot of the parts bin (design/components/PartsBin, `Saved shelf`): the assemblies of the open document and
//! of the library as ruled tiles, under the part list. Closed it is one line (`SAVED`, how many it holds); the help for grouping is
//! that line's tooltip.
//!
//! The shelf is a list of [`Section`]s, each a heading over its tiles: `This rocket` (the document's own definitions, in
//! `Rocket::assemblies()` order) and, under it, `Library` (the files of the assemblies library, by name). An assembly in both is listed
//! in both. Its body has a bounded height with a scrollbar of its own ([`body_height`]), so the list above keeps its room.
//!
//! * **A tile** is a row like the bin's: a small silhouette, the name, a second line (`Stack · 3 parts`) and, at the right of a
//!   `This rocket` tile, how many instances are placed (`x2`, or `unused`) and, when the library holds a newer version, the mark
//!   `● update` over it. A press that moves past the drag slop carries a new instance off the shelf (`drag::start_assembly`; from a
//!   `Library` tile the rocket gets the definition first, in the same undo step); one that does not is a click, which only picks the
//!   instance up when clicking to place.
//! * **A drop target.** Over the shelf ([`Message::ShelfHover`], `ctx.over_shelf`) a carried part or instance is *saved*, not
//!   deleted: the bin's cue says `Drop to save`.
//! * **The tile menu** (right click) opens inside the bin, at the cursor: `Update` (a newer library version), `Edit`, `Rename` (the
//!   tile's name becomes a text field; Enter applies, Esc or a click elsewhere in the bin cancels), `Duplicate as new assembly`,
//!   `Add to my library` (a `This rocket` tile the library lacks) and `Delete`, which on a `This rocket` tile is disabled with the
//!   hint `Used 2 times` while instances use the assembly and on a `Library` tile deletes the file at once.

use crate::build::{BuildCtx, BuildRef};
use bowshock_model::{AssemblyDef, AssemblyId, FragmentKind};
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, mouse_area, responsive, row, scrollable, stack, text, text_input, Space};
use iced::{mouse, Center, Element, Fill, Padding, Point, Size, Task, Theme, Widget};

use super::rows::{self, RowState};
use super::Message;
use crate::{assembly, drag};
use bowshock_app_core::{Action, Ctx, Request};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{PART_ROW_H, SPACE_1, SPACE_2, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::ui::label;
use bowshock_ui::widgets::button::{button as kit_button, Weight};
use bowshock_ui::widgets::dashed;
use bowshock_ui::widgets::field::chevron;
use bowshock_ui::widgets::{target, tip};

/// The modifier of the group shortcut as the menu bar writes it (`chrome/menu_bar.rs`, `MOD`).
const MOD: &str = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl+" };
/// The id of the inline rename field.
const RENAME_ID: &str = "shelf-rename";
/// Height of a section heading.
const HEAD_H: f32 = 24.0;
/// How many tiles tall the shelf's body is at most (the half tile shows there is more to scroll to).
const TILES_SHOWN: f32 = 3.5;
/// Height of the empty text of a section with no tiles (up to two lines of it).
const EMPTY_H: f32 = 36.0;
/// Width of the tile menu.
const MENU_W: f32 = 208.0;
/// Height of one menu entry.
const MENU_ROW: f32 = 26.0;
/// Height of the separator in the menu.
const MENU_RULE: f32 = 9.0;
/// Margin the menu keeps to the bin's edge.
const MENU_EDGE: f32 = 6.0;
/// Gap between the bin's edge and the menu beside it.
const MENU_GAP: f32 = 4.0;

/// What a tile menu entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// Close the menu and do nothing (a click outside it).
    Close,
    /// Bring this rocket's copy up to the library's newer version (`Update`).
    Update,
    /// Open the assembly as a document of its own (`Edit`).
    Edit,
    /// Turn the tile's name into a text field.
    Rename,
    /// A copy of the assembly under a new identity (`Duplicate as new assembly`).
    Duplicate,
    /// Write this rocket's definition to the library (`Add to my library`).
    AddToLibrary,
    /// Remove the assembly: from the rocket (refused while instances use it, which the menu shows by disabling the entry) or, on a
    /// `Library` tile, delete its file.
    Delete,
    /// A press on a disabled entry: nothing happens and the menu stays open.
    Keep,
}

/// One row of the tile menu.
#[derive(Debug, Clone, PartialEq)]
enum MenuRow {
    Item { label: &'static str, hint: Option<String>, action: MenuAction, danger: bool, enabled: bool },
    Rule,
}

impl MenuRow {
    fn height(&self) -> f32 {
        match self {
            MenuRow::Item { .. } => MENU_ROW,
            MenuRow::Rule => MENU_RULE,
        }
    }
}

/// The rows of the menu of a tile in section `side`, whose assembly is used by `used` instances of this rocket. `update`: the library
/// holds a newer version (`Update` comes first). `add`: the library lacks the assembly (`Add to my library`). On a `This rocket` tile
/// `Delete` is disabled, with the hint `Used 2 times`, while instances use the assembly; on a `Library` tile it always works.
fn menu_rows(side: Side, used: usize, update: bool, add: bool) -> Vec<MenuRow> {
    let item = |label, action| MenuRow::Item { label, hint: None, action, danger: false, enabled: true };
    let mut rows = Vec::new();
    if update {
        rows.push(item("Update", MenuAction::Update));
    }
    rows.push(item("Edit", MenuAction::Edit));
    rows.push(item("Rename", MenuAction::Rename));
    rows.push(item("Duplicate as new assembly", MenuAction::Duplicate));
    if add {
        rows.push(item("Add to my library", MenuAction::AddToLibrary));
    }
    rows.push(MenuRow::Rule);
    let used = if side == Side::Rocket { used } else { 0 };
    rows.push(MenuRow::Item {
        label: "Delete",
        hint: (used > 0).then(|| assembly::used_hint(used)),
        action: MenuAction::Delete,
        danger: true,
        enabled: used == 0,
    });
    rows
}

/// Where the menu's top left goes: beside the tile, `gap` right of the bin's right edge `right`, level with the cursor `at`, and kept
/// inside the `window` of this size (below the cursor if it fits, else lifted to fit).
fn menu_origin(at: Point, right: f32, window: Size, height: f32) -> Point {
    let left = (right + MENU_GAP).min(window.width - MENU_W - MENU_EDGE).max(MENU_EDGE);
    Point::new(left, at.y.min(window.height - height - MENU_EDGE).max(MENU_EDGE))
}

/// The count at the right of a tile: `x2` for two instances placed, `unused` for none.
pub fn count_label(used: usize) -> String {
    if used == 0 {
        "unused".to_string()
    } else {
        format!("x{used}")
    }
}

/// The second line of a tile: `Stack · 3 parts`.
pub fn detail(kind: FragmentKind, parts: usize) -> String {
    format!("{} · {parts} {}", assembly::kind_label(kind), if parts == 1 { "part" } else { "parts" })
}

/// What the shelf says while it holds nothing.
pub fn empty_text() -> String {
    format!("Group parts with {MOD}G, or drag a group here to save it.")
}

/// What the library section says while it holds nothing.
pub fn library_empty_text() -> String {
    "Grouping saves assemblies here.".to_string()
}

/// Height of the shelf's body (headings and tiles) for `sections` sections holding `tiles` tiles in all: all of it, up to about three
/// tiles and the headings, beyond which it scrolls.
pub fn body_height(sections: usize, tiles: usize) -> f32 {
    let heads = sections as f32 * HEAD_H;
    (heads + tiles as f32 * PART_ROW_H).min(heads + TILES_SHOWN * PART_ROW_H)
}

/// An invisible layer that records the bounds it is laid out in (window coordinates) into `cell` as it draws: how the bin and the
/// shelf tell the app where they are, so the cursor against them decides what a drop does (`Ctx::refresh_over`).
struct Probe<'a>(&'a std::cell::Cell<Option<iced::Rectangle>>);

impl<M> iced::widget::canvas::Program<M> for Probe<'_> {
    type State = ();

    fn draw(&self, _: &(), _: &iced::Renderer, _: &Theme, bounds: iced::Rectangle, _: mouse::Cursor) -> Vec<iced::widget::canvas::Geometry> {
        self.0.set(Some(bounds));
        Vec::new()
    }
}

/// The probe layer for `cell`, filling whatever it is stacked over.
pub fn probe<'a, M: 'a>(cell: &'a std::cell::Cell<Option<iced::Rectangle>>) -> Element<'a, M> {
    iced::widget::canvas(Probe(cell)).width(Fill).height(Fill).boxed()
}
/// One section of the shelf: a heading over tiles.
struct Section<'a> {
    title: &'static str,
    tiles: Vec<Element<'a, Message>>,
    /// Said under the heading while there are no tiles.
    empty: String,
}

/// A tile pressed that has not yet become a click or a drag.
#[derive(Debug)]
struct Press {
    id: AssemblyId,
    origin: Option<Point>,
}

/// Which section of the shelf a tile is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// `This rocket`: a definition of the open document.
    Rocket,
    /// `Library`: a file of the assemblies library.
    Library,
}

/// An open tile menu.
#[derive(Debug)]
struct Menu {
    side: Side,
    id: AssemblyId,
    /// Where it opened, in the bin.
    at: Point,
    /// A press on a disabled entry went by: the release that follows it is not a click elsewhere.
    keep: bool,
}

/// The shelf's state: the press on a tile, the tile under the cursor, the open menu and the rename in progress.
#[derive(Debug)]
pub struct State {
    press: Option<Press>,
    hover: Option<(Side, AssemblyId)>,
    menu: Option<Menu>,
    /// The assembly being renamed (which section's tile) and the text typed so far.
    rename: Option<(Side, AssemblyId, String)>,
}

/// The definition of tile `id` of section `side`.
fn def_of<'a>(ctx: &'a Ctx, side: Side, id: &AssemblyId) -> Option<&'a AssemblyDef> {
    match side {
        Side::Rocket => ctx.doc.rocket().assembly(id),
        Side::Library => ctx.library.def(id),
    }
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// An idle shelf.
    pub fn new() -> Self {
        State { press: None, hover: None, menu: None, rename: None }
    }

    /// The assembly whose menu is open.
    #[cfg(any(test, feature = "test-support"))]
    pub fn menu_open(&self) -> Option<&AssemblyId> {
        self.menu.as_ref().map(|m| &m.id)
    }

    /// The assembly being renamed.
    #[cfg(any(test, feature = "test-support"))]
    pub fn renaming(&self) -> Option<&AssemblyId> {
        self.rename.as_ref().map(|(_, id, _)| id)
    }

    /// A press on tile `id`: with a part in hand (clicking to place) the shelf drop; otherwise it waits to become a drag or a click.
    pub fn press(&mut self, ctx: &mut BuildCtx<'_>, id: AssemblyId) {
        self.menu = None;
        self.rename = None;
        if ctx.drag.in_hand() {
            if ctx.click_to_place {
                drag::end_carry(ctx, drag::Gesture::Press, drag::Over::Shelf);
            }
            return;
        }
        self.press = Some(Press { id, origin: ctx.cursor });
    }

    /// The cursor moved: a pressed tile that has gone more than `slop` px is carried off the shelf.
    pub fn cursor_moved(&mut self, ctx: &mut BuildCtx<'_>, slop: f32) {
        let at = ctx.cursor;
        let started = self.press.as_ref().filter(|p| matches!((p.origin, at), (Some(o), Some(at)) if o.distance(at) > slop)).map(|p| p.id.clone());
        if let Some(id) = started {
            self.press = None;
            drag::start_assembly(ctx, &id);
        }
    }

    /// The left button went up: a press that never became a drag is a click, which (clicking to place only) picks the instance up.
    /// Any menu closes: the release is one the menu did not take (but for the one that ends a press on a disabled entry).
    pub fn released(&mut self, ctx: &mut BuildCtx<'_>) {
        let kept = self.menu.as_mut().is_some_and(|m| std::mem::take(&mut m.keep));
        if !kept {
            self.menu = None;
        }
        if let Some(press) = self.press.take() {
            if ctx.click_to_place && !ctx.drag.in_hand() {
                drag::start_assembly(ctx, &press.id);
            }
        }
    }

    /// Escape: forget the press, close the menu, cancel the rename.
    pub fn cancel(&mut self) {
        self.press = None;
        self.menu = None;
        self.rename = None;
    }

    /// Cancels a rename in progress (anything else done in the bin leaves the field, like a click elsewhere).
    pub fn stop_rename(&mut self) {
        self.rename = None;
    }

    /// The cursor entered tile `id` of section `side`.
    pub fn enter(&mut self, side: Side, id: AssemblyId) {
        self.hover = Some((side, id));
    }

    /// The cursor left tile `id` of section `side` (a later tile's enter may already have been seen).
    pub fn leave(&mut self, side: Side, id: &AssemblyId) {
        if self.hover.as_ref().is_some_and(|(s, h)| *s == side && h == id) {
            self.hover = None;
        }
    }

    /// Right click on tile `id` of section `side`: its menu opens at the cursor (window coordinates less the top bar: the bin is the
    /// window's left column). Nothing opens while a part is in hand. The library is looked at again first, so the menu says what is
    /// true now.
    pub fn open_menu(&mut self, ctx: &mut BuildCtx<'_>, side: Side, id: AssemblyId) {
        ctx.library.refresh();
        if ctx.drag.in_hand() || def_of(ctx, side, &id).is_none() {
            return;
        }
        self.press = None;
        self.rename = None;
        let at = ctx.cursor.unwrap_or(Point::ORIGIN);
        self.menu = Some(Menu { side, id, at, keep: false });
    }

    /// Carries out a menu entry on the assembly the menu is open for.
    pub fn menu_action(&mut self, ctx: &mut BuildCtx<'_>, action: MenuAction) -> Task<Action<Message>> {
        let Some((side, id)) = self.menu.as_ref().map(|m| (m.side, m.id.clone())) else {
            return Task::none();
        };
        match action {
            MenuAction::Keep => {
                if let Some(menu) = self.menu.as_mut() {
                    menu.keep = true;
                }
            }
            MenuAction::Close => self.menu = None,
            MenuAction::Rename => {
                self.menu = None;
                if let Some(name) = def_of(ctx, side, &id).map(|d| d.name.clone()) {
                    self.rename = Some((side, id, name));
                    return Task::batch([iced::widget::operation::focus(RENAME_ID), iced::widget::operation::text_input::select_all(RENAME_ID)]);
                }
            }
            MenuAction::Duplicate => {
                self.menu = None;
                match side {
                    Side::Rocket => {
                        assembly::duplicate(ctx, &id);
                    }
                    Side::Library => {
                        assembly::library_duplicate(ctx, &id);
                    }
                }
            }
            MenuAction::Delete => match side {
                // An assembly in use cannot be deleted from the rocket: the entry is disabled, and pressing it does nothing.
                Side::Rocket => {
                    if assembly::used(ctx.doc.rocket(), &id) == 0 {
                        self.menu = None;
                        assembly::remove(ctx, &id);
                    }
                }
                // The library's file goes at once; rockets keep their copies.
                Side::Library => {
                    self.menu = None;
                    assembly::library_delete(ctx, &id);
                }
            },
            MenuAction::Update => {
                self.menu = None;
                assembly::update(ctx, &id);
            }
            MenuAction::Edit => {
                self.menu = None;
                if let Some(path) = assembly::edit(ctx, &id) {
                    return Task::done(Action::Request(Request::OpenRecent(path)));
                }
            }
            MenuAction::AddToLibrary => {
                self.menu = None;
                assembly::add_to_library(ctx, &id);
            }
        }
        Task::none()
    }

    /// The text of the rename field changed.
    pub fn rename_input(&mut self, text: String) {
        if let Some((_, _, buffer)) = self.rename.as_mut() {
            *buffer = text;
        }
    }

    /// Enter in the rename field: the assembly takes the name (an empty one is refused quietly).
    pub fn rename_commit(&mut self, ctx: &mut Ctx) {
        if let Some((side, id, text)) = self.rename.take() {
            match side {
                Side::Rocket => assembly::rename(ctx, &id, &text),
                Side::Library => assembly::library_rename(ctx, &id, &text),
            }
        }
    }

    /// Drops what refers to an assembly that is gone (undo, a new document, a file deleted), and the menu once a part is in hand.
    pub fn sync(&mut self, ctx: BuildRef<'_>) {
        let alive = |side: Side, id: &AssemblyId| def_of(ctx.core, side, id).is_some();
        if self.menu.as_ref().is_some_and(|m| !alive(m.side, &m.id)) || ctx.drag.in_hand() {
            self.menu = None;
        }
        if self.rename.as_ref().is_some_and(|(side, id, _)| !alive(*side, id)) {
            self.rename = None;
        }
        if self.hover.as_ref().is_some_and(|(side, id)| !alive(*side, id)) {
            self.hover = None;
        }
        // A press waits on a tile of either section; it lives while the assembly is in one of them.
        if self.press.as_ref().is_some_and(|p| !alive(Side::Rocket, &p.id) && !alive(Side::Library, &p.id)) {
            self.press = None;
        }
    }

    /// The sections of the shelf. `This rocket` is the document's definitions (an assembly opened as a document holds none, and nothing
    /// can be put into it); the library's go under it, when this computer has a library.
    fn sections<'a>(&'a self, ctx: BuildRef<'a>) -> Vec<Section<'a>> {
        let mut sections = Vec::new();
        if ctx.assembly_doc.is_none() {
            let tiles = ctx.core.doc.rocket().assemblies().iter().map(|def| self.tile(ctx, def, Side::Rocket)).collect();
            sections.push(Section { title: "This rocket", tiles, empty: empty_text() });
        }
        if ctx.library.available() {
            let tiles = ctx.core.library.entries().iter().map(|e| self.tile(ctx, &e.def, Side::Library)).collect();
            sections.push(Section { title: "Library", tiles, empty: library_empty_text() });
        }
        if sections.is_empty() {
            sections.push(Section { title: "This assembly", tiles: Vec::new(), empty: "An assembly cannot hold other assemblies.".to_string() });
        }
        sections
    }

    /// The tile of `def` in section `side`.
    fn tile<'a>(&'a self, ctx: BuildRef<'a>, def: &'a AssemblyDef, side: Side) -> Element<'a, Message> {
        let rocket = ctx.doc.rocket();
        let id = def.identity.clone();
        let used = assembly::used(rocket, &id);
        // A new instance of it off the shelf is in hand, or (this rocket's tile) the selected instance is one of it, or the cursor is on it.
        let carried = ctx.drag.instance.as_ref().is_some_and(|c| c.moving.is_none() && c.assembly == id);
        let current = side == Side::Rocket && ctx.selected_instance().and_then(|i| rocket.instance(i)).is_some_and(|i| i.assembly == id);
        let state = if carried {
            RowState::Dragging
        } else if current {
            RowState::Current
        } else if !ctx.drag.in_hand() && self.hover.as_ref().is_some_and(|(s, h)| *s == side && *h == id) {
            RowState::Hovered
        } else {
            RowState::Idle
        };

        let renaming = self.rename.as_ref().filter(|(s, target, _)| *s == side && *target == id).map(|(_, _, buffer)| buffer.as_str());
        let name: Element<'a, Message> = match renaming {
            Some(buffer) => text_input("Name", buffer)
                .id(RENAME_ID)
                .on_input(Message::RenameInput)
                .on_submit(Message::RenameCommit)
                .size(TEXT_BODY)
                .padding([1.0, 4.0])
                .style(theme::input)
                .boxed(),
            None => text(def.name.as_str()).size(TEXT_BODY).wrapping(Wrapping::None).style(theme::ink).boxed(),
        };
        let line = text(detail(def.kind(), def.fragment.ids().len())).font(MONO).size(TEXT_LABEL).wrapping(Wrapping::None).style(theme::muted);
        let lines = container(column![name, line].spacing(2)).width(Fill).clip(true);
        let mut cells: Vec<Element<'a, Message>> = vec![rows::silhouette(rows::assembly_outline(def), 1.0), lines.boxed()];
        if side == Side::Rocket {
            let count = text(count_label(used)).font(MONO).size(TEXT_LABEL).style(if used == 0 { theme::faint } else { theme::muted });
            cells.push(if assembly::update_for(ctx.core, &id).is_some() {
                column![update_mark(), count].spacing(2).align_x(iced::Right).boxed()
            } else {
                count.boxed()
            });
        }
        let content = row(cells).spacing(SPACE_2).align_y(Center);
        let ruled = rows::ruled(content.boxed(), state);
        // While the name is typed the tile takes no presses.
        if renaming.is_some() {
            return ruled;
        }
        let (menu, enter, leave, kind) = match side {
            Side::Rocket => (Message::TileMenu(id.clone()), Message::TileEnter(id.clone()), Message::TileLeave(id.clone()), target::SHELF),
            Side::Library => {
                (Message::LibraryTileMenu(id.clone()), Message::LibraryTileEnter(id.clone()), Message::LibraryTileLeave(id.clone()), target::LIBRARY)
            }
        };
        let tile = mouse_area(ruled)
            .on_press(Message::TilePress(id))
            .on_right_press(menu)
            .on_enter(enter)
            .on_exit(leave)
            .interaction(mouse::Interaction::Grab)
            .boxed();
        target::mark(tile, target::id(kind, &def.name))
    }

    /// How many assemblies the shelf holds: this rocket's and the library's.
    pub fn count(&self, ctx: &Ctx) -> usize {
        let rocket = if ctx.assembly_doc.is_none() { ctx.doc.rocket().assemblies().len() } else { 0 };
        rocket + if ctx.library.available() { ctx.library.entries().len() } else { 0 }
    }

    /// Whether the shelf has to show its body whatever the bin says: a tile menu or a rename is open on one of its tiles.
    pub fn engaged(&self) -> bool {
        self.menu.is_some() || self.rename.is_some()
    }

    /// The shelf: a one-line `SAVED` head (chevron, how many it holds, `Update all` when two or more are out of date; the help for
    /// grouping is its tooltip) and, while `open`, the sections under it, wrapped in the drop target that reports the cursor over it.
    pub fn view<'a>(&'a self, ctx: BuildRef<'a>, open: bool) -> Element<'a, Message> {
        let open = open || self.engaged();
        let count = self.count(ctx.core);
        let mut head_cells: Vec<Element<'a, Message>> = vec![chevron(open), label("SAVED"), Space::new().width(Fill).boxed()];
        if !open && count > 0 {
            head_cells.push(text(count.to_string()).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed());
        }
        let toggle = button(row(head_cells).spacing(SPACE_2).align_y(Center).width(Fill))
            .width(Fill)
            .padding([SPACE_1, theme::PAD_PANEL])
            .style(|t: &Theme, s| theme::ghost(t, s))
            .on_press(Message::ToggleShelf);
        let mut head = row![tip::hover(toggle.boxed(), empty_text())].align_y(Center);
        if open && assembly::outdated(ctx.core).len() >= 2 {
            head = head.push(
                container(Element::from(kit_button("Update all", Weight::Ghost).small().on_press(Message::UpdateAll))).padding([0.0, theme::PAD_PANEL]).boxed(),
            );
        }
        let mut column_ = column![head].width(Fill);
        if open {
            column_ = column_.push(self.body(ctx));
        }
        let area = mouse_area(column_).on_enter(Message::ShelfHover(true)).on_exit(Message::ShelfHover(false));
        stack![area, probe(&ctx.core.shelf_bounds)].boxed()
    }

    /// The sections of the open shelf (a bounded body that scrolls past about three tiles), or one faint line while nothing is saved.
    fn body<'a>(&'a self, ctx: BuildRef<'a>) -> Element<'a, Message> {
        if self.count(ctx.core) == 0 {
            let line = if ctx.assembly_doc.is_some() { "An assembly cannot hold other assemblies." } else { "Nothing saved yet" };
            return container(text(line).size(TEXT_LABEL).style(theme::faint)).padding([SPACE_1, theme::PAD_PANEL]).width(Fill).boxed();
        }
        let sections = self.sections(ctx);
        let (heads, tiles) = (sections.len(), sections.iter().map(|s| s.tiles.len()).sum::<usize>());
        let empties = sections.iter().filter(|s| s.tiles.is_empty()).count();
        let mut body: Vec<Element<'a, Message>> = Vec::new();
        for section in sections {
            body.push(
                container(text(section.title).size(TEXT_LABEL).style(theme::muted)).padding([0.0, theme::PAD_PANEL]).center_y(HEAD_H).width(Fill).boxed(),
            );
            if section.tiles.is_empty() {
                body.push(container(text(section.empty).size(TEXT_LABEL).style(theme::faint)).padding([SPACE_1, theme::PAD_PANEL]).boxed());
            }
            body.extend(section.tiles);
        }
        scrollable(column(body).width(Fill))
            .height(body_height(heads, tiles) + empties as f32 * EMPTY_H)
            .direction(scrollable::Direction::Vertical(scrollable::Scrollbar::new().width(4).scroller_width(4).margin(1)))
            .style(theme::scroll)
            .boxed()
    }

    /// The tile menu as a window-sized layer (a backdrop that closes it, and the card beside the shelf, level with the click and kept
    /// inside the window), if one is open. The app draws it above the whole page, like the part menu.
    pub fn menu_layer<'a>(&self, ctx: BuildRef<'_>) -> Option<Element<'a, Message>> {
        let menu = self.menu.as_ref().filter(|m| def_of(ctx.core, m.side, &m.id).is_some() && !ctx.drag.in_hand())?;
        let update = menu.side == Side::Rocket && assembly::update_for(ctx.core, &menu.id).is_some();
        let add = menu.side == Side::Rocket && ctx.library.available() && ctx.library.def(&menu.id).is_none();
        let rows = menu_rows(menu.side, assembly::used(ctx.doc.rocket(), &menu.id), update, add);
        let height = rows.iter().map(MenuRow::height).sum::<f32>() + 2.0;
        let at = menu.at;
        let right = ctx.bin_bounds.get().map_or(MENU_EDGE, |b| b.x + b.width);
        Some(
            responsive(move |window: Size| {
                let card = container(column(rows.iter().map(menu_entry)).padding([1.0, 0.0])).width(MENU_W).style(theme::overlay);
                let origin = menu_origin(at, right, window, height);
                let placed = container(card).padding(Padding { top: origin.y, left: origin.x, right: 0.0, bottom: 0.0 });
                let backdrop = mouse_area(Space::new().width(Fill).height(Fill))
                    .interaction(mouse::Interaction::Idle)
                    .on_press(Message::MenuAction(MenuAction::Close))
                    .on_right_press(Message::MenuAction(MenuAction::Close));
                stack![backdrop, placed].boxed()
            })
            .boxed(),
        )
    }
}

/// The mark on a tile whose library copy is newer: an `accent` dot and the word `update`.
fn update_mark<'a>() -> Element<'a, Message> {
    let dot = container(Space::new())
        .width(6)
        .height(6)
        .style(|t: &Theme| container::Style { background: Some(iced::Background::Color(theme::tokens(t).accent)), ..container::Style::default() });
    row![dot, text("update").font(MONO).size(TEXT_LABEL).style(theme::colored(|t| t.accent))].spacing(SPACE_1 + 1.0).align_y(Center).boxed()
}

/// One row of the tile menu: an entry, or a hairline. A disabled entry (a dashed frame, its hint beside it) swallows the press so
/// the menu stays open.
fn menu_entry(row_: &MenuRow) -> Element<'static, Message> {
    match row_ {
        MenuRow::Rule => container(container(Space::new().width(Fill).height(1)).style(theme::hairline)).padding([4.0, 0.0]).boxed(),
        MenuRow::Item { label, hint, action, danger, enabled } => {
            let mut cells: Vec<Element<'static, Message>> = vec![text(*label).size(TEXT_LABEL).font(MONO).boxed(), Space::new().width(Fill).boxed()];
            if let Some(hint) = hint {
                cells.push(text(hint.clone()).size(TEXT_LABEL).font(MONO).style(theme::faint).boxed());
            }
            let danger = *danger;
            let press = button(row(cells).spacing(SPACE_2).align_y(Center))
                .width(Fill)
                .height(MENU_ROW)
                .padding([0.0, 10.0])
                .style(move |t: &Theme, status| {
                    let mut style = theme::ghost(t, status);
                    if danger && matches!(status, button::Status::Active) {
                        style.text_color = theme::tokens(t).err;
                    }
                    style
                })
                .on_press_maybe(enabled.then_some(Message::MenuAction(*action)));
            if *enabled {
                press.boxed()
            } else {
                mouse_area(stack![press, dashed::frame(|t| t.line_200)]).on_press(Message::MenuAction(MenuAction::Keep)).boxed()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_counts_its_instances() {
        assert_eq!(count_label(0), "unused");
        assert_eq!(count_label(1), "x1");
        assert_eq!(count_label(12), "x12");
    }

    #[test]
    fn the_second_line_names_the_kind_and_the_parts() {
        assert_eq!(detail(FragmentKind::Stack, 3), "Stack · 3 parts");
        assert_eq!(detail(FragmentKind::Surface, 1), "Surface · 1 part");
        assert_eq!(detail(FragmentKind::Internal, 2), "Internal · 2 parts");
    }

    #[test]
    fn the_empty_shelf_names_the_group_shortcut() {
        let key = if cfg!(target_os = "macos") { "⌘G" } else { "Ctrl+G" };
        assert_eq!(empty_text(), format!("Group parts with {key}, or drag a group here to save it."));
    }

    #[test]
    fn the_body_is_bounded_at_about_three_tiles() {
        assert_eq!(body_height(1, 1), HEAD_H + PART_ROW_H);
        assert_eq!(body_height(1, 3), HEAD_H + 3.0 * PART_ROW_H);
        assert_eq!(body_height(1, 4), HEAD_H + 3.5 * PART_ROW_H);
        assert_eq!(body_height(1, 40), HEAD_H + 3.5 * PART_ROW_H);
    }

    #[test]
    fn delete_is_disabled_with_a_hint_while_the_assembly_is_used() {
        let delete =
            |used| menu_rows(Side::Rocket, used, false, false).into_iter().find(|r| matches!(r, MenuRow::Item { action: MenuAction::Delete, .. })).unwrap();
        let MenuRow::Item { enabled, hint, .. } = delete(2) else { unreachable!() };
        assert!(!enabled);
        assert_eq!(hint.as_deref(), Some("Used 2 times"));
        let MenuRow::Item { enabled, hint, .. } = delete(0) else { unreachable!() };
        assert!(enabled);
        assert_eq!(hint, None);
    }

    #[test]
    fn the_menu_offers_what_applies() {
        let actions = |rows: Vec<MenuRow>| -> Vec<MenuAction> {
            rows.into_iter().filter_map(|r| if let MenuRow::Item { action, .. } = r { Some(action) } else { None }).collect()
        };
        use MenuAction::*;
        assert_eq!(actions(menu_rows(Side::Rocket, 0, false, false)), [Edit, Rename, Duplicate, Delete]);
        // Update comes first; Add to my library only when asked for.
        assert_eq!(actions(menu_rows(Side::Rocket, 2, true, true)), [Update, Edit, Rename, Duplicate, AddToLibrary, Delete]);
        // A library tile's Delete is never disabled, whatever this rocket does with the assembly.
        let rows = menu_rows(Side::Library, 3, false, false);
        assert_eq!(actions(rows.clone()), [Edit, Rename, Duplicate, Delete]);
        assert!(matches!(rows.last(), Some(MenuRow::Item { enabled: true, hint: None, danger: true, .. })));
    }

    #[test]
    fn the_menu_opens_beside_the_bin_level_with_the_click_and_stays_inside_the_window() {
        let window = Size::new(1280.0, 800.0);
        let height = 90.0;
        // Beside the bin (right edge 276), level with the click.
        assert_eq!(menu_origin(Point::new(100.0, 640.0), 276.0, window, height), Point::new(276.0 + MENU_GAP, 640.0));
        // Near the foot of the window: lifted to fit.
        assert_eq!(menu_origin(Point::new(100.0, 790.0), 276.0, window, height).y, 800.0 - height - MENU_EDGE);
        // A bin reaching the window's right edge keeps the menu inside it.
        assert_eq!(menu_origin(Point::new(100.0, 100.0), 1270.0, window, height).x, 1280.0 - MENU_W - MENU_EDGE);
    }
}
