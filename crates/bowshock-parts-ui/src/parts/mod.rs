//! The Parts screen: the design's needs (left), profile and candidates (centre), the order (right). Updating the design
//! to match a picked product is an explicit, undoable action; [`derive`] computes what is shown.

pub mod catalog;
mod derive;
mod export;
mod flat;
mod head;
mod list;
mod order;
mod preview;
pub mod profile;
mod settings;
mod tree;
mod update;
mod view;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use iced::widget::{container, row, text, Space};
use iced::{keyboard, Element, Fill, Task, Widget};

use bowshock_app_core::render::scene::Nav;
use bowshock_app_core::{dialogs, env, worker, Action, Ctx, Selection};
use bowshock_model::{bay_group_id, bay_group_of, bay_owner_of, Joint, PartId, Pieces, Rocket};
use bowshock_parts::apply::apply;
use bowshock_parts::fit::Filter;
use bowshock_parts::inventory::Inventory;
use bowshock_parts::outline;
use bowshock_parts::plan::{self, Settings, Sources};
use bowshock_parts::require::bay_of;
use bowshock_parts::{carried_product, Catalog, CatalogPart, Method};
use bowshock_ui::theme;
use bowshock_ui::tokens::{BIN_W, LANES_H, RAIL_W, RIGHT_PANEL_W, SPACE_2, TEXT_BODY};
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::modal::modal;
use bowshock_ui::widgets::spinner::spinner;

use catalog::{active_catalog, Active};
use derive::{choice_for, derive, effective_choices, numbers_of, CandRow, Derived, Detail, Inputs, ListMode, Numbers};

/// Height of the strip at the top, taller than the rocket drawing's while a part to print or cut is previewed there, px.
const PREVIEW_H: f32 = 310.0;

/// The files the catalog loader accepts.
const CATALOG_FILES: &[(&str, &[&str])] = &[("Parts catalog", &["bin", "json"])];

/// How a part is obtained, as the part head's switches name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MethodPick {
    /// Bought premade.
    Premade,
    /// Manufactured: 3D printed.
    Print,
    /// Manufactured: cut from sheet stock.
    Cut,
}

impl MethodPick {
    fn method(self) -> Method {
        match self {
            MethodPick::Premade => Method::Buy,
            MethodPick::Print => Method::Print,
            MethodPick::Cut => Method::Cut,
        }
    }

    fn of(method: Method) -> MethodPick {
        match method {
            Method::Buy => MethodPick::Premade,
            Method::Print => MethodPick::Print,
            Method::Cut => MethodPick::Cut,
        }
    }
}

/// A length a print option sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintField {
    /// The printed wall.
    Wall,
    /// The thickness of the ring or lip.
    Ring,
    /// The diameter of the eye-bolt hole.
    Eyebolt,
    /// The height of the print bed.
    Bed,
}

/// An edit of the print options of a nose cone or transition.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PrintEdit {
    Pieces(Pieces),
    Joint(Joint),
    Solid(bool),
    OpenTip(bool),
    /// A length in metres, or `None` for its default (off, for the eye-bolt hole and the bed).
    Set(PrintField, Option<f64>),
}

/// Which end of a chute's target band a field edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    /// The slowest acceptable descent rate.
    Low,
    /// The fastest.
    High,
}

/// What the first entry loads (off the UI thread).
#[derive(Clone, Debug)]
pub struct Boot {
    active: Active,
    inventory: Result<Inventory, String>,
    settings: Result<Settings, String>,
}

