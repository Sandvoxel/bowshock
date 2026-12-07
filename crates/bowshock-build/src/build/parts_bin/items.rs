//! What each parts-bin category offers, whether a row is available for the current selection, and where a click puts it.
//!
//! Everything here is a function of the rocket and the selection, so it is unit tested without a window.

use crate::build::BuildCtx;
use bowshock_model::{Bay, Face, InternalKind, Part, PartId, PartKind, RadialKind, Rocket, System};

use super::tiles::{self, Adds, Tile};
use super::Category;
use crate::drag;
use bowshock_app_core::{Ctx, Selection};

/// A row of the bin: its category and its position in that category's full (unfiltered) list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowId {
    /// The category the row belongs to (search shows rows of every category).
    pub category: Category,
    /// Index into [`items`] of that category.
    pub index: usize,
}

impl RowId {
    /// Row `index` of `category`.
    pub fn new(category: Category, index: usize) -> Self {
        RowId { category, index }
    }
}

/// Something a row can add.
#[derive(Debug, Clone)]
pub enum Item {
    /// A nose cone, tube or transition (an axial part).
    Axial(&'static str, PartKind),
    /// Fins, a lug or a rail button.
    Radial(&'static str, RadialKind),
    /// Something that lives inside an axial part.
    Internal(&'static str, InternalKind),
    /// A saved assembly, by index into the bin's preset list.
    Preset(usize),
}

/// The airframe parts offered, with their default sizes (metres), from `builder/items.toml`. The names are the bin's: the model
/// calls any contracting transition a boattail, but the bin offers a plain Transition that happens to contract too.
pub fn axial_catalogue() -> Vec<(&'static str, PartKind)> {
    tiles::bundled()
        .airframe
        .iter()
        .filter_map(|t| match &t.adds {
            Adds::Axial(kind) => Some((t.name.as_str(), kind.clone())),
            _ => None,
        })
        .collect()
}

/// A tile as a row of the bin.
fn row_of(tile: &'static Tile) -> Item {
    let name = tile.name.as_str();
    match &tile.adds {
        Adds::Axial(kind) => Item::Axial(name, kind.clone()),
        Adds::Radial(kind) => Item::Radial(name, kind.clone()),
        Adds::Internal(kind) => Item::Internal(name, kind.clone()),
    }
}

/// The airframe list in the bin's order: the axial parts, the tube coupler (an internal part) after the transition, and the
/// radial pod / strap-on last (it is a body, so it lives with the airframe; its body is sized for the rocket when it is carried,
/// see [`Rocket::default_pod`]).
pub fn airframe_items() -> Vec<Item> {
    tiles::bundled().airframe.iter().map(row_of).collect()
}

/// The pod row's name in the bin.
pub const POD_NAME: &str = "Pod / strap-on";

/// The radial parts offered ("Fins & guides"), with their default sizes (metres).
pub fn radial_catalogue() -> Vec<(&'static str, RadialKind)> {
    tiles::bundled()
        .fins
        .iter()
        .filter_map(|t| match &t.adds {
            Adds::Radial(kind) => Some((t.name.as_str(), kind.clone())),
            _ => None,
        })
        .collect()
}

/// The bin's name for the one disc tile: a bulkhead, which is a centering ring where a tube passes through it, and which steps at
/// the end of a coupler (see [`Bulkhead`]).
pub const BULKHEAD_NAME: &str = "Bulkhead / ring";

/// What else the tile named `name` is found by in the bin's search, lower case (the disc tile is also a centering ring and an e-bay
/// bulkhead).
pub fn aliases(name: &str) -> &'static [String] {
    tiles::bundled().every().find(|t| t.name == name).map_or(&[], |t| t.aliases.as_slice())
}

/// How far (metres) from an end of a coupler the middle of a carried bulkhead may be and still land flush inside that end.
const COUPLER_END_REACH: f64 = 0.02;

/// The airframe's couplers with the stations of their fore and aft ends.
fn couplers(rocket: &Rocket) -> impl Iterator<Item = (PartId, f64, f64)> + '_ {
    rocket
        .internals()
        .iter()
        .filter(|p| matches!(p.kind, InternalKind::Coupler { .. }) && rocket.index_of(p.parent).is_some())
        .filter_map(|p| rocket.part_span(p.id).map(|(fore, aft)| (p.id, fore, aft)))
}

/// The airframe part holding a bulkhead of `extent` whose fore face is at station `fore`, and the offset in it.
fn end_place(rocket: &Rocket, fore: f64, extent: f64) -> Option<(PartId, f64)> {
    let stations = rocket.stations();
    let mid = fore + extent / 2.0;
    let index = stations.get(..stations.len().checked_sub(1)?)?.iter().rposition(|&s| s <= mid).unwrap_or(0);
    let parent = rocket.parts().get(index)?.id;
    (!matches!(rocket.part(parent)?.kind, PartKind::NoseCone { .. })).then_some((parent, fore - stations[index]))
}

/// Where a carried bulkhead `kind` lands with the cursor at station `z` (its middle) when that is within [`COUPLER_END_REACH`] of
/// an end of a coupler: flush inside that end (the fore face on the coupler's fore end, or the aft face on its aft end), where it
/// steps against the coupler, as (airframe part, offset). `None` with no coupler end near, and for any other kind of part.
pub fn coupler_end_landing(rocket: &Rocket, kind: &InternalKind, z: f64) -> Option<(PartId, f64)> {
    if !matches!(kind, InternalKind::Bulkhead(_)) {
        return None;
    }
    let extent = kind.extent();
    // An end that is in a nose cone (it holds nothing) is no choice.
    let ends = couplers(rocket).flat_map(|(_, fore, aft)| [fore, aft - extent]).filter(|&f| end_place(rocket, f, extent).is_some());
    let fore = ends.map(|f| (f, (f + extent / 2.0 - z).abs())).filter(|e| e.1 <= COUPLER_END_REACH).min_by(|a, b| a.1.total_cmp(&b.1))?.0;
    end_place(rocket, fore, extent)
}

/// How far (metres) from the fore end of a motor mount the middle of a carried bulkhead may be, set on that end as a cup, and still land
/// capping it.
const MOUNT_END_REACH: f64 = 0.02;

/// Where a carried bulkhead `kind` lands with the cursor at station `z` (its middle) when that is within [`MOUNT_END_REACH`] of where
/// it caps a motor mount's fore end (its aft face on it; see [`Rocket::cup_place`]), where it is a cup, as (airframe part, offset).
/// `None` with no mount end near, and for any other kind of part.
pub fn mount_end_landing(rocket: &Rocket, kind: &InternalKind, z: f64) -> Option<(PartId, f64)> {
    let half = kind.extent() / 2.0;
    let places = rocket.internals().iter().filter_map(|m| rocket.cup_place(m.id, kind));
    let near = places.filter_map(|(parent, offset)| Some(((parent, offset), (rocket.part_station(parent)? + offset + half - z).abs())));
    near.filter(|c| c.1 <= MOUNT_END_REACH).min_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0)
}

