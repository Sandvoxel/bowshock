//! What each parts-bin category offers, whether a row is available for the current selection, and where a click puts it.
//!
//! Everything here is a function of the rocket and the selection, so it is unit tested without a window.

use bowshock_model::{DeployEvent, Deployment, InternalKind, MassRole, MaterialId, NoseShape, Part, PartId, PartKind, PodBody, RadialKind, Rocket, System};

use super::Category;
use crate::app::{drag, Ctx, Selection};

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

/// The airframe parts offered, with their default sizes (metres). The names are the bin's: the model calls any contracting
/// transition a boattail, but the bin offers a plain Transition that happens to contract too.
pub fn axial_catalogue() -> Vec<(&'static str, PartKind)> {
    let nose = |shape| PartKind::NoseCone { shape, length: 0.2286, diameter: 0.0762, tip_radius: 0.0 };
    vec![
        ("Nose cone", nose(NoseShape::TangentOgive)),
        ("Conical nose", nose(NoseShape::Conical)),
        ("Elliptical nose", nose(NoseShape::Elliptical)),
        ("Von Kármán nose", nose(NoseShape::VonKarman)),
        ("Parabolic nose", nose(NoseShape::Parabolic)),
        ("Body tube", PartKind::BodyTube { length: 0.600, diameter: 0.0762 }),
        ("Transition", PartKind::Transition { length: 0.0762, fore_diameter: 0.0762, aft_diameter: 0.054 }),
        ("Boattail", PartKind::Transition { length: 0.050, fore_diameter: 0.0762, aft_diameter: 0.060 }),
        ("Payload bay", PartKind::BodyTube { length: 0.250, diameter: 0.0762 }),
    ]
}

/// The airframe list in the bin's order: the axial catalogue with the tube coupler (an internal part) after the transition, and
/// the radial pod / strap-on last (it is a body, so it lives with the airframe; its body is sized for the rocket when it is
/// carried, see [`Rocket::default_pod`]).
pub fn airframe_items() -> Vec<Item> {
    let mut items: Vec<Item> = axial_catalogue().into_iter().map(|(n, k)| Item::Axial(n, k)).collect();
    let at = items.iter().position(|i| matches!(i, Item::Axial("Boattail", _))).unwrap_or(items.len());
    items.insert(at, Item::Internal("Tube coupler", coupler()));
    items.push(Item::Radial(POD_NAME, RadialKind::Pod { gap: 0.0, body: PodBody::standard(0.0762, 0.6) }));
    items
}

/// The pod row's name in the bin.
pub const POD_NAME: &str = "Pod / strap-on";

/// The radial parts offered ("Fins & guides"), with their default sizes (metres).
pub fn radial_catalogue() -> Vec<(&'static str, RadialKind)> {
    vec![
        ("Trapezoidal fins", RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.0762, sweep: 0.06, thickness: 0.00318 }),
        ("Elliptical fins", RadialKind::EllipticalFin { root_chord: 0.12, span: 0.0762, thickness: 0.00318 }),
        ("Freeform fins", RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.03, 0.0762), (0.07, 0.0762), (0.09, 0.03), (0.12, 0.0)], thickness: 0.00318 }),
        ("Launch lug", RadialKind::LaunchLug { length: 0.0508, diameter: 0.0095 }),
        ("Rail button", RadialKind::RailButton { height: 0.008, diameter: 0.011 }),
    ]
}

/// The bin's name for the stepped bulkhead that closes the end of a coupler (an avionics bay's): two bulkheads of the model, a plug
/// in the coupler's end at its bore and a cap against the outside of that end at its outer diameter, grouped.
pub const EBAY_NAME: &str = "E-bay bulkhead";

/// Why an E-bay bulkhead cannot be placed in `rocket`, if it cannot.
pub const EBAY_NEEDS_COUPLER: &str = "Needs a coupler: drop it on a coupler end";

/// How far past a coupler's end (metres) a carried E-bay bulkhead still goes to that coupler.
const EBAY_REACH: f64 = 0.03;