/// The Parts screen's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// The catalog, inventory and settings are loaded (`None`: the worker died).
    Booted(Option<Boot>),
    /// The parts server answered (`manual`: the user asked, so "up to date" is worth saying).
    Fetched(Option<Result<Option<Arc<Catalog>>, String>>, bool),
    /// Ask the parts server for a newer catalog.
    CheckUpdates,
    /// Pick a catalog file.
    LoadFile,
    /// The catalog file dialog answered.
    FilePicked(Option<PathBuf>),
    /// The picked catalog file was loaded.
    FileLoaded(Option<Result<(Active, bool), String>>),
    /// Select a part (the profile, the tree, an order line), a bay's component or the bay as a whole, or nothing.
    Select(Option<PartId>),
    /// Advance to the next unsourced part in tree order.
    NextUnsourced,
    /// Show Order rather than Tree at compact widths.
    ShowOrder(bool),
    /// Open or close the list of a bay's components (the bay is named by [`bowshock_model::bay_group_id`]).
    ToggleBay(PartId),
    /// The cursor is over a part in the profile, the tree or the order (or left them).
    HoverPart(Option<PartId>),
    /// Set how a flat part is obtained.
    SetMethod(PartId, MethodPick),
    /// Filter: in-stock products only.
    InStock(bool),
    /// Filter: product titles containing this.
    Search(String),
    /// Drop the filters that hide products (stock, stores, search).
    ClearFilters,
    /// Filter: pick or unpick one material (a `MaterialId` key); products of any picked material stay.
    ToggleMaterial(String),
    /// Filter: unpick every material.
    ClearMaterials,
    /// Open the stores and catalog settings.
    OpenStores,
    /// Include or leave out one store.
    Include(String, bool),
    /// Include or leave out every store.
    IncludeAll(bool),
    /// The cursor is over a candidate (or left every one).
    Hover(Option<String>),
    /// A candidate was clicked.
    Pick(String),
    /// Apply the picked product to the design and record the choice.
    Apply,
    /// Record the picked product as the choice, leaving the design's numbers.
    UseKeep,
    /// Forget the choice of the selected part.
    ClearChoice,
    /// Edit an end of the selected chute's target band (m/s).
    Target(Band, f64),
    /// Back to the default target band.
    ResetTarget,
    /// Suggest products for parts without a choice, without changing geometry.
    Suggest,
    /// Open or close the export menu.
    ExportMenu(bool),
    /// Export the order as CSV (asks for the file).
    ExportCsv,
    /// The CSV file dialog answered.
    CsvPath(Option<PathBuf>),
    /// The format of a 3D printed part's export.
    PrintFormat(export::PrintFormat),
    /// The format of a cut part's outline export.
    CutFormat(export::CutFormat),
    /// The preview's view was steered (orbit, pan, zoom, fit).
    PreviewNav(Nav),
    /// Show the preview of a part to print cut open.
    Cutaway(bool),
    /// Frame the base of the part to print in the preview (its shoulder, ring or lip) instead of the whole.
    CloseUp(bool),
    /// Frame the open tip of the nose cone to print in the preview.
    TipCloseUp(bool),
    /// Edit a print option of a part.
    PrintOption(PartId, PrintEdit),
    /// The paper of a cut part's PDF.
    Paper(outline::Paper),
    /// Export the selected 3D printed part (asks for the file).
    ExportPrint,
    /// The file dialog of a part's 3D export answered.
    PrintPath(PartId, export::PrintFormat, Option<PathBuf>),
    /// Export the outline of the selected cut part (asks for the file).
    ExportCut,
    /// The file dialog of a part's outline export answered.
    CutPath(PartId, export::CutFormat, Option<PathBuf>),
    /// Move the order's lines into the inventory.
    MarkOrdered,
    /// Open a product page in the browser.
    OpenUrl(String),
    /// Close the open modal.
    CloseModal,
    /// The shipping text of a store.
    Shipping(String, String),
    /// The parts server text.
    ServerText(String),
    /// Keep the parts server URL.
    CommitServer,
    /// Swallows a click (a card over the screen).
    Nothing,
}

/// Where the screen keeps its files; `None` keeps that one in memory only.
#[derive(Debug, Default, Clone)]
struct Paths {
    /// The cached parts catalog.
    cache: Option<PathBuf>,
    inventory: Option<PathBuf>,
    settings: Option<PathBuf>,
}