/// Where a carried bulkhead `kind` lands with the cursor at station `z`: flush inside the coupler end near it
/// ([`coupler_end_landing`]), else on the motor mount end near it ([`mount_end_landing`]).
pub fn end_landing(rocket: &Rocket, kind: &InternalKind, z: f64) -> Option<(PartId, f64)> {
    coupler_end_landing(rocket, kind, z).or_else(|| mount_end_landing(rocket, kind, z))
}

/// Where a click puts a bulkhead when a motor mount is selected: capping its fore end as a cup, unless a bulkhead is there already.
/// `None` with no motor mount selected, or where it cannot cap it (see [`Rocket::cup_place`]).
fn mount_click(rocket: &Rocket, selection: Selection, kind: &InternalKind) -> Option<(PartId, f64)> {
    let (parent, offset) = rocket.cup_place(selection.part()?, kind)?;
    let station = rocket.part_station(parent)? + offset;
    let taken =
        rocket.internals().iter().any(|p| matches!(p.kind, InternalKind::Bulkhead(_)) && rocket.part_station(p.id).is_some_and(|s| (s - station).abs() < 1e-6));
    (!taken).then_some((parent, offset))
}

/// Where a click puts a bulkhead when a coupler is selected: at an end of it that has no bulkhead yet, the fore end first. `None`
/// with no coupler selected, or when both its ends have one already.
fn coupler_click(rocket: &Rocket, selection: Selection, extent: f64) -> Option<(PartId, f64)> {
    let selected = selection.part().filter(|id| rocket.internal(*id).is_some_and(|p| matches!(p.kind, InternalKind::Coupler { .. })))?;
    let free = |fore: f64| {
        !rocket.internals().iter().any(|p| matches!(p.kind, InternalKind::Bulkhead(_)) && rocket.part_station(p.id).is_some_and(|s| (s - fore).abs() < 1e-6))
    };
    let fore = couplers(rocket)
        .filter(|&(id, ..)| id == selected)
        .flat_map(|(_, fore, aft)| [fore, aft - extent])
        .filter(|&f| end_place(rocket, f, extent).is_some())
        .find(|&f| free(f))?;
    end_place(rocket, fore, extent)
}

/// The bin's name for the avionics bay: a switch band with one bay coupler through it, in one drop.
pub const BAY_NAME: &str = "Avionics bay";

/// Why an avionics bay cannot be placed in `rocket`, if it cannot.
pub const BAY_NEEDS_TUBE: &str = "Needs a body tube to size from";

/// Length of the switch band of an avionics bay, metres (one inch).
pub const BAY_BAND: f64 = 0.0254;

/// Whether `rocket` has a body tube to size an avionics bay from.
pub fn has_body_tube(rocket: &Rocket) -> bool {
    rocket.parts().iter().any(|p| matches!(p.kind, PartKind::BodyTube { .. }))
}

