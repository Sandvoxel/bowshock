//! What the screen shows, worked out from the document, the catalog, the inventory and the settings: the parts with their
//! status, the candidates of the selected part as table rows, the order, and the numbers of the design. Pure of UI; the screen
//! caches the result per document revision.

use std::collections::{BTreeMap, BTreeSet};

use bowshock_app_core::Ctx;
use bowshock_model::{bay_fitting_of, bay_group_id, bay_owner_of, Hardware, InternalKind, MaterialId, PartId, PrintOptions, Rocket, System};
use bowshock_parts::apply::apply;
use bowshock_parts::fit::{self, Candidate, Context, Filter};
use bowshock_parts::inventory::{owned_id, parse_owned_id, Inventory};
use bowshock_parts::plan::{self, FlatGroup, Order, Settings, Sources};
use bowshock_parts::require::{self, Group, Need, NeedKind};
use bowshock_parts::search;
use bowshock_parts::sheet;
use bowshock_parts::{carried_product, descent, vendor_name, Catalog, CatalogPart, Choice, Choices, Method};
use bowshock_sim::from_model::Level as HealthLevel;
use bowshock_ui::units::{self, Quantity, UnitSystem};

use super::flat;
use super::profile::{Dot, Level, Marks, PartInfo};

/// How many candidates are shown at most.
pub const MAX_ROWS: usize = 150;
/// How many of the best candidates get a balance computed (mass and margin change, new warnings).
const BALANCED_ROWS: usize = 12;

/// Width of a number column, px.
const NUM_W: f32 = 64.0;
/// Width of a phrase column (cut plan, material), px.
const WIDE_W: f32 = 96.0;

/// Everything [`derive`] reads.
pub struct Inputs<'a> {
    pub ctx: &'a Ctx,
    pub catalog: &'a Catalog,
    pub inventory: &'a Inventory,
    pub settings: &'a Settings,
    pub filter: &'a Filter,
    /// The target descent bands the user edited, by chute.
    pub targets: &'a BTreeMap<PartId, (f64, f64)>,
    /// The selected part (the app's selection); shown only when it is a part the screen can source.
    pub selected: Option<PartId>,
    /// Only products whose title contains this (any case).
    pub search: &'a str,
    /// The materials picked to filter by; none: every material.
    pub materials: &'a BTreeSet<String>,
}

/// The balance numbers of a rocket.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Numbers {
    /// kg.
    pub mass: f64,
    /// Calibers.
    pub margin: f64,
    /// m from the nose tip.
    pub cg: f64,
    /// m from the nose tip.
    pub cp: f64,
}

impl Numbers {
    /// The profile's marks: the margin read against the rocket's stability bands.
    pub fn marks(&self, rocket: &Rocket) -> Marks {
        let bands = rocket.stability_bands();
        let level = if self.margin >= bands.stable {
            Level::Ok
        } else if self.margin >= bands.marginal {
            Level::Warn
        } else {
            Level::Err
        };
        Marks { cg: self.cg, cp: self.cp, margin: self.margin, level }
    }
}

/// Whether a recovery device packs in its tube (see the inspector's packing check).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Packing {
    /// How much wider than the bore it is, m (positive: too wide).
    pub wide: f64,
    /// How far past the end of its tube it reaches, m (positive: past).
    pub past_end: f64,
}

/// The packing of recovery device `id` in `rocket`; `None` for any other part.
pub fn packing(rocket: &Rocket, id: PartId) -> Option<Packing> {
    let part =
        rocket.internal(id).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. } | InternalKind::ShockCord { .. }))?;
    let parent = rocket.part(part.parent)?;
    let resolved = rocket.resolved(id)?;
    let bore = rocket.inner_diameter_at(part.parent, part.offset + part.kind.extent() / 2.0)?;
    Some(Packing { wide: resolved.outer_diameter - bore, past_end: part.offset + part.kind.extent() - parent.kind.length() })
}

/// The balance of `rocket` as the screen reads it.
pub fn numbers_of(ctx: &Ctx, rocket: &Rocket) -> Option<Numbers> {
    ctx.physics.balance_of(rocket).map(|b| Numbers { mass: b.mass, margin: b.margin_cal, cg: b.cg, cp: b.cp })
}

/// Where a part comes from, as its tree row reads.
#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    /// A catalog product is chosen: its vendor key.
    Vendor(String),
    /// An owned item is chosen.
    Owned,
    /// Bought at a hardware store or taken from the user's own stock: nothing in the catalog is for it (a bay's rods and bolts).
    Local,
    /// Manufactured, cut from sheet stock.
    Sheet,
    /// Manufactured, 3D printed.
    Printed,
    /// Nothing chosen; this many products fit.
    Fit(usize),
    /// Nothing fits exactly; this many are close.
    Near(usize),
    /// Nothing fits (or, cut, no stock of the right thickness).
    None,
    /// The chosen product or owned item is no longer there.
    Gone,
}

impl Status {
    /// The status square.
    pub fn dot(&self) -> Dot {
        match self {
            Status::Vendor(_) | Status::Owned | Status::Local | Status::Sheet | Status::Printed => Dot::Chosen,
            Status::Fit(_) => Dot::Open,
            Status::Near(_) | Status::None | Status::Gone => Dot::Problem,
        }
    }
}

/// How the right-hand words of a row are toned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ink,
    Muted,
    Warn,
}

/// One part in the tree.
#[derive(Clone, Debug)]
pub struct TreeRow {
    pub part: PartId,
    pub label: String,
    pub group: Group,
    /// The avionics bay coupler it is a component of (see [`Need::bay`]).
    pub bay: Option<PartId>,
    pub system: System,
    /// The one-line requirement.
    pub requirement: String,
    pub status: Status,
    /// The top right: the price, `owned`, `quote`, `547 fit`, `no match`.
    pub right: String,
    pub tone: Tone,
    /// The bottom right: the store, `sheet`, `DXF`.
    pub sub: String,
}

