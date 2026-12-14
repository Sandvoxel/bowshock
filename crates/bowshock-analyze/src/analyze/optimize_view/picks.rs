//! The pick lists of the variable rows and the dimensions a search may move.

use super::VarRow;
use crate::analyze::optimize::Metrics;
use bowshock_app_core::refs::dim_quantity;
use bowshock_model::snap::{FIN_STOCK_MM, MOTOR_DIAMETERS_MM, TUBE_LENGTHS_IN, TUBE_SIZES};
use bowshock_model::{Dim, FlightId, InternalKind, MotorMount, MotorRef, NoseShape, PartId, PartKind, PartRef, Rocket};
use bowshock_motors::{Motor, MotorDb};
use bowshock_sim::from_model;
use bowshock_ui::units::Quantity;

/// The goals as the pick list names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalKind {
    MaxApogee,
    MinApogee,
    TargetApogee,
    MaxVelocity,
    MinVelocity,
    TargetMargin,
    MinLanding,
    MinMass,
}

impl GoalKind {
    pub(super) const ALL: [GoalKind; 8] = [
        GoalKind::MaxApogee,
        GoalKind::MinApogee,
        GoalKind::TargetApogee,
        GoalKind::MaxVelocity,
        GoalKind::MinVelocity,
        GoalKind::TargetMargin,
        GoalKind::MinLanding,
        GoalKind::MinMass,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            GoalKind::MaxApogee => "Maximize apogee",
            GoalKind::MinApogee => "Minimize apogee",
            GoalKind::TargetApogee => "Target apogee",
            GoalKind::MaxVelocity => "Maximize max speed",
            GoalKind::MinVelocity => "Minimize max speed",
            GoalKind::TargetMargin => "Target static margin",
            GoalKind::MinLanding => "Minimize landing distance",
            GoalKind::MinMass => "Minimize mass",
        }
    }

    pub(super) fn quantity(self) -> (Quantity, &'static str) {
        match self {
            GoalKind::MaxApogee | GoalKind::MinApogee | GoalKind::TargetApogee => (Quantity::Altitude, "Apogee"),
            GoalKind::MaxVelocity | GoalKind::MinVelocity => (Quantity::Velocity, "Max speed"),
            GoalKind::TargetMargin => (Quantity::Calibers, "Static margin"),
            GoalKind::MinLanding => (Quantity::Altitude, "Landing distance"),
            GoalKind::MinMass => (Quantity::Mass, "Liftoff mass"),
        }
    }

    pub(super) fn target(self) -> Option<(&'static str, Quantity)> {
        match self {
            GoalKind::TargetApogee => Some(("Apogee", Quantity::Altitude)),
            GoalKind::TargetMargin => Some(("Margin", Quantity::Scalar)),
            _ => None,
        }
    }
}

impl std::fmt::Display for GoalKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// The constraints, in the order of [`super::State::limits`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    MinMargin,
    MaxMargin,
    MinRailExit,
    MaxMach,
    MinFlutter,
    MaxApogee,
}

impl Limit {
    pub(super) const ALL: [Limit; 6] = [Limit::MinMargin, Limit::MinFlutter, Limit::MinRailExit, Limit::MaxMargin, Limit::MaxMach, Limit::MaxApogee];

    pub(super) fn name(self) -> &'static str {
        match self {
            Limit::MinMargin => "Min margin",
            Limit::MaxMargin => "Max margin",
            Limit::MinRailExit => "Min rail exit",
            Limit::MaxMach => "Max Mach",
            Limit::MinFlutter => "Min flutter",
            Limit::MaxApogee => "Max apogee",
        }
    }

    pub(super) fn quantity(self) -> Quantity {
        match self {
            Limit::MinMargin | Limit::MaxMargin => Quantity::Calibers,
            Limit::MinRailExit => Quantity::Velocity,
            Limit::MaxApogee => Quantity::Altitude,
            _ => Quantity::Scalar,
        }
    }

    pub(super) fn measured(self, m: &Metrics) -> Option<f64> {
        match self {
            Limit::MinMargin | Limit::MaxMargin => Some(m.margin),
            Limit::MinRailExit => Some(m.rail_exit),
            Limit::MaxMach => Some(m.max_mach),
            Limit::MinFlutter => m.flutter_margin,
            Limit::MaxApogee => Some(m.apogee),
        }
    }

    pub(super) fn holds(self, measured: f64, limit: f64) -> bool {
        match self {
            Limit::MinMargin | Limit::MinRailExit | Limit::MinFlutter => measured >= limit,
            Limit::MaxMargin | Limit::MaxMach | Limit::MaxApogee => measured <= limit,
        }
    }

    pub(super) fn default_value(self) -> f64 {
        match self {
            Limit::MinMargin => 1.0,
            Limit::MaxMargin => 3.0,
            Limit::MinRailExit => 15.0,
            Limit::MaxMach => 0.9,
            Limit::MinFlutter => bowshock_app_core::checks::FLUTTER_MIN_MARGIN,
            Limit::MaxApogee => 1500.0,
        }
    }
}