/// Makes the switch band `band` just placed (a body tube of [`BAY_BAND`] length, already matched to its neighbours) an avionics
/// bay: a coupler centred on it, as long as the band plus a body diameter each side and as wide as the band's bore, made a bay
/// with [`Bay::default_for`] (closures, hardware and rods are the bay's own, not parts). The coupler is named "Avionics bay"
/// (numbered when there is one already); it is the band's internal part, so it moves and goes with the band, and its settings stay
/// editable (no assembly locks it).
pub fn make_avionics_bay(rocket: &mut Rocket, band: PartId) {
    let Some((length, diameter)) = rocket.part(band).map(|p| (p.kind.length(), p.kind.fore_diameter())) else { return };
    let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: length + 2.0 * diameter, bay: None };
    let Ok(coupler) = rocket.attach_internal(band, 0.0, kind) else { return };
    // The coupler reaches one body diameter in front of the band (a new coupler starts straddling the band's nearer end).
    let _ = rocket.move_internal(coupler, band, -diameter);
    rocket.set_name(band, Some("Switch band".into()));
    rocket.set_name(coupler, Some(BAY_NAME.into()));
    drag::number_new(rocket, band);
    drag::number_new(rocket, coupler);
    make_bay(rocket, coupler, BayPreset::Both);
}

/// Makes coupler `id` a bay with `preset`'s ends, closed ends as [`Bay::default_for`] its bore makes them.
fn make_bay(rocket: &mut Rocket, id: PartId, preset: BayPreset) {
    let Some(size) = rocket.resolved(id) else { return };
    let bay = preset.apply(Bay::default_for(size.inner_diameter));
    rocket.set_bay(id, bay);
}

/// Which ends of an avionics bay are closed: the presets of the inspector and of the nose-joint landing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BayPreset {
    /// Both ends closed (what a new bay is).
    Both,
    /// Only the aft end closed: the fore end is open (the bay at a nose cone's joint).
    Aft,
    /// Only the fore end closed: the aft end is open.
    Fore,
}

impl BayPreset {
    /// Every preset, in the order the inspector offers them.
    pub const ALL: [BayPreset; 3] = [BayPreset::Both, BayPreset::Aft, BayPreset::Fore];

    /// What the inspector's switch calls it.
    pub fn label(self) -> &'static str {
        match self {
            BayPreset::Both => "Both",
            BayPreset::Aft => "Aft only",
            BayPreset::Fore => "Fore only",
        }
    }

    /// The preset `bay` is, or `None` when it is neither end closed.
    pub fn of(bay: &Bay) -> Option<BayPreset> {
        match (bay.fore.closed, bay.aft.closed) {
            (true, true) => Some(BayPreset::Both),
            (false, true) => Some(BayPreset::Aft),
            (true, false) => Some(BayPreset::Fore),
            (false, false) => None,
        }
    }

    /// `bay` with its ends as this preset has them: an end it closes keeps the settings of its disc (a new bay's, until they are
    /// changed), an end it opens keeps them too, for when it closes again.
    pub fn apply(self, mut bay: Bay) -> Bay {
        for (side, closed) in [(Face::Fore, self != BayPreset::Aft), (Face::Aft, self != BayPreset::Fore)] {
            bay.end_mut(side).closed = closed;
        }
        bay
    }
}

/// Puts an avionics bay in place of a switch band at node `index`, when that is the joint between a nose cone and the body tube
/// behind it: a bay coupler on the tube with only its aft end closed, named "Avionics bay". With no shoulder it is sized to the
/// joint like a plain coupler ([`fit_coupler_to_nose`]); with one, the shoulder is its housing and the coupler goes inside it
/// ([`fit_bay_to_shoulder`]). Returns whether it did; the rocket is left as it was otherwise.
pub fn make_nose_bay(rocket: &mut Rocket, index: usize) -> bool {
    let (Some(nose), Some(tube)) = (rocket.parts().first().cloned(), rocket.parts().get(1).cloned()) else { return false };
    if index != 1 || !matches!(nose.kind, PartKind::NoseCone { .. }) || !matches!(tube.kind, PartKind::BodyTube { .. }) {
        return false;
    }
    let backup = rocket.clone();
    let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: 0.1524, bay: None };
    let Ok(coupler) = rocket.attach_internal(tube.id, 0.0, kind) else { return false };
    rocket.set_name(coupler, Some(BAY_NAME.into()));
    drag::number_new(rocket, coupler);
    let fitted = if nose.shoulder_aft.length > 0.0 {
        fit_bay_to_shoulder(rocket, coupler, &nose, tube.id)
    } else if fit_coupler_to_nose(rocket, coupler) == NoseJoint::Fitted {
        make_bay(rocket, coupler, BayPreset::Aft);
        true
    } else {
        false
    };
    if !fitted {
        *rocket = backup;
    }
    fitted
}

/// The shortest reach into the nose cone that still straddles the joint, metres: a bay that does not cross the joint leaves the gas
/// of an ejection charge nothing to start behind (see [`Rocket::ejection_compartment`]).
const MIN_STRADDLE: f64 = 0.001;