/// An avionics bay as the list shows it: one item with its components under it. A bay is one part of the design, but not one thing
/// to buy: it is the sum of its components, each of which has its own source.
#[derive(Clone, Debug)]
pub struct BayRow {
    /// What selects the bay as a whole ([`bay_group_id`] of its coupler).
    pub id: PartId,
    /// The bay's coupler.
    pub coupler: PartId,
    /// The bay's name (`Avionics bay`).
    pub label: String,
    pub system: System,
    /// Its components, in the order the list shows them.
    pub parts: Vec<PartId>,
    /// How many of them have a source.
    pub sourced: usize,
    /// Chosen when every component is, a problem when one is, else open.
    pub dot: Dot,
}

impl BayRow {
    /// A component's name under the bay: its label without the bay's name (`Fore plug`).
    pub fn short<'l>(&self, label: &'l str) -> &'l str {
        label.strip_prefix(self.label.as_str()).and_then(|rest| rest.strip_prefix(" \u{b7} ")).unwrap_or(label)
    }
}

/// What the pane under the part head lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListMode {
    /// Products that fit the part.
    Products,
    /// Composite plate (G10, carbon) the flat part can be cut from: priced stock to buy.
    Sheets,
    /// Cut from the user's own wood stock: nothing to list or price.
    OwnStock,
    /// Nothing: the part is 3D printed.
    Print,
    /// Nothing to list: the part is hardware (a bay's rod or bolt), bought at a hardware store.
    Local,
    /// An avionics bay as a whole: its components, each with its source and a way in to choose it.
    Bay,
}

/// A column of the candidate table between the product and the price.
#[derive(Clone, Debug, PartialEq)]
pub struct Column {
    /// `Rate m/s`: the unit is in the title, never in a cell.
    pub title: String,
    pub width: f32,
    /// A number: mono, right-aligned.
    pub num: bool,
}

/// One cell of the candidate table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cell {
    pub text: String,
    /// The signed difference from the design, after the value in faint ink.
    pub note: Option<String>,
    pub warn: bool,
}

impl Cell {
    fn plain(text: impl Into<String>) -> Cell {
        Cell { text: text.into(), ..Cell::default() }
    }
}

/// One row of the candidate table.
#[derive(Clone, Debug, Default)]
pub struct CandRow {
    /// The catalog id (an owned item's `owned:<n>`).
    pub id: String,
    pub title: String,
    /// The product option, shown faint after the title.
    pub variant: Option<String>,
    /// The store's display name.
    pub store: String,
    pub url: String,
    /// US dollars; `None` for an owned item.
    pub price: Option<f64>,
    pub cells: Vec<Cell>,
    /// The descent rate under this canopy, m/s, and whether its Cd is estimated.
    pub rate: Option<(f64, bool)>,
    /// The cut plan of a tube, in words.
    pub cut: Option<String>,
    /// Mass and margin change of the design with this product applied (the best rows only).
    pub dmass: Option<f64>,
    pub dmargin: Option<f64>,
    pub warnings: Vec<String>,
    /// Close but outside the fit rule (the design must move to it).
    pub near: bool,
    /// The product matches the design's numbers: using it as drawn and updating the design are the same.
    pub exact: bool,
}

/// The target descent band of a chute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    /// m/s.
    pub band: (f64, f64),
    /// The user edited it.
    pub custom: bool,
}

/// How the list says a part is cut from sheet: the Manufacture source and its method.
pub const MANUFACTURE_CUT: &str = "Manufacture \u{b7} Cut";
/// How the list says a part is 3D printed.
pub const MANUFACTURE_PRINT: &str = "Manufacture \u{b7} 3D print";

/// What a printed nose cone or transition has to be told about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyInfo {
    /// A nose cone (its tip can be open) rather than a transition.
    pub nose: bool,
    /// It has a shoulder to join or print apart.
    pub shoulders: bool,
    /// The part's own wall, m: what the printed wall and the ring are unless set.
    pub wall: f64,
}

/// What is shown for the selected part.
#[derive(Clone, Debug)]
pub struct Detail {
    pub part: PartId,
    pub label: String,
    pub requirement: String,
    pub system: System,
    pub mode: ListMode,
    /// How a part that can be manufactured or sent out (see [`plan::method_for`]) is obtained; `None` for any other part.
    pub method: Option<Method>,
    /// The ways the part can be manufactured ([`plan::manufacture_methods`]) and the one chosen when the user picks Manufacture.
    pub manufacture: (&'static [Method], Option<Method>),
    /// The print options of the part's choice, and what a nose cone or transition offers of them.
    pub print: PrintOptions,
    pub body: Option<BodyInfo>,
    pub columns: Vec<Column>,
    pub rows: Vec<CandRow>,
    /// How many candidates there are before the list was cut to [`MAX_ROWS`].
    pub total: usize,
    /// How many of them are near misses.
    pub near: usize,
    pub target: Option<Target>,
    /// The material of a flat part's stock, as a name (`Birch plywood`).
    pub material: String,
    /// How many pieces the part is cut as (a fin set: one per fin).
    pub pieces: usize,
    /// The other parts cut from the same stock, with their piece counts.
    pub shares: Vec<(PartId, String, usize)>,
    /// The product (or owned item) now chosen for the part.
    pub chosen: Option<String>,
    /// The descent rate of the design's own device in the flight, m/s.
    pub design_rate: Option<f64>,
    /// The packing of the design's recovery device, when it does not pack.
    pub packing: Option<Packing>,
    /// Sheet stock of the part's thickness exists, but filters or sizes rule all of it out; or none at all.
    pub any_sheet: bool,
    /// Premade products exist for this flat part.
    pub premade: usize,
    /// A flat part's thickness with its unit (`6.0 mm`), for the sheet messages.
    pub thickness: String,
    /// What to ask for at the hardware store (`2 × 1/4-20 all-thread, 216.6 mm + 4 nuts`) for a local part.
    pub ask: String,
    /// The components of a bay, in order, for the bay as a whole.
    pub components: Vec<TreeRow>,
    /// The materials of the products the search leaves (before the material filter), by name, for the filter's chips.
    pub materials: Vec<MaterialOption>,
    /// How many of those have no material listed and so are hidden by the material filter (0 when it is off).
    pub unlisted: usize,
}

/// One material the candidate list offers to filter by.
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialOption {
    /// The `MaterialId` key.
    pub key: String,
    /// Its display name.
    pub name: String,
    /// How many candidates are of it.
    pub count: usize,
    /// It is picked (and so filtering).
    pub on: bool,
}

/// The whole derived screen.
#[derive(Debug)]
pub struct Derived {
    pub needs: Vec<Need>,
    pub rows: Vec<TreeRow>,
    /// The avionics bays, in the order of their first component.
    pub bays: Vec<BayRow>,
    pub order: Order,
    pub design: Option<Numbers>,
    pub selected: Option<PartId>,
    pub detail: Option<Detail>,
    /// The descended mass and target band of every chute (what ranking and suggesting read).
    pub fctx: Context,
    /// The flat boxes of rings, bulkheads and fins.
    pub flats: plan::Flats,
    /// The profile's tip and status of every part.
    pub info: BTreeMap<PartId, PartInfo>,
}

impl Derived {
    /// How many parts have a source.
    pub fn sourced(&self) -> usize {
        self.rows.iter().filter(|r| r.status.dot() == Dot::Chosen).count()
    }

