//! The design → requirements step: what each sourced part of a rocket needs from a product.

use bowshock_model::{
    bay_closure_id, bay_closure_of, bay_fitting_id, bay_fitting_of, hardware_wire, BayFitting, DeployEvent, Deployment, Face, Hardware, InternalKind,
    NoseShape, PartId, PartKind, Piece, PieceKind, RadialKind, Rocket,
};

/// What one design part needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Need {
    /// The design part.
    pub part: PartId,
    /// Its display name.
    pub label: String,
    /// The part it sits in (the tube of an internal part), if any.
    pub parent: Option<PartId>,
    /// The avionics bay coupler this is a component of (the bay's own coupler tube, closures, rods and hardware, and the switch band
    /// it sits in), if any: a bay is one design part but a mix of things to buy or make, listed together.
    pub bay: Option<PartId>,
    /// The group the need is listed under: a bay's components are the Avionics group's, a bulkhead's cap and hardware their disc's.
    pub group: Group,
    /// What it needs.
    pub kind: NeedKind,
}

/// The requirement of one design part (lengths in m).
#[derive(Clone, Debug, PartialEq)]
pub enum NeedKind {
    Tube {
        od: f64,
        wall: f64,
        length: f64,
        material: String,
    },
    Nose {
        od: f64,
        length: f64,
        shape: NoseShape,
    },
    Transition {
        fore: f64,
        aft: f64,
        length: f64,
    },
    InnerTube {
        od: f64,
        wall: f64,
        length: f64,
        motor_mm: Option<u32>,
        /// How many tubes this is: the tubes of a motor cluster, each one piece to buy or cut (1 for a lone tube).
        count: u32,
    },
    Coupler {
        od: f64,
        wall: f64,
        length: f64,
    },
    Ring {
        od: f64,
        id: f64,
        /// How many holes of diameter `id` the ring has: one per tube where a motor cluster passes through it (1 for a single hole).
        /// More than one is a ring to make, never a catalogue one.
        holes: u32,
        thickness: f64,
        /// The [`bowshock_model::MaterialId`] key of the part (what sheet it is cut from).
        material: String,
    },
    Bulkhead {
        od: f64,
        thickness: f64,
        /// The [`bowshock_model::MaterialId`] key of the part.
        material: String,
    },
    /// A bulkhead that is a cup over the fore end of a motor mount: one piece, a solid top `thickness` thick of diameter `od` and sides
    /// `depth` deep from `od` in to `id`, the mount's outer diameter. Made (turned or printed), not matched to a product (see
    /// [`crate::plan::is_local`]).
    Cup {
        od: f64,
        id: f64,
        thickness: f64,
        depth: f64,
        /// The [`bowshock_model::MaterialId`] key of the part.
        material: String,
    },
    Fins {
        count: u32,
        thickness: f64,
        material: String,
    },
    /// `bore`: the inner diameter of the tube the device packs into, if known.
    Chute {
        diameter: f64,
        cd: f64,
        packed_diameter: f64,
        packed_length: f64,
        drogue: bool,
        bore: Option<f64>,
    },
    Streamer {
        length: f64,
        width: f64,
    },
    ShockCord {
        length: f64,
    },
    /// The threaded rods of an avionics bay: `count` of them, `length` long, with `nuts` nuts in all. The catalog sells nothing
    /// of the kind, so they are bought at a hardware store (see [`crate::plan::is_local`]).
    Rod {
        diameter: f64,
        length: f64,
        count: u32,
        nuts: u32,
    },
    /// The U-bolt or eyebolt on one end of an avionics bay or one face of a bulkhead: `wire` is the diameter of its wire, `width` the
    /// width of its loop (outside). Bought at a hardware store.
    Hardware {
        kind: Hardware,
        wire: f64,
        width: f64,
    },
}

/// The Parts screen's groups of needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    Airframe,
    /// The components of avionics bays (see [`Need::bay`]), each bay's together, in order.
    Avionics,
    MotorMount,
    Recovery,
    Fins,
}