/// Sizes new coupler `id` (a plain coupler on `tube`, behind `nose`) as a bay housed in the aft shoulder of `nose`, with its aft end
/// closed and its fore end open into the nose: as wide as the shoulder's bore, its aft closure (cap included) flush with the
/// shoulder's end, so the gas of a charge behind the joint starts at the shoulder's end and pushes the shoulder out of the tube,
/// with the bay in it. It reaches forward past the joint as deep into the nose as the nose's bore takes it, less
/// [`NOSE_CLEARANCE`]. Mounted on the tube like the bay of a shoulderless nose, so every bay rule at the joint (not coupled, the tube
/// is an avionics bay, the section's extent) is the same. Returns whether it fits: not with a solid shoulder, a shoulder no longer
/// than the aft closure, or a nose whose bore at its base is narrower than the shoulder's.
fn fit_bay_to_shoulder(rocket: &mut Rocket, id: PartId, nose: &Part, tube: PartId) -> bool {
    let Some(InternalKind::Coupler { thickness, .. }) = rocket.internal(id).map(|p| p.kind.clone()) else { return false };
    let shoulder = nose.shoulder_aft;
    let Some(outer) = rocket.shoulder_diameter(nose.id, true).map(|d| d - 2.0 * shoulder.thickness).filter(|&o| o > 2.0 * thickness) else { return false };
    let cap = BayPreset::Aft.apply(Bay::default_for(outer - 2.0 * thickness)).aft.cap();
    let into_tube = shoulder.length - cap;
    // Held by the tube, a coupler may hang out of it by 90 % of its own length.
    let into_nose = (nose_reach(nose, outer) - NOSE_CLEARANCE).clamp(0.0, 8.9 * into_tube);
    if into_tube <= 0.0 || into_nose < MIN_STRADDLE {
        return false;
    }
    rocket.set_internal_kind(id, InternalKind::Coupler { outer_diameter: Some(outer), thickness, length: into_tube + into_nose, bay: None });
    let _ = rocket.move_internal(id, tube, -into_nose);
    make_bay(rocket, id, BayPreset::Aft);
    true
}

/// How deep into `nose` from its base a coupler of outer diameter `outer` reaches: where the nose's bore, which widens toward its
/// base, is as wide as the coupler (0 when even the base's bore is narrower).
fn nose_reach(nose: &Part, outer: f64) -> f64 {
    let length = nose.kind.length();
    if nose.inner_diameter_at(length) < outer {
        return 0.0;
    }
    let (mut lo, mut hi) = (0.0, length);
    if nose.inner_diameter_at(0.0) >= outer {
        hi = 0.0;
    } else {
        for _ in 0..48 {
            let mid = (lo + hi) / 2.0;
            if nose.inner_diameter_at(mid) < outer {
                lo = mid;
            } else {
                hi = mid;
            }
        }
    }
    length - hi
}

/// The bin's name for the plain tube coupler.
pub const COUPLER_NAME: &str = "Tube coupler";

/// How far short of where a nose cone's bore narrows to a coupler's outer diameter a coupler at the nose joint stops, metres.
const NOSE_CLEARANCE: f64 = 0.002;

/// What [`fit_coupler_to_nose`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoseJoint {
    /// The coupler is not at the joint between a nose cone and the body tube behind it: left alone.
    Elsewhere,
    /// The coupler was sized to reach into the nose.
    Fitted,
    /// The nose cone has a shoulder, which already joins it to the tube: the coupler was left as it was.
    Shouldered,
}

/// Why a coupler at a shouldered nose cone's joint is not sized to the nose.
pub const NOSE_SHOULDERED: &str = "The nose cone's shoulder already joins it to the tube; coupler left at its set length";

/// A new coupler `id` that straddles the joint between the nose cone and the body tube behind it is sized for that joint: one body
/// diameter into the tube, and into the nose as deep as the nose's bore (the outer profile less its wall) still takes the coupler's
/// outer diameter, less [`NOSE_CLEARANCE`]. It is held by the tube. Couplers anywhere else, and a nose with a shoulder, are left alone.
pub fn fit_coupler_to_nose(rocket: &mut Rocket, id: PartId) -> NoseJoint {
    let Some(InternalKind::Coupler { outer_diameter, thickness, bay, .. }) = rocket.internal(id).map(|p| p.kind.clone()) else { return NoseJoint::Elsewhere };
    let parent = rocket.internal(id).map_or(id, |p| p.parent);
    let (Some(nose), Some(tube)) = (rocket.parts().first().cloned(), rocket.parts().get(1).cloned()) else { return NoseJoint::Elsewhere };
    if !matches!(nose.kind, PartKind::NoseCone { .. }) || !matches!(tube.kind, PartKind::BodyTube { .. }) || (parent != nose.id && parent != tube.id) {
        return NoseJoint::Elsewhere;
    }
    let (Some((fore, aft)), Some(&joint)) = (rocket.part_span(id), rocket.stations().get(1)) else { return NoseJoint::Elsewhere };
    if fore > joint - 1e-9 || aft < joint + 1e-9 || ((fore + aft) / 2.0 - joint).abs() > 1e-6 {
        return NoseJoint::Elsewhere;
    }
    if nose.shoulder_aft.length > 0.0 {
        return NoseJoint::Shouldered;
    }
    let outer = outer_diameter.unwrap_or_else(|| tube.inner_diameter_at(0.0));
    let reach = nose_reach(&nose, outer);
    let into_tube = tube.kind.fore_diameter();
    // Held by the tube, a coupler may hang out of it by 90 % of its own length.
    let into_nose = (reach - NOSE_CLEARANCE).clamp(0.0, 8.9 * into_tube);
    rocket.set_internal_kind(id, InternalKind::Coupler { outer_diameter, thickness, length: into_tube + into_nose, bay });
    let _ = rocket.move_internal(id, tube.id, -into_nose);
    NoseJoint::Fitted
}

