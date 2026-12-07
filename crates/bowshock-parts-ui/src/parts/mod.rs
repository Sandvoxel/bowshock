//! The Parts screen: work backwards from the design to a parts list.
//!
//! Three columns, like the other screens. Left: the parts the design needs, by group ([`tree`]); each row says what is chosen
//! and what it costs, or how many products fit. An avionics bay is one row that opens to its components (coupler tube, closures,
//! rods, hardware, the switch band): selecting the bay lists them in the centre, each a way in to its own source. Centre: the rocket's side profile ([`profile`]), the screen's part selector (a
//! click selects a part, as a click in Build does: the selection is the app's); the part head ([`head`]) naming the selected part
//! and what it needs; the candidate table ([`list`]); and the action bar.
//! Right: the order ([`order`]); the stores and catalog settings open as a modal ([`settings`]).
//!
//! * Nothing changes in the design until **Use and update design**: it writes the product's dimensions and the choice as one undo
//!   step. **Use as drawn** only records the choice. Choices are stored in the document (`Rocket::sourcing`).
//! * The catalog is the built-in one, or a newer snapshot cached on disk ([`catalog`]); it loads off the UI thread on the first
//!   entry. With a parts server configured, the first entry also asks it for a newer snapshot; with none, nothing touches the network.
//! * What is shown is worked out by [`derive`] per document revision and selection, and cached; hovering a row builds the preview
//!   in [`State::update`], so a frame never computes a balance.

pub mod catalog;
mod derive;
mod export;
mod flat;
mod head;
mod list;
mod order;
pub mod profile;
mod settings;
mod tree;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use iced::widget::{column, container, row, stack, text, Space};
use iced::{keyboard, Element, Fill, Task, Widget};

use bowshock_app_core::{dialogs, env, worker, Action, Ctx, Selection};
use bowshock_model::{bay_group_id, bay_group_of, bay_owner_of, PartId, Rocket};
use bowshock_parts::apply::apply;
use bowshock_parts::fit::Filter;
use bowshock_parts::inventory::Inventory;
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
use derive::{choice_for, derive, effective_choices, numbers_of, Derived, Inputs, ListMode, Numbers};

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
    /// Sent out as DXF.
    Dxf,
}

impl MethodPick {
    fn method(self) -> Method {
        match self {
            MethodPick::Premade => Method::Buy,
            MethodPick::Print => Method::Print,
            MethodPick::Cut => Method::Cut,
            MethodPick::Dxf => Method::SendOut,
        }
    }

    fn of(method: Method) -> MethodPick {
        match method {
            Method::Buy => MethodPick::Premade,
            Method::Print => MethodPick::Print,
            Method::Cut => MethodPick::Cut,
            Method::SendOut => MethodPick::Dxf,
        }
    }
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
    /// A candidate was double-clicked: pick it and take the primary action.
    Commit(String),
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
    /// Choose the cheapest products for every part without a choice.
    Suggest,
    /// Open or close the export menu.
    ExportMenu(bool),
    /// Export the order as CSV (asks for the file).
    ExportCsv,
    /// The CSV file dialog answered.
    CsvPath(Option<PathBuf>),
    /// Export the DXF files (asks for the base name).
    ExportDxf,
    /// The DXF dialog answered.
    DxfPath(Option<PathBuf>),
    /// The format of a 3D printed part's export.
    PrintFormat(export::PrintFormat),
    /// The format of a cut part's outline export.
    CutFormat(export::CutFormat),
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

/// A candidate applied to the design, for the preview (balance only; no simulation).
#[derive(Debug, Clone)]
struct Preview {
    /// The document revision it was made for.
    revision: u64,
    part: PartId,
    rocket: Rocket,
    numbers: Option<Numbers>,
    product: String,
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
    /// What the cutting service would object to in the files just written.
    Violations(Vec<String>),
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
    /// The component of a bay that is selected, if one is (its coupler tube, a closure, the rods or a bolt): the app's selection is
    /// then the bay's coupler (those are no parts of their own in the design, so Build shows the bay), and this says which of them
    /// the screen shows. With none, a selected bay coupler is the bay as a whole.
    component: Option<PartId>,
    /// The bays whose components the list shows besides the one selected (see [`tree::is_open`]).
    open_bays: BTreeSet<PartId>,
    /// The part under the cursor in the profile, the tree or the order: all three outline it.
    hover_part: Option<PartId>,
    picked: Option<String>,
    hover: Option<String>,
    picked_preview: Option<Preview>,
    hover_preview: Option<Preview>,
    targets: BTreeMap<PartId, (f64, f64)>,
    modal: Option<Modal>,
    export_open: bool,
    /// The format the Export button of a 3D printed part writes.
    print_format: export::PrintFormat,
    /// The format the Export button of a cut part writes.
    cut_format: export::CutFormat,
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
            hover_part: None,
            picked: None,
            hover: None,
            picked_preview: None,
            hover_preview: None,
            targets: BTreeMap::new(),
            modal: None,
            export_open: false,
            print_format: export::PrintFormat::Stl,
            cut_format: export::CutFormat::Dxf,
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

