//! Display words for requirements, lengths, money and cut plans.

use super::*;

pub(super) fn chosen_id(choice: &Choice) -> Option<String> {
    choice.inventory.map(owned_id).or_else(|| choice.product.clone())
}

/// A length in the display unit, without the unit.
pub(super) fn len(m: f64, u: UnitSystem) -> String {
    units::len(m, u)
}

/// The display name of a material key.
pub(super) fn material_name(key: &str) -> String {
    MaterialId::from_key(key).map_or_else(|| key.replace('_', " "), |m| m.name().to_string())
}

/// The one-line requirement of a part: `Ø76.2 × 457.2 mm · Kraft phenolic`.
pub(super) fn requirement(kind: &NeedKind, u: UnitSystem) -> String {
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
pub(super) fn kind_line(need: &Need, rocket: &Rocket) -> String {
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
pub(super) fn system_of(rocket: &Rocket, id: PartId) -> System {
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

pub(super) fn money(v: f64) -> String {
    format!("${v:.2}")
}

/// `2 × 914.4` for a cut plan.
pub(super) fn cut_words(plan: &bowshock_parts::cutting::CutPlan, u: UnitSystem) -> String {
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
pub(super) fn signed_len(diff: f64, u: UnitSystem) -> Option<String> {
    let unit = Quantity::Length.unit_for(u);
    let v = unit.from_si(diff);
    (v.abs() >= 0.5 * 10f64.powi(-(unit.decimals.min(1) as i32)))
        .then(|| format!("{}{:.*}", if v > 0.0 { "+" } else { "\u{2212}" }, unit.decimals.min(1), v.abs()))
}

/// A signed mass in the display unit, without the unit: `+12`, `−13.4`.
pub(super) fn signed_mass(kg: f64, u: UnitSystem) -> String {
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
pub(super) fn delta_title(what: &str) -> &'static str {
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
pub(super) fn dim_of(p: &CatalogPart, what: &str) -> Option<f64> {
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