/// The internal parts of one category, default sizes in metres and kilograms. Diameters that are `None` follow the part they go in.
fn internals(list: &'static [Tile]) -> Vec<(&'static str, InternalKind)> {
    list.iter()
        .filter_map(|t| match &t.adds {
            Adds::Internal(kind) => Some((t.name.as_str(), kind.clone())),
            _ => None,
        })
        .collect()
}

/// The structural internals ("Internal").
pub fn structure_catalogue() -> Vec<(&'static str, InternalKind)> {
    internals(&tiles::bundled().internal)
}

/// The recovery devices.
pub fn recovery_catalogue() -> Vec<(&'static str, InternalKind)> {
    internals(&tiles::bundled().recovery)
}

/// The mass components.
pub fn mass_catalogue() -> Vec<(&'static str, InternalKind)> {
    internals(&tiles::bundled().mass)
}

/// Every internal, recovery and mass part the bin offers, with default sizes (for menus that add a part elsewhere, such as
/// Station Lanes).
pub fn internal_catalogue() -> Vec<(&'static str, InternalKind)> {
    structure_catalogue().into_iter().chain(recovery_catalogue()).chain(mass_catalogue()).collect()
}

/// `kind` with its diameters scaled so the largest end is `diameter` (lengths and shape unchanged); `None` leaves it alone.
pub fn sized(kind: &PartKind, diameter: Option<f64>) -> PartKind {
    let Some(d) = diameter else {
        return kind.clone();
    };
    match *kind {
        // the tip sphere scales with the base (and is limited if the new base is too small for it)
        PartKind::NoseCone { diameter: old, tip_radius, .. } => kind.with_aft_diameter(d).with_tip_radius(if old > 0.0 { tip_radius * d / old } else { 0.0 }),
        PartKind::BodyTube { length, .. } => PartKind::BodyTube { length, diameter: d },
        PartKind::Transition { length, fore_diameter, aft_diameter } => {
            let k = d / fore_diameter.max(aft_diameter);
            PartKind::Transition { length, fore_diameter: fore_diameter * k, aft_diameter: aft_diameter * k }
        }
    }
}

/// A motor mount or inner tube too wide for `host_inner` is narrowed to 80 % of it (keeping its wall); other kinds are unchanged.
pub fn fitted(kind: &InternalKind, host_inner: f64) -> InternalKind {
    match *kind {
        InternalKind::InnerTube { outer_diameter, thickness, length, motor_mount, overhang } if outer_diameter > host_inner * 0.95 && host_inner > 0.0 => {
            InternalKind::InnerTube { outer_diameter: host_inner * 0.8, thickness, length, motor_mount, overhang }
        }
        _ => kind.clone(),
    }
}

/// Where a part of this kind goes when it is not placed by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// The aft-most tube (motor mount, rings, bulkheads).
    Aft,
    /// The forward-most tube (recovery gear and avionics).
    Forward,
}

/// The zone an internal part of this kind goes in.
pub fn zone_of(kind: &InternalKind) -> Zone {
    match kind.system() {
        System::Recovery | System::Avionics => Zone::Forward,
        _ => Zone::Aft,
    }
}

fn holds_internals(part: &Part) -> bool {
    !matches!(part.kind, PartKind::NoseCone { .. })
}

/// The axial part a new internal or radial part goes into: the selected part (or the part a selected radial or internal part
/// sits on), else the forward-most or aft-most body tube (any non-nose part if there is no tube). Never a nose cone.
pub fn host_for(rocket: &Rocket, selection: Selection, zone: Zone) -> Option<PartId> {
    let chosen = selection
        .part()
        .and_then(|id| if rocket.part(id).is_some() { Some(id) } else { rocket.parent_of(id) })
        .filter(|id| rocket.part(*id).is_some_and(holds_internals));
    chosen.or_else(|| {
        let tubes: Vec<&Part> = rocket.parts().iter().filter(|p| matches!(p.kind, PartKind::BodyTube { .. })).collect();
        let pool: Vec<&Part> = if tubes.is_empty() { rocket.parts().iter().filter(|p| holds_internals(p)).collect() } else { tubes };
        match zone {
            Zone::Aft => pool.last(),
            Zone::Forward => pool.first(),
        }
        .map(|p| p.id)
    })
}

/// The bore of axial part `host` at its middle, metres.
pub fn host_inner(rocket: &Rocket, host: PartId) -> Option<f64> {
    let part = rocket.part(host)?;
    Some(part.inner_diameter_at(part.kind.length() / 2.0))
}