/// The catalog in use and the stores it lists.
#[derive(Debug)]
struct Loaded {
    active: Active,
    /// Every vendor of the catalog, sorted.
    vendors: Vec<String>,
    /// How many rows each vendor has.
    counts: BTreeMap<String, usize>,
}

/// A candidate belongs to one selection and revision, even if another part lists the same product.
#[derive(Debug)]
struct Candidate {
    /// The document revision it was made for.
    revision: u64,
    part: PartId,
    preview: Option<Preview>,
    product: String,
}

/// A candidate applied to the design, for the preview (balance only; no simulation).
#[derive(Debug)]
struct Preview {
    rocket: Rocket,
    numbers: Option<Numbers>,
}

/// What a cached [`Derived`] was made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    revision: u64,
    stamp: u64,
    selection: Option<PartId>,
    flight: usize,
    units: UnitSystem,
    landing: u64,
}

/// A card over the screen.
#[derive(Debug, Clone, PartialEq)]
enum Modal {
    /// The stores and catalog settings.
    Stores,
}

/// The Parts screen's state.
#[derive(Debug)]
pub struct State {
    started: bool,
    paths: Paths,
    server_checked: bool,
    updating: bool,
    loaded: Option<Loaded>,
    inventory: Inventory,
    inventory_error: Option<String>,
    settings: Settings,
    settings_error: Option<String>,
    in_stock: bool,
    search: String,
    /// The materials picked to filter products by (any number). Kept when the search changes and from part to part: a list applies
    /// the ones it offers (see [`bowshock_parts::search::active_materials`]).
    materials: BTreeSet<String>,
    ship_text: BTreeMap<String, String>,
    server_text: String,
    /// The selected component of a bay (coupler tube, closure, rods or bolt); the app's selection is then the bay's coupler.
    /// With none, a selected bay coupler is the bay as a whole.
    component: Option<PartId>,
    /// The bays whose components the list shows besides the one selected (see [`tree::is_open`]).
    open_bays: BTreeSet<PartId>,
    show_order: bool,
    /// The part under the cursor in the profile, the tree or the order: all three outline it.
    hover_part: Option<PartId>,
    picked: Option<Candidate>,
    hover: Option<Candidate>,
    targets: BTreeMap<PartId, (f64, f64)>,
    modal: Option<Modal>,
    export_open: bool,
    /// The format the Export button of a 3D printed part writes.
    print_format: export::PrintFormat,
    /// The format the Export button of a cut part writes.
    cut_format: export::CutFormat,
    /// The paper of a cut part's PDF.
    paper: outline::Paper,
    /// The preview of a part to print is cut open, and framed on its base.
    cutaway: bool,
    close_up: bool,
    tip_close_up: bool,
    /// The preview's camera, the size of its view, whether the camera frames the box last framed (see [`State::preview_camera`]) and
    /// which kind of part it last looked at (a solid of revolution or a flat part: each has its own starting angle).
    preview_camera: Cell<bowshock_ui::camera::Camera>,
    preview_size: Cell<iced::Size>,
    preview_framed: Cell<Option<[f32; 6]>>,
    preview_kind: Cell<Option<(bool, bool)>>,
    preview_subject: Cell<Option<(PartId, Method)>>,
    /// The preview of the part, by what it is of (see [`preview::Key`]): rebuilt only when that changes.
    preview_cache: RefCell<Option<(preview::Key, Rc<preview::Preview>)>>,
    /// Bumped by every change of what [`derive`] reads besides the document and the selection.
    stamp: u64,
    cache: RefCell<Option<(Key, Rc<Derived>)>>,
}