/// The airframe's couplers with the stations of their fore and aft ends.
fn couplers(rocket: &Rocket) -> impl Iterator<Item = (PartId, f64, f64)> + '_ {
    rocket
        .internals()
        .iter()
        .filter(|p| matches!(p.kind, InternalKind::Coupler { .. }) && rocket.index_of(p.parent).is_some())
        .filter_map(|p| rocket.part_span(p.id).map(|(fore, aft)| (p.id, fore, aft)))
}

/// The airframe part holding a bulkhead of `extent` whose fore face is at station `fore`, and the offset in it.
fn ebay_place(rocket: &Rocket, fore: f64, extent: f64) -> Option<(PartId, f64)> {
    let stations = rocket.stations();
    let mid = fore + extent / 2.0;
    let index = stations.get(..stations.len().checked_sub(1)?)?.iter().rposition(|&s| s <= mid).unwrap_or(0);
    let parent = rocket.parts().get(index)?.id;
    (!matches!(rocket.part(parent)?.kind, PartKind::NoseCone { .. })).then_some((parent, fore - stations[index]))
}

/// Where a carried E-bay bulkhead of thickness `extent` lands with the cursor at station `z`: flush inside the end of the coupler
/// nearest to it (within [`EBAY_REACH`] of the coupler), as (airframe part, offset). `None` with no coupler near.
pub fn ebay_landing(rocket: &Rocket, extent: f64, z: f64) -> Option<(PartId, f64)> {
    let near = couplers(rocket).filter(|&(_, fore, aft)| z >= fore - EBAY_REACH && z <= aft + EBAY_REACH);
    // An end that is in a nose cone (it holds nothing) is no choice.
    let ends = near.flat_map(|(_, fore, aft)| [fore, aft - extent]).filter(|&f| ebay_place(rocket, f, extent).is_some());
    let fore = ends.min_by(|a, b| (a + extent / 2.0 - z).abs().total_cmp(&(b + extent / 2.0 - z).abs()))?;
    ebay_place(rocket, fore, extent)
}

/// Where a click puts an E-bay bulkhead: at an end of the selected coupler (else the first coupler) that has no bulkhead yet, the
/// fore end first; `None` when every end already has one.
fn ebay_click(rocket: &Rocket, selection: Selection, extent: f64) -> Option<(PartId, f64)> {
    let selected = selection.part().filter(|id| rocket.internal(*id).is_some_and(|p| matches!(p.kind, InternalKind::Coupler { .. })));
    let free = |fore: f64| {
        !rocket.internals().iter().any(|p| matches!(p.kind, InternalKind::Bulkhead { .. }) && rocket.part_station(p.id).is_some_and(|s| (s - fore).abs() < 1e-6))
    };
    let ends: Vec<f64> = couplers(rocket).filter(|&(id, ..)| selected.is_none_or(|s| s == id)).flat_map(|(_, fore, aft)| [fore, aft - extent]).filter(|&f| ebay_place(rocket, f, extent).is_some()).collect();
    let fore = ends.iter().copied().find(|&f| free(f))?;
    ebay_place(rocket, fore, extent)
}

/// Thickness of the cap of an E-bay bulkhead, metres (the plug, the bin's bulkhead tile, is the 6.35 mm one).
const EBAY_CAP: f64 = 0.0032;

