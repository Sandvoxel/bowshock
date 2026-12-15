//! Display units, number formatting and quantity-expression parsing. The app computes in SI; this module alone converts
//! to and from display units and parses typed values (`2*38`, `3in`, `1' 2"`, `{id}` references).

mod expr;

#[cfg(test)]
pub use expr::refs;
pub use expr::{eval, formula_kind, formula_text, parse_expr, parse_formula, parse_quantity, EvalError, Expr, Op, ParseError};

/// Physical quantities the UI edits and displays. SI bases: m, kg, rad, m/s, m/s², N, N·s, kg/m³, m², s, K, m (roughness,
/// altitude); percentage and calibers are ratios.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Quantity {
    /// Lengths (m).
    Length,
    /// Masses (kg).
    Mass,
    /// Plane angles (rad).
    Angle,
    /// Speeds (m/s).
    Velocity,
    /// Accelerations (m/s²).
    Acceleration,
    /// Forces (N).
    Force,
    /// Impulses (N·s).
    Impulse,
    /// Mass densities (kg/m³).
    Density,
    /// Areas (m²).
    Area,
    /// Durations (s).
    Time,
    /// Absolute temperatures (K).
    Temperature,
    /// Surface roughness heights (m).
    Roughness,
    /// Altitudes above the launch site or sea level (m).
    Altitude,
    /// Pressures (Pa).
    Pressure,
    /// Ratios shown as percentages (1.0 = 100 %).
    Percentage,
    /// Lengths in units of body diameter (dimensionless ratio).
    Calibers,
    /// A plain number with no physical unit (drag coefficient, counts, exponents).
    Scalar,
    /// A whole number (pin count, line count, run count): shown and committed as an integer, scrubbed in steps of one.
    Count,
}

/// A display unit of a quantity: `si = value * to_si + offset`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unit {
    /// Text shown next to the number.
    pub symbol: &'static str,
    /// Size of one display unit in SI.
    pub to_si: f64,
    /// SI value of display zero (non-zero only for temperatures).
    pub offset: f64,
    /// Most decimals shown: a value typed more finely than [`coarse`](Self::coarse) keeps up to this many.
    pub decimals: usize,
    /// Decimals a value is always shown with, and the size of a scrub step (`10^-coarse`).
    pub coarse: usize,
}

impl Unit {
    /// Converts an SI value to this unit.
    #[allow(clippy::wrong_self_convention)]
    pub fn from_si(&self, si: f64) -> f64 {
        (si - self.offset) / self.to_si
    }

    /// Converts a value shown in this unit to SI.
    #[allow(clippy::wrong_self_convention)]
    pub fn to_si(&self, shown: f64) -> f64 {
        shown * self.to_si + self.offset
    }

    /// One scrub step in display units: `10^-coarse`.
    pub fn step(&self) -> f64 {
        10f64.powi(-(self.coarse.min(self.decimals) as i32))
    }
}

/// A group of quantities sharing one unit choice in a [`UnitSystem`] (a row of the custom-units panel). Areas and roughness
/// follow the length pick; angle (°) and time (s) are fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// Part dimensions and stations: mm, cm, m, in, ft.
    Length,
    /// Masses: g, kg, oz, lb.
    Mass,
    /// Speeds: m/s, km/h, ft/s, mph.
    Velocity,
    /// Accelerations: g, m/s², ft/s².
    Acceleration,
    /// Forces: N, lbf.
    Force,
    /// Impulses: N·s, lbf·s.
    Impulse,
    /// Pressures: kPa, psi.
    Pressure,
    /// Densities: kg/m³, g/cm³, lb/ft³.
    Density,
    /// Temperatures: °C, K, °F.
    Temperature,
    /// Altitude and ground distance: m, ft, km, mi.
    Distance,
}

impl Family {
    /// Every family, in panel order.
    pub const ALL: [Family; 10] = [
        Family::Length,
        Family::Mass,
        Family::Velocity,
        Family::Acceleration,
        Family::Force,
        Family::Impulse,
        Family::Pressure,
        Family::Density,
        Family::Temperature,
        Family::Distance,
    ];