impl Default for State {
    fn default() -> Self {
        State {
            started: false,
            paths: Paths::default(),
            server_checked: false,
            updating: false,
            loaded: None,
            inventory: Inventory::default(),
            inventory_error: None,
            settings: Settings::default(),
            settings_error: None,
            in_stock: true,
            search: String::new(),
            materials: BTreeSet::new(),
            ship_text: BTreeMap::new(),
            server_text: String::new(),
            component: None,
            open_bays: BTreeSet::new(),
            show_order: false,
            hover_part: None,
            picked: None,
            hover: None,
            targets: BTreeMap::new(),
            modal: None,
            export_open: false,
            print_format: export::PrintFormat::Stl,
            cut_format: export::CutFormat::Dxf,
            paper: outline::Paper::A4,
            cutaway: false,
            close_up: false,
            tip_close_up: false,
            preview_camera: Cell::new(preview::view_of(true, false)),
            preview_size: Cell::new(iced::Size::new(900.0, PREVIEW_H)),
            preview_framed: Cell::new(None),
            preview_kind: Cell::new(None),
            preview_subject: Cell::new(None),
            preview_cache: RefCell::new(None),
            stamp: 0,
            cache: RefCell::new(None),
        }
    }
}

/// A ui-kit widget (button, empty state) as an element.
fn el<'a>(w: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    w.into()
}

/// The file a part is exported to unless the user says otherwise: its name lower-cased, `Fin set` as `fin-set.stl`.
fn export_name(label: &str, extension: &str) -> String {
    let words: Vec<String> = label.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    format!("{}.{extension}", if words.is_empty() { "part".to_string() } else { words.join("-") })
}

fn own(m: Message) -> Action<Message> {
    Action::Own(m)
}

impl State {
    /// The format the Export button of a 3D printed part writes.
    fn print_format(&self) -> export::PrintFormat {
        self.print_format
    }

    /// The format the Export button of a cut part writes.
    fn cut_format(&self) -> export::CutFormat {
        self.cut_format
    }

    /// The paper of a cut part's PDF.
    fn paper(&self) -> outline::Paper {
        self.paper
    }

    /// What the top strip shows in place of the rocket: the part now selected as it will be printed or cut; `None` while it is
    /// bought or none is selected. Cached by what it is of, so it is made again only when that changes.
    fn manufactured_preview(&self, ctx: &Ctx, d: &Derived) -> Option<Rc<preview::Preview>> {
        let detail = d.detail.as_ref()?;
        let method = detail.method.filter(|m| matches!(m, Method::Print | Method::Cut))?;
        let key = preview::Key { part: detail.part, method, print: detail.print, cut: self.cut_format, paper: self.paper, revision: ctx.doc.revision() };
        if let Some((k, p)) = &*self.preview_cache.borrow() {
            if *k == key {
                return Some(p.clone());
            }
        }
        let made = Rc::new(preview::build(ctx.doc.rocket(), &key, &detail.label)?);
        *self.preview_cache.borrow_mut() = Some((key, made.clone()));
        Some(made)
    }

    /// The camera of the 3D preview of `solid`: kept as the user turned it, framing the box round the pieces whenever that changes
    /// (or the view's size does), and starting from the home view for the kind of part (or the close-up's, square on to the section).
    fn preview_camera(&self, solid: &preview::Solid) -> bowshock_ui::camera::Camera {
        let mut camera = self.preview_camera.get();
        let tip = self.tip_close_up.then_some(solid.tip).flatten();
        let near = tip.is_some() || (self.close_up && solid.revolved);
        let kind = (solid.revolved, near);
        // A new part or way of making it, or the other kind of view: framed afresh, from the home angle. Edits of its options keep
        // the angle the user turned it to (and the zoom, unless the pieces' box changed).
        if self.preview_kind.get() != Some(kind) || self.preview_subject.get() != Some(solid.subject) {
            self.preview_kind.set(Some(kind));
            self.preview_subject.set(Some(solid.subject));
            camera = preview::view_of(kind.0, kind.1);
            self.preview_framed.set(None);
        }
        let (min, max) = tip.or_else(|| (self.close_up && solid.revolved).then_some(solid.base)).unwrap_or((solid.min, solid.max));
        let boxed = [min.x, min.y, min.z, max.x, max.y, max.z];
        if self.preview_framed.get() != Some(boxed) {
            camera = preview::framed(camera, min, max, self.preview_size.get(), near);
            self.preview_framed.set(Some(boxed));
        }
        self.preview_camera.set(camera);
        camera
    }

