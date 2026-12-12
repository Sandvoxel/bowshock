//! The pick lists of the variable rows and the dimensions a search may move.

use bowshock_app_core::refs::dim_quantity;
use bowshock_model::snap::{FIN_STOCK_MM, MOTOR_DIAMETERS_MM, TUBE_LENGTHS_IN, TUBE_SIZES};
use bowshock_model::{Dim, FlightId, InternalKind, PartId, PartKind, PartRef, Rocket};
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

/// Extra HPR airframe outer diameters beyond `TUBE_SIZES`.
const EXTRA_HPR_DIAMETERS: [(&str, f64); 3] = [("2.6 in", 0.0660), ("5.5 in", 0.1397), ("6 in", 0.1524)];
/// Imperial fin-sheet thicknesses (m).
const FIN_SHEET_IN: [(&str, f64); 5] =
    [("1/16 in", 0.0254 / 16.0), ("3/32 in", 0.0254 * 3.0 / 32.0), ("1/8 in", 0.0254 / 8.0), ("3/16 in", 0.0254 * 3.0 / 16.0), ("1/4 in", 0.0254 / 4.0)];
/// Standard plywood thicknesses for internal rings and bulkheads (mm).
const PLY_STOCK_MM: [f64; 4] = [3.0, 6.0, 9.0, 12.0];

/// One discrete stock size entry (SI metres and display name).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct StockSize {
    pub(super) value: f64,
    pub(super) name: String,
}

fn push_unique(out: &mut Vec<StockSize>, value: f64, name: impl Into<String>, tol: f64) {
    if value.is_finite() && value > 0.0 && !out.iter().any(|s| (s.value - value).abs() <= tol) {
        out.push(StockSize { value, name: name.into() });
    }
}

/// All standard stock sizes applicable to `(part, dim)` sorted ascending, or empty if continuous-only.
pub(super) fn stock_catalog(rocket: &Rocket, part: PartId, dim: Dim) -> Vec<StockSize> {
    let Some(kind) = rocket.kind_of(part) else { return Vec::new() };
    let mut out = Vec::new();
    match (dim, kind) {
        (Dim::Diameter | Dim::ForeDiameter, PartRef::Axial(_)) => {
            for &(name, d) in &TUBE_SIZES {
                push_unique(&mut out, d, name, 2e-4);
            }
            for &(name, d) in &EXTRA_HPR_DIAMETERS {
                push_unique(&mut out, d, name, 2e-4);
            }
            for d in MOTOR_DIAMETERS_MM {
                push_unique(&mut out, d / 1000.0, format!("{d:.0} mm"), 2e-4);
            }
        }
        (Dim::Diameter, PartRef::Internal(p)) => {
            if let InternalKind::InnerTube { thickness, motor_mount: true, .. } = p.kind {
                for d in MOTOR_DIAMETERS_MM {
                    push_unique(&mut out, d / 1000.0 + 2.0 * thickness, format!("{d:.0} mm"), 2e-4);
                }
            }
            for &(name, d) in &TUBE_SIZES {
                push_unique(&mut out, d, name, 2e-4);
            }
            for &(name, d) in &EXTRA_HPR_DIAMETERS {
                push_unique(&mut out, d, name, 2e-4);
            }
            for d in MOTOR_DIAMETERS_MM {
                push_unique(&mut out, d / 1000.0, format!("{d:.0} mm"), 2e-4);
            }
        }
        (Dim::InnerDiameter, _) => {
            for d in MOTOR_DIAMETERS_MM {
                push_unique(&mut out, d / 1000.0, format!("{d:.0} mm"), 2e-4);
            }
            for &(name, d) in &TUBE_SIZES {
                push_unique(&mut out, d, name, 2e-4);
            }
            for &(name, d) in &EXTRA_HPR_DIAMETERS {
                push_unique(&mut out, d, name, 2e-4);
            }
        }
        (Dim::Thickness, PartRef::Radial(r)) if r.kind.is_fin() => {
            for t in FIN_STOCK_MM {
                let v = t / 1000.0;
                let label = FIN_SHEET_IN.iter().find(|(_, iv)| (iv - v).abs() <= 5e-5).map_or_else(|| format!("{t:.1} mm"), |(name, _)| (*name).to_string());
                push_unique(&mut out, v, label, 5e-5);
            }
            for &(name, t) in &FIN_SHEET_IN {
                push_unique(&mut out, t, name, 5e-5);
            }
        }
        (Dim::Thickness, PartRef::Internal(_)) => {
            for t in PLY_STOCK_MM {
                push_unique(&mut out, t / 1000.0, format!("{t:.0} mm ply"), 5e-5);
            }
        }
        (Dim::Length, PartRef::Axial(p)) if matches!(p.kind, PartKind::BodyTube { .. }) => {
            for n in TUBE_LENGTHS_IN {
                push_unique(&mut out, n * 0.0254, format!("{n:.0} in"), 2e-4);
            }
        }
        (Dim::Length, PartRef::Internal(p)) if matches!(p.kind, InternalKind::InnerTube { .. } | InternalKind::Coupler { .. }) => {
            for n in TUBE_LENGTHS_IN {
                push_unique(&mut out, n * 0.0254, format!("{n:.0} in"), 2e-4);
            }
        }
        _ => {}
    }
    out.sort_by(|a, b| a.value.total_cmp(&b.value));
    out
}