    /// The quantity whose unit list the family picks from.
    pub fn quantity(self) -> Quantity {
        match self {
            Family::Length => Quantity::Length,
            Family::Mass => Quantity::Mass,
            Family::Velocity => Quantity::Velocity,
            Family::Acceleration => Quantity::Acceleration,
            Family::Force => Quantity::Force,
            Family::Impulse => Quantity::Impulse,
            Family::Pressure => Quantity::Pressure,
            Family::Density => Quantity::Density,
            Family::Temperature => Quantity::Temperature,
            Family::Distance => Quantity::Altitude,
        }
    }

    /// The panel row's name.
    pub fn label(self) -> &'static str {
        match self {
            Family::Length => "Length",
            Family::Mass => "Mass",
            Family::Velocity => "Speed",
            Family::Acceleration => "Acceleration",
            Family::Force => "Force",
            Family::Impulse => "Impulse",
            Family::Pressure => "Pressure",
            Family::Density => "Density",
            Family::Temperature => "Temperature",
            Family::Distance => "Altitude",
        }
    }

    /// The key the family is stored under in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Family::Length => "length",
            Family::Mass => "mass",
            Family::Velocity => "velocity",
            Family::Acceleration => "acceleration",
            Family::Force => "force",
            Family::Impulse => "impulse",
            Family::Pressure => "pressure",
            Family::Density => "density",
            Family::Temperature => "temperature",
            Family::Distance => "distance",
        }
    }
}

/// The display units: one unit per [`Family`], as indices into [`Quantity::units`] in [`Family::ALL`] order. A small `Copy` value;
/// [`UnitSystem::PRESETS`] are the named presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UnitSystem {
    picks: [u8; 10],
}

impl Default for UnitSystem {
    fn default() -> Self {
        UnitSystem::MM_G_S
    }
}

impl UnitSystem {
    /// Millimetres, grams, seconds (the default).
    pub const MM_G_S: UnitSystem = UnitSystem { picks: [0, 0, 0, 0, 0, 0, 0, 1, 0, 0] };
    /// Centimetres, grams, seconds.
    pub const CM_G_S: UnitSystem = UnitSystem { picks: [1, 0, 0, 0, 0, 0, 0, 1, 0, 0] };
    /// Metres, kilograms, seconds (SI: acceleration in m/s²).
    pub const M_KG_S: UnitSystem = UnitSystem { picks: [2, 1, 0, 1, 0, 0, 0, 0, 0, 0] };
    /// Inches, ounces, seconds (feet per second, lbf, psi, °F).
    pub const IN_OZ_S: UnitSystem = UnitSystem { picks: [3, 2, 2, 0, 1, 1, 1, 2, 2, 1] };
    /// Feet, pounds, seconds (as [`UnitSystem::IN_OZ_S`]).
    pub const FT_LB_S: UnitSystem = UnitSystem { picks: [4, 3, 2, 0, 1, 1, 1, 2, 2, 1] };

    /// The named sets, in selector order.
    pub const PRESETS: [UnitSystem; 5] = [UnitSystem::MM_G_S, UnitSystem::CM_G_S, UnitSystem::M_KG_S, UnitSystem::IN_OZ_S, UnitSystem::FT_LB_S];