    /// The user steered the preview's 3D view.
    fn steer(&mut self, nav: Nav) {
        let mut camera = self.preview_camera.get();
        match nav {
            Nav::Resized(bounds) => {
                self.preview_size.set(bounds.size());
                self.preview_framed.set(None);
            }
            Nav::Fit(size) => {
                self.preview_size.set(size);
                self.preview_framed.set(None);
            }
            Nav::Orbit(delta) => camera.orbit(delta),
            Nav::RollBy(delta) => camera.roll_by(delta),
            Nav::Pan(delta) => camera.pan(delta),
            Nav::Zoom { factor, offset } => camera.zoom(factor, offset),
        }
        self.preview_camera.set(camera);
    }

    /// Edits one print option of `part` as one undo step (a run of edits of one field is one step).
    fn print_option(&mut self, ctx: &mut Ctx, part: PartId, edit: PrintEdit) {
        let mut choice = ctx.doc.rocket().sourcing().get(&part).cloned().unwrap_or_default();
        let print = &mut choice.print;
        let key = match edit {
            PrintEdit::Pieces(p) => {
                print.pieces = p;
                "pieces"
            }
            PrintEdit::Joint(j) => {
                print.joint = j;
                "joint"
            }
            PrintEdit::Solid(on) => {
                print.solid = on;
                "solid"
            }
            PrintEdit::OpenTip(on) => {
                print.open_tip = on;
                "tip"
            }
            PrintEdit::Set(field, value) => {
                let value = value.map(|v| v.max(1e-4));
                match field {
                    PrintField::Wall => print.wall = value,
                    PrintField::Ring => print.ring = value,
                    PrintField::Eyebolt => print.eyebolt = value,
                    PrintField::Bed => print.bed = value,
                }
                match field {
                    PrintField::Wall => "wall",
                    PrintField::Ring => "ring",
                    PrintField::Eyebolt => "eyebolt",
                    PrintField::Bed => "bed",
                }
            }
        };
        if ctx.doc.rocket().sourcing().get(&part) == Some(&choice) {
            return;
        }
        ctx.doc.edit_merging("Edit print options", &format!("print:{part}:{key}"), |r| {
            r.set_sourcing(part, Some(choice));
        });
    }

    pub fn new() -> Self {
        State::default()
    }

    /// Called every time the app switches to Parts. The first entry loads the catalog and checks the parts server; every entry
    /// with nothing selected selects the first part without a source.
    pub fn enter(&mut self, ctx: &mut Ctx) -> Task<Action<Message>> {
        // Coming back with a bay selected (in Build, say) is the bay as a whole, not the component last picked here.
        self.component = None;
        self.clear_picks();
        if self.started {
            return self.default_selection(ctx);
        }
        self.started = true;
        // A headless run (a drive script) reads and keeps no inventory or settings of the user's, like the other settings files.
        let persist = ctx.env.animate;
        let paths = Paths {
            cache: env::default_parts_catalog(),
            inventory: env::default_inventory().filter(|_| persist),
            settings: env::default_sourcing_settings().filter(|_| persist),
        };
        let (cache, inventory, settings) = (paths.cache.clone(), paths.inventory.clone(), paths.settings.clone());
        self.paths = paths;
        worker::perform(
            move || Boot {
                active: cache.as_deref().map_or_else(Active::bundled, active_catalog),
                inventory: inventory.map_or_else(|| Ok(Inventory::default()), |p| Inventory::load(&p)),
                settings: settings.map_or_else(|| Ok(Settings::default()), |p| Settings::load(&p)),
            },
            |boot| own(Message::Booted(boot)),
        )
    }