/// Makes the bulkhead `id` just placed (the plug, in the end of a coupler) a stepped E-bay bulkhead: the plug as wide as the
/// coupler's bore, and a cap of the coupler's outer diameter against the outside of that end, the two grouped as one assembly
/// ("E-bay bulkhead", numbered when there is one already) so they move, copy and delete together.
pub fn make_ebay(rocket: &mut Rocket, id: PartId) {
    let Some((InternalKind::Bulkhead { thickness, .. }, parent, offset, anchor)) = rocket.internal(id).map(|p| (p.kind.clone(), p.parent, p.offset, p.anchor)) else {
        return;
    };
    let Some((fore, aft)) = rocket.part_span(id) else { return };
    let mid = (fore + aft) / 2.0;
    let Some((coupler, c_fore, c_aft)) = couplers(rocket).find(|&(_, f, a)| mid >= f - 1e-6 && mid <= a + 1e-6) else { return };
    let Some(size) = rocket.resolved(coupler) else { return };
    let at_fore = mid < (c_fore + c_aft) / 2.0;
    let taken = rocket.assemblies().iter().filter(|d| d.name.starts_with(EBAY_NAME)).count();
    let suffix = if taken == 0 { String::new() } else { format!(" {}", taken + 1) };
    rocket.set_internal_kind(id, InternalKind::Bulkhead { diameter: Some(size.inner_diameter), thickness });
    rocket.set_name(id, Some(format!("{EBAY_NAME} plug{suffix}")));
    let cap_offset = if at_fore { offset - EBAY_CAP } else { offset + thickness };
    let cap_kind = InternalKind::Bulkhead { diameter: Some(size.outer_diameter), thickness: EBAY_CAP };
    let Ok(cap) = rocket.attach_internal(parent, cap_offset, cap_kind) else { return };
    rocket.set_name(cap, Some(format!("{EBAY_NAME} cap{suffix}")));
    if let Some(anchor) = anchor {
        rocket.set_anchor(cap, anchor);
    }
    // Grouping is a convenience: if the two cannot be grouped (a cap across a joint), they stay as the plug and the cap.
    let _ = rocket.group(&[id, cap], &format!("{EBAY_NAME}{suffix}"));
}

fn coupler() -> InternalKind {
    InternalKind::Coupler { outer_diameter: None, thickness: 0.0016, length: 0.1524 }
}

/// The structural internals ("Internal"), default sizes in metres. Diameters that are `None` follow the part they go in.
pub fn structure_catalogue() -> Vec<(&'static str, InternalKind)> {
    vec![
        ("Motor mount", InternalKind::InnerTube { outer_diameter: 0.0413, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 }),
        ("Centering ring", InternalKind::CenteringRing { outer_diameter: None, inner_diameter: None, thickness: 0.00635 }),
        ("Bulkhead", InternalKind::Bulkhead { diameter: None, thickness: 0.00635 }),
        (EBAY_NAME, InternalKind::Bulkhead { diameter: None, thickness: 0.00635 }),
        ("Coupler", coupler()),
    ]
}

/// The recovery devices, default sizes in metres.
pub fn recovery_catalogue() -> Vec<(&'static str, InternalKind)> {
    let chute = |diameter: f64, cd: f64, lines: u32, packed: f64, event: DeployEvent| InternalKind::Parachute {
        diameter,
        cd,
        line_count: lines,
        line_length: diameter,
        line_material: MaterialId::BRAIDED_NYLON_2MM,
        packed_length: packed,
        packed_diameter: None,
        deploy: Deployment { event, delay: 0.0 },
    };
    vec![
        ("Parachute", chute(0.4572, 0.8, 8, 0.12, DeployEvent::Altitude(244.0))),
        ("Drogue", chute(0.3048, 0.75, 6, 0.09, DeployEvent::Apogee)),
        ("Streamer", InternalKind::Streamer { length: 0.762, width: 0.0508, cd: 0.6, deploy: Deployment { event: DeployEvent::Ejection, delay: 0.0 } }),
        ("Shock cord", InternalKind::ShockCord { length: 3.0, packed_length: 0.08 }),
        ("Ejection charge", InternalKind::EjectionCharge { setup: bowshock_model::ChargeSetup::default() }),
    ]
}