    /// The name of part `id`.
    pub fn label(&self, id: PartId) -> Option<&str> {
        self.needs.iter().find(|n| n.part == id).map(|n| n.label.as_str())
    }

    /// The bay that `id` selects as a whole, or that part `id` is a component of.
    pub fn bay_of(&self, id: PartId) -> Option<&BayRow> {
        self.bays.iter().find(|b| b.id == id || b.parts.contains(&id))
    }
}

/// The choices the order is made from: the document's, and for flat parts with none their default method.
pub fn effective_choices(rocket: &Rocket, needs: &[Need]) -> Choices {
    let mut out = rocket.sourcing().clone();
    for need in needs.iter().filter(|n| plan::is_flat(&n.kind)) {
        out.entry(need.part).or_insert_with(|| Choice { method: plan::default_method(&need.kind), ..Choice::default() });
    }
    out
}

/// The choice that takes `part` (a catalog product, or an inventory item) as it is.
pub fn choice_for(part: &CatalogPart, method: Method, lock_vendor: Option<String>) -> Choice {
    match parse_owned_id(&part.id) {
        Some(n) => Choice { method, inventory: Some(n), lock_vendor, ..Choice::default() },
        None => Choice { method, product: Some(part.id.clone()), lock_vendor, ..Choice::default() },
    }
}

/// The id of the product or owned item a choice names.
fn chosen_id(choice: &Choice) -> Option<String> {
    choice.product.clone().or(choice.inventory.map(owned_id))
}

/// A length in the display unit, without the unit.
fn len(m: f64, u: UnitSystem) -> String {
    units::len(m, u)
}

/// The display name of a material key.
fn material_name(key: &str) -> String {
    MaterialId::from_key(key).map_or_else(|| key.replace('_', " "), |m| m.name().to_string())
}

/// The one-line requirement of a part: `Ø76.2 × 457.2 mm · Kraft phenolic`.
pub fn requirement(kind: &NeedKind, u: UnitSystem) -> String {
    let unit = units::len_unit(u);
    match kind {
        NeedKind::Tube { od, length, material, .. } => format!("\u{d8}{} \u{d7} {} {unit} \u{b7} {}", len(*od, u), len(*length, u), material_name(material)),
        NeedKind::Nose { od, length, shape } => format!("\u{d8}{} \u{d7} {} {unit} \u{b7} {}", len(*od, u), len(*length, u), shape.name().to_lowercase()),
        NeedKind::Transition { fore, aft, length } => format!("\u{d8}{} \u{2192} \u{d8}{} \u{d7} {} {unit}", len(*fore, u), len(*aft, u), len(*length, u)),
        NeedKind::InnerTube { od, length, motor_mm, count, .. } => {
            let motor = motor_mm.map_or_else(String::new, |mm| format!(" \u{b7} {mm} mm motor"));
            let each = if *count > 1 { format!("{count} \u{d7} ") } else { String::new() };
            format!("{each}\u{d8}{} \u{d7} {} {unit}{motor}", len(*od, u), len(*length, u))
        }
        NeedKind::Coupler { od, length, .. } => format!("\u{d8}{} \u{d7} {} {unit}", len(*od, u), len(*length, u)),
        NeedKind::Ring { od, id, holes, thickness, material } => {
            let drilled = if *holes > 1 { format!("{holes} \u{d7} \u{d8}") } else { "\u{d8}".to_string() };
            format!("\u{d8}{} / {drilled}{} \u{d7} {} {unit} \u{b7} {}", len(*od, u), len(*id, u), len(*thickness, u), material_name(material).to_lowercase())
        }
        NeedKind::Bulkhead { od, thickness, material } => {
            format!("\u{d8}{} \u{d7} {} {unit} \u{b7} {}", len(*od, u), len(*thickness, u), material_name(material).to_lowercase())
        }
        NeedKind::Cup { od, id, thickness, depth, material } => format!(
            "\u{d8}{} / \u{d8}{} \u{d7} {} {unit} \u{b7} {} top \u{b7} {}",
            len(*od, u),
            len(*id, u),
            len(*thickness + *depth, u),
            len(*thickness, u),
            material_name(material).to_lowercase()
        ),
        NeedKind::Fins { count, thickness, material } => {
            format!("{count} fins \u{b7} {} {unit} {}", len(*thickness, u), material_name(material).to_lowercase())
        }
        NeedKind::Chute { diameter, cd, .. } => format!("\u{d8}{} {unit} \u{b7} Cd {cd:.2}", len(*diameter, u)),
        NeedKind::Streamer { length, width } => format!("{} \u{d7} {} {unit}", len(*length, u), len(*width, u)),
        NeedKind::ShockCord { length } => format!("{} {unit} long", len(*length, u)),
        NeedKind::Rod { diameter, length, count, nuts } => {
            let nuts = match nuts {
                0 => String::new(),
                n => format!(" \u{b7} {n} nut{}", if *n == 1 { "" } else { "s" }),
            };
            format!("{count} \u{d7} \u{d8}{} \u{d7} {} {unit}{nuts}", len(*diameter, u), len(*length, u))
        }
        NeedKind::Hardware { kind, wire, width } => {
            let name = if *kind == Hardware::Eyebolt { "eyebolt" } else { "U-bolt" };
            format!("{name} \u{b7} \u{d8}{} wire \u{d7} {} {unit} wide", len(*wire, u), len(*width, u))
        }
    }
}

/// `Recovery · parachute`: the lane and the kind, as Station Lanes words them.
fn kind_line(need: &Need, rocket: &Rocket) -> String {
    let group = system_of(rocket, need.part).name();
    let kind = if rocket.internal(need.part).is_some() {
        rocket.internal_kind_label(need.part).unwrap_or_default()
    } else if let Some(r) = rocket.radials().iter().find(|r| r.id == need.part) {
        r.kind.name()
    } else if let Some(p) = rocket.part(need.part) {
        p.kind.name()
    } else if bowshock_model::bay_closure_of(need.part).is_some() {
        if matches!(need.kind, NeedKind::Ring { .. }) {
            "centering ring"
        } else {
            "bulkhead"
        }
    } else if let Some((_, fitting)) = bay_fitting_of(need.part) {
        match (fitting, &need.kind) {
            (_, NeedKind::Hardware { kind: Hardware::Eyebolt, .. }) => "eyebolt",
            (bowshock_model::BayFitting::Rods, _) => "threaded rod",
            _ => "U-bolt",
        }
    } else {
        ""
    };
    format!("{group} \u{b7} {}", kind.to_lowercase())
}

/// The lane of part `id`.
fn system_of(rocket: &Rocket, id: PartId) -> System {
    if let Some(coupler) = bay_owner_of(id) {
        system_of(rocket, coupler)
    } else if let Some(p) = rocket.internal(id) {
        p.kind.system()
    } else if let Some(r) = rocket.radials().iter().find(|r| r.id == id) {
        r.kind.system()
    } else {
        System::Structure
    }
}

fn money(v: f64) -> String {
    format!("${v:.2}")
}

/// `2 × 914.4` for a cut plan.
fn cut_words(plan: &bowshock_parts::cutting::CutPlan, u: UnitSystem) -> String {
    let mut counts: Vec<(f64, usize)> = Vec::new();
    for (length, _, _) in &plan.bought {
        match counts.iter_mut().find(|c| (c.0 - length).abs() < 1e-6) {
            Some(c) => c.1 += 1,
            None => counts.push((*length, 1)),
        }
    }
    let parts: Vec<String> = counts.iter().map(|(l, n)| format!("{n} \u{d7} {}", len(*l, u))).collect();
    format!("{}{}", parts.join(", "), if plan.approximate { " ~" } else { "" })
}

/// A signed difference in the display length unit: `+2.5`, empty when the same.
fn signed_len(diff: f64, u: UnitSystem) -> Option<String> {
    let unit = Quantity::Length.unit_for(u);
    let v = unit.from_si(diff);
    (v.abs() >= 0.5 * 10f64.powi(-(unit.decimals.min(1) as i32)))
        .then(|| format!("{}{:.*}", if v > 0.0 { "+" } else { "\u{2212}" }, unit.decimals.min(1), v.abs()))
}

/// A signed mass in the display unit, without the unit: `+12`, `−13.4`.
pub fn signed_mass(kg: f64, u: UnitSystem) -> String {
    let unit = Quantity::Mass.unit_for(u);
    let sign = if kg.abs() < 1e-9 {
        ""
    } else if kg > 0.0 {
        "+"
    } else {
        "\u{2212}"
    };
    format!("{sign}{}", units::format_in(kg.abs(), unit))
}

/// A signed mass with its unit: `+12 g`.
pub fn mass_delta(kg: f64, u: UnitSystem) -> String {
    format!("{} {}", signed_mass(kg, u), Quantity::Mass.unit_for(u).symbol)
}

/// The title of a delta dimension as a column head.
fn delta_title(what: &str) -> &'static str {
    match what {
        "od" => "OD",
        "id" => "ID",
        "wall" => "Wall",
        "length" => "Length",
        "thickness" => "Thick.",
        "diameter" => "Size",
        "packed" => "Packed",
        "width" => "Width",
        "fins" => "Fins",
        _ => "Size",
    }
}