/// Impulse-class band filter for motor optimization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ImpulseFilter {
    #[default]
    All,
    AG,
    HJ,
    KL,
    MPlus,
}

impl ImpulseFilter {
    pub const ALL: [ImpulseFilter; 5] = [ImpulseFilter::All, ImpulseFilter::AG, ImpulseFilter::HJ, ImpulseFilter::KL, ImpulseFilter::MPlus];

    pub fn label(self) -> &'static str {
        match self {
            ImpulseFilter::All => "All",
            ImpulseFilter::AG => "A–G",
            ImpulseFilter::HJ => "H–J",
            ImpulseFilter::KL => "K–L",
            ImpulseFilter::MPlus => "M+",
        }
    }

    pub fn matches(self, class: char) -> bool {
        let c = class.to_ascii_uppercase();
        match self {
            ImpulseFilter::All => true,
            ImpulseFilter::AG => ('A'..='G').contains(&c),
            ImpulseFilter::HJ => ('H'..='J').contains(&c),
            ImpulseFilter::KL => ('K'..='L').contains(&c),
            ImpulseFilter::MPlus => c >= 'M',
        }
    }
}

impl std::fmt::Display for ImpulseFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// Motors from `db` that physically fit `mount` (bore within 0.5 mm, else up to 2.5 mm clearance) and length within `mount.room()`.
pub(super) fn mount_motors<'a>(db: &'a MotorDb, mount: &MotorMount) -> Vec<&'a Motor> {
    let mut fits: Vec<&Motor> = db.fitting(mount.inner_diameter, Some(mount.room())).collect();
    if fits.is_empty() {
        fits = db
            .motors
            .iter()
            .filter(|m| m.diameter <= mount.inner_diameter + 0.0005 && mount.inner_diameter - m.diameter <= 0.0025 && m.length <= mount.room() + 1e-9)
            .collect();
    }
    fits.retain(|m| !m.points.is_empty() && m.total_impulse() > 0.0);
    fits
}

/// Longest motor length that fits `mount` without encroaching on recovery hardware or other internals ahead of the mount.
pub(super) fn clear_motor_room(rocket: &Rocket, mount: &MotorMount) -> f64 {
    let mut room = mount.room();
    for p in rocket.internals() {
        if p.id == mount.id {
            continue;
        }
        let Some(fore) = rocket.part_station(p.id) else { continue };
        let aft = fore + p.kind.extent();
        if aft <= mount.fore_station + 1e-6 {
            room = room.min((mount.motor_aft_station - aft).max(0.0));
        }
    }
    room.max(mount.length + mount.overhang - mount.blocked)
}

/// Candidate motors fitting `mount` (and clear of recovery hardware / forward internals) and passing `filter`, deduplicated and sorted by total impulse.
pub(super) fn fitting_motors(rocket: &Rocket, db: &MotorDb, mount: &MotorMount, filter: ImpulseFilter) -> Vec<MotorRef> {
    let max_len = clear_motor_room(rocket, mount);
    let mut fits: Vec<&Motor> = mount_motors(db, mount).into_iter().filter(|m| m.length <= max_len + 1e-9 && filter.matches(m.impulse_class())).collect();
    fits.sort_by(|a, b| {
        a.total_impulse().total_cmp(&b.total_impulse()).then_with(|| a.discontinued().cmp(&b.discontinued())).then_with(|| a.designation.cmp(&b.designation))
    });
    let mut seen: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
    fits.into_iter().filter(|m| seen.insert((m.designation.to_ascii_uppercase(), m.manufacturer.to_ascii_uppercase()))).map(from_model::motor_ref).collect()
}