/// The mass components, default sizes in metres and kilograms.
pub fn mass_catalogue() -> Vec<(&'static str, InternalKind)> {
    let mass = |mass: f64, length: f64, role: MassRole| InternalKind::MassComponent { mass, length, diameter: None, role };
    vec![
        ("Altimeter", mass(0.030, 0.060, MassRole::Altimeter)),
        ("Battery", mass(0.045, 0.050, MassRole::Battery)),
        ("Tracker", mass(0.050, 0.070, MassRole::Tracker)),
        ("Payload", mass(0.250, 0.120, MassRole::Payload)),
        ("Ballast", mass(0.100, 0.030, MassRole::Ballast)),
    ]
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
        InternalKind::CenteringRing { .. } => {
            let around = mount.map(|m| vec![m.offset + m.kind.extent() - ext, m.offset]).unwrap_or_else(|| vec![aft]);
            first_free(&around).unwrap_or_else(|| {
                // Stack fore of the fore-most ring.
                let fore = rocket.internals_of(host).filter(|p| matches!(p.kind, InternalKind::CenteringRing { .. })).map(|p| p.offset).fold(aft, f64::min);
                (fore - ext).max(0.0)
            })
        }
        // A charge goes at a joint: the fore end, then the aft.
        InternalKind::Bulkhead { .. } | InternalKind::Coupler { .. } | InternalKind::EjectionCharge { .. } => first_free(&[0.0, aft]).unwrap_or(0.0),
        _ => rocket.internals_of(host).filter(|p| matches!(zone_of(&p.kind), Zone::Forward)).map(|p| p.offset + p.kind.extent()).fold(0.0, f64::max),
    }
}

/// The airframe row named `name` (for tests that press a row by what it is, not by its place in the list).
#[cfg(test)]
pub fn airframe_row(name: &str) -> usize {
    airframe_items().iter().position(|i| matches!(i, Item::Radial(n, _) | Item::Axial(n, _) | Item::Internal(n, _) if *n == name)).expect("a row of that name")
}

/// Adds internal part `kind` by a click: into the host for its zone, at its default offset, then selects it. Returns its id.
pub fn attach_internal(ctx: &mut Ctx, name: &str, kind: InternalKind) -> Option<PartId> {
    let rocket = ctx.doc.rocket();
    if name == EBAY_NAME {
        let (host, offset) = ebay_click(rocket, ctx.selection, kind.extent())?;
        let id = ctx.doc.edit("Add e-bay bulkhead", |r| {
            r.attach_internal(host, offset, kind).ok().inspect(|&id| {
                make_ebay(r, id);
                drag::number_new(r, id);
            })
        })?;
        ctx.select_one(Some(id));
        return Some(id);
    }
    let host = host_for(rocket, ctx.selection, zone_of(&kind))?;
    let kind = fitted(&kind, host_inner(rocket, host)?);
    let offset = default_offset(rocket, host, &kind);
    let id = ctx.doc.edit(&format!("Add {}", name.to_lowercase()), |r| r.attach_internal(host, offset, kind).ok().inspect(|&id| drag::number_new(r, id)))?;
    ctx.selection = Selection::Part(id);
    Some(id)
}

/// Adds radial part `kind` by a click, with the bin's symmetry count: onto the selected part (or the aft-most body tube), fins
/// flush with its aft end and lugs and buttons at its middle, then selects it. Returns its id.
pub fn attach_radial(ctx: &mut Ctx, name: &str, kind: RadialKind) -> Option<PartId> {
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

/// Adds axial part `kind` by a click and selects it. Returns its id.
pub fn attach_axial(ctx: &mut Ctx, kind: PartKind) -> Option<PartId> {
    let target = click_target(ctx.doc.rocket(), ctx.selection, &kind)?;
    let before = ctx.doc.rocket().ids();
    let placed = match target {
        ClickTarget::Core(node) => drag::place(ctx, node, kind),
        ClickTarget::Pod(pod, node) => drag::place_in_pod(ctx, pod, node, kind),
    };
    if !placed {
        return None;
    }
    let id = ctx.doc.rocket().ids().into_iter().find(|id| !before.contains(id))?;
    ctx.selection = Selection::Part(id);
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(names[names.len() - 2], "Payload bay");
        assert_eq!(names.last(), Some(&POD_NAME));
    }
}