impl NeedKind {
    /// The group a part of this kind is listed under unless it is a component of a bay or of another part.
    pub fn group(&self) -> Group {
        match self {
            NeedKind::Tube { .. }
            | NeedKind::Nose { .. }
            | NeedKind::Transition { .. }
            | NeedKind::Coupler { .. }
            | NeedKind::Bulkhead { .. }
            | NeedKind::Cup { .. } => Group::Airframe,
            NeedKind::InnerTube { .. } | NeedKind::Ring { .. } => Group::MotorMount,
            NeedKind::Chute { .. } | NeedKind::Streamer { .. } | NeedKind::ShockCord { .. } => Group::Recovery,
            NeedKind::Fins { .. } => Group::Fins,
            // Rods are a bay's; hardware outside a bay is listed with its disc.
            NeedKind::Rod { .. } | NeedKind::Hardware { .. } => Group::Avionics,
        }
    }
}

/// Motor mount tube sizes, mm.
const MOTOR_SIZES: [u32; 8] = [13, 18, 24, 29, 38, 54, 75, 98];

/// The motor size (mm) of a tube with inner diameter `id` m: the nearest standard size within 2 mm.
fn motor_mm(id: f64) -> Option<u32> {
    let mm = id * 1000.0;
    MOTOR_SIZES.into_iter().min_by(|a, b| (f64::from(*a) - mm).abs().total_cmp(&(f64::from(*b) - mm).abs())).filter(|s| (f64::from(*s) - mm).abs() <= 2.0)
}

/// When a deployment happens, as one sortable number (earlier is smaller).
fn deploy_order(d: &Deployment) -> f64 {
    let class = match d.event {
        DeployEvent::Apogee | DeployEvent::Ejection | DeployEvent::TimeFromLaunch | DeployEvent::TiltAbove(_) => 0.0,
        DeployEvent::Altitude(a) => 1e4 + (1e6 - a),
        DeployEvent::SpeedBelow(_) => 1e7,
    };
    class + d.delay
}