/// Primary nose cone part of `rocket` (its id and current profile), if any.
pub(super) fn nose_cone_of(rocket: &Rocket) -> Option<(PartId, NoseShape)> {
    rocket.parts().iter().find_map(|p| match p.kind {
        PartKind::NoseCone { shape, .. } => Some((p.id, shape)),
        _ => None,
    })
}

/// Display label for a nose cone shape (shows non-default parameter when custom).
pub(super) fn nose_shape_label(shape: NoseShape) -> String {
    match shape {
        NoseShape::PowerSeries(n) if (n - 0.5).abs() > 1e-6 => format!("Power series ({n:.2})"),
        NoseShape::Haack(c) if (c - 1.0 / 3.0).abs() > 1e-6 => format!("Haack ({c:.2})"),
        _ => shape.name().to_string(),
    }
}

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

/// Stock name for `value` if it matches a size in the run's catalogue within tolerance.
pub(super) fn stock_label(sizes: &[StockSize], dim: Dim, value: f64) -> Option<&str> {
    let tol = if dim == Dim::Thickness { 5e-5 } else { 2e-4 };
    sizes.iter().filter(|s| (s.value - value).abs() <= tol).min_by(|a, b| (a.value - value).abs().total_cmp(&(b.value - value).abs())).map(|s| s.name.as_str())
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
        assert_eq!(stock_label(&diams, Dim::Diameter, 0.0762), Some("3 in"));

        let thicks = stock_choices(&rocket, fins, Dim::Thickness, 0.0015, 0.0065);
        let thick_vals: Vec<f64> = thicks.iter().map(|s| s.value).collect();
        assert_eq!(thick_vals.len(), 5, "1/16, 3/32, 1/8, 3/16, 1/4 in: {thicks:?}");
        assert_eq!(stock_label(&thicks, Dim::Thickness, 0.0032), Some("1/8 in"));

        // End-to-end optimizer run with discrete fin thicknesses stays on exact stock sizes.
        let spec = Spec::of(&rocket.flights()[0]);
        let p = Problem {
            rocket,
            motors: Arc::new(MotorDb::bundled()),
            spec,
            variables: vec![Variable { field: FieldRef::new(fins, Dim::Thickness), min: 0.0015, max: 0.0065, choices: thick_vals.clone() }],
            motor_search: None,
            nose_shape: None,
            goal: Goal::MaxApogee,
            constraints: Constraints::default(),
            max_evaluations: 20,
            mode: optimize::Mode::Best,
            robust: None,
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

    #[test]
    fn motor_only_apply_updates_config_motor_in_one_undo_step() {
        use crate::analyze::optimize_view::{End, Msg, State};
        use bowshock_app_core::{document::Document, worker, Ctx};

        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let before = rocket.clone();
        let mount = bowshock_app_core::flight::first_mount_of(&rocket).unwrap();
        let config = rocket.active_config_id();
        let start_motor = rocket.configuration(config).unwrap().slot(mount.id).unwrap().motor.clone().unwrap();

        let mut ctx = Ctx::new();
        ctx.doc = Document::new(rocket);
        let mut state = State::new();
        state.evaluations = 25;
        state.sync(&ctx);
        for i in 0..state.variables.len() {
            let _ = state.update(Msg::ToggleVariable(i, false), &mut ctx);
        }
        let _ = state.update(Msg::OptimizeMotor(true), &mut ctx);
        let _ = state.update(Msg::ImpulseFilter(ImpulseFilter::HJ), &mut ctx);

        let problem = state.prepare(&ctx).expect("motor-only problem prepares cleanly");
        assert!(problem.variables.is_empty());
        let ms = problem.motor_search.as_ref().expect("motor_search populated");
        assert!(!ms.choices.is_empty(), "H–J fitting motors exist for 38 mm mount");
        let serial = state.serial;
        let (_task, stream) = worker::spawn_iter(serial, Vec::new(), |_, e: Event| e);
        state.begin(&problem, stream, &ctx);
        let events = Mutex::new(Vec::new());
        let end = optimize::run(&problem, &AtomicBool::new(false), &|e| events.lock().unwrap().push(e));
        for e in events.into_inner().unwrap() {
            state.event(serial, e, &mut ctx);
        }
        state.event(serial, end, &mut ctx);

        let run = state.run.as_ref().unwrap();
        assert!(matches!(run.end, Some(End::Done { .. })));
        let best = run.best().unwrap();
        let base = run.baseline().unwrap();
        let best_motor = best.motor.as_ref().expect("best row carries winning motor");
        assert!(best.metrics.unwrap().apogee > base.metrics.unwrap().apogee);
        assert_ne!(best_motor.designation, start_motor.designation);

        let sections = state.readout(&ctx);
        let motor_row = sections.iter().flat_map(|s| &s.rows).find(|r| r.label == "Motor").expect("Motor diff row");
        assert_eq!(motor_row.value, best_motor.designation);
        assert_eq!(motor_row.share.as_deref(), Some(format!("{} →", start_motor.designation).as_str()));

        let best_ref = best_motor.clone();
        let _ = state.update(Msg::Apply, &mut ctx);
        assert_eq!(ctx.doc.undo_label(), Some("Apply optimization"));
        let applied = ctx.doc.rocket().configuration(config).unwrap().slot(mount.id).unwrap().motor.as_ref().unwrap();
        assert_eq!(applied.designation, best_ref.designation);

        assert_eq!(ctx.doc.undo().as_deref(), Some("Apply optimization"));
        assert_eq!(ctx.doc.rocket(), &before, "one undo restores original motor and design");
    }

    #[test]
    fn joint_motor_and_geometry_optimizes_both_and_filters_impulse_classes() {
        use crate::analyze::optimize_view::{Msg, State};
        use bowshock_app_core::{document::Document, worker, Ctx};

        let rocket = Rocket::from_bytes(EXAMPLE).unwrap();
        let before = rocket.clone();
        let mount = bowshock_app_core::flight::first_mount_of(&rocket).unwrap();
        let db = MotorDb::bundled();
        let hj = fitting_motors(&rocket, &db, &mount, ImpulseFilter::HJ);
        let ag = fitting_motors(&rocket, &db, &mount, ImpulseFilter::AG);
        let mplus = fitting_motors(&rocket, &db, &mount, ImpulseFilter::MPlus);
        assert!(!hj.is_empty() && mplus.is_empty(), "38 mm mount has H–J motors and no M+ motors");
        assert!(hj.iter().all(|r| ImpulseFilter::HJ.matches(from_model::find_motor(&db, r).unwrap().impulse_class())));
        assert!(ag.iter().all(|r| ImpulseFilter::AG.matches(from_model::find_motor(&db, r).unwrap().impulse_class())));

        let mut ctx = Ctx::new();
        ctx.doc = Document::new(rocket);
        let mut state = State::new();
        state.evaluations = 25;
        state.sync(&ctx);
        for i in 1..state.variables.len() {
            let _ = state.update(Msg::ToggleVariable(i, false), &mut ctx);
        }
        let _ = state.update(Msg::OptimizeMotor(true), &mut ctx);
        let _ = state.update(Msg::ImpulseFilter(ImpulseFilter::HJ), &mut ctx);
        let problem = state.prepare(&ctx).unwrap();
        assert_eq!(problem.variables.len(), 1);
        assert!(problem.motor_search.is_some());
        let serial = state.serial;
        let (_task, stream) = worker::spawn_iter(serial, Vec::new(), |_, e: Event| e);
        state.begin(&problem, stream, &ctx);
        let events = Mutex::new(Vec::new());
        let end = optimize::run(&problem, &AtomicBool::new(false), &|e| events.lock().unwrap().push(e));
        for e in events.into_inner().unwrap() {
            state.event(serial, e, &mut ctx);
        }
        state.event(serial, end, &mut ctx);
        let run = state.run.as_ref().unwrap();
        assert!(run.rows.iter().any(|r| r.stage == optimize::Stage::Polish));
        assert!(run.best().and_then(|b| b.motor.as_ref()).is_some());
        let _ = state.update(Msg::Apply, &mut ctx);
        assert_eq!(ctx.doc.undo_label(), Some("Apply optimization"));
        assert_eq!(ctx.doc.undo().as_deref(), Some("Apply optimization"));
        assert_eq!(ctx.doc.rocket(), &before);
    }
}