    /// The short name of a preset (`"mm · g · s"`), `None` for a custom mix.
    pub fn preset(self) -> Option<&'static str> {
        const NAMES: [&str; 5] = ["mm · g · s", "cm · g · s", "m · kg · s", "in · oz · s", "ft · lb · s"];
        UnitSystem::PRESETS.iter().position(|p| *p == self).map(|i| NAMES[i])
    }

    /// Selector label: a preset's name, else `length · mass · s` of the custom mix (`"in · kg · s"`).
    pub fn label(self) -> String {
        match self.preset() {
            Some(name) => name.to_string(),
            None => format!("{} · {} · s", self.unit(Family::Length).symbol, self.unit(Family::Mass).symbol),
        }
    }

    fn index(self, family: Family) -> usize {
        let units = family.quantity().units();
        usize::from(self.picks[family as usize]).min(units.len() - 1)
    }

    /// The unit this set gives `family`.
    pub fn unit(self, family: Family) -> &'static Unit {
        &family.quantity().units()[self.index(family)]
    }

    /// This set with `family` shown in the unit with `symbol`; unchanged when the family has no such unit.
    pub fn with(mut self, family: Family, symbol: &str) -> UnitSystem {
        if let Some(i) = family.quantity().units().iter().position(|u| u.symbol == symbol) {
            self.picks[family as usize] = i as u8;
        }
        self
    }

    /// `(settings key, unit symbol)` for every family, for the settings file.
    pub fn symbols(self) -> Vec<(&'static str, &'static str)> {
        Family::ALL.iter().map(|f| (f.key(), self.unit(*f).symbol)).collect()
    }

    /// The set a settings file describes: the default set with each known `(key, symbol)` applied; unknown keys and symbols
    /// are ignored.
    pub fn from_symbols<'a>(pairs: impl IntoIterator<Item = (&'a str, &'a str)>) -> UnitSystem {
        let mut set = UnitSystem::default();
        for (key, symbol) in pairs {
            if let Some(family) = Family::ALL.iter().find(|f| f.key() == key) {
                set = set.with(*family, symbol);
            }
        }
        set
    }
}

// Exact definitions: 1 in = 25.4 mm, 1 ft = 0.3048 m, 1 lb = 0.45359237 kg, 1 oz = lb/16 = 0.028349523125 kg,
// g0 = 9.80665 m/s², 1 lbf = lb * g0 = 4.4482216152605 N, 1 mil = 0.001 in = 25.4 µm, K = (F + 459.67) * 5/9.
const INCH: f64 = 0.0254;
const FOOT: f64 = 0.3048;
const POUND: f64 = 0.45359237;
const OUNCE: f64 = 0.028349523125;
const G0: f64 = 9.80665;
const LBF: f64 = 4.4482216152605;

const fn unit(symbol: &'static str, to_si: f64, decimals: usize) -> Unit {
    Unit { symbol, to_si, offset: 0.0, decimals, coarse: decimals }
}

/// A unit shown with `coarse` decimals and scrubbed in steps of that size, keeping up to `decimals` for a value typed finer.
const fn fine(symbol: &'static str, to_si: f64, coarse: usize, decimals: usize) -> Unit {
    Unit { symbol, to_si, offset: 0.0, decimals, coarse }
}

// Lengths drag in about 0.1–3 mm and masses in about 0.1–5 g: finer than anyone builds or weighs to, never thousandths of an inch.
static LENGTH: [Unit; 5] = [fine("mm", 0.001, 1, 2), fine("cm", 0.01, 2, 3), fine("m", 1.0, 3, 4), fine("in", INCH, 2, 3), fine("ft", FOOT, 2, 4)];
static MASS: [Unit; 4] = [unit("g", 0.001, 1), unit("kg", 1.0, 3), unit("oz", OUNCE, 2), fine("lb", POUND, 2, 3)];
static ANGLE: [Unit; 2] = [unit("°", std::f64::consts::PI / 180.0, 1), unit("rad", 1.0, 3)];
static VELOCITY: [Unit; 4] = [unit("m/s", 1.0, 1), unit("km/h", 1.0 / 3.6, 1), unit("ft/s", FOOT, 1), unit("mph", 1609.344 / 3600.0, 1)];
static ACCELERATION: [Unit; 3] = [unit("g", G0, 2), unit("m/s²", 1.0, 2), unit("ft/s²", FOOT, 2)];
static FORCE: [Unit; 2] = [unit("N", 1.0, 2), unit("lbf", LBF, 2)];
static IMPULSE: [Unit; 2] = [unit("N·s", 1.0, 2), unit("lbf·s", LBF, 2)];
static DENSITY: [Unit; 3] = [unit("kg/m³", 1.0, 0), unit("g/cm³", 1000.0, 3), unit("lb/ft³", POUND / (FOOT * FOOT * FOOT), 1)];
static AREA: [Unit; 4] = [unit("mm²", 1e-6, 1), unit("cm²", 1e-4, 2), unit("m²", 1.0, 4), unit("in²", INCH * INCH, 3)];
static TIME: [Unit; 3] = [unit("s", 1.0, 2), unit("ms", 0.001, 1), unit("min", 60.0, 2)];
static TEMPERATURE: [Unit; 3] = [
    Unit { symbol: "°C", to_si: 1.0, offset: 273.15, decimals: 1, coarse: 1 },
    Unit { symbol: "K", to_si: 1.0, offset: 0.0, decimals: 1, coarse: 1 },
    Unit { symbol: "°F", to_si: 5.0 / 9.0, offset: 459.67 * 5.0 / 9.0, decimals: 1, coarse: 1 },
];
static ROUGHNESS: [Unit; 2] = [unit("µm", 1e-6, 1), unit("mil", 25.4e-6, 2)];
static ALTITUDE: [Unit; 4] = [unit("m", 1.0, 0), unit("ft", FOOT, 0), unit("km", 1000.0, 3), unit("mi", 1609.344, 3)];
static PERCENTAGE: [Unit; 1] = [unit("%", 0.01, 1)];
static CALIBERS: [Unit; 1] = [unit("cal", 1.0, 2)];
static SCALAR: [Unit; 1] = [unit("·", 1.0, 2)];
static COUNT: [Unit; 1] = [unit("·", 1.0, 0)];
static PRESSURE: [Unit; 2] = [unit("kPa", 1000.0, 2), unit("psi", 6_894.757_293_168, 2)];