/// Every sourced part of `rocket`, in station order: axial parts fore to aft, each followed by its internals, then radials.
pub fn needs(rocket: &Rocket) -> Vec<Need> {
    let deploys: Vec<f64> = rocket
        .internals()
        .iter()
        .filter_map(|p| if let InternalKind::Parachute { deploy, .. } = &p.kind { Some(deploy_order(deploy)) } else { None })
        .collect();
    let mut out = Vec::new();
    for part in rocket.parts() {
        let thick = part.thickness;
        let kind = match &part.kind {
            PartKind::NoseCone { shape, length, diameter, .. } => Some(NeedKind::Nose { od: *diameter, length: *length, shape: *shape }),
            PartKind::BodyTube { length, diameter } => {
                Some(NeedKind::Tube { od: *diameter, wall: thick, length: *length, material: part.material.key().to_string() })
            }
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                Some(NeedKind::Transition { fore: *fore_diameter, aft: *aft_diameter, length: *length })
            }
        };
        let band = rocket.bay_in(part.id).filter(|c| rocket.bay_band(*c) == Some(part.id));
        let label = match band {
            Some(coupler) => format!("{} \u{b7} Switch band", bay_name(rocket, coupler)),
            None => part.display_name(),
        };
        let group = if band.is_some() { Group::Avionics } else { Group::Airframe };
        out.extend(kind.map(|kind| Need { part: part.id, label, parent: None, bay: band, group, kind }));
        let mut inside: Vec<_> = rocket.internals_of(part.id).collect();
        inside.sort_by(|a, b| a.offset.total_cmp(&b.offset));
        for internal in inside {
            let Some(res) = rocket.resolved(internal.id) else {
                continue;
            };
            let kind = match &internal.kind {
                InternalKind::InnerTube { outer_diameter, thickness, length, .. } => Some(NeedKind::InnerTube {
                    od: *outer_diameter,
                    wall: *thickness,
                    length: *length,
                    motor_mm: motor_mm(res.inner_diameter),
                    count: internal.tube_count(),
                }),
                InternalKind::Coupler { thickness, length, .. } => Some(NeedKind::Coupler { od: res.outer_diameter, wall: *thickness, length: *length }),
                InternalKind::Bulkhead(b) => Some(match rocket.bulkhead_cup(internal.id) {
                    Some(cup) => NeedKind::Cup {
                        od: res.outer_diameter,
                        id: cup.mount_diameter,
                        thickness: b.disc.thickness,
                        depth: cup.depth,
                        material: internal.material.key().to_string(),
                    },
                    None => disc_need(
                        res.outer_diameter,
                        res.inner_diameter,
                        rocket.ring_holes(internal.id).len() as u32,
                        b.disc.thickness,
                        internal.material.key(),
                    ),
                }),
                InternalKind::Parachute { diameter, cd, packed_length, deploy, .. } => {
                    let mine = deploy_order(deploy);
                    Some(NeedKind::Chute {
                        diameter: *diameter,
                        cd: *cd,
                        packed_diameter: res.outer_diameter,
                        packed_length: *packed_length,
                        drogue: deploys.iter().any(|d| *d > mine),
                        bore: rocket.inner_diameter_at(part.id, internal.offset + res.length / 2.0),
                    })
                }
                InternalKind::Streamer { length, width, .. } => Some(NeedKind::Streamer { length: *length, width: *width }),
                InternalKind::ShockCord { length, .. } => Some(NeedKind::ShockCord { length: *length }),
                _ => None,
            };
            let bay = internal.kind.bay().map(|_| internal.id);
            let name = bay_name(rocket, internal.id);
            let label = if bay.is_some() { format!("{name} \u{b7} Coupler tube") } else { name };
            // A bay's components are the Avionics group's; a bulkhead's cap and hardware go with their disc.
            let group = if bay.is_some() { Group::Avionics } else { kind.as_ref().map_or(Group::Airframe, NeedKind::group) };
            out.extend(kind.map(|kind| Need { part: internal.id, label, parent: Some(part.id), bay, group, kind }));
            let components = closures(rocket, internal.id).into_iter().chain(fittings(rocket, internal.id));
            out.extend(components.map(|(id, label, kind)| Need { part: id, label, parent: Some(part.id), bay, group, kind }));
        }
    }
    for radial in rocket.radials() {
        let thickness = match &radial.kind {
            RadialKind::FinSet { thickness, .. } | RadialKind::EllipticalFin { thickness, .. } | RadialKind::FreeformFin { thickness, .. } => *thickness,
            _ => continue,
        };
        let kind = NeedKind::Fins { count: u32::from(radial.count), thickness, material: radial.material.key().to_string() };
        out.push(Need { part: radial.id, label: radial.display_name(), parent: Some(radial.parent), bay: None, group: Group::Fins, kind });
    }
    out
}

/// The need of a flat disc of outer diameter `od` with a hole of `id` (0: none), `thickness` thick, of material `material`: a ring
/// when it has a hole, else a bulkhead. Lengths in m.
fn disc_need(od: f64, id: f64, holes: u32, thickness: f64, material: &str) -> NeedKind {
    if id > 0.0 {
        NeedKind::Ring { od, id, holes: holes.max(1), thickness, material: material.to_string() }
    } else {
        NeedKind::Bulkhead { od, thickness, material: material.to_string() }
    }
}

/// Every solid of the bay coupler or bulkhead `owner`; empty for any other part.
fn solids(rocket: &Rocket, owner: PartId) -> Vec<Piece> {
    if rocket.bay(owner).is_some() {
        rocket.bay_pieces(owner)
    } else {
        rocket.bulkhead_pieces(owner)
    }
}