/// Where a click puts an internal part of `kind` in `host`: aft flush for tubes and rings (rings stack fore of each
/// other, around a motor mount if there is one), the fore end for bulkheads, couplers and ejection charges (a second charge goes
/// aft), and recovery gear and avionics stacked aft of whatever recovery gear and avionics are already in the tube.
pub fn default_offset(rocket: &Rocket, host: PartId, kind: &InternalKind) -> f64 {
    let Some(part) = rocket.part(host) else {
        return 0.0;
    };
    let (len, ext) = (part.kind.length(), kind.extent());
    let aft = (len - ext).max(0.0);
    let mount = rocket.internals_of(host).filter(|p| p.kind.is_motor_mount()).max_by(|a, b| a.offset.total_cmp(&b.offset));
    let taken = |at: f64| {
        rocket
            .internals_of(host)
            .any(|p| std::mem::discriminant(&p.kind) == std::mem::discriminant(kind) && p.offset < at + ext - 1e-6 && at < p.offset + p.kind.extent() - 1e-6)
    };
    let first_free = |candidates: &[f64]| candidates.iter().copied().find(|&c| !taken(c));
    match kind {
        InternalKind::InnerTube { .. } => aft,
        // Around the motor mount if there is one (a ring), stacking fore of the fore-most; else at a joint like a charge.
        InternalKind::Bulkhead(_) if mount.is_some() => {
            let around = mount.map(|m| vec![m.offset + m.kind.extent() - ext, m.offset]).unwrap_or_else(|| vec![aft]);
            first_free(&around).unwrap_or_else(|| {
                let fore = rocket.internals_of(host).filter(|p| matches!(p.kind, InternalKind::Bulkhead(_))).map(|p| p.offset).fold(aft, f64::min);
                (fore - ext).max(0.0)
            })
        }
        // A charge goes at a joint: the fore end, then the aft.
        InternalKind::Bulkhead(_) | InternalKind::Coupler { .. } | InternalKind::EjectionCharge { .. } => first_free(&[0.0, aft]).unwrap_or(0.0),
        _ => rocket.internals_of(host).filter(|p| matches!(zone_of(&p.kind), Zone::Forward)).map(|p| p.offset + p.kind.extent()).fold(0.0, f64::max),
    }
}

/// The airframe row named `name` (for tests that press a row by what it is, not by its place in the list).
#[cfg(any(test, feature = "test-support"))]
pub fn airframe_row(name: &str) -> usize {
    airframe_items().iter().position(|i| matches!(i, Item::Radial(n, _) | Item::Axial(n, _) | Item::Internal(n, _) if *n == name)).expect("a row of that name")
}

/// Adds internal part `kind` by a click: into the host for its zone, at its default offset, then selects it. Returns its id.
pub fn attach_internal(ctx: &mut Ctx, name: &str, kind: InternalKind) -> Option<PartId> {
    let rocket = ctx.doc.rocket();
    // A bulkhead clicked with a coupler selected goes flush inside its end, where it steps; with a motor mount selected it caps its
    // fore end, where it is a cup.
    let placed = coupler_click(rocket, ctx.selection, kind.extent()).or_else(|| mount_click(rocket, ctx.selection, &kind));
    if let Some((host, offset)) = placed.filter(|_| matches!(kind, InternalKind::Bulkhead(_))) {
        let id =
            ctx.doc.edit(&format!("Add {}", name.to_lowercase()), |r| r.attach_internal(host, offset, kind).ok().inspect(|&id| drag::number_new(r, id)))?;
        ctx.select_one(Some(id));
        return Some(id);
    }
    let host = host_for(rocket, ctx.selection, zone_of(&kind))?;
    let kind = fitted(&kind, host_inner(rocket, host)?);
    let offset = default_offset(rocket, host, &kind);
    let mut joint = NoseJoint::Elsewhere;
    let id = ctx.doc.edit(&format!("Add {}", name.to_lowercase()), |r| {
        r.attach_internal(host, offset, kind).ok().inspect(|&id| {
            drag::number_new(r, id);
            if name == COUPLER_NAME {
                joint = fit_coupler_to_nose(r, id);
            }
        })
    })?;
    if joint == NoseJoint::Shouldered {
        ctx.notify(NOSE_SHOULDERED);
    }
    ctx.selection = Selection::Part(id);
    Some(id)
}

/// Adds radial part `kind` by a click, with the bin's symmetry count: onto the selected part (or the aft-most body tube), fins
/// flush with its aft end and lugs and buttons at its middle, then selects it. Returns its id.
pub fn attach_radial(ctx: &mut BuildCtx<'_>, name: &str, kind: RadialKind) -> Option<PartId> {
    let rocket = ctx.doc.rocket();
    let host = host_for(rocket, ctx.selection, Zone::Aft).or_else(|| rocket.parts().last().map(|p| p.id))?;
    // A pod is only ever placed on the core (not on the pod part that is selected); everything else goes on the selected part,
    // a pod's tube included.
    let host = if kind.is_pod() && rocket.index_of(host).is_none() { rocket.parts().last()?.id } else { host };
    let kind = if kind.is_pod() { rocket.default_pod() } else { kind };
    let len = rocket.part(host)?.kind.length();
    let offset = if kind.is_fin() || kind.is_pod() { (len - kind.extent()).max(0.0) } else { (len - kind.extent()) / 2.0 };
    let count = ctx.drag.symmetry;
    let id = ctx
        .doc
        .edit(&format!("Add {}", name.to_lowercase()), |r| r.attach_radial(host, offset, 0.0, count, kind).ok().inspect(|&id| drag::number_new(r, id)))?;
    ctx.selection = Selection::Part(id);
    Some(id)
}

