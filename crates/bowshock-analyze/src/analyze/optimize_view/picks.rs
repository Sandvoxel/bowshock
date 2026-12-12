//! The pick lists of the variable rows and the dimensions a search may move.

use bowshock_app_core::refs::dim_quantity;
use bowshock_model::{Dim, FlightId, PartId, Rocket};
use bowshock_ui::units::Quantity;

use super::VarRow;

#[derive(Debug, Clone)]
pub(super) struct FlightChoice {
    pub(super) id: FlightId,
    pub(super) name: String,
}

impl PartialEq for FlightChoice {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl std::fmt::Display for FlightChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.name)
    }
}

#[derive(Debug, Clone)]
pub(super) struct PartChoice {
    pub(super) id: PartId,
    pub(super) label: String,
}

impl PartialEq for PartChoice {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl std::fmt::Display for PartChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone)]
pub(super) struct DimChoice {
    pub(super) dim: Dim,
    pub(super) label: String,
}

impl PartialEq for DimChoice {
    fn eq(&self, other: &Self) -> bool {
        self.dim == other.dim
    }
}

impl std::fmt::Display for DimChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// The dimensions a search may move: everything the direct-edit handles have, except a freeform vertex, the nose shape
/// parameter and an axial part's position (which is its place in the stack).
const DIMS: [Dim; 23] = [
    Dim::Length,
    Dim::Diameter,
    Dim::ForeDiameter,
    Dim::Wall,
    Dim::Position,
    Dim::Span,
    Dim::RootChord,
    Dim::TipChord,
    Dim::Sweep,
    Dim::Thickness,
    Dim::Cant,
    Dim::Angle,
    Dim::Gap,
    Dim::Height,
    Dim::InnerDiameter,
    Dim::Overhang,
    Dim::PackedLength,
    Dim::ShoulderLength,
    Dim::ShoulderDiameter,
    Dim::ShoulderThickness,
    Dim::ForeShoulderLength,
    Dim::ForeShoulderDiameter,
    Dim::ForeShoulderThickness,
];

/// The dimensions of part `id` a variable may be.
pub(super) fn eligible_dims(rocket: &Rocket, id: PartId) -> Vec<Dim> {
    let axial = rocket.part(id).is_some();
    let mut dims: Vec<Dim> = DIMS.iter().copied().filter(|&d| !(axial && d == Dim::Position) && rocket.dim(id, d).is_some()).collect();
    if rocket.dim(id, Dim::FilletRadius).is_some() {
        dims.push(Dim::FilletRadius);
    }
    dims
}

/// Every part that has a dimension to move, named (twins numbered).
pub(super) fn part_choices(rocket: &Rocket) -> Vec<PartChoice> {
    let ids: Vec<PartId> =
        rocket.parts().iter().map(|p| p.id).chain(rocket.radials().iter().map(|p| p.id)).chain(rocket.internals().iter().map(|p| p.id)).collect();
    let named: Vec<(PartId, String)> =
        ids.into_iter().filter(|&id| !eligible_dims(rocket, id).is_empty()).filter_map(|id| rocket.kind_of(id).map(|p| (id, p.name().to_string()))).collect();
    let mut seen: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    named
        .iter()
        .map(|(id, name)| {
            let total = named.iter().filter(|(_, n)| n == name).count();
            let k = seen.entry(name.clone()).and_modify(|k| *k += 1).or_insert(1);
            PartChoice { id: *id, label: if total > 1 { format!("{name} ({k})") } else { name.clone() } }
        })
        .collect()
}

/// A variable on `dim` of `part` with the default range: the current value ±25 %, within what the dimension may be.
pub(super) fn default_row(rocket: &Rocket, part: PartId, dim: Dim) -> Option<VarRow> {
    let current = rocket.dim(part, dim)?;
    let spread = if current.abs() < 1e-9 {
        if dim_quantity(dim) == Quantity::Angle {
            0.1
        } else {
            0.05
        }
    } else {
        0.25 * current.abs()
    };
    let limit = |x: f64| rocket.clamp_dim(part, dim, x).map_or(x, |c| c.0);
    Some(VarRow { part, dim, min: limit(current - spread), max: limit(current + spread), enabled: true })
}