/// The discs of `owner` that are sourced apart from it, fore to aft, each with the id it is sourced under (see
/// [`bowshock_model::bay_closure_id`]): for an avionics bay coupler, a plug at the bore for every closed end and a cap at the outer
/// diameter on a stepped one; for a bulkhead, its cap (the disc itself is the part).
pub fn closure_discs(rocket: &Rocket, owner: PartId) -> Vec<(PartId, Piece)> {
    let discs = solids(rocket, owner).into_iter().filter(|p| matches!(p.kind, PieceKind::Disc | PieceKind::Cap));
    discs.filter_map(|p| Some((bay_closure_id(owner, p.side?, p.kind == PieceKind::Cap), p))).collect()
}

/// "Fore plug", "Aft cap": the name of a closure disc.
fn closure_name(p: &Piece) -> String {
    let side = if p.side == Some(Face::Fore) { "Fore" } else { "Aft" };
    format!("{side} {}", if p.kind == PieceKind::Disc { "plug" } else { "cap" })
}

/// What the closure discs of `owner` need: a bulkhead of each one's diameter, thickness and material, or a ring where it has a hole,
/// with the label of each ("Avionics bay · Fore plug").
pub fn closures(rocket: &Rocket, owner: PartId) -> Vec<(PartId, String, NeedKind)> {
    closure_discs(rocket, owner)
        .into_iter()
        .map(|(id, p)| {
            // To the micrometre: the faces of an end's disc are stations that differ by rounding noise.
            let kind = disc_need(p.diameter, p.inner, u32::from(p.holes), (p.length() * 1e6).round() / 1e6, p.material.key());
            (id, closure_label(rocket, id), kind)
        })
        .collect()
}

/// The name of avionics bay coupler or bulkhead `owner`: its own name, as the user sees it.
fn bay_name(rocket: &Rocket, owner: PartId) -> String {
    rocket.internal_label(owner).unwrap_or_default()
}

/// The avionics bay coupler whose component `id` is: the coupler itself, one of its closures, rods or hardware, or the switch band it
/// sits in (see [`Need::bay`]). `None` for any other part, and for the cap or hardware of a bulkhead.
pub fn bay_of(rocket: &Rocket, id: PartId) -> Option<PartId> {
    let own = bay_closure_of(id).map(|c| c.0).or_else(|| bay_fitting_of(id).map(|f| f.0)).or_else(|| rocket.bay(id).map(|_| id));
    own.filter(|owner| rocket.bay(*owner).is_some()).or_else(|| rocket.bay_in(id).filter(|c| rocket.bay_band(*c) == Some(id)))
}

/// "Fore U-bolt", "Aft eyebolt": the name of the hardware on a face.
fn hardware_name(side: Face, kind: Hardware) -> String {
    let side = if side == Face::Fore { "Fore" } else { "Aft" };
    format!("{side} {}", if kind == Hardware::Eyebolt { "eyebolt" } else { "U-bolt" })
}

/// What the rods and hardware of `owner` need, in the order it lists them: for a bay the rods (one item, however many), then the
/// hardware of the fore end and of the aft end; for a bulkhead its hardware. Each has its label ("Avionics bay · Threaded rod"). An
/// open end has no hardware.
pub fn fittings(rocket: &Rocket, owner: PartId) -> Vec<(PartId, String, NeedKind)> {
    let (Some(size), bay) = (rocket.resolved(owner), rocket.bay(owner)) else { return Vec::new() };
    // The wire follows the diameter of the disc the bolts go through: a bay's bore, a bulkhead's outer diameter.
    let wire = hardware_wire(if bay.is_some() { size.inner_diameter } else { size.outer_diameter });
    let mut out = Vec::new();
    if let Some(bay) = bay {
        let id = bay_fitting_id(owner, BayFitting::Rods);
        if let Some(rod) = rocket.bay_fitting(id).first() {
            let count = rocket.bay_fitting(id).len() as u32;
            let ends = u32::from(bay.fore.closed) + u32::from(bay.aft.closed);
            // To the micrometre, as the closures' thicknesses are: the faces are stations that differ by rounding noise.
            let length = (rod.length() * 1e6).round() / 1e6;
            out.push((id, fitting_label(rocket, id), NeedKind::Rod { diameter: rod.diameter, length, count, nuts: count * ends }));
        }
    }
    for side in Face::ALL {
        let id = bay_fitting_id(owner, BayFitting::Hardware(side));
        if let Some(bolt) = rocket.bay_fitting(id).first() {
            let kind = if bolt.kind == PieceKind::Eyebolt { Hardware::Eyebolt } else { Hardware::UBolt };
            out.push((id, fitting_label(rocket, id), NeedKind::Hardware { kind, wire, width: bolt.diameter }));
        }
    }
    out
}