/// The attach node a click on an axial row uses: right after the selected part when it is valid, else the last valid node.
pub fn click_node(rocket: &Rocket, selection: Selection, kind: &PartKind) -> Option<usize> {
    let nodes = rocket.nodes_for(kind);
    let after = selection.part().and_then(|id| rocket.index_of(id).or_else(|| rocket.parent_of(id).and_then(|p| rocket.index_of(p)))).map(|i| i + 1);
    after.filter(|n| nodes.iter().any(|(i, _)| i == n)).or_else(|| nodes.last().map(|(i, _)| *i))
}

/// Where a click on an axial row puts a part: a node of the core's stack or of a pod's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickTarget {
    /// Attach node of the core.
    Core(usize),
    /// Attach node of the stack of pod `.0`.
    Pod(PartId, usize),
}

/// The pod the selection is in or is: a selected pod part (or its fins or internals) or a selected pod set.
fn selected_pod(rocket: &Rocket, selection: Selection) -> Option<PartId> {
    let id = selection.part()?;
    rocket.pod_of(id).map(|p| p.id).or_else(|| rocket.is_pod(id).then_some(id))
}

/// The target of a click on an axial row. With a part of a pod selected it is that pod (right behind the selected part when
/// valid, else the pod's last valid node); otherwise it is the core ([`click_node`]); when the core cannot take the part (a
/// second nose cone) the first pod that can.
pub fn click_target(rocket: &Rocket, selection: Selection, kind: &PartKind) -> Option<ClickTarget> {
    if let Some(pod) = selected_pod(rocket, selection) {
        let nodes = rocket.nodes_for_pod(pod, kind);
        let after = selection.part().and_then(|id| rocket.pod_part_index(id)).map(|(_, i)| i + 1);
        let node = after.filter(|n| nodes.iter().any(|(i, _)| i == n)).or_else(|| nodes.last().map(|(i, _)| *i));
        if let Some(node) = node {
            return Some(ClickTarget::Pod(pod, node));
        }
    }
    click_node(rocket, selection, kind).map(ClickTarget::Core).or_else(|| {
        let (pod, nodes) = rocket.pod_targets(kind).into_iter().next()?;
        Some(ClickTarget::Pod(pod, nodes.last()?.0))
    })
}