/// The number of [`Quantity`] variants (the size of the per-quantity override table).
const QUANTITY_COUNT: usize = Quantity::Count as usize + 1;

thread_local! {
    /// The unit the user picked for a quantity across the whole project (right-click on a unit chip), by `Quantity as usize`.
    static OVERRIDES: std::cell::RefCell<[Option<&'static Unit>; QUANTITY_COUNT]> = const { std::cell::RefCell::new([None; QUANTITY_COUNT]) };
}

/// Makes `unit` the display unit of `quantity` everywhere ([`Quantity::unit_for`] and so every field, readout and label).
pub fn set_unit_override(quantity: Quantity, unit: &'static Unit) {
    OVERRIDES.with(|o| o.borrow_mut()[quantity as usize] = Some(unit));
}

/// Forgets every project-wide unit choice (the unit system select was changed).
pub fn clear_unit_overrides() {
    OVERRIDES.with(|o| *o.borrow_mut() = [None; QUANTITY_COUNT]);
}

impl Quantity {
    /// All selectable units, in click-cycle order; the first is the most common.
    pub fn units(self) -> &'static [Unit] {
        match self {
            Quantity::Length => &LENGTH,
            Quantity::Mass => &MASS,
            Quantity::Angle => &ANGLE,
            Quantity::Velocity => &VELOCITY,
            Quantity::Acceleration => &ACCELERATION,
            Quantity::Force => &FORCE,
            Quantity::Impulse => &IMPULSE,
            Quantity::Density => &DENSITY,
            Quantity::Area => &AREA,
            Quantity::Time => &TIME,
            Quantity::Temperature => &TEMPERATURE,
            Quantity::Roughness => &ROUGHNESS,
            Quantity::Altitude => &ALTITUDE,
            Quantity::Pressure => &PRESSURE,
            Quantity::Percentage => &PERCENTAGE,
            Quantity::Calibers => &CALIBERS,
            Quantity::Scalar => &SCALAR,
            Quantity::Count => &COUNT,
        }
    }

    /// The unit this quantity uses in `system`, unless the user chose one for the whole project ([`set_unit_override`]).
    /// Angle is always degrees, time seconds.
    pub fn unit_for(self, system: UnitSystem) -> &'static Unit {
        if let Some(unit) = OVERRIDES.with(|o| o.borrow()[self as usize]) {
            return unit;
        }
        self.system_unit(system)
    }

    /// The unit `system` gives this quantity, ignoring any project-wide choice. Areas follow the length unit and roughness is µm
    /// (mil for inches and feet); other quantities use their [`Family`] pick.
    pub fn system_unit(self, system: UnitSystem) -> &'static Unit {
        let units = self.units();
        let index = match self {
            Quantity::Area => [0, 1, 2, 3, 3][system.index(Family::Length)],
            Quantity::Roughness => usize::from(system.index(Family::Length) >= 3),
            Quantity::Angle | Quantity::Time | Quantity::Percentage | Quantity::Calibers | Quantity::Scalar | Quantity::Count => 0,
            _ => self.family().map_or(0, |f| system.index(f)),
        };
        &units[index.min(units.len() - 1)]
    }

    /// The family whose unit pick this quantity follows directly, `None` for those that follow another family or have a
    /// single unit.
    pub fn family(self) -> Option<Family> {
        Some(match self {
            Quantity::Length => Family::Length,
            Quantity::Mass => Family::Mass,
            Quantity::Velocity => Family::Velocity,
            Quantity::Acceleration => Family::Acceleration,
            Quantity::Force => Family::Force,
            Quantity::Impulse => Family::Impulse,
            Quantity::Pressure => Family::Pressure,
            Quantity::Density => Family::Density,
            Quantity::Temperature => Family::Temperature,
            Quantity::Altitude => Family::Distance,
            _ => return None,
        })
    }

    /// Position of `unit` in [`Quantity::units`] (matched by symbol), or 0 if it is not one of this quantity's units.
    pub fn unit_index(self, unit: &Unit) -> usize {
        self.units().iter().position(|u| u.symbol == unit.symbol).unwrap_or(0)
    }

    /// The next unit in the click cycle, wrapping around after the last.
    pub fn next_unit(self, current: &Unit) -> &'static Unit {
        let units = self.units();
        &units[(self.unit_index(current) + 1) % units.len()]
    }

    /// Extra spellings accepted as unit suffixes, as `(text, index into units())`. Unit symbols are always accepted.
    fn aliases(self) -> &'static [(&'static str, usize)] {
        match self {
            Quantity::Length => &[("\"", 3), ("″", 3), ("inch", 3), ("inches", 3), ("'", 4), ("′", 4), ("foot", 4), ("feet", 4)],
            Quantity::Mass => &[("lbs", 3), ("gram", 0), ("grams", 0)],
            Quantity::Angle => &[("°", 0), ("deg", 0), ("degrees", 0), ("radian", 1), ("radians", 1)],
            Quantity::Velocity => &[("kph", 1), ("kmh", 1), ("fps", 2)],
            Quantity::Acceleration => &[("m/s2", 1), ("ft/s2", 2)],
            Quantity::Force => &[],
            Quantity::Impulse => &[("Ns", 0), ("lbfs", 1)],
            Quantity::Density => &[("kg/m3", 0), ("g/cm3", 1), ("lb/ft3", 2), ("lbs/ft3", 2)],
            Quantity::Area => &[("mm2", 0), ("cm2", 1), ("m2", 2), ("in2", 3)],
            Quantity::Time => &[("sec", 0), ("secs", 0)],
            Quantity::Temperature => &[("C", 0), ("F", 2), ("degC", 0), ("degF", 2)],
            Quantity::Roughness => &[("um", 0), ("μm", 0), ("mils", 1)],
            Quantity::Altitude => &[("feet", 1), ("foot", 1), ("mile", 3), ("miles", 3)],
            Quantity::Pressure => &[("kpa", 0), ("PSI", 1)],
            Quantity::Percentage => &[("pct", 0)],
            Quantity::Calibers => &[("cals", 0), ("caliber", 0), ("calibers", 0)],
            Quantity::Scalar | Quantity::Count => &[],
        }
    }
}