/// The value of dimension `what` of a product.
fn dim_of(p: &CatalogPart, what: &str) -> Option<f64> {
    let d = &p.dims;
    match what {
        "od" => d.od_m,
        "id" => d.id_m,
        "wall" => d.wall_m.or_else(|| Some((d.od_m? - d.id_m?) / 2.0)),
        "length" => d.length_m,
        "thickness" => d.thickness_m,
        "diameter" => d.chute_diameter_m,
        "packed" => d.packed_diameter_m,
        "width" => d.width_m,
        "fins" => d.fin_count.map(f64::from),
        _ => None,
    }
}

/// The descent context of every chute: the descended mass and the target band.
fn descent_context(inputs: &Inputs, needs: &[Need]) -> (Context, BTreeMap<PartId, Target>) {
    let ctx = inputs.ctx;
    let flight = ctx.physics.flight();
    let fallback = ctx.physics.balance().map(|b| b.mass - b.motor_mass);
    let mut out = Context::default();
    let mut targets = BTreeMap::new();
    for need in needs {
        let NeedKind::Chute { diameter, cd, drogue, .. } = need.kind else { continue };
        let band = inputs.targets.get(&need.part).copied();
        let default = descent::default_target(drogue, ctx.effective_checks().landing_speed());
        targets.insert(need.part, Target { band: band.unwrap_or(default), custom: band.is_some() });
        let rate = flight.as_ref().and_then(|f| f.descent_rates.iter().find(|(name, _)| *name == need.label).map(|r| r.1));
        if rate.is_none() && fallback.is_none() {
            continue;
        }
        let (mass, mass_estimated) = descent::descended_mass(rate, diameter, cd, fallback.unwrap_or(0.0));
        if mass > 0.0 {
            out.descent.insert(need.part, descent::Descent { mass, mass_estimated, target: band.unwrap_or(default) });
        }
    }
    (out, targets)
}