/// The display name of the fitting `id` of a bay or a bulkhead: its owner's name and the fitting's ("Avionics bay · Fore U-bolt");
/// empty if `id` is none.
pub fn fitting_label(rocket: &Rocket, id: PartId) -> String {
    let Some((owner, fitting)) = bay_fitting_of(id) else { return String::new() };
    let what = match fitting {
        BayFitting::Rods => "Threaded rod".to_string(),
        BayFitting::Hardware(side) => match rocket.bay_fitting(id).first() {
            Some(p) => hardware_name(side, if p.kind == PieceKind::Eyebolt { Hardware::Eyebolt } else { Hardware::UBolt }),
            None => return String::new(),
        },
    };
    format!("{} \u{b7} {what}", bay_name(rocket, owner))
}

/// The display name of the closure disc `id`: its owner's name and the disc's ("Coupler · Fore plug", "Bulkhead · Aft cap"); empty if
/// `id` is none.
pub fn closure_label(rocket: &Rocket, id: PartId) -> String {
    let (Some((owner, ..)), Some(disc)) = (bay_closure_of(id), rocket.bay_closure(id)) else { return String::new() };
    format!("{} \u{b7} {}", bay_name(rocket, owner), closure_name(&disc))
}

#[cfg(test)]
mod tests {
    use bowshock_model::{Bay, BayEnd, Bulkhead, Disc, Hole, MaterialId, NoseShape, Stepped, ROD_QUARTER_INCH};

    use super::*;