/// Formats an SI value in the unit the quantity uses in `system`: `("152.40", "mm")`. Values that round to zero print
/// without a sign; non-finite values print as `"—"`.
pub fn format(value_si: f64, quantity: Quantity, system: &UnitSystem) -> (String, &'static str) {
    let unit = quantity.unit_for(*system);
    (format_in(value_si, unit), unit.symbol)
}

/// Formats an SI value in a specific unit: number only, `unit.decimals` decimals, no digit grouping.
pub fn format_in(value_si: f64, unit: &Unit) -> String {
    if !value_si.is_finite() {
        return "—".to_string();
    }
    let shown = unit.from_si(value_si);
    let text = format!("{:.*}", unit.decimals, shown);
    // Trailing zeros past the coarse decimals go: `36.00 in`, but a typed `4.724 in` keeps its third.
    let keep = unit.coarse.min(unit.decimals);
    let text = match text.split_once('.') {
        Some((whole, frac)) => {
            let frac = frac.trim_end_matches('0');
            let frac = if frac.len() < keep { &text[whole.len() + 1..whole.len() + 1 + keep] } else { frac };
            if frac.is_empty() {
                whole.to_string()
            } else {
                format!("{whole}.{frac}")
            }
        }
        None => text,
    };
    match text.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_string(),
        _ => text,
    }
}