/// The other parts of a flat group than `part`, with their piece counts, in the group's order.
fn shares_of(group: &FlatGroup, part: PartId, label_of: &dyn Fn(PartId) -> String) -> Vec<(PartId, String, usize)> {
    let mut out: Vec<(PartId, String, usize)> = Vec::new();
    for owner in group.owners.iter().filter(|o| **o != part) {
        match out.iter_mut().find(|s| s.0 == *owner) {
            Some(s) => s.2 += 1,
            None => out.push((*owner, label_of(*owner), 1)),
        }
    }
    out
}

/// Worked out per document revision (and per change of the inputs).
pub fn derive(inputs: &Inputs) -> Derived {
    let ctx = inputs.ctx;
    let u = ctx.units;
    let rocket = ctx.doc.rocket();
    let needs = require::needs(rocket);
    let choices = effective_choices(rocket, &needs);
    let flats = flat::flats(rocket);
    let owned = inputs.inventory.to_parts();
    let src = Sources { catalog: inputs.catalog, inventory: inputs.inventory, settings: inputs.settings, flats: &flats };
    let order = plan::order(&needs, &choices, &src);
    let (fctx, targets) = descent_context(inputs, &needs);

    let mut rows = Vec::with_capacity(needs.len());
    let mut info = BTreeMap::new();
    for need in &needs {
        let choice = choices.get(&need.part);
        let flat_method = plan::method_for(&need.kind, choice);
        let missing = order.missing.contains(&need.part);
        let count = || {
            let cands = fit::candidates(need, inputs.catalog, &owned, inputs.filter, &choices, &fctx);
            let near = cands.iter().filter(|c| c.near).count();
            (cands.len() - near, near)
        };
        let status = if plan::is_local(&need.kind) {
            Status::Local
        } else {
            match flat_method {
                Some(Method::Print) => Status::Printed,
                Some(Method::Cut) if missing => Status::None,
                Some(Method::Cut) => Status::Sheet,
                _ => match choice {
                    Some(c) if missing && (c.product.is_some() || c.inventory.is_some()) => Status::Gone,
                    Some(c) if c.inventory.is_some() || c.product.as_deref().and_then(parse_owned_id).is_some() => Status::Owned,
                    Some(Choice { product: Some(id), .. }) => {
                        Status::Vendor(inputs.catalog.get(id).cloned().or_else(|| carried_product(rocket, id)).map_or_else(|| "?".to_string(), |p| p.vendor))
                    }
                    _ => match count() {
                        (0, 0) => Status::None,
                        (0, near) => Status::Near(near),
                        (n, _) => Status::Fit(n),
                    },
                },
            }
        };
        let price = order
            .lines
            .iter()
            .filter(|l| l.for_parts.contains(&need.part) && l.product.is_some())
            .map(|l| l.unit_price.unwrap_or(0.0) * f64::from(l.qty))
            .sum::<f64>();
        let (right, tone, sub) = match &status {
            Status::Vendor(v) => (money(price), Tone::Ink, vendor_name(v).to_string()),
            Status::Owned => ("owned".to_string(), Tone::Ink, "inventory".to_string()),
            Status::Local if matches!(need.kind, NeedKind::Cup { .. }) => ("made".to_string(), Tone::Muted, "turned or printed".to_string()),
            Status::Local => ("local".to_string(), Tone::Muted, "hardware store".to_string()),
            Status::Sheet if order.own_stock.iter().any(|g| g.owners.contains(&need.part)) => {
                ("own stock".to_string(), Tone::Muted, MANUFACTURE_CUT.to_string())
            }
            Status::Sheet => (money(price), Tone::Ink, MANUFACTURE_CUT.to_string()),
            Status::Printed => ("made".to_string(), Tone::Muted, MANUFACTURE_PRINT.to_string()),
            Status::Fit(n) => (format!("{n} fit"), Tone::Muted, String::new()),
            Status::Near(n) => ("no match".to_string(), Tone::Warn, format!("{n} close")),
            Status::None if flat_method == Some(Method::Cut) => ("no sheet".to_string(), Tone::Warn, String::new()),
            Status::None => ("no match".to_string(), Tone::Warn, String::new()),
            Status::Gone => ("gone".to_string(), Tone::Warn, "choose again".to_string()),
        };
        let requirement = requirement(&need.kind, u);
        let status_row = match &status {
            Status::Vendor(_) => {
                let title = choice
                    .and_then(|c| c.product.as_deref())
                    .and_then(|id| inputs.catalog.get(id).cloned().or_else(|| carried_product(rocket, id)))
                    .map_or_else(String::new, |p| p.title);
                ("Chosen".to_string(), format!("{} \u{b7} {}", short(&title, 28), right))
            }
            Status::Owned => (String::new(), "From your inventory".to_string()),
            Status::Local if matches!(need.kind, NeedKind::Cup { .. }) => (String::new(), "Turn it or print it, or use your own stock".to_string()),
            Status::Local => (String::new(), "Buy at a hardware store, or use your own stock".to_string()),
            Status::Sheet if order.own_stock.iter().any(|g| g.owners.contains(&need.part)) => {
                (String::new(), format!("{MANUFACTURE_CUT}, from your own stock"))
            }
            Status::Sheet => (String::new(), format!("{MANUFACTURE_CUT}, from bought sheet")),
            Status::Printed => (String::new(), MANUFACTURE_PRINT.to_string()),
            Status::Fit(n) => ("Fits".to_string(), format!("{n} products")),
            Status::Near(n) => (String::new(), format!("Nothing fits exactly; {n} close")),
            Status::None => (String::new(), "Nothing in the catalog fits".to_string()),
            Status::Gone => (String::new(), "The chosen product is gone".to_string()),
        };
        info.insert(
            need.part,
            PartInfo { name: need.label.clone(), kind: kind_line(need, rocket), needs: requirement.clone(), status: status_row, dot: status.dot() },
        );
        rows.push(TreeRow {
            part: need.part,
            label: need.label.clone(),
            group: need.group,
            bay: need.bay,
            system: system_of(rocket, need.part),
            requirement,
            status,
            right,
            tone,
            sub,
        });
    }

    let bays = bays(rocket, &rows);
    for bay in &bays {
        let n = bay.parts.len();
        info.insert(
            bay.id,
            PartInfo {
                name: bay.label.clone(),
                kind: format!("{} \u{b7} bay", bay.system.name()),
                needs: format!("{n} component{}", if n == 1 { "" } else { "s" }),
                status: ("Sourced".to_string(), format!("{}/{n}", bay.sourced)),
                dot: bay.dot,
            },
        );
    }
    let selected = inputs.selected.filter(|p| needs.iter().any(|n| n.part == *p) || bays.iter().any(|b| b.id == *p));

    let design = numbers_of(ctx, rocket);
    let detail = selected.and_then(|p| match bays.iter().find(|b| b.id == p) {
        Some(bay) => Some(bay_detail(bay, &rows)),
        None => needs
            .iter()
            .find(|n| n.part == p)
            .map(|need| detail(inputs, need, &choices, &owned, &order, &flats, &fctx, targets.get(&need.part).copied(), design.as_ref())),
    });
    Derived { needs, rows, bays, order, design, selected, detail, fctx, flats, info }
}