    pub fn new() -> Self {
        State::default()
    }

    /// Called every time the app switches to Parts. The first entry loads the catalog and checks the parts server; every entry
    /// with nothing selected selects the first part without a source.
    pub fn enter(&mut self, ctx: &mut Ctx) -> Task<Action<Message>> {
        // Coming back with a bay selected (in Build, say) is the bay as a whole, not the component last picked here.
        self.component = None;
        if self.started {
            self.default_selection(ctx);
            return Task::none();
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

    /// What the screen shows as selected: a component of the selected bay, else the bay as a whole when the app's selection is a
    /// bay coupler (or the switch band it sits in), else the cap or hardware of the selected bulkhead the screen has chosen, else the
    /// app's selected part.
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

    /// With nothing selected, the first part without a source (else the first part); a bay's component selects the bay.
    fn default_selection(&mut self, ctx: &mut Ctx) {
        if ctx.selection != Selection::None {
            return;
        }
        let Some(d) = self.derived(ctx) else { return };
        let first = d.rows.iter().find(|r| r.status.dot() != profile::Dot::Chosen).or(d.rows.first()).map(|r| r.bay.map_or(r.part, bay_group_id));
        if first.is_some() {
            self.select(ctx, first);
        }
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
        self.picked_preview = None;
        self.hover_preview = None;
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
            units: ctx.units,
            landing: ctx.checks.landing_speed().to_bits(),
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

    /// The preview of product `id` applied to part `part` (one balance).
    fn preview(&self, ctx: &Ctx, part: PartId, id: &str) -> Option<Preview> {
        let product = self.product(id).or_else(|| carried_product(ctx.doc.rocket(), id))?;
        let rocket = apply(ctx.doc.rocket(), part, &product);
        Some(Preview { revision: ctx.doc.revision(), part, numbers: numbers_of(ctx, &rocket), rocket, product: id.to_string() })
    }

    /// The preview on show: the hovered product's, else the picked one's, for the selected part of this revision.
    fn shown(&self, ctx: &Ctx) -> Option<&Preview> {
        self.hover_preview.as_ref().or(self.picked_preview.as_ref()).filter(|p| p.revision == ctx.doc.revision() && Some(p.part) == self.selected(ctx))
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
                | Message::ToggleBay(_)
                | Message::ExportMenu(_)
                | Message::OpenUrl(_)
        );
        let task = self.handle(message, ctx);
        if changes_inputs {
            self.stamp += 1;
        }
        task
    }

    fn handle(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Booted(boot) => {
                let boot = boot.unwrap_or_else(|| Boot { active: Active::bundled(), inventory: Ok(Inventory::default()), settings: Ok(Settings::default()) });
                match boot.settings {
                    Err(e) => {
                        ctx.notify(format!("Parts settings are unreadable: {e}"));
                        self.settings_error = Some(e);
                    }
                    Ok(s) => self.settings = s,
                }
                match boot.inventory {
                    Err(e) => {
                        ctx.notify(format!("The inventory is unreadable and is left as it is: {e}"));
                        self.inventory_error = Some(e);
                    }
                    Ok(i) => self.inventory = i,
                }
                self.server_text = self.settings.parts_server.clone().unwrap_or_default();
                if boot.active.unreadable {
                    ctx.notify("Cached parts catalog unreadable; using the built-in one");
                }
                self.set_active(boot.active);
                self.stamp += 1;
                self.default_selection(ctx);
                if !self.server_checked {
                    return self.check_updates(ctx, false);
                }
            }
            Message::CheckUpdates => return self.check_updates(ctx, true),
            Message::Fetched(result, manual) => {
                self.updating = false;
                match result {
                    Some(Ok(Some(catalog))) => {
                        let (date, parts) = (catalog.generated.get(..10).unwrap_or(&catalog.generated).to_string(), catalog.parts.len());
                        self.set_active(Active::cached(catalog));
                        ctx.notify(format!("Parts catalog updated ({date}, {parts} parts)"));
                    }
                    Some(Ok(None)) if manual => ctx.notify("The parts catalog is up to date"),
                    Some(Ok(None)) => {}
                    Some(Err(e)) => ctx.notify(format!("Parts catalog update failed: {e}")),
                    None => ctx.notify("Parts catalog update failed: the worker stopped"),
                }
            }
            Message::LoadFile => return dialogs::pick_file("Load parts catalog", CATALOG_FILES, |p| own(Message::FilePicked(p))),
            Message::FilePicked(Some(path)) => {
                let cache = self.paths.cache.clone();
                return worker::perform(move || catalog::load_file(&path, cache.as_deref()), |r| own(Message::FileLoaded(r)));
            }
            Message::FilePicked(None) => {}
            Message::FileLoaded(result) => match result {
                Some(Ok((active, older))) => {
                    if older {
                        ctx.notify("That catalog is older than the built-in one; using the built-in one");
                    } else {
                        ctx.notify(format!("Parts catalog loaded ({} parts)", active.catalog().parts.len()));
                    }
                    self.set_active(active);
                }
                Some(Err(e)) => ctx.notify(format!("Could not load the catalog: {e}")),
                None => ctx.notify("Could not load the catalog: the worker stopped"),
            },
            Message::Select(part) => {
                self.select(ctx, part);
                self.clear_picks();
            }
            Message::ToggleBay(id) => {
                let Some(d) = self.derived(ctx) else { return Task::none() };
                if let Some(bay) = d.bays.iter().find(|b| b.id == id) {
                    if tree::is_open(&d, &self.open_bays, bay) {
                        // Closing a bay drops the selection that kept it open.
                        self.open_bays.remove(&id);
                        if d.selected.is_some_and(|s| s == id || bay.parts.contains(&s)) {
                            self.select(ctx, None);
                            self.clear_picks();
                        }
                    } else {
                        self.open_bays.insert(id);
                    }
                }
            }
            Message::HoverPart(part) => self.hover_part = part,
            Message::SetMethod(part, pick) => {
                let method = pick.method();
                ctx.doc.edit("Set how a part is sourced", |r| {
                    let mut choice = r.sourcing().get(&part).cloned().unwrap_or_default();
                    if choice.method != method {
                        choice.product = None;
                        choice.inventory = None;
                    }
                    choice.method = method;
                    r.set_sourcing(part, Some(choice));
                });
                self.select(ctx, Some(part));
                self.clear_picks();
            }
            Message::InStock(on) => {
                self.in_stock = on;
                self.clear_picks();
            }
            Message::Search(s) => {
                self.search = s;
                self.clear_picks();
            }
            Message::ToggleMaterial(key) => {
                if !self.materials.remove(&key) {
                    self.materials.insert(key);
                }
                self.clear_picks();
            }
            Message::ClearMaterials => {
                self.materials.clear();
                self.clear_picks();
            }
            Message::ClearFilters => {
                self.in_stock = false;
                self.search.clear();
                self.materials.clear();
                if !self.settings.excluded.is_empty() {
                    self.settings.excluded.clear();
                    self.save_settings(ctx);
                }
                self.clear_picks();
            }
            Message::OpenStores => {
                self.export_open = false;
                self.modal = Some(Modal::Stores);
            }
            Message::Include(vendor, on) => {
                if on {
                    self.settings.excluded.remove(&vendor);
                } else {
                    self.settings.excluded.insert(vendor);
                }
                self.save_settings(ctx);
                self.clear_picks();
            }
            Message::IncludeAll(on) => {
                self.settings.excluded =
                    if on { BTreeSet::new() } else { self.loaded.as_ref().map(|l| l.vendors.iter().cloned().collect()).unwrap_or_default() };
                self.save_settings(ctx);
                self.clear_picks();
            }
            Message::Hover(id) => {
                let part = self.selected(ctx);
                self.hover_preview = match (&id, part, self.derived(ctx)) {
                    (Some(id), Some(part), Some(d)) if d.detail.as_ref().is_some_and(|x| x.mode == ListMode::Products) => self.preview(ctx, part, id),
                    _ => None,
                };
                self.hover = id;
            }
            Message::Pick(id) => {
                let part = self.selected(ctx);
                self.picked_preview = match (part, self.derived(ctx)) {
                    (Some(part), Some(d)) if d.detail.as_ref().is_some_and(|x| x.mode == ListMode::Products) => self.preview(ctx, part, &id),
                    _ => None,
                };
                self.picked = Some(id);
            }
            Message::Commit(id) => {
                let _ = self.handle(Message::Pick(id.clone()), ctx);
                let row = self.derived(ctx).and_then(|d| d.detail.as_ref().and_then(|x| x.rows.iter().find(|r| r.id == id).map(|r| (x.mode, r.exact))));
                return match row {
                    Some((ListMode::Sheets, _)) | Some((_, true)) => self.handle(Message::UseKeep, ctx),
                    Some(_) => self.handle(Message::Apply, ctx),
                    None => Task::none(),
                };
            }
            Message::Apply => {
                let (Some(d), Some(id)) = (self.derived(ctx), self.picked.clone()) else { return Task::none() };
                let (Some(detail), Some(product)) = (d.detail.as_ref().filter(|x| x.mode == ListMode::Products), self.product(&id)) else {
                    return Task::none();
                };
                let part = detail.part;
                let lock = ctx.doc.rocket().sourcing().get(&part).and_then(|c| c.lock_vendor.clone());
                let choice = choice_for(&product, Method::Buy, lock);
                ctx.doc.edit(&format!("Use {}", product.title), |r| {
                    let next = apply(r, part, &product);
                    *r = next;
                    r.set_sourcing(part, Some(choice));
                });
                ctx.flash_part(part);
                self.clear_picks();
            }
            Message::UseKeep => {
                let (Some(d), Some(id)) = (self.derived(ctx), self.picked.clone()) else { return Task::none() };
                let (Some(detail), Some(product)) = (d.detail.as_ref(), self.product(&id)) else { return Task::none() };
                let part = detail.part;
                let method = if detail.mode == ListMode::Sheets { Method::Cut } else { Method::Buy };
                let lock = ctx.doc.rocket().sourcing().get(&part).and_then(|c| c.lock_vendor.clone());
                let choice = choice_for(&product, method, lock);
                ctx.doc.edit(&format!("Use {}", product.title), |r| {
                    r.set_sourcing(part, Some(choice));
                });
                ctx.flash_part(part);
                self.clear_picks();
            }
            Message::ClearChoice => {
                if let Some(part) = self.derived(ctx).and_then(|d| d.selected) {
                    ctx.doc.edit("Clear the sourcing choice", |r| {
                        r.set_sourcing(part, None);
                    });
                }
            }
            Message::Target(end, value) => {
                if let Some((part, band)) = self.derived(ctx).and_then(|d| Some((d.selected?, d.detail.as_ref()?.target?.band))) {
                    let mut band = self.targets.get(&part).copied().unwrap_or(band);
                    match end {
                        Band::Low => {
                            band.0 = value.max(0.0);
                            band.1 = band.1.max(band.0);
                        }
                        Band::High => {
                            band.1 = value.max(0.0);
                            band.0 = band.0.min(band.1);
                        }
                    }
                    self.targets.insert(part, band);
                }
            }
            Message::ResetTarget => {
                if let Some(part) = self.derived(ctx).and_then(|d| d.selected) {
                    self.targets.remove(&part);
                }
            }
            Message::Suggest => {
                let (Some(d), Some(loaded)) = (self.derived(ctx), &self.loaded) else { return Task::none() };
                let src = Sources { catalog: loaded.active.catalog(), inventory: &self.inventory, settings: &self.settings, flats: &d.flats };
                // The flat parts' shown method (manufactured, cut, until the user says otherwise) is kept, not replaced by a premade part.
                let before = effective_choices(ctx.doc.rocket(), &d.needs);
                let chosen = plan::suggest(&d.needs, &before, &src, &self.filter(), &d.fctx);
                let changed: Vec<(PartId, bowshock_parts::Choice)> =
                    chosen.iter().filter(|(id, c)| ctx.doc.rocket().sourcing().get(id) != Some(*c)).map(|(id, c)| (*id, c.clone())).collect();
                if !changed.is_empty() {
                    ctx.doc.edit("Suggest cheapest parts", |r| {
                        for (id, choice) in &changed {
                            r.set_sourcing(*id, Some(choice.clone()));
                        }
                    });
                }
                self.clear_picks();
                let n = changed.len();
                ctx.notify(if n == 0 {
                    "Every part already has a source".to_string()
                } else {
                    format!("Chose products for {n} {}", if n == 1 { "part" } else { "parts" })
                });
            }
            Message::ExportMenu(open) => self.export_open = open,
            Message::ExportCsv => {
                self.export_open = false;
                return dialogs::save_file(ctx.env.export_file.clone(), "Export the order", "parts-order.csv".to_string(), ("CSV", &["csv"]), |p| {
                    own(Message::CsvPath(p))
                });
            }
            Message::CsvPath(Some(path)) => {
                if let Some(d) = self.derived(ctx) {
                    match export::write_csv(&d.order, &path) {
                        Ok(n) => ctx.notify(format!("Wrote {n} lines to {}", path.display())),
                        Err(e) => ctx.notify(format!("Could not export the order: {e}")),
                    }
                }
            }
            Message::CsvPath(None) | Message::DxfPath(None) => {}
            Message::ExportDxf => {
                self.export_open = false;
                return dialogs::save_file(ctx.env.export_file.clone(), "Export DXF files", "parts.dxf".to_string(), ("DXF", &["dxf"]), |p| {
                    own(Message::DxfPath(p))
                });
            }
            Message::DxfPath(Some(path)) => {
                if let Some(d) = self.derived(ctx) {
                    match export::write_dxf(ctx.doc.rocket(), &d.order, &path) {
                        Ok(done) if done.files.is_empty() => ctx.notify("No parts are set to send out"),
                        Ok(done) => {
                            ctx.notify(format!("Wrote {} DXF file(s) next to {}", done.files.len(), path.display()));
                            if !done.violations.is_empty() {
                                self.modal = Some(Modal::Violations(done.violations));
                            }
                        }
                        Err(e) => ctx.notify(format!("Could not export the DXF files: {e}")),
                    }
                }
            }
            Message::PrintFormat(format) => self.print_format = format,
            Message::CutFormat(format) => self.cut_format = format,
            Message::ExportPrint => {
                let Some(detail) = self.derived(ctx).and_then(|d| d.detail.clone()) else { return Task::none() };
                let (part, format) = (detail.part, self.print_format);
                let (title, filter): (&'static str, (&'static str, &'static [&'static str])) = match format {
                    export::PrintFormat::Stl => ("Export the part as STL", ("STL", &["stl"])),
                    export::PrintFormat::ThreeMf => ("Export the part as 3MF", ("3MF", &["3mf"])),
                };
                return dialogs::save_file(ctx.env.export_file.clone(), title, export_name(&detail.label, format.extension()), filter, move |p| {
                    own(Message::PrintPath(part, format, p))
                });
            }
            Message::PrintPath(part, format, Some(path)) => {
                let name = derive::name_of(ctx.doc.rocket(), part);
                match export::write_print(ctx.doc.rocket(), part, &name, format, &path) {
                    Ok(()) => ctx.notify(format!("Wrote {}", path.display())),
                    Err(e) => ctx.notify(format!("Could not export the part: {e}")),
                }
            }
            Message::ExportCut => {
                let Some(detail) = self.derived(ctx).and_then(|d| d.detail.clone()) else { return Task::none() };
                let (part, format) = (detail.part, self.cut_format);
                let (title, filter): (&'static str, (&'static str, &'static [&'static str])) = match format {
                    export::CutFormat::Dxf => ("Export the outline as DXF", ("DXF", &["dxf"])),
                    export::CutFormat::Svg => ("Export the outline as SVG", ("SVG", &["svg"])),
                    export::CutFormat::Pdf => ("Export the outline as PDF", ("PDF", &["pdf"])),
                };
                return dialogs::save_file(ctx.env.export_file.clone(), title, export_name(&detail.label, format.extension()), filter, move |p| {
                    own(Message::CutPath(part, format, p))
                });
            }
            Message::CutPath(part, format, Some(path)) => match export::write_cut(ctx.doc.rocket(), part, format, &path) {
                Ok(()) => ctx.notify(format!("Wrote {}", path.display())),
                Err(e) => ctx.notify(format!("Could not export the outline: {e}")),
            },
            Message::PrintPath(_, _, None) | Message::CutPath(_, _, None) => {}
            Message::MarkOrdered => self.mark_ordered(ctx),
            Message::OpenUrl(url) => {
                if ctx.env.animate {
                    return worker::perform(move || bowshock_app_core::open::open(&url), |_| own(Message::Nothing));
                }
            }
            Message::CloseModal => self.modal = None,
            Message::Shipping(vendor, text) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    self.settings.shipping.remove(&vendor);
                } else if let Some(v) = trimmed.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0) {
                    self.settings.shipping.insert(vendor.clone(), v);
                }
                self.ship_text.insert(vendor, text);
                self.save_settings(ctx);
            }
            Message::ServerText(text) => self.server_text = text,
            Message::CommitServer => {
                let url = self.server_text.trim().to_string();
                self.settings.parts_server = (!url.is_empty()).then_some(url);
                self.save_settings(ctx);
                if !self.server_checked {
                    return self.check_updates(ctx, false);
                }
            }
            Message::Nothing => {}
        }
        Task::none()
    }

    /// Moves the order's purchased lines into the inventory and points the choices at the owned items.
    fn mark_ordered(&mut self, ctx: &mut Ctx) {
        if let Some(why) = &self.inventory_error {
            ctx.notify(format!("The inventory is unreadable, not changing it: {why}"));
            return;
        }
        let (Some(d), Some(loaded)) = (self.derived(ctx), &self.loaded) else { return };
        let document = ctx.doc.path().map_or_else(|| ctx.doc.title(), |p| p.display().to_string());
        let backup = self.inventory.clone();
        let mut moved: Vec<(String, u64, Vec<PartId>)> = Vec::new();
        for line in &d.order.lines {
            let Some(product) = line.product.as_deref().and_then(|id| loaded.active.catalog().get(id)) else { continue };
            let pieces = line.qty * product.pack_qty.max(1);
            let item = self.inventory.receive(product, pieces, &document, &line.for_parts);
            moved.push((product.id.clone(), item, line.for_parts.clone()));
        }
        if moved.is_empty() {
            ctx.notify("Nothing to mark as ordered");
            return;
        }
        if let Some(path) = &self.paths.inventory {
            if let Err(e) = self.inventory.save(path) {
                self.inventory = backup;
                ctx.notify(format!("Could not save the inventory: {e}"));
                return;
            }
        }
        ctx.doc.edit("Mark parts ordered", |r| {
            for (product, item, parts) in &moved {
                for part in parts {
                    let Some(mut choice) = r.sourcing().get(part).cloned().filter(|c| c.product.as_deref() == Some(product.as_str())) else { continue };
                    choice.product = None;
                    choice.inventory = Some(*item);
                    r.set_sourcing(*part, Some(choice));
                }
            }
        });
        ctx.notify(format!("Marked {} lines as ordered; they are in your inventory", moved.len()));
    }

    /// The shortcut `key` maps to on this screen, if any: `Esc` closes a card, else drops the picked product, else the
    /// selection; `↑` / `↓` step through the parts; `Enter` takes the picked product's primary action.
    pub fn on_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, ctx: &Ctx) -> Option<Message> {
        use keyboard::key::Named;
        let keyboard::Key::Named(named) = key else { return None };
        if modifiers.command() || modifiers.alt() || modifiers.control() {
            return None;
        }
        match named {
            Named::Escape if self.modal.is_some() => Some(Message::CloseModal),
            Named::Escape if self.export_open => Some(Message::ExportMenu(false)),
            // Re-selecting the same part drops the picked product.
            Named::Escape if self.picked.is_some() => Some(Message::Select(self.selected(ctx))),
            Named::Escape if self.selected(ctx).is_some() => Some(Message::Select(None)),
            Named::ArrowUp | Named::ArrowDown => {
                let d = self.derived(ctx)?;
                let listed = tree::visible(&d, &self.open_bays);
                let at = self.selected(ctx).and_then(|p| listed.iter().position(|l| *l == p));
                let next = match (named, at) {
                    (Named::ArrowUp, Some(i)) => i.checked_sub(1)?,
                    (Named::ArrowDown, Some(i)) => (i + 1 < listed.len()).then_some(i + 1)?,
                    (_, None) => 0,
                    _ => return None,
                };
                listed.get(next).map(|p| Message::Select(Some(*p)))
            }
            Named::Enter => self.picked.clone().map(Message::Commit),
            _ => None,
        }
    }

    /// Whether the screen needs frame ticks: while the catalog loads or the parts server is asked (their spinners).
    pub fn animating(&self) -> bool {
        (self.started && self.loaded.is_none()) || self.updating
    }

    /// The screen.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        let Some(d) = self.derived(ctx) else {
            // The frame from the first frame: the side panels at their widths, the centre waiting for the catalog.
            let wait = row![spinner(14.0), text("Loading parts catalog\u{2026}").size(TEXT_BODY).style(theme::muted)].spacing(SPACE_2).align_y(iced::Center);
            let left = container(Space::new()).width(RAIL_W + BIN_W).height(Fill).style(theme::panel).boxed();
            let right = container(Space::new()).width(RIGHT_PANEL_W).height(Fill).style(theme::panel).boxed();
            return row![left, container(wait).center(Fill).style(theme::ground), right].height(Fill).boxed();
        };
        let left = container(tree::view(&d, self.hover_part, &self.open_bays)).width(RAIL_W + BIN_W).height(Fill).style(theme::panel).boxed();
        let right = container(order::view(self, ctx, &d)).width(RIGHT_PANEL_W).height(Fill).style(theme::panel).boxed();

        let mut centre: Vec<Element<'a, Message>> = vec![container(self.profile(ctx, &d)).width(Fill).height(LANES_H).style(theme::ground).boxed(), rule()];
        if let Some(detail) = &d.detail {
            centre.push(head::view(self, ctx, detail));
            centre.push(rule());
        }
        centre.push(container(list::pane(self, ctx, &d)).width(Fill).height(Fill).boxed());
        if let Some(bar) = list::actions(self, ctx, &d) {
            centre.push(bar);
        }
        let centre = column(centre).height(Fill).width(Fill).boxed();
        let screen: Element<'a, Message> = row![left, centre, right].height(Fill).boxed();
        let close = || el(push("Close", Weight::Secondary).on_press(Message::CloseModal));
        match &self.modal {
            Some(Modal::Violations(violations)) => {
                let body = settings::violations(violations);
                let buttons = row![Space::new().width(Fill).boxed(), close()].boxed();
                stack![screen, modal("The cutting service would object", body, buttons, 460.0, Message::Nothing, Message::CloseModal)].boxed()
            }
            Some(Modal::Stores) => {
                let body = settings::stores_modal(self, ctx);
                let buttons = row![Space::new().width(Fill).boxed(), close()].boxed();
                stack![screen, modal("Stores and catalog", body, buttons, 520.0, Message::Nothing, Message::CloseModal)].boxed()
            }
            None => screen,
        }
    }

    /// The profile: the previewed candidate over the design while a product is hovered or picked, else the design.
    fn profile<'a>(&'a self, ctx: &'a Ctx, d: &Derived) -> Element<'a, Message> {
        let design = ctx.doc.rocket();
        let shown = self.shown(ctx);
        let rocket = shown.map_or(design, |p| &p.rocket);
        profile::Profile {
            rocket,
            design: shown.map(|_| design),
            info: d.info.clone(),
            selected: self.selected(ctx),
            hover: self.hover_part,
            flash: ctx.flash_levels().map(|(id, level, _)| (id, level)),
            marks: match shown {
                Some(p) => p.numbers.map(|n| n.marks(rocket)),
                None => d.design.map(|n| n.marks(design)),
            },
            design_marks: d.design.map(|n| n.marks(design)),
            units: ctx.units,
        }
        .view()
    }
}

#[cfg(test)]
mod tests;