    /// What the screen shows as selected: a bay component, else the bay, else the bulkhead's cap or hardware, else the app's
    /// selected part.
    fn selected(&self, ctx: &Ctx) -> Option<PartId> {
        let owner = ctx.selection.part();
        let rocket = ctx.doc.rocket();
        let Some(bay) = owner.and_then(|o| bay_of(rocket, o)) else {
            return self.component.filter(|c| owner.is_some() && bay_owner_of(*c) == owner).or(owner);
        };
        self.component.filter(|c| bay_of(rocket, *c) == Some(bay)).or(Some(bay_group_id(bay)))
    }

    /// Selects `part` (a part of the design, a bay's component or a bay as a whole). A component that is no part of the design (a
    /// closure, the rods, a bolt, the bay as a whole) makes its bay's coupler (or its bulkhead) the app's selection.
    fn select(&mut self, ctx: &mut Ctx, part: Option<PartId>) {
        let rocket = ctx.doc.rocket();
        let coupler = part.and_then(bay_owner_of);
        let in_bay = part.is_some_and(|p| bay_of(rocket, p).is_some() || coupler.is_some());
        self.component = part.filter(|p| in_bay && bay_group_of(*p).is_none());
        ctx.select_one(coupler.or(part));
    }

    /// With nothing selected, start with the first unsourced part in the tree, else the first row.
    fn default_selection(&mut self, ctx: &mut Ctx) -> Task<Action<Message>> {
        if ctx.selection != Selection::None {
            return Task::none();
        }
        let Some(d) = self.derived(ctx) else { return Task::none() };
        if let Some(part) = tree::next_unsourced(&d).or_else(|| tree::visible(&d, &self.open_bays).first().copied()) {
            self.select(ctx, Some(part));
            return tree::reveal(part);
        }
        Task::none()
    }