/// The avionics bays among `rows`, each with its components in the order of `rows`.
fn bays(rocket: &Rocket, rows: &[TreeRow]) -> Vec<BayRow> {
    let mut out: Vec<BayRow> = Vec::new();
    for coupler in rows.iter().filter_map(|r| r.bay) {
        if out.iter().any(|b| b.coupler == coupler) {
            continue;
        }
        let parts: Vec<&TreeRow> = rows.iter().filter(|r| r.bay == Some(coupler)).collect();
        let sourced = parts.iter().filter(|r| r.status.dot() == Dot::Chosen).count();
        let dot = if sourced == parts.len() {
            Dot::Chosen
        } else if parts.iter().any(|r| r.status.dot() == Dot::Problem) {
            Dot::Problem
        } else {
            Dot::Open
        };
        out.push(BayRow {
            id: bay_group_id(coupler),
            coupler,
            label: name_of(rocket, coupler),
            system: system_of(rocket, coupler),
            parts: parts.iter().map(|r| r.part).collect(),
            sourced,
            dot,
        });
    }
    out
}

/// What is shown for a bay selected as a whole: no candidates, its components.
fn bay_detail(bay: &BayRow, rows: &[TreeRow]) -> Detail {
    let n = bay.parts.len();
    Detail {
        part: bay.id,
        label: bay.label.clone(),
        requirement: format!("{n} component{} \u{b7} {}/{n} sourced", if n == 1 { "" } else { "s" }, bay.sourced),
        system: bay.system,
        mode: ListMode::Bay,
        method: None,
        manufacture: (&[], None),
        print: PrintOptions::default(),
        body: None,
        columns: Vec::new(),
        rows: Vec::new(),
        total: 0,
        near: 0,
        target: None,
        material: String::new(),
        pieces: 0,
        shares: Vec::new(),
        chosen: None,
        design_rate: None,
        packing: None,
        any_sheet: false,
        premade: 0,
        thickness: String::new(),
        ask: String::new(),
        components: rows.iter().filter(|r| r.bay == Some(bay.coupler)).cloned().collect(),
        materials: Vec::new(),
        unlisted: 0,
    }
}

/// `s` cut to `n` characters with an ellipsis.
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}\u{2026}", s.chars().take(n - 1).collect::<String>())
    }
}

/// The title and the variant worth showing (not the store's `Default Title`).
fn title_of(p: &CatalogPart) -> (String, Option<String>) {
    let variant = p.variant.as_deref().map(str::trim).filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("default title")).map(str::to_string);
    (p.title.trim().to_string(), variant)
}

fn matches_search(p: &CatalogPart, search: &str) -> bool {
    let s = search.trim().to_lowercase();
    s.is_empty() || p.title.to_lowercase().contains(&s) || p.variant.as_deref().is_some_and(|v| v.to_lowercase().contains(&s))
}