    fn rocket_with_coupler() -> (Rocket, PartId) {
        let mut rocket = Rocket::default();
        rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.076, tip_radius: 0.0 }).unwrap();
        let tube = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.076 }).unwrap();
        let coupler = rocket.attach_internal(tube, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        (rocket, coupler)
    }

    #[test]
    fn a_bay_needs_its_components_in_order_after_its_coupler_tube() {
        let (mut rocket, coupler) = rocket_with_coupler();
        let plain = needs(&rocket);
        assert!(
            plain.iter().all(|n| !matches!(n.kind, NeedKind::Bulkhead { .. } | NeedKind::Rod { .. } | NeedKind::Hardware { .. })),
            "a plain coupler needs only itself"
        );
        assert!(plain.iter().all(|n| n.bay.is_none() && n.group != Group::Avionics));
        let plain_label = plain.iter().find(|n| n.part == coupler).map(|n| n.label.clone());

        assert!(rocket.set_bay(coupler, Bay::default_for(0.07)));
        let all = needs(&rocket);
        let at = all.iter().position(|n| n.part == coupler).expect("the coupler");
        let size = rocket.resolved(coupler).unwrap();
        let name = rocket.internal(coupler).unwrap().display_name();
        assert_eq!(all[at].kind, NeedKind::Coupler { od: size.outer_diameter, wall: 0.002, length: 0.2 });
        assert_eq!(all[at].label, format!("{name} \u{b7} Coupler tube"), "the coupler is a plain coupler tube purchase, named for its bay");
        assert_ne!(Some(&all[at].label), plain_label.as_ref());
        let closures = &all[at + 1..at + 5];
        // Both ends stepped: plug (bore, 1/4") and cap (outer diameter, 1/8") each, fore to aft.
        let want = [(size.inner_diameter, 0.00635), (size.outer_diameter, 0.0032), (size.inner_diameter, 0.00635), (size.outer_diameter, 0.0032)];
        let slots = [(Face::Fore, false), (Face::Fore, true), (Face::Aft, false), (Face::Aft, true)];
        for (need, ((od, thickness), (side, cap))) in closures.iter().zip(want.into_iter().zip(slots)) {
            assert_eq!(need.part, bay_closure_id(coupler, side, cap));
            assert_eq!(bay_closure_of(need.part), Some((coupler, side, cap)));
            assert_eq!(need.parent, all[at].parent);
            assert_eq!((need.bay, need.group), (Some(coupler), Group::Avionics));
            let NeedKind::Bulkhead { od: got_od, thickness: got_t, material } = &need.kind else { panic!("{:?}", need.kind) };
            assert!((got_od - od).abs() < 1e-9 && (got_t - thickness).abs() < 1e-9, "{:?}", need.kind);
            assert_eq!(material, MaterialId::BIRCH_PLYWOOD.key());
        }
        assert_eq!(closures[0].label, format!("{name} \u{b7} Fore plug"));
        assert_eq!(closures[3].label, format!("{name} \u{b7} Aft cap"));

        // Then the rods, one item for all of them, and the hardware of each end, fore first.
        let fittings = &all[at + 5..];
        assert_eq!(fittings.len(), 3, "{fittings:?}");
        let rod = rocket.bay_pieces(coupler).into_iter().find(|p| p.kind == PieceKind::Rod).unwrap();
        assert_eq!(fittings[0].part, bay_fitting_id(coupler, BayFitting::Rods));
        assert_eq!(fittings[0].label, format!("{name} \u{b7} Threaded rod"));
        let NeedKind::Rod { diameter, length, count, nuts } = fittings[0].kind else { panic!("{:?}", fittings[0].kind) };
        assert_eq!((count, nuts), (2, 4), "two 1/4-20 rods, a nut on each closed end");
        assert!((diameter - ROD_QUARTER_INCH).abs() < 1e-9 && (length - rod.length()).abs() < 1e-6, "{diameter} {length}");
        let wire = hardware_wire(size.inner_diameter);
        for (need, side, name_of) in [(&fittings[1], Face::Fore, "Fore U-bolt"), (&fittings[2], Face::Aft, "Aft U-bolt")] {
            assert_eq!(need.part, bay_fitting_id(coupler, BayFitting::Hardware(side)));
            assert_eq!(need.label, format!("{name} \u{b7} {name_of}"));
            let NeedKind::Hardware { kind, wire: w, width } = need.kind else { panic!("{:?}", need.kind) };
            assert_eq!(kind, Hardware::UBolt);
            assert!((w - wire).abs() < 1e-9 && (width - 6.0 * wire).abs() < 1e-9, "{w} {width}");
        }
        assert!(fittings.iter().all(|n| n.bay == Some(coupler) && n.group == Group::Avionics && n.parent == all[at].parent));
        assert_eq!(all.len(), plain.len() + 4 + 3, "four closures, the rods and two bolts");
        let own = |n: &&Need| bay_closure_of(n.part).is_none() && bay_fitting_of(n.part).is_none();
        assert!(all.iter().filter(own).all(|n| rocket.part(n.part).is_some() || rocket.internal(n.part).is_some()));
        assert!(all.iter().all(|n| bay_of(&rocket, n.part) == n.bay), "bay_of says which bay a need belongs to");
        assert_eq!(bay_of(&rocket, coupler), Some(coupler));

        // An unstepped end has just a plug; an open end nothing, and no hardware or nut at it; an eyebolt is named so.
        let mut bay = rocket.bay(coupler).unwrap().clone();
        bay.fore = BayEnd { closed: true, disc: Disc { thickness: 0.006, stepped: Stepped::Off, hardware: Hardware::Eyebolt, ..bay.fore.disc } };
        bay.aft.closed = false;
        assert!(rocket.set_bay(coupler, bay));
        let all = needs(&rocket);
        assert_eq!(all.len(), plain.len() + 1 + 2, "a plug, the rods and one eyebolt");
        let labels: Vec<&str> = all.iter().filter(|n| n.bay.is_some()).map(|n| n.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                format!("{name} \u{b7} Coupler tube"),
                format!("{name} \u{b7} Fore plug"),
                format!("{name} \u{b7} Threaded rod"),
                format!("{name} \u{b7} Fore eyebolt")
            ]
        );
        assert!(all.iter().any(|n| matches!(n.kind, NeedKind::Rod { count: 2, nuts: 2, .. })), "one nut per rod at the one closed end");
    }

    #[test]
    fn a_short_switch_band_is_a_component_of_its_bay_and_a_long_tube_is_not() {
        let mut rocket = Rocket::default();
        rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.076, tip_radius: 0.0 }).unwrap();
        let band = rocket.insert(1, PartKind::BodyTube { length: 0.05, diameter: 0.076 }).unwrap();
        let long = rocket.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.076 }).unwrap();
        let kind = || InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.15, bay: None };
        let coupler = rocket.attach_internal(band, 0.0, kind()).unwrap();
        assert!(rocket.set_bay(coupler, Bay::default_for(0.07)));
        // A bay in a long tube: the tube is just a tube.
        let other = rocket.attach_internal(long, 0.1, kind()).unwrap();
        assert!(rocket.set_bay(other, Bay::default_for(0.07)));
        let all = needs(&rocket);
        let name = rocket.internal(coupler).unwrap().display_name();
        let of_band = all.iter().find(|n| n.part == band).unwrap();
        assert_eq!((of_band.bay, of_band.group), (Some(coupler), Group::Avionics));
        assert_eq!(of_band.label, format!("{name} \u{b7} Switch band"));
        assert!(matches!(of_band.kind, NeedKind::Tube { .. }));
        let of_long = all.iter().find(|n| n.part == long).unwrap();
        assert_eq!((of_long.bay, of_long.group, of_long.label.as_str()), (None, Group::Airframe, "Body tube"));
        assert_eq!(bay_of(&rocket, band), Some(coupler));
        assert_eq!(bay_of(&rocket, long), None);
        // The band comes first, then its bay's coupler tube and the rest of the bay.
        let in_band: Vec<PartId> = all.iter().filter(|n| n.bay == Some(coupler)).map(|n| n.part).collect();
        assert_eq!(in_band[..2], [band, coupler]);
        assert_eq!(in_band.len(), 9, "band, coupler, four closures, rods and two bolts");
    }

    #[test]
    fn a_bulkhead_needs_a_ring_or_a_bulkhead_and_its_cap_and_bolt_with_it() {
        let (mut rocket, coupler) = rocket_with_coupler();
        let tube = rocket.parent_of(coupler).unwrap();
        rocket.move_internal(coupler, tube, 0.1).unwrap();
        // A solid disc flush in the coupler's end steps: a bulkhead need, its cap a second one, an eyebolt a third.
        let disc = Bulkhead::new(0.006).with_hardware(Hardware::Eyebolt, Face::Aft);
        let (c_fore, _) = rocket.part_span(coupler).unwrap();
        let tube_station = rocket.part_station(tube).unwrap();
        let id = rocket.attach_internal(tube, c_fore - tube_station, InternalKind::Bulkhead(disc.with_hole(Hole::Solid))).unwrap();
        let all = needs(&rocket);
        let at = all.iter().position(|n| n.part == id).unwrap();
        let size = rocket.resolved(coupler).unwrap();
        let NeedKind::Bulkhead { od, thickness, .. } = all[at].kind else { panic!("{:?}", all[at].kind) };
        assert!((od - size.inner_diameter).abs() < 1e-9 && (thickness - 0.006).abs() < 1e-9, "the plug fills the coupler's bore");
        let (cap, bolt) = (&all[at + 1], &all[at + 2]);
        assert_eq!(cap.part, bay_closure_id(id, Face::Fore, true));
        let NeedKind::Bulkhead { od, thickness, .. } = cap.kind else { panic!("{:?}", cap.kind) };
        assert!((od - size.outer_diameter).abs() < 1e-9 && (thickness - 0.0032).abs() < 1e-9);
        // The bolt is on the aft face, which has no cap: a hardware need with the bulkhead's group.
        assert_eq!(bolt.part, bay_fitting_id(id, BayFitting::Hardware(Face::Aft)));
        assert!(matches!(bolt.kind, NeedKind::Hardware { kind: Hardware::Eyebolt, .. }));
        assert_eq!((cap.group, bolt.group, all[at].group), (Group::Airframe, Group::Airframe, Group::Airframe));
        assert!(all[at..=at + 2].iter().all(|n| n.bay.is_none() && n.parent == Some(tube)));
        assert_eq!(cap.label, format!("{} \u{b7} Fore cap", all[at].label));
        assert!(bay_of(&rocket, id).is_none() && bay_of(&rocket, cap.part).is_none() && bay_of(&rocket, bolt.part).is_none());

        // With a hole it is a ring (and so is its cap); a plain disc away from the coupler has no cap.
        let mut ring = rocket.bulkhead(id).copied().unwrap();
        ring.hole = Hole::Custom(0.03);
        assert!(rocket.set_internal_kind(id, InternalKind::Bulkhead(ring)));
        let all = needs(&rocket);
        let at = all.iter().position(|n| n.part == id).unwrap();
        assert!(matches!(all[at].kind, NeedKind::Ring { id: hole, .. } if (hole - 0.03).abs() < 1e-9));
        assert!(matches!(all[at + 1].kind, NeedKind::Ring { id: hole, .. } if (hole - 0.03).abs() < 1e-9));
        assert_eq!(all[at].group, Group::MotorMount);
        let plain = rocket.attach_internal(tube, 0.4, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid))).unwrap();
        let all = needs(&rocket);
        let at = all.iter().position(|n| n.part == plain).unwrap();
        assert!(matches!(all[at].kind, NeedKind::Bulkhead { .. }) && all.get(at + 1).is_none_or(|n| n.part != bay_closure_id(plain, Face::Aft, true)));
    }

    #[test]
    fn a_cup_is_one_made_part_with_its_bolt_and_not_a_bulkhead_to_buy() {
        let (mut rocket, coupler) = rocket_with_coupler();
        let tube = rocket.parent_of(coupler).unwrap();
        rocket.remove_internal(coupler);
        rocket
            .attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let disc = Bulkhead::new(0.006).with_hardware(Hardware::Eyebolt, Face::Aft);
        let id = rocket.attach_internal(tube, 0.3 - 0.006, InternalKind::Bulkhead(disc)).unwrap();
        let all = needs(&rocket);
        let at = all.iter().position(|n| n.part == id).unwrap();
        let bore = rocket.inner_diameter_at(tube, 0.3).unwrap();
        let NeedKind::Cup { od, id: pocket, thickness, depth, .. } = &all[at].kind else { panic!("{:?}", all[at].kind) };
        assert!((od - bore).abs() < 1e-9 && (pocket - 0.054).abs() < 1e-12 && (thickness - 0.006).abs() < 1e-12 && (depth - 0.054).abs() < 1e-12);
        assert_eq!((all[at].group, all[at].label.as_str()), (Group::Airframe, "Cup"));
        // Its bolt is on the fore face, listed with it.
        assert_eq!(all[at + 1].part, bay_fitting_id(id, BayFitting::Hardware(Face::Fore)));
        assert!(matches!(all[at + 1].kind, NeedKind::Hardware { kind: Hardware::Eyebolt, .. }));
        // Off, it is a plain bulkhead to buy or cut.
        let off = rocket.bulkhead(id).copied().unwrap().with_cup(bowshock_model::Cup::Off);
        assert!(rocket.set_internal_kind(id, InternalKind::Bulkhead(off)));
        let all = needs(&rocket);
        assert!(matches!(all.iter().find(|n| n.part == id).unwrap().kind, NeedKind::Bulkhead { .. }));
    }
}