    /// The parts server in use: the environment's, else the settings'.
    fn server(&self, ctx: &Ctx) -> Option<String> {
        ctx.env.parts_server.clone().or_else(|| self.settings.parts_server.clone()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    /// Asks the parts server for a newer catalog (once at a time).
    fn check_updates(&mut self, ctx: &Ctx, manual: bool) -> Task<Action<Message>> {
        let (Some(url), Some(loaded)) = (self.server(ctx), &self.loaded) else { return Task::none() };
        if self.updating {
            return Task::none();
        }
        self.updating = true;
        self.server_checked = true;
        let current = loaded.active.catalog().generated.clone();
        let cache = self.paths.cache.clone();
        worker::perform(move || catalog::fetch(&url, cache.as_deref(), &current).map(|c| c.map(Arc::new)), move |r| own(Message::Fetched(r, manual)))
    }

    fn set_active(&mut self, active: Active) {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for p in &active.catalog().parts {
            *counts.entry(p.vendor.clone()).or_default() += 1;
        }
        let vendors: Vec<String> = counts.keys().cloned().collect();
        for v in &vendors {
            self.ship_text.entry(v.clone()).or_insert_with(|| self.settings.shipping.get(v).map(|s| format!("{s:.2}")).unwrap_or_default());
        }
        self.loaded = Some(Loaded { active, vendors, counts });
        self.clear_picks();
    }

    fn clear_picks(&mut self) {
        self.picked = None;
        self.hover = None;
    }

    /// The filter the lists use: every store but the left-out ones.
    fn filter(&self) -> Filter {
        let vendors: BTreeSet<String> =
            self.loaded.as_ref().map(|l| l.vendors.iter().filter(|v| !self.settings.excluded.contains(*v)).cloned().collect()).unwrap_or_default();
        Filter { vendors: Some(vendors), in_stock_only: self.in_stock }
    }

    /// What the screen shows now: cached per document revision, selection, flight and change of the inputs. `None` before the
    /// catalog loads.
    fn derived(&self, ctx: &Ctx) -> Option<Rc<Derived>> {
        let loaded = self.loaded.as_ref()?;
        let key = Key {
            revision: ctx.doc.revision(),
            stamp: self.stamp,
            selection: self.selected(ctx),
            flight: ctx.physics.flight().map_or(0, |f| Rc::as_ptr(&f) as usize),
            units: ctx.settings.units,
            landing: ctx.effective_checks().landing_speed().to_bits(),
        };
        if let Some((k, d)) = &*self.cache.borrow() {
            if *k == key {
                return Some(d.clone());
            }
        }
        let filter = self.filter();
        let d = Rc::new(derive(&Inputs {
            ctx,
            catalog: loaded.active.catalog(),
            inventory: &self.inventory,
            settings: &self.settings,
            filter: &filter,
            targets: &self.targets,
            selected: self.selected(ctx),
            search: &self.search,
            materials: &self.materials,
        }));
        *self.cache.borrow_mut() = Some((key, d.clone()));
        Some(d)
    }

    /// The product `id`: a catalog row or an owned item.
    fn product(&self, id: &str) -> Option<CatalogPart> {
        let loaded = self.loaded.as_ref()?;
        loaded.active.catalog().get(id).cloned().or_else(|| self.inventory.to_parts().into_iter().find(|p| p.id == id))
    }

    fn candidate(&self, ctx: &Ctx, detail: &Detail, product: String) -> Candidate {
        let part = detail.part;
        let preview = if detail.mode == ListMode::Products {
            self.product(&product).or_else(|| carried_product(ctx.doc.rocket(), &product)).map(|row| {
                let rocket = apply(ctx.doc.rocket(), part, &row);
                Preview { numbers: numbers_of(ctx, &rocket), rocket }
            })
        } else {
            None
        };
        Candidate { revision: ctx.doc.revision(), part, product, preview }
    }

    fn current<'a>(&self, ctx: &Ctx, candidate: Option<&'a Candidate>) -> Option<&'a Candidate> {
        candidate.filter(|p| p.revision == ctx.doc.revision() && Some(p.part) == self.selected(ctx))
    }

    fn picked_row<'d>(&self, ctx: &Ctx, detail: &'d Detail) -> Option<&'d CandRow> {
        let pick = self.current(ctx, self.picked.as_ref())?;
        detail.rows.iter().find(|r| r.id == pick.product)
    }

    /// A picked product owns the preview until the pick is cleared.
    fn shown(&self, ctx: &Ctx) -> Option<&Candidate> {
        self.current(ctx, self.picked.as_ref()).or_else(|| self.current(ctx, self.hover.as_ref()))
    }

    fn save_settings(&mut self, ctx: &mut Ctx) {
        if let Some(why) = &self.settings_error {
            ctx.notify(format!("Parts settings are unreadable, not saving: {why}"));
            return;
        }
        if let Some(path) = &self.paths.settings {
            if let Err(e) = self.settings.save(path) {
                ctx.notify(format!("Could not save the Parts settings: {e}"));
            }
        }
    }

    /// Handles one of the screen's messages.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        let changes_inputs = !matches!(
            message,
            Message::Hover(_)
                | Message::Pick(_)
                | Message::Nothing
                | Message::HoverPart(_)
                | Message::Select(_)
                | Message::NextUnsourced
                | Message::ShowOrder(_)
                | Message::ToggleBay(_)
                | Message::ExportMenu(_)
                | Message::Suggest
                | Message::OpenStores
                | Message::CloseModal
                | Message::OpenUrl(_)
        );
        let task = self.handle(message, ctx);
        if changes_inputs {
            self.stamp += 1;
        }
        task
    }
}

#[cfg(test)]
mod tests;