#[allow(clippy::too_many_arguments)]
fn detail(
    inputs: &Inputs,
    need: &Need,
    choices: &Choices,
    owned: &[CatalogPart],
    order: &Order,
    flats: &plan::Flats,
    fctx: &Context,
    target: Option<Target>,
    design: Option<&Numbers>,
) -> Detail {
    let ctx = inputs.ctx;
    let u = ctx.units;
    let rocket = ctx.doc.rocket();
    let choice = choices.get(&need.part);
    let method = plan::method_for(&need.kind, choice);
    let own = order.own_stock.iter().find(|g| g.owners.contains(&need.part));
    let mode = match method {
        _ if plan::is_local(&need.kind) => ListMode::Local,
        Some(Method::Cut) if own.is_some() => ListMode::OwnStock,
        Some(Method::Cut) => ListMode::Sheets,
        Some(Method::Print) => ListMode::Print,
        _ => ListMode::Products,
    };
    let label_of = |part: PartId| name_of(rocket, part);
    let design_rate = ctx.physics.flight().and_then(|f| f.descent_rates.iter().find(|(name, _)| *name == need.label).map(|r| r.1));
    let mut detail = Detail {
        part: need.part,
        label: need.label.clone(),
        requirement: requirement(&need.kind, u),
        system: system_of(rocket, need.part),
        mode,
        method,
        manufacture: (plan::manufacture_methods(&need.kind), plan::manufacture_default(&need.kind)),
        print: choice.map_or_else(PrintOptions::default, |c| c.print),
        body: match need.kind {
            NeedKind::Nose { .. } | NeedKind::Transition { .. } => rocket.part(need.part).map(|p| BodyInfo {
                nose: matches!(need.kind, NeedKind::Nose { .. }),
                shoulders: [true, false].into_iter().any(|aft| rocket.shoulder(need.part, aft).is_some_and(|s| s.is_some())),
                wall: p.thickness,
            }),
            _ => None,
        },
        columns: Vec::new(),
        rows: Vec::new(),
        total: 0,
        near: 0,
        target,
        material: plan::flat_material(&need.kind).map_or_else(String::new, material_name),
        pieces: flats.get(&need.part).map_or(0, Vec::len),
        shares: Vec::new(),
        chosen: choice.and_then(chosen_id),
        design_rate,
        packing: packing(rocket, need.part).filter(|p| p.wide > 1e-6 || p.past_end > 1e-6),
        any_sheet: false,
        premade: 0,
        thickness: String::new(),
        ask: plan::shopping(&need.kind).map_or_else(String::new, |(title, qty)| format!("{qty} \u{d7} {title}")),
        components: Vec::new(),
        materials: Vec::new(),
        unlisted: 0,
    };
    let len_unit = units::len_unit(u);

    match mode {
        ListMode::Products => {
            let found: Vec<Candidate> = fit::candidates(need, inputs.catalog, owned, inputs.filter, choices, fctx)
                .into_iter()
                .filter(|c| matches_search(c.part, inputs.search))
                .collect();
            // The materials on offer are those of what the search leaves; the ones picked that this list lacks are not applied.
            let counts = search::material_counts(found.iter().map(|c| c.part));
            let active = search::active_materials(inputs.materials, &counts);
            detail.materials =
                counts.into_iter().map(|(key, count)| MaterialOption { name: material_name(&key), on: active.contains(&key), key, count }).collect();
            detail.materials.sort_by(|a, b| a.name.cmp(&b.name));
            detail.unlisted = if active.is_empty() { 0 } else { found.iter().filter(|c| search::material_of(c.part).is_none()).count() };
            let cands: Vec<Candidate> = found.into_iter().filter(|c| search::matches_materials(c.part, &active)).collect();
            detail.total = cands.len();
            detail.near = cands.iter().filter(|c| c.near).count();
            let shown = &cands[..cands.len().min(MAX_ROWS)];
            detail.columns = columns(need, shown, u);
            let design_warnings: Vec<String> =
                ctx.physics.warnings_for(rocket, ctx.physics.balance()).into_iter().filter(|w| w.level != HealthLevel::Ok).map(|w| w.message).collect();
            for (i, c) in shown.iter().enumerate() {
                let (title, variant) = title_of(c.part);
                let mut row = CandRow {
                    id: c.part.id.clone(),
                    title,
                    variant,
                    store: vendor_name(&c.part.vendor).to_string(),
                    url: c.part.url.clone(),
                    price: (c.part.vendor != "owned").then_some(c.cost.total),
                    rate: c.rate,
                    cut: c.cost.cut.as_ref().map(|p| cut_words(p, u)),
                    warnings: c.warnings.clone(),
                    near: c.near,
                    exact: c.deltas.is_empty(),
                    ..CandRow::default()
                };
                if i < BALANCED_ROWS {
                    let applied = apply(rocket, need.part, c.part);
                    if let (Some(now), Some(b)) = (design, ctx.physics.balance_of(&applied)) {
                        row.dmass = Some(b.mass - now.mass);
                        row.dmargin = Some(b.margin_cal - now.margin);
                        for w in ctx.physics.warnings_for(&applied, Some(&b)) {
                            if w.level != HealthLevel::Ok && !design_warnings.contains(&w.message) {
                                row.warnings.push(w.message);
                            }
                        }
                    }
                }
                row.cells = cells(need, c, &row, &detail.columns, target, u);
                detail.rows.push(row);
            }
        }
        ListMode::Sheets => {
            detail.columns = vec![
                Column { title: format!("Sheet {len_unit}"), width: 112.0, num: true },
                Column { title: "Sheets".to_string(), width: 52.0, num: true },
                Column { title: "Material".to_string(), width: 112.0, num: false },
            ];
            let thickness = match &need.kind {
                NeedKind::Fins { thickness, .. } | NeedKind::Ring { thickness, .. } | NeedKind::Bulkhead { thickness, .. } => *thickness,
                _ => 0.0,
            };
            let material = plan::flat_material(&need.kind);
            let boxes = flats.get(&need.part).cloned().unwrap_or_default();
            let options = sheet::options(material, thickness, inputs.catalog, owned);
            detail.any_sheet = !options.is_empty();
            detail.thickness = format!("{} {len_unit}", len(thickness, u));
            let mut rows: Vec<(f64, CandRow)> = Vec::new();
            for row in options {
                let is_owned = row.vendor == "owned";
                let allowed = is_owned
                    || (inputs.filter.vendors.as_ref().is_none_or(|v| v.contains(&row.vendor))
                        && !(inputs.filter.in_stock_only && row.available == Some(false)));
                if !allowed || boxes.is_empty() || !matches_search(row, inputs.search) {
                    continue;
                }
                let Some((option, sheets, cost)) = sheet::best_of(&[row], &boxes) else { continue };
                let (w, h) = option.size;
                let (title, variant) = title_of(row);
                rows.push((
                    cost,
                    CandRow {
                        id: row.id.clone(),
                        title,
                        variant,
                        store: vendor_name(&row.vendor).to_string(),
                        url: row.url.clone(),
                        price: (!is_owned).then_some(cost),
                        cells: vec![
                            Cell::plain(format!("{} \u{d7} {}", len(w, u), len(h, u))),
                            Cell::plain(sheets.len().to_string()),
                            Cell::plain(row.material.as_deref().map_or_else(|| "sheet".to_string(), material_name)),
                        ],
                        exact: true,
                        ..CandRow::default()
                    },
                ));
            }
            rows.sort_by(|a, b| a.0.total_cmp(&b.0));
            detail.total = rows.len();
            detail.rows = rows.into_iter().take(MAX_ROWS).map(|r| r.1).collect();
            if let Some(l) = order.sheet_layouts.iter().find(|l| l.group.owners.contains(&need.part)) {
                detail.shares = shares_of(&l.group, need.part, &label_of);
            }
        }
        ListMode::OwnStock => {
            if let Some(g) = own {
                detail.thickness = format!("{} {len_unit}", len(g.thickness, u));
                detail.shares = shares_of(g, need.part, &label_of);
            }
        }
        ListMode::Local | ListMode::Bay | ListMode::Print => {}
    }
    detail.premade = fit::candidates(need, inputs.catalog, owned, inputs.filter, choices, fctx).iter().filter(|c| !c.near).count();
    detail
}