/// Stock sizes for `(part, dim)` falling inside `[min, max]`, sorted ascending.
pub(super) fn stock_choices(rocket: &Rocket, part: PartId, dim: Dim, min: f64, max: f64) -> Vec<StockSize> {
    const EPS: f64 = 1e-6;
    stock_catalog(rocket, part, dim).into_iter().filter(|s| s.value >= min - EPS && s.value <= max + EPS).collect()
}

/// Stock name for `value` if it matches a stock size of `(part, dim)` within tolerance.
pub(super) fn stock_label(rocket: &Rocket, part: PartId, dim: Dim, value: f64) -> Option<String> {
    let tol = if dim == Dim::Thickness { 5e-5 } else { 2e-4 };
    stock_catalog(rocket, part, dim)
        .into_iter()
        .filter(|s| (s.value - value).abs() <= tol)
        .min_by(|a, b| (a.value - value).abs().total_cmp(&(b.value - value).abs()))
        .map(|s| s.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyze::optimize::{self, Constraints, Event, Goal, Problem, Variable};
    use bowshock_app_core::flight::Spec;
    use bowshock_model::FieldRef;
    use bowshock_motors::MotorDb;
    use std::sync::atomic::AtomicBool;
    use std::sync::{Arc, Mutex};

    const EXAMPLE: &[u8] = include_bytes!("../../../../bowshock/assets/examples/hpr_l1_cert.bowshock");

    #[test]
    fn common_sizes_snaps_diameters_and_fin_thicknesses_within_range() {
        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let tube = rocket.parts().iter().find(|p| matches!(p.kind, PartKind::BodyTube { .. })).unwrap().id;
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).unwrap().id;

        let diams = stock_choices(&rocket, tube, Dim::Diameter, 0.065, 0.160);
        let diam_vals: Vec<f64> = diams.iter().map(|s| s.value).collect();
        assert!(diam_vals.windows(2).all(|w| w[0] < w[1]), "sorted ascending: {diam_vals:?}");
        assert!(diam_vals.iter().any(|&v| (v - 0.0660).abs() < 1e-4), "includes 2.6 in / BT-80");
        assert!(diam_vals.iter().any(|&v| (v - 0.0762).abs() < 1e-4), "includes 3 in");
        assert!(diam_vals.iter().any(|&v| (v - 0.1016).abs() < 1e-4), "includes 4 in");
        assert!(diam_vals.iter().any(|&v| (v - 0.1397).abs() < 1e-4), "includes 5.5 in");
        assert!(diam_vals.iter().any(|&v| (v - 0.1524).abs() < 1e-4), "includes 6 in");
        assert_eq!(stock_label(&rocket, tube, Dim::Diameter, 0.0762).as_deref(), Some("3 in"));

        let thicks = stock_choices(&rocket, fins, Dim::Thickness, 0.0015, 0.0065);
        let thick_vals: Vec<f64> = thicks.iter().map(|s| s.value).collect();
        assert_eq!(thick_vals.len(), 5, "1/16, 3/32, 1/8, 3/16, 1/4 in: {thicks:?}");
        assert_eq!(stock_label(&rocket, fins, Dim::Thickness, 0.0032).as_deref(), Some("1/8 in"));

        // End-to-end optimizer run with discrete fin thicknesses stays on exact stock sizes.
        let spec = Spec::of(&rocket.flights()[0]);
        let p = Problem {
            rocket,
            motors: Arc::new(MotorDb::bundled()),
            spec,
            variables: vec![Variable { field: FieldRef::new(fins, Dim::Thickness), min: 0.0015, max: 0.0065, choices: thick_vals.clone() }],
            goal: Goal::MaxApogee,
            constraints: Constraints::default(),
            max_evaluations: 20,
        };
        let evaluated = Mutex::new(Vec::new());
        let end = optimize::run(&p, &AtomicBool::new(false), &|e| {
            if let Event::Evaluated { values, .. } = e {
                evaluated.lock().unwrap().push(values[0]);
            }
        });
        let Event::Done { best, .. } = end else { panic!("{end:?}") };
        let evaluated = evaluated.into_inner().unwrap();
        assert!(!evaluated.is_empty());
        for v in evaluated.into_iter().chain(best) {
            assert!(thick_vals.iter().any(|&c| (c - v).abs() < 1e-9), "value {v} not in stock set {thick_vals:?}");
        }
    }

    #[test]
    fn continuous_fallback_when_no_stock_sizes_in_range_or_ineligible_dim() {
        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let tube = rocket.parts().iter().find(|p| matches!(p.kind, PartKind::BodyTube { .. })).unwrap().id;
        let fins = rocket.radials().iter().find(|r| r.kind.is_fin()).unwrap().id;
        let nose = rocket.parts()[0].id;

        // Fin span and nose length are continuous-only.
        assert!(stock_choices(&rocket, fins, Dim::Span, 0.03, 0.15).is_empty());
        assert!(stock_choices(&rocket, nose, Dim::Length, 0.10, 0.60).is_empty());
        // Diameter range strictly between stock sizes yields empty -> continuous fallback.
        let empty = stock_choices(&rocket, tube, Dim::Diameter, 0.080, 0.090);
        assert!(empty.is_empty(), "expected no stock diameters in 80–90 mm: {empty:?}");

        let v = Variable { field: FieldRef::new(tube, Dim::Diameter), min: 0.080, max: 0.090, choices: Vec::new() };
        assert!((v.resolve(0.3) - 0.083).abs() < 1e-12);
    }
}