/// `value_si` in the display unit of `quantity` in `system`, as the number and its unit symbol. Lengths drop a decimal
/// (`1142.0 mm`, not `1142.00`): the status strip's readouts are for reading, not for editing.
pub fn readout(value_si: f64, quantity: Quantity, system: UnitSystem) -> (String, &'static str) {
    let unit = quantity.unit_for(system);
    let unit = match quantity {
        Quantity::Length if unit.decimals > 1 => Unit { decimals: unit.decimals - 1, ..*unit },
        _ => *unit,
    };
    (format_in(value_si, &unit), unit.symbol)
}

/// [`readout`] as one string, `1142.0 mm`.
pub fn with_unit(value_si: f64, quantity: Quantity, system: UnitSystem) -> String {
    let (number, symbol) = readout(value_si, quantity, system);
    format!("{number} {symbol}")
}

/// [`readout`] without the unit symbol, `712.4`.
pub fn bare(value_si: f64, quantity: Quantity, system: UnitSystem) -> String {
    readout(value_si, quantity, system).0
}

/// A time as a delay row shows it: whole seconds when it is whole (`4 s`), else one decimal.
pub fn secs(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{:.0} s", v.round())
    } else {
        format!("{v:.1} s")
    }
}

/// Whether `system` shows lengths in inches or feet.
pub fn is_imperial(system: UnitSystem) -> bool {
    matches!(Quantity::Length.unit_for(system).symbol, "in" | "ft")
}

/// A length in the display unit of `system`, number only and a decimal short of an input field's, as the viewport tags, the
/// parts bin and the size lines show lengths (`76.2` in mm, `3.00` in in). Pair it with [`len_unit`].
pub fn len(metres: f64, system: UnitSystem) -> String {
    bare(metres, Quantity::Length, system)
}

/// The symbol of the length unit of `system` (`mm`).
pub fn len_unit(system: UnitSystem) -> &'static str {
    Quantity::Length.unit_for(system).symbol
}

/// `value_si` of `quantity` in `system` with `base_decimals` decimals (for the first unit): the number and its unit symbol.
/// A unit a power of ten larger (km, mi) gets as many more decimals.
pub fn num_scaled(value_si: f64, quantity: Quantity, system: UnitSystem, base_decimals: usize) -> (String, &'static str) {
    let chosen = quantity.unit_for(system);
    let ratio = chosen.to_si / quantity.units()[0].to_si;
    let extra = if ratio >= 10.0 { ratio.log10().floor() as usize } else { 0 };
    let unit = Unit { decimals: base_decimals + extra, ..*chosen };
    (format_in(value_si, &unit), unit.symbol)
}

/// [`num_scaled`] with a space and the unit, `616 m`.
pub fn with_unit_scaled(value_si: f64, quantity: Quantity, system: UnitSystem, base_decimals: usize) -> String {
    let (n, u) = num_scaled(value_si, quantity, system, base_decimals);
    format!("{n} {u}")
}

/// A signed difference to the reference, with a true minus: `+274`, `−34`, `0`.
pub fn signed(diff: f64, decimals: usize) -> String {
    let scale = 10f64.powi(decimals as i32);
    let rounded = (diff * scale).round() / scale;
    if rounded == 0.0 {
        "0".to_string()
    } else if rounded > 0.0 {
        format!("+{rounded:.decimals$}")
    } else {
        format!("−{:.decimals$}", -rounded)
    }
}

#[cfg(test)]
mod tests;