/// The display name of part `id`.
pub(super) fn name_of(rocket: &Rocket, id: PartId) -> String {
    if bowshock_model::bay_closure_of(id).is_some() {
        require::closure_label(rocket, id)
    } else if bay_fitting_of(id).is_some() {
        require::fitting_label(rocket, id)
    } else if let Some(label) = rocket.internal_label(id) {
        label
    } else if let Some(r) = rocket.radials().iter().find(|r| r.id == id) {
        r.display_name()
    } else {
        rocket.part(id).map_or_else(String::new, |p| p.display_name())
    }
}

/// The columns between the product and the price, for the candidates `shown` of `need`.
fn columns(need: &Need, shown: &[Candidate], u: UnitSystem) -> Vec<Column> {
    let len_unit = units::len_unit(u);
    let num = |title: String, width: f32| Column { title, width, num: true };
    match need.kind {
        NeedKind::Chute { .. } => {
            let mut cols = vec![num(format!("Size {len_unit}"), NUM_W), num(format!("Rate {}", Quantity::Velocity.unit_for(u).symbol), NUM_W)];
            if shown.iter().any(|c| c.part.dims.packed_diameter_m.is_some()) {
                cols.push(num(format!("Packed {len_unit}"), NUM_W));
            }
            cols.push(num(format!("\u{394} mass {}", Quantity::Mass.unit_for(u).symbol), NUM_W + 8.0));
            cols
        }
        NeedKind::Tube { .. } | NeedKind::InnerTube { .. } => vec![
            num(format!("OD {len_unit}"), NUM_W + 16.0),
            num(format!("Wall {len_unit}"), NUM_W + 8.0),
            num(format!("Buy {len_unit}"), WIDE_W),
            Column { title: "Material".to_string(), width: WIDE_W, num: false },
        ],
        _ => {
            let mut whats: Vec<&'static str> = Vec::new();
            for c in shown {
                for d in &c.deltas {
                    if !whats.contains(&d.what) {
                        whats.push(d.what);
                    }
                }
            }
            whats
                .into_iter()
                .map(|w| if w == "fins" { num("Fins".to_string(), 48.0) } else { num(format!("{} {len_unit}", delta_title(w)), NUM_W + 16.0) })
                .collect()
        }
    }
}

/// The cells of one candidate, in the order of `columns`.
fn cells(need: &Need, c: &Candidate, row: &CandRow, columns: &[Column], target: Option<Target>, u: UnitSystem) -> Vec<Cell> {
    let lenc = |v: Option<f64>| Cell::plain(v.map_or_else(|| "\u{2014}".to_string(), |v| len(v, u)));
    match &need.kind {
        NeedKind::Chute { diameter, .. } => {
            let mut out = vec![{
                let mut cell = lenc(c.part.dims.chute_diameter_m);
                cell.note = c.part.dims.chute_diameter_m.and_then(|d| signed_len(d - diameter, u));
                cell
            }];
            let speed = Quantity::Velocity.unit_for(u);
            out.push(match c.rate {
                Some((r, estimated)) => Cell {
                    text: format!("{}{:.*}", if estimated { "~" } else { "" }, speed.decimals.min(1), speed.from_si(r)),
                    note: None,
                    warn: target.is_some_and(|t| r < t.band.0 - 1e-9 || r > t.band.1 + 1e-9),
                },
                None => Cell::plain("\u{2014}"),
            });
            if columns.len() == 4 {
                out.push(lenc(c.part.dims.packed_diameter_m));
            }
            out.push(Cell::plain(row.dmass.map_or_else(|| "\u{2014}".to_string(), |d| signed_mass(d, u))));
            out
        }
        NeedKind::Tube { od, wall, .. } | NeedKind::InnerTube { od, wall, .. } => {
            let p = c.part;
            let mut odc = lenc(p.dims.od_m);
            odc.note = p.dims.od_m.and_then(|o| signed_len(o - od, u));
            odc.warn = c.near;
            let w = dim_of(p, "wall");
            let mut wc = lenc(w);
            wc.note = w.and_then(|w| signed_len(w - wall, u));
            vec![
                odc,
                wc,
                Cell::plain(row.cut.clone().unwrap_or_else(|| "\u{2014}".to_string())),
                Cell::plain(p.material.as_deref().map_or_else(|| "\u{2014}".to_string(), material_name)),
            ]
        }
        _ => columns
            .iter()
            .map(|col| {
                let what = ["od", "id", "wall", "length", "thickness", "diameter", "packed", "width", "fins"]
                    .into_iter()
                    .find(|w| col.title == "Fins" && *w == "fins" || col.title.starts_with(&format!("{} ", delta_title(w))))
                    .unwrap_or("length");
                let value = dim_of(c.part, what);
                let delta = c.deltas.iter().find(|d| d.what == what);
                if what == "fins" {
                    return Cell::plain(value.map_or_else(|| "\u{2014}".to_string(), |v| format!("{v:.0}")));
                }
                let mut cell = lenc(value);
                cell.note = delta.and_then(|d| signed_len(d.product - d.design, u));
                cell.warn = c.near && matches!(what, "od" | "id");
                cell
            })
            .collect(),
    }
}