/// Adds axial part `name` of `kind` by a click and selects it. Returns its id. The avionics bay ([`BAY_NAME`]) goes in the core
/// stack only, as its whole self (see [`make_avionics_bay`]).
pub fn attach_axial(ctx: &mut BuildCtx<'_>, name: &str, kind: PartKind) -> Option<PartId> {
    let bay = name == BAY_NAME;
    let target =
        if bay { click_node(ctx.doc.rocket(), ctx.selection, &kind).map(ClickTarget::Core) } else { click_target(ctx.doc.rocket(), ctx.selection, &kind) }?;
    let before = ctx.doc.rocket().ids();
    let placed = match target {
        ClickTarget::Core(node) if bay => drag::place_bay(ctx, node, kind),
        ClickTarget::Core(node) => drag::place(ctx, node, kind),
        ClickTarget::Pod(pod, node) => drag::place_in_pod(ctx, pod, node, kind),
    };
    if !placed {
        return None;
    }
    let id = ctx.doc.rocket().ids().into_iter().find(|id| !before.contains(id))?;
    // A part of an assembly (the bay's band) selects the whole of it.
    ctx.select_one(Some(id));
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{Bulkhead, DEFAULT_THICKNESS};

    fn rocket() -> (Rocket, PartId, PartId) {
        let mut r = Rocket::default();
        let nose = r.insert(0, sized(&axial_catalogue()[0].1, None)).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
        let _ = nose;
        (r, tube, tube)
    }

    #[test]
    fn internals_go_in_the_aft_tube_recovery_forward_and_never_in_a_nose() {
        let (mut r, tube, _) = rocket();
        let aft = r.insert(2, PartKind::BodyTube { length: 0.4, diameter: 0.0762 }).unwrap();
        let mount = &structure_catalogue()[0].1;
        let chute = &recovery_catalogue()[0].1;
        assert_eq!(host_for(&r, Selection::None, zone_of(mount)), Some(aft));
        assert_eq!(host_for(&r, Selection::None, zone_of(chute)), Some(tube));
        assert_eq!(host_for(&r, Selection::Part(tube), zone_of(mount)), Some(tube));
        // A nose cone is never the host: the fallback is used.
        let nose = r.parts()[0].id;
        assert_eq!(host_for(&r, Selection::Part(nose), zone_of(mount)), Some(aft));
        // Only a nose cone: nowhere to go.
        let mut only = Rocket::default();
        only.insert(0, axial_catalogue()[0].1.clone()).unwrap();
        assert_eq!(host_for(&only, Selection::None, Zone::Aft), None);
    }

    #[test]
    fn default_offsets_are_aft_flush_stacked_rings_and_forward_stacked_recovery() {
        let (mut r, tube, _) = rocket();
        let mount = structure_catalogue()[0].1.clone();
        let ring = structure_catalogue()[1].1.clone();
        assert!((default_offset(&r, tube, &mount) - 0.4).abs() < 1e-9);
        r.attach_internal(tube, 0.4, mount).unwrap();
        // Rings sit at the mount's aft end, then its fore end, then stack fore of that.
        let aft_ring = default_offset(&r, tube, &ring);
        assert!((aft_ring - (0.6 - 0.00635)).abs() < 1e-9);
        r.attach_internal(tube, aft_ring, ring.clone()).unwrap();
        assert!((default_offset(&r, tube, &ring) - 0.4).abs() < 1e-9);
        // Recovery gear stacks from the fore end.
        let chute = recovery_catalogue()[0].1.clone();
        let cord = recovery_catalogue()[3].1.clone();
        assert_eq!(default_offset(&r, tube, &chute), 0.0);
        r.attach_internal(tube, 0.0, chute).unwrap();
        assert!((default_offset(&r, tube, &cord) - 0.12).abs() < 1e-9);
    }

    #[test]
    fn click_node_follows_the_selection() {
        let (r, tube, _) = rocket();
        let kind = PartKind::BodyTube { length: 0.3, diameter: 0.0762 };
        // Nothing selected: the last valid node; the nose selected: right behind it.
        assert_eq!(click_node(&r, Selection::None, &kind), Some(2));
        assert_eq!(click_node(&r, Selection::Part(r.parts()[0].id), &kind), Some(1));
        assert_eq!(click_node(&r, Selection::Part(tube), &kind), Some(2));
    }

    #[test]
    fn a_mount_too_wide_for_its_tube_is_narrowed() {
        let mount = structure_catalogue()[0].1.clone();
        let InternalKind::InnerTube { outer_diameter, .. } = fitted(&mount, 0.03) else { panic!("an inner tube") };
        assert!((outer_diameter - 0.024).abs() < 1e-9);
        assert_eq!(fitted(&mount, 0.0762), mount);
    }

    #[test]
    fn the_airframe_list_has_the_coupler_before_the_boattail() {
        let items = airframe_items();
        let names: Vec<&str> = items
            .iter()
            .map(|i| match i {
                Item::Axial(n, _) | Item::Internal(n, _) | Item::Radial(n, _) => *n,
                _ => "",
            })
            .collect();
        let coupler = names.iter().position(|n| *n == "Tube coupler").unwrap();
        assert_eq!(names[coupler + 1], "Boattail");
        assert_eq!(names[names.len() - 3], "Payload bay");
        assert_eq!(names[names.len() - 2], BAY_NAME);
        assert_eq!(names.last(), Some(&POD_NAME));
    }

    #[test]
    fn one_tile_is_the_bulkhead_and_the_ring_and_the_e_bay_bulkhead() {
        let catalogue = structure_catalogue();
        let names: Vec<&str> = catalogue.iter().map(|c| c.0).collect();
        assert_eq!(names, ["Motor mount", BULKHEAD_NAME, "Coupler"], "no separate ring, bulkhead or e-bay tile");
        assert!(matches!(&catalogue[1].1, InternalKind::Bulkhead(b) if *b == Bulkhead::new(DEFAULT_THICKNESS)), "everything automatic");
        assert!(["centering ring", "bulkhead", "e-bay"]
            .iter()
            .all(|a| aliases(BULKHEAD_NAME).iter().any(|x| x == a) || BULKHEAD_NAME.to_lowercase().contains(a)));
    }

    #[test]
    fn a_bulkhead_near_a_coupler_end_lands_flush_inside_it_and_elsewhere_lands_where_it_is() {
        let (mut r, tube, _) = rocket();
        let c = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        r.move_internal(c, tube, 0.2).unwrap();
        let (c_fore, c_aft) = r.part_span(c).unwrap();
        let bulkhead = &structure_catalogue()[1].1;
        let t = bulkhead.extent();
        let station = r.part_station(tube).unwrap();
        // Near the fore end, then the aft end: flush inside, in the tube.
        let (parent, offset) = coupler_end_landing(&r, bulkhead, c_fore + 0.01).unwrap();
        assert_eq!(parent, tube);
        assert!((station + offset - c_fore).abs() < 1e-9);
        let (_, offset) = coupler_end_landing(&r, bulkhead, c_aft - 0.012).unwrap();
        assert!((station + offset + t - c_aft).abs() < 1e-9);
        // Mid-coupler and well past an end are not near one; nor is any other kind of part.
        assert!(coupler_end_landing(&r, bulkhead, (c_fore + c_aft) / 2.0).is_none());
        assert!(coupler_end_landing(&r, bulkhead, c_aft + 0.1).is_none());
        assert!(coupler_end_landing(&r, &structure_catalogue()[2].1, c_fore + 0.01).is_none());
        // A part placed there steps against the coupler by itself.
        let id = r.attach_internal(tube, offset, bulkhead.clone()).unwrap();
        assert!(r.bulkhead_step(id).is_some_and(|s| s.outward == bowshock_model::Face::Aft));
    }
}
