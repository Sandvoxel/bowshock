//! Ejection charges: the black powder that blows a recovery joint open, the shear pins that hold it shut until then, and what the
//! two do to each other. A charge is a **part** ([`InternalKind::EjectionCharge`], with its [`ChargeSetup`]) the user places in a
//! tube, typically on a bulkhead. It fires one joint, the end of its tube it faces (the joint of the recovery plan's device in the
//! tube, else the end at an avionics bay, else the nearer end; the user can pick the other end), and everything else is worked out
//! from the parts on every call (never stored): the compartment the charge fires into ([`Compartment`]) and the results
//! ([`Ejection`]). A rocket with no charge parts still gets the calculator's suggestion for a joint ([`Rocket::joint_ejection`]).
//!
//! # Model
//!
//! * The charge pressurises the **compartment**: the tube it is in, from where the gas starts to the nearest closed end in that
//!   tube. The gas starts at the joint, or at the far end of a coupler that runs through it (an avionics bay's coupler slides out of
//!   the tube when the joint opens and its bulkhead is what the gas pushes on). It ends at the nearest bulkhead, solid centering
//!   ring or coupler in the tube, else at the tube's far end, which is taken as closed (a nose cone, or a coupler and bulkhead at the
//!   next joint). The inner diameter is the tube's.
//! * **Charge from pressure.** Black powder burns at constant volume to a hot gas that follows the ideal gas law, so the pressure
//!   above ambient is `P = m R T / V` and the charge for a target pressure is `m = P V / (R T)`. The constants are the ones every
//!   published hobby calculator uses (HARA, Rocketry Forum, Aerocon Systems' spreadsheet by C. Pierce, altimetercloud, the ICLR wiki's
//!   shear pin script): `R = 22.16 ft lbf / (lbm degR)` and `T = 3307 degR`, that is `R = 119.2 J / (kg K)` at `T = 1837 K`,
//!   `R T = 219 kJ / kg` ([`BP_ENERGY`]). R. Nakka (*Introduction to Rocket Design*, Appendix H, read 2026-12) finds them low against
//!   a ProPep analysis and NASA SP-8051's impetus. The pressure is above ambient pressure, so the grams do not depend on the altitude
//!   in the calculation: they are **not scaled** for it (Fusion Space's "Charge" does not either), but a charge that fires high
//!   warns ([`HIGH_ALTITUDE`]): B. Fetter (*Using Black Powder for Parachute Deployment*, vNARCON report, 2025) measured a lower
//!   pressure from the same charge at altitude than at sea level, by a factor well beyond his model. The result is a starting point to
//!   ground test, never a substitute.
//! * **Packed gear.** The volume is the compartment's, whole: Fetter found the parachute and its blanket absorb much of the charge's
//!   energy (pressures within a 10:1 range for one charge), which a deduction of the gear's volume does not capture, so there is
//!   none. What the packing is only changes the note ([`Packing`]): ground test in the flight configuration.
//! * **Force and margin.** The force on the bulkhead is `F = P A` on the inner cross-section. The joint **breaks** when it exceeds
//!   the pins and the **friction hold** of the fit; the **margin** is `F / (n F_upper + F_friction)` with the pins at their upper bound.
//!   Fetter's rule of thumb is about 40 % above the minimum to shear the pins for an energetic deployment, so below
//!   [`MIN_MARGIN`] (1.4) the charge warns. A charge can be sized by pressure (`P` given, 15 psi: hobby practice is 10 to 20) or by
//!   force: `F = (n F_upper + F_friction) margin` (default [`DEFAULT_MARGIN`], 1.5), `P = F / A`, at least [`MIN_SIZED_PRESSURE`] (the
//!   8 psi bottom of the ICLR wiki's "8 to 15 psi" so a charge with no pins still pushes the gear out).
//! * **Backup.** A backup charge fired by the second altimeter is sized `max(1.2 m, m + 0.5 g)` of the primary (NASA Student Launch
//!   teams' convention of a backup a fifth or half a gram larger).
//! * **Pins** ([`PinKind`]). A nylon 6/6 screw has two strengths, because the question differs. To check that the pins **hold** in
//!   flight the lower bound is used: 9 600 psi (DuPont Zytel 101, the low end of the data sheets) over the minor-diameter area, which
//!   is 31 lbf for a 2-56 and 49.8 lbf for a 4-40 (Fetter, Table 6-1, from B. Feretich's notes). To size the charge so that it **breaks**
//!   the strongest plausible pins, the upper bound is used: Feretich's 10 500 psi over the pitch-diameter area, 46, 76 and 114 lbf for a
//!   2-56, 4-40 and 6-32. Measured pulls scatter between them (T. Damerau's 2004 RocketMaterials.org series averaged 21 to 25 lbf per
//!   #2 and 38 to 40 lbf per #4 screw), and moisture, cold and a fast load move them by tens of percent; a custom strength is both bounds.
//! * **Separation energy** (what the 3D replay kicks the two sides apart with). The gas expands adiabatically from the compartment
//!   volume `V` over the stroke `s` (the length the coupler or shoulder is engaged in the compartment, which the piston slides out
//!   through) at an exponent [`GAMMA`], doing `W = P V / (gamma - 1) (1 - (V / (V + A s))^(gamma - 1))` of work; the pins take
//!   `n F_upper d` (they shear over about [`PIN_TRAVEL`]) and the friction of the fit `F_friction s`. Most of it heats the gas and
//!   the parachute and its blanket rather than moving the sections: only [`SEPARATION_EFFICIENCY`] (0.2) of it is taken as
//!   motion (Fetter's absorbed-energy findings: the packed gear and blanket take the larger part of the charge's energy; no source
//!   gives the fraction, it is a choice of the lower end of the 0.2 to 0.3 plausible). The sides then part at
//!   `sqrt(2 E (1 / m1 + 1 / m2))` ([`relative_speed`]), momentum-conserving.
//! * **Fit, friction hold and leakage** ([`JointFit`]). A joint without pins is held by the friction of its fit, hobby practice for low
//!   flights (STAR's *Tube Attachment* guide: friction fits "for low-power, mid-power and most L1 and some L2" rockets, adjusted a
//!   layer of masking tape at a time until the lower section holds up to a gentle lift and parts with some effort, and "a stronger
//!   interface" for dual-deploy or heavy rockets). The ICLR wiki's *Approximating Frictional Force in Friction Fits* derives it from
//!   the interference of the fit (`mu P A`), which needs the tolerances; here the hold is a per-joint **estimate**: **5, 10 and 20 lbf**
//!   for a loose, normal and tight taped fit, in the 5 to 20 lbf range of a masking-tape fit (the model's own estimate, not a
//!   measurement: pull the joint with a scale and type the number over it, [`ChargeSetup::friction`]). The same fit leaks air: a
//!   bay is never perfectly sealed, air seeps through the seam, the tape and the fastener holes. The model takes the share
//!   [`LEAK_SHARE`] (a tenth) of the joint's circumference to be open, with an **effective gap** of 0.03, 0.075 and 0.2 mm for a
//!   tight, normal and loose fit (a snug coupler has a gap of 0.05 to 0.1 mm), and [`leak_area`] turns that into an equivalent
//!   area that adds to the vent holes of the bay in `bowshock-sim`'s `bay_pressure`, where it flows as a sharp-edged hole. These
//!   are the model's own estimates, with no measurement behind them: a real gap is a long narrow slot whose flow is viscous and
//!   far smaller than a hole of the same area, so the share is a calibration, chosen so that a normal fit on a 152 mm, 5 litre bay
//!   leaves about 5 kPa (0.8 psi) at the 4 kPa/s of a Mach 1 climb through the lower air (a fast climb still builds a load; a slow
//!   one does not).
//! * **Flight loads.** [`pins_for`] sizes the pins for a separating load the flight puts on the joint (drag separation, the
//!   over-pressure of a bay the holes and the leak do not bleed, the opening shock of an earlier canopy, the burnout transient; see
//!   `bowshock-sim`'s `joint_load`). When the friction hold alone holds the peak with [`PIN_SAFETY`] to spare ([`friction_enough`])
//!   no pins are recommended; otherwise the pins and the friction hold the load together, with at least [`MIN_PINS`] pins.
//! * **Mass.** A charge weighs its powder and a holder ([`HOLDER_MASS`]): the well, cap and wiring.

use serde::{Deserialize, Serialize};

use crate::bay::BaySide;
use crate::internal::{InternalKind, InternalPart};
use crate::recovery::RecoveryJoint;
use crate::rocket::Rocket;
use crate::PartId;

/// One pound-force (N).
pub const LBF: f64 = 4.448_221_615;
/// One pound per square inch (Pa).
pub const PSI: f64 = 6_894.757_293;
/// Gas constant of black powder's combustion gas, `22.16 ft lbf / (lbm degR)` in `J / (kg K)`.
pub const BP_R: f64 = 119.23;
/// Combustion temperature of black powder at constant volume, `3307 degR` in K.
pub const BP_T: f64 = 1_837.2;
/// What a kilogram of black powder gives to the ideal gas law, `R T` (J per kg: pressure in Pa times volume in m^3 over kilograms).
pub const BP_ENERGY: f64 = BP_R * BP_T;
/// The pressure above ambient a charge is sized for unless the user says otherwise (15 psi; hobby practice is 10 to 20), Pa.
pub const DEFAULT_PRESSURE: f64 = 15.0 * PSI;
/// The lowest pressure a charge sized by force gets (8 psi, the bottom of the ICLR wiki's 8 to 15), Pa.
pub const MIN_SIZED_PRESSURE: f64 = 8.0 * PSI;
/// What a snug, taped coupler or shoulder holds against being pulled out (the friction hold of a [`JointFit::Tight`] joint, 20 lbf), N.
pub const FRICTION_TIGHT: f64 = 20.0 * LBF;
/// The friction hold of a [`JointFit::Normal`] joint (10 lbf), N.
pub const FRICTION_NORMAL: f64 = 10.0 * LBF;
/// The friction hold of a [`JointFit::Loose`] joint (5 lbf), N.
pub const FRICTION_LOOSE: f64 = 5.0 * LBF;
/// The most friction hold a setup keeps (1000 N), N.
pub const MAX_FRICTION: f64 = 1_000.0;
/// The effective gap of the part of the circumference of a [`JointFit::Tight`] joint that leaks air (0.03 mm), m.
pub const LEAK_GAP_TIGHT: f64 = 0.000_03;
/// The effective gap of a [`JointFit::Normal`] joint (0.075 mm), m.
pub const LEAK_GAP_NORMAL: f64 = 0.000_075;
/// The effective gap of a [`JointFit::Loose`] joint (0.2 mm), m.
pub const LEAK_GAP_LOOSE: f64 = 0.000_2;
/// The share of a joint's circumference that leaks: the rest is in contact or under tape (see the [module](self)).
pub const LEAK_SHARE: f64 = 0.1;
/// The margin a charge sized by force gets over what the pins need (Fetter: about 40 % above the minimum, with some to spare).
pub const DEFAULT_MARGIN: f64 = 1.5;
/// The lowest margin (bulkhead force over what the pins and friction need) a charge is trusted to break the joint with (Fetter).
pub const MIN_MARGIN: f64 = 1.4;
/// The factor a flight's separating load is multiplied by when sizing pins.
pub const PIN_SAFETY: f64 = 2.0;
/// The fewest pins recommended: two, opposite each other, so the joint does not cock.
pub const MIN_PINS: u8 = 2;
/// The most pins a joint can be given.
pub const MAX_PINS: u8 = 12;
/// Distance over which a pin shears, about the diameter of the screw (m).
pub const PIN_TRAVEL: f64 = 0.003;
/// Shear strength of nylon 6/6 for the check that pins hold (the low end of the data sheets), psi.
pub const NYLON_SHEAR_LOWER: f64 = 9_600.0;
/// Shear strength of nylon 6/6 for sizing a charge to break them (Feretich), psi.
pub const NYLON_SHEAR_UPPER: f64 = 10_500.0;
/// Exponent of the adiabatic expansion of the charge's gas (an assumption: combustion products of black powder are mixed, mostly
/// CO2, N2 and a condensed fraction, with `gamma` about 1.2 to 1.3; the energy changes by a few percent across that range).
pub const GAMMA: f64 = 1.25;
/// The share of the gas's work that goes into the motion of the sections (see the [module](self)).
pub const SEPARATION_EFFICIENCY: f64 = 0.2;
/// The fewest metres of stroke a joint with no coupler or shoulder is credited with: the sides part at once.
pub const MIN_STROKE: f64 = 0.005;
/// The most charge a setup can hold (100 g), kg.
pub const MAX_CHARGE: f64 = 0.1;
/// The altitude above ground (m) from which a charge warns: Fetter measured less pressure from black powder in thin air.
pub const HIGH_ALTITUDE: f64 = 3_000.0;
/// What a backup charge weighs against its primary: this factor...
pub const BACKUP_FACTOR: f64 = 1.2;
/// ...or this much more (0.5 g), kg, whichever is more.
pub const BACKUP_EXTRA: f64 = 0.000_5;
/// The mass of the well, cap and wiring a charge sits in (3 g), kg.
pub const HOLDER_MASS: f64 = 0.003;
/// Length of the canister a charge is drawn and placed as (m).
pub const CHARGE_LENGTH: f64 = 0.03;
/// Diameter of the canister a charge is drawn as (m).
pub const CHARGE_DIAMETER: f64 = 0.016;
/// The shares of the estimate a ground-test ladder fires.
pub const TEST_LADDER: [f64; 4] = [0.7, 0.85, 1.0, 1.15];
/// The most test shots a charge keeps.
pub const MAX_TESTS: usize = 24;

/// Stations closer than this (1 µm) are the same station.
const TOL: f64 = 1e-6;

/// What a shear pin is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum PinKind {
    /// A 2-56 nylon screw: 31 lbf (138 N) holds, 46 lbf (203 N) at the most.
    Nylon256,
    /// A 4-40 nylon screw: 49.8 lbf (222 N) holds, 76 lbf (336 N) at the most.
    Nylon440,
    /// A 6-32 nylon screw: 74.9 lbf (333 N) holds, 114 lbf (508 N) at the most.
    Nylon632,
    /// Any other: the force that shears one, N (both bounds).
    Custom(f64),
}

impl PinKind {
    /// The presets, for a picker.
    pub const PRESETS: [PinKind; 3] = [PinKind::Nylon256, PinKind::Nylon440, PinKind::Nylon632];

    /// The thread: major diameter (in) and threads per inch.
    fn thread(self) -> Option<(f64, f64)> {
        match self {
            PinKind::Nylon256 => Some((0.086, 56.0)),
            PinKind::Nylon440 => Some((0.112, 40.0)),
            PinKind::Nylon632 => Some((0.138, 32.0)),
            PinKind::Custom(_) => None,
        }
    }

    /// The force that shears one pin at the **lower** bound, N: [`NYLON_SHEAR_LOWER`] over the minor-diameter area
    /// `pi/4 (d - 1.22687 p)^2`. What to check that the pins hold with.
    pub fn lower(self) -> f64 {
        match (self.thread(), self) {
            (Some((d, tpi)), _) => NYLON_SHEAR_LOWER * LBF * std::f64::consts::FRAC_PI_4 * (d - 1.226_87 / tpi).powi(2),
            (None, PinKind::Custom(n)) => n,
            (None, _) => 0.0,
        }
    }

    /// The force that shears one pin at the **upper** bound, N: [`NYLON_SHEAR_UPPER`] over the pitch-diameter area
    /// `pi/4 (d - 0.6495 p)^2`. What to size a charge that has to break them with.
    pub fn upper(self) -> f64 {
        match (self.thread(), self) {
            (Some((d, tpi)), _) => NYLON_SHEAR_UPPER * LBF * std::f64::consts::FRAC_PI_4 * (d - 0.649_5 / tpi).powi(2),
            (None, PinKind::Custom(n)) => n,
            (None, _) => 0.0,
        }
    }

    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            PinKind::Nylon256 => "2-56 nylon",
            PinKind::Nylon440 => "4-40 nylon",
            PinKind::Nylon632 => "6-32 nylon",
            PinKind::Custom(_) => "Custom",
        }
    }
}

/// How snug the coupler or shoulder of a joint sits in its tube. It sets two estimates (see the [module](self)): the friction hold
/// that keeps the joint shut without pins (taped to a snug fit, as hobby practice does for low flights), and the effective gap
/// air leaks through, which bleeds a bay with no vent holes. Neither is a measurement: both are the model's own estimate and the
/// friction hold can be typed over per joint ([`ChargeSetup::friction`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum JointFit {
    /// A snug fit with several layers of masking tape: 20 lbf holds, an effective gap of 0.03 mm.
    Tight,
    /// A normal fit with a layer or two of tape that slides in with some push: 10 lbf holds, an effective gap of 0.075 mm.
    #[default]
    Normal,
    /// A loose, slightly slack fit: 5 lbf holds, an effective gap of 0.2 mm.
    Loose,
}

impl JointFit {
    /// Every fit, tightest first.
    pub const ALL: [JointFit; 3] = [JointFit::Tight, JointFit::Normal, JointFit::Loose];

    /// The name in a picker.
    pub fn name(self) -> &'static str {
        match self {
            JointFit::Tight => "Tight",
            JointFit::Normal => "Normal",
            JointFit::Loose => "Loose",
        }
    }

    /// What the friction of the fit holds against the separating load by default (N).
    pub fn friction(self) -> f64 {
        match self {
            JointFit::Tight => FRICTION_TIGHT,
            JointFit::Normal => FRICTION_NORMAL,
            JointFit::Loose => FRICTION_LOOSE,
        }
    }

    /// The effective gap (m) round the joint's circumference that air leaks through, the seams and fastener holes included.
    pub fn leak_gap(self) -> f64 {
        match self {
            JointFit::Tight => LEAK_GAP_TIGHT,
            JointFit::Normal => LEAK_GAP_NORMAL,
            JointFit::Loose => LEAK_GAP_LOOSE,
        }
    }

    /// Whether this is the default, for leaving it out of a saved file.
    fn is_normal(&self) -> bool {
        *self == JointFit::Normal
    }
}

/// The equivalent area (m^2) of the leak of a joint of inner `diameter` (m) with `fit`: the [`LEAK_SHARE`] of its circumference
/// times the fit's effective gap.
pub fn leak_area(diameter: f64, fit: JointFit) -> f64 {
    std::f64::consts::PI * diameter.max(0.0) * LEAK_SHARE * fit.leak_gap()
}

/// Which charge of a joint this is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChargeRole {
    /// The charge the first altimeter fires; the pins and the sizing of the joint are its.
    #[default]
    Primary,
    /// The charge the second altimeter fires a moment later; auto-sized from the primary.
    Backup,
}

impl ChargeRole {
    /// Both roles, for a picker.
    pub const ALL: [ChargeRole; 2] = [ChargeRole::Primary, ChargeRole::Backup];

    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            ChargeRole::Primary => "Primary",
            ChargeRole::Backup => "Backup",
        }
    }
}

/// What a charge is sized from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SizeBy {
    /// A target pressure above ambient.
    #[default]
    Pressure,
    /// The force the pins need, times a margin.
    Force,
}

/// What the parachute is packed with against the charge's flame, which only changes the note on the charge (see the
/// [module](self)).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Packing {
    /// A chute protector (Nomex blanket or bag) between the charge and the parachute.
    #[default]
    Protector,
    /// Cellulose wadding ("dog barf") between the charge and the parachute.
    Wadding,
    /// A piston that the gas pushes, which pushes the gear.
    Piston,
    /// Nothing: the bare parachute sits against the charge.
    Bare,
}

impl Packing {
    /// All of them, for a picker.
    pub const ALL: [Packing; 4] = [Packing::Protector, Packing::Wadding, Packing::Piston, Packing::Bare];

    /// Display name.
    pub fn name(self) -> &'static str {
        match self {
            Packing::Protector => "Chute protector (Nomex blanket/bag)",
            Packing::Wadding => "Cellulose wadding",
            Packing::Piston => "Piston",
            Packing::Bare => "None (bare chute)",
        }
    }

    /// What to remember when ground testing it.
    pub fn note(self) -> &'static str {
        match self {
            Packing::Protector => "The parachute and its protector absorb charge energy (Fetter 2025: up to ~10:1 pressure spread): size up and ground test fully packed.",
            Packing::Wadding => "The parachute and wadding absorb charge energy (Fetter 2025: up to ~10:1 pressure spread): size up and ground test fully packed. Use enough wadding, about 1-2 tube diameters of length; cellulose is flame-retardant, paper is not.",
            Packing::Piston => "A piston needs less powder, but the pressure behind it peaks high: ground test it packed as it will fly.",
            Packing::Bare => "The parachute absorbs charge energy (Fetter 2025: up to ~10:1 pressure spread): size up and ground test fully packed.",
        }
    }
}

/// One shot of the ground-test log of a charge.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TestShot {
    /// The date, as the user wrote it (the app fills in today's).
    pub date: String,
    /// The charge fired, kg.
    pub charge: f64,
    /// Whether the joint came apart cleanly.
    pub passed: bool,
    /// What the user noted.
    pub note: String,
}

/// An ejection charge part's settings (see [`InternalKind::EjectionCharge`]). Everything has a default: a charge is the
/// calculator's at [`DEFAULT_PRESSURE`], on the joint its tube faces, with no pins.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChargeSetup {
    /// The charge, kg of FFFFg black powder; `None` takes the calculator's (a backup's the backup rule's).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub charge: Option<f64>,
    /// Primary or backup.
    pub role: ChargeRole,
    /// The joint it fires, as the airframe part just aft of it; `None` takes the joint its tube faces.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joint: Option<PartId>,
    /// The number of shear pins on the joint (the primary's count is the joint's).
    pub pins: u8,
    /// What the pins are.
    pub pin: PinKind,
    /// What the charge is sized from.
    pub size_by: SizeBy,
    /// The pressure above ambient it is sized for when [`size_by`](Self::size_by) is the pressure, Pa; `None` is
    /// [`DEFAULT_PRESSURE`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressure: Option<f64>,
    /// The margin over what the pins need when [`size_by`](Self::size_by) is the force.
    pub margin: f64,
    /// What the parachute is packed with.
    pub packing: Packing,
    /// How snug the joint fits: its default friction hold and the leak of its bay. A backup follows the primary's.
    #[serde(skip_serializing_if = "JointFit::is_normal")]
    pub fit: JointFit,
    /// What the friction of the fit holds against the separating load, N; `None` is the [`fit`](Self::fit)'s.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub friction: Option<f64>,
    /// The ground-test log.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<TestShot>,
}

impl Default for ChargeSetup {
    fn default() -> Self {
        ChargeSetup {
            charge: None,
            role: ChargeRole::Primary,
            joint: None,
            pins: 0,
            pin: PinKind::Nylon256,
            size_by: SizeBy::Pressure,
            pressure: None,
            margin: DEFAULT_MARGIN,
            packing: Packing::Protector,
            fit: JointFit::Normal,
            friction: None,
            tests: Vec::new(),
        }
    }
}

impl ChargeSetup {
    /// The setup with every number made finite and in range: charges `0..=`[`MAX_CHARGE`], at most [`MAX_PINS`] pins, positive
    /// pressures and pin strengths (anything else is dropped), a margin of 1 to 5, at most [`MAX_TESTS`] short test shots.
    pub fn sanitized(mut self) -> Self {
        let positive = |v: f64| v.is_finite() && v > 0.0;
        self.charge = self.charge.filter(|c| c.is_finite()).map(|c| c.clamp(0.0, MAX_CHARGE));
        self.pins = self.pins.min(MAX_PINS);
        self.pressure = self.pressure.filter(|&p| positive(p));
        self.margin = if self.margin.is_finite() { self.margin.clamp(1.0, 5.0) } else { DEFAULT_MARGIN };
        self.friction = self.friction.filter(|f| f.is_finite() && *f > 0.0).map(|f| f.min(MAX_FRICTION));
        if let PinKind::Custom(n) = self.pin {
            self.pin = if positive(n) { PinKind::Custom(n) } else { PinKind::Nylon256 };
        }
        self.tests.truncate(MAX_TESTS);
        for t in &mut self.tests {
            t.charge = if t.charge.is_finite() { t.charge.clamp(0.0, MAX_CHARGE) } else { 0.0 };
            t.date = t.date.chars().take(24).collect();
            t.note = t.note.chars().take(160).collect();
        }
        self
    }
}

/// The compartment a charge fires into, from the parts (see the [module](self)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Compartment {
    /// The airframe part it is in.
    pub part: PartId,
    /// Whether it lies fore of the joint (the nose side) rather than aft of it.
    pub fore: bool,
    /// Inner diameter of the tube, m.
    pub inner_diameter: f64,
    /// The length from where the gas starts to the nearest closed end, m.
    pub free_length: f64,
    /// Station where the gas starts: the joint, or the far end of a coupler that runs through it.
    pub start: f64,
    /// How far the coupler or shoulder that slides out of the compartment is engaged in it, m: the length the gas pushes over.
    pub stroke: f64,
}

/// A charge worked out: its compartment, what it gives and what it asks of the pins (see the [module](self)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ejection {
    /// The charge part; `None` for the calculator's suggestion for a joint with no charge part.
    pub part: Option<PartId>,
    /// Primary or backup.
    pub role: ChargeRole,
    /// The joint it fires.
    pub joint: RecoveryJoint,
    /// The compartment.
    pub compartment: Compartment,
    /// The volume the gas fills, m^3.
    pub volume: f64,
    /// The cross-section the pressure pushes on, m^2.
    pub area: f64,
    /// Whether the tube has vent holes that let the bay follow the ambient pressure (see [`crate::Vent`]).
    pub vented: bool,
    /// How snug the joint fits (the joint's primary charge's).
    pub fit: JointFit,
    /// What the friction of the fit holds, N: the entered value, else the fit's.
    pub friction: f64,
    /// Whether the user entered the friction hold (rather than the fit's).
    pub friction_stored: bool,
    /// The equivalent area (m^2) the joint's fit leaks air through; a bay bleeds through it as well as its vent holes.
    pub leak_area: f64,
    /// The number of pins on the joint.
    pub pins: u8,
    /// What the pins are.
    pub pin: PinKind,
    /// What the joint's charge is sized from.
    pub size_by: SizeBy,
    /// The pressure above ambient the primary charge is sized for, Pa.
    pub sized_pressure: f64,
    /// The margin the sizing is asked for (it matters when sized by force).
    pub sized_margin: f64,
    /// The primary charge the sizing gives, kg.
    pub sized: f64,
    /// The charge the calculator gives this one: [`sized`](Self::sized) for a primary, the backup rule's for a backup, kg.
    pub recommended: f64,
    /// Whether the user entered the charge (rather than the calculator's).
    pub stored: bool,
    /// The charge used: the entered one, else [`recommended`](Self::recommended), kg.
    pub charge: f64,
    /// The pressure above ambient that charge gives, Pa.
    pub pressure: f64,
    /// The force on the bulkhead, N.
    pub force: f64,
    /// What the pins at their upper bound and the friction of the fit hold, N.
    pub required: f64,
    /// What the pins at their lower bound and the friction hold, N: what holds in flight.
    pub holds: f64,
    /// [`force`](Self::force) over [`required`](Self::required).
    pub margin: f64,
    /// The energy that parts the two sides, J (see [`separation_energy`]).
    pub energy: f64,
}

impl Ejection {
    /// Whether the charge breaks the joint with the margin [`MIN_MARGIN`] (always when there are no pins to break and the fit
    /// gives way).
    pub fn breaks(&self) -> bool {
        self.margin >= MIN_MARGIN
    }

    /// The most pins of the joint's type this charge breaks with the margin [`MIN_MARGIN`] (pins at their upper bound).
    pub fn max_pins(&self) -> u8 {
        let n = ((self.force / MIN_MARGIN - self.friction) / self.pin.upper().max(1e-9)).floor();
        if n > 0.0 {
            n.min(f64::from(MAX_PINS)) as u8
        } else {
            0
        }
    }

    /// The charge (kg) that breaks `pins` pins of the joint's type with the margin the setup is sized for (at least
    /// [`MIN_MARGIN`]).
    pub fn mass_for_pins(&self, pins: u8) -> f64 {
        let margin = self.sized_margin.max(MIN_MARGIN);
        charge_mass(margin * (f64::from(pins) * self.pin.upper() + self.friction) / self.area.max(1e-12), self.volume)
    }

    /// The ground-test ladder: the grams (kg) of each [`TEST_LADDER`] share of the estimate.
    pub fn ladder(&self) -> [f64; 4] {
        TEST_LADDER.map(|f| f * self.recommended)
    }

    /// What a flight's peak separating `load` (N) asks of the pins and the charge (see [`PinCheck`]).
    pub fn pin_check(&self, load: f64) -> PinCheck {
        let (lower, upper) = (self.pin.lower(), self.pin.upper());
        let recommended = pins_for(load, lower, self.friction);
        let needed = f64::from(recommended) * upper + self.friction;
        PinCheck {
            load,
            friction_enough: friction_enough(load, self.friction),
            friction: self.friction,
            recommended,
            recommended_upper: pins_for(load, upper, self.friction),
            holds: self.holds >= PIN_SAFETY * load,
            breaks_recommended: self.force >= MIN_MARGIN * needed,
            mass_to_break: charge_mass(self.sized_margin.max(MIN_MARGIN) * needed / self.area.max(1e-12), self.volume),
        }
    }
}

/// What a flight's separating load asks of a joint's pins, set against what the charge can break (see [`Ejection::pin_check`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinCheck {
    /// Whether the friction hold of the fit alone holds the load with [`PIN_SAFETY`] to spare: no shear pins are needed.
    pub friction_enough: bool,
    /// The friction hold of the fit, N.
    pub friction: f64,
    /// The peak separating load the flight puts on the joint before it opens, N.
    pub load: f64,
    /// The pins of the joint's type that hold it with [`PIN_SAFETY`] to spare at the pins' lower bound, with the friction hold
    /// ([`pins_for`]): what to fit. Zero when [`friction_enough`](Self::friction_enough); otherwise at least [`MIN_PINS`].
    pub recommended: u8,
    /// The same at the pins' upper bound: the fewest that could hold it.
    pub recommended_upper: u8,
    /// Whether the pins and the fit the joint has hold the load with [`PIN_SAFETY`] to spare at the lower bound.
    pub holds: bool,
    /// Whether the charge breaks the recommended pins (at their upper bound) with the margin [`MIN_MARGIN`].
    pub breaks_recommended: bool,
    /// The charge that breaks the recommended pins with that margin at this compartment, kg.
    pub mass_to_break: f64,
}

/// The charge (kg of FFFFg black powder) whose gas fills `volume` (m^3) to `pressure` above ambient (Pa): `m = P V / (R T)`.
pub fn charge_mass(pressure: f64, volume: f64) -> f64 {
    (pressure * volume / BP_ENERGY).max(0.0)
}

/// The pressure above ambient (Pa) `mass` kg of black powder give in `volume` (m^3): `P = m R T / V`; zero for no volume.
pub fn charge_pressure(mass: f64, volume: f64) -> f64 {
    if volume > 0.0 {
        (mass * BP_ENERGY / volume).max(0.0)
    } else {
        0.0
    }
}

/// The backup charge (kg) for a primary of `primary` kg: `max(1.2 m, m + 0.5 g)`.
pub fn backup_mass(primary: f64) -> f64 {
    (primary * BACKUP_FACTOR).max(primary + BACKUP_EXTRA)
}

/// The energy (J) of the gas's work left to part two sides once a charge that gives `pressure` above ambient (Pa) in `volume`
/// (m^3) has pushed over `stroke` (m) on `area` (m^2) against `pin_force` (the pins, N) and the friction `friction` (N), before
/// the [`SEPARATION_EFFICIENCY`]; zero when the pressure does not break the joint. See the [module](self).
pub fn separation_energy(pressure: f64, volume: f64, area: f64, stroke: f64, pin_force: f64, friction: f64) -> f64 {
    if stroke <= 0.0 || volume <= 0.0 || area <= 0.0 || pressure * area <= pin_force + friction {
        return 0.0;
    }
    let ratio = volume / (volume + area * stroke);
    let work = pressure * volume / (GAMMA - 1.0) * (1.0 - ratio.powf(GAMMA - 1.0));
    (work - pin_force * PIN_TRAVEL - friction * stroke).max(0.0)
}

/// The speed (m/s) two bodies of `m1` and `m2` kg part at when `energy` joules go into their relative motion and their
/// momentum is conserved: `sqrt(2 E (1 / m1 + 1 / m2))`. Body 1 goes `m2 / (m1 + m2)` of it one way, body 2 `m1 / (m1 + m2)` the
/// other.
pub fn relative_speed(energy: f64, m1: f64, m2: f64) -> f64 {
    if energy <= 0.0 || m1 <= 0.0 || m2 <= 0.0 {
        return 0.0;
    }
    (2.0 * energy * (1.0 / m1 + 1.0 / m2)).sqrt()
}

/// Whether the friction hold `friction` (N) alone holds a separating `load` (N) with [`PIN_SAFETY`] to spare.
pub fn friction_enough(load: f64, friction: f64) -> bool {
    load.is_finite() && friction > 0.0 && friction >= PIN_SAFETY * load.max(0.0)
}

/// The pins that hold a separating `load` (N) with [`PIN_SAFETY`] to spare together with the friction hold `friction` (N), of
/// strength `pin` (N each): none when the friction alone holds it ([`friction_enough`]), else at least [`MIN_PINS`] (two, opposite
/// each other, so the joint does not cock) and at most [`MAX_PINS`] (a load needing more is beyond what pins are for).
pub fn pins_for(load: f64, pin: f64, friction: f64) -> u8 {
    if friction_enough(load, friction) {
        return 0;
    }
    if pin.is_nan() || pin <= 0.0 || !load.is_finite() {
        return MIN_PINS;
    }
    let n = ((load.max(0.0) * PIN_SAFETY - friction.max(0.0)) / pin).ceil();
    n.clamp(f64::from(MIN_PINS), f64::from(MAX_PINS)) as u8
}

impl Rocket {
    /// The ejection charge parts, in part order.
    pub fn charge_parts(&self) -> Vec<PartId> {
        self.internals.iter().filter(|p| matches!(p.kind, InternalKind::EjectionCharge { .. })).map(|p| p.id).collect()
    }

    /// The settings of ejection charge part `id`.
    pub fn charge_setup(&self, id: PartId) -> Option<&ChargeSetup> {
        match &self.internal(id)?.kind {
            InternalKind::EjectionCharge { setup } => Some(setup),
            _ => None,
        }
    }

    /// Replaces the settings of ejection charge part `id` (sanitized). Returns whether anything changed; a part that is no
    /// charge changes nothing.
    pub fn set_charge_setup(&mut self, id: PartId, setup: ChargeSetup) -> bool {
        let setup = setup.sanitized();
        if self.charge_setup(id).is_none_or(|s| *s == setup) {
            return false;
        }
        self.set_internal_kind(id, InternalKind::EjectionCharge { setup })
    }

    /// The joints a charge can fire: the eligible ends of the tube it is in.
    pub fn charge_joint_options(&self, id: PartId) -> Vec<RecoveryJoint> {
        let Some(part) = self.internal(id).filter(|p| matches!(p.kind, InternalKind::EjectionCharge { .. })) else { return Vec::new() };
        self.recovery_joints().into_iter().filter(|j| j.eligible() && (j.between.0 == part.parent || j.between.1 == part.parent)).collect()
    }

    /// The joint charge `id` fires when the user chose none: the one a recovery device packed in its tube opens, else the end
    /// of the tube at an avionics bay, else the nearer end (the rule a device without a choice follows).
    pub fn charge_auto_joint(&self, id: PartId) -> Option<RecoveryJoint> {
        let part = self.internal(id).filter(|p| matches!(p.kind, InternalKind::EjectionCharge { .. }))?;
        self.index_of(part.parent)?;
        let (joints, bays) = (self.recovery_joints(), self.avionics_bays());
        let adjacent = |k: usize| joints[k].eligible() && (joints[k].between.0 == part.parent || joints[k].between.1 == part.parent);
        let opened = self
            .devices_found()
            .iter()
            .filter(|d| d.part.parent == part.parent)
            .find_map(|d| self.device_open_index(d.part, &joints, &bays).0.filter(|&k| adjacent(k)));
        opened.or_else(|| self.default_joint(part, &joints, &bays).filter(|&k| adjacent(k))).map(|k| joints[k])
    }

    /// The joint charge `id` fires: the user's choice when it is one of its tube's ends, else [`charge_auto_joint`](Self::charge_auto_joint).
    pub fn charge_joint(&self, id: PartId) -> Option<RecoveryJoint> {
        let chosen = self.charge_setup(id)?.joint;
        chosen.and_then(|aft| self.charge_joint_options(id).into_iter().find(|j| j.between.1 == aft)).or_else(|| self.charge_auto_joint(id))
    }

    /// The charge parts that fire the joint just fore of airframe part `aft`, in part order.
    pub fn charges_at(&self, aft: PartId) -> Vec<PartId> {
        self.charge_parts().into_iter().filter(|&c| self.charge_joint(c).is_some_and(|j| j.between.1 == aft)).collect()
    }

    /// The charge of the joint whose settings count for it: its first primary, else its first charge.
    fn lead_charge(&self, aft: PartId) -> Option<PartId> {
        let at = self.charges_at(aft);
        at.iter().copied().find(|&c| self.charge_setup(c).is_some_and(|s| s.role == ChargeRole::Primary)).or_else(|| at.first().copied())
    }

    /// Charge part `id` worked out: its joint's compartment, the pins and sizing of the joint's primary charge, and its own
    /// charge. `None` for a part that is no charge, or one whose tube has no bore or no joint to fire.
    pub fn charge(&self, id: PartId) -> Option<Ejection> {
        let part = self.internal(id)?;
        let setup = self.charge_setup(id)?;
        let joint = self.charge_joint(id)?;
        let compartment = self.compartment_on(&joint, joint.between.0 == part.parent)?;
        let lead = self.lead_charge(joint.between.1).filter(|&l| l != id && setup.role == ChargeRole::Backup).and_then(|l| self.charge_setup(l));
        Some(self.work_out(Some(id), joint, compartment, setup, lead))
    }

    /// The calculator's suggestion for the joint just fore of airframe part `aft` with no charge part: the default setup in the
    /// compartment on the side its device is packed in. `None` for a joint that does not exist or has no compartment.
    pub fn suggested_ejection(&self, aft: PartId) -> Option<Ejection> {
        let joint = self.recovery_joints().into_iter().find(|j| j.between.1 == aft && j.eligible())?;
        let compartment = self.ejection_compartment(aft)?;
        Some(self.work_out(None, joint, compartment, &ChargeSetup::default(), None))
    }

    /// The ejection of the joint just fore of airframe part `aft`: its lead charge part's (the first primary), else the
    /// calculator's suggestion. `None` when the joint has no compartment.
    pub fn joint_ejection(&self, aft: PartId) -> Option<Ejection> {
        self.lead_charge(aft).and_then(|c| self.charge(c)).or_else(|| self.suggested_ejection(aft))
    }

    /// The numbers of a charge with `setup` in `compartment` of `joint`; `lead` is the primary whose pins and sizing a backup
    /// follows.
    fn work_out(&self, part: Option<PartId>, joint: RecoveryJoint, compartment: Compartment, setup: &ChargeSetup, lead: Option<&ChargeSetup>) -> Ejection {
        let rules = lead.unwrap_or(setup);
        let area = std::f64::consts::FRAC_PI_4 * compartment.inner_diameter * compartment.inner_diameter;
        let volume = area * compartment.free_length;
        let (pins, pin) = (rules.pins, rules.pin);
        let fit = rules.fit;
        let friction = rules.friction.unwrap_or_else(|| fit.friction());
        let required = f64::from(pins) * pin.upper() + friction;
        let holds = f64::from(pins) * pin.lower() + friction;
        let sized_pressure = match rules.size_by {
            SizeBy::Pressure => rules.pressure.unwrap_or(DEFAULT_PRESSURE),
            SizeBy::Force => (required * rules.margin / area.max(1e-12)).max(MIN_SIZED_PRESSURE),
        };
        let sized = charge_mass(sized_pressure, volume);
        let recommended = match setup.role {
            ChargeRole::Primary => sized,
            ChargeRole::Backup => backup_mass(lead.map_or(sized, |l| l.charge.unwrap_or(sized))),
        };
        let charge = setup.charge.unwrap_or(recommended);
        let pressure = charge_pressure(charge, volume);
        let force = pressure * area;
        let work = separation_energy(pressure, volume, area, compartment.stroke.max(MIN_STROKE), f64::from(pins) * pin.upper(), friction);
        Ejection {
            part,
            role: setup.role,
            joint,
            compartment,
            volume,
            area,
            vented: self.is_vented(compartment.part),
            fit,
            friction,
            friction_stored: rules.friction.is_some(),
            leak_area: leak_area(compartment.inner_diameter, fit),
            pins,
            pin,
            size_by: rules.size_by,
            sized_pressure,
            sized_margin: rules.margin,
            sized,
            recommended,
            stored: setup.charge.is_some(),
            charge,
            pressure,
            force,
            required,
            holds,
            margin: force / required,
            energy: SEPARATION_EFFICIENCY * work,
        }
    }

    /// The mass of an ejection charge part: its powder and the holder.
    pub(crate) fn charge_part_mass(&self, part: &InternalPart) -> f64 {
        HOLDER_MASS + self.charge(part.id).map_or(0.0, |e| e.charge)
    }

    /// The compartment of the joint just fore of `aft` when no charge says which tube: the side the recovery device is packed in,
    /// else the longer. `None` for a joint that does not exist or is not eligible, or when neither side is a tube with a bore.
    pub fn ejection_compartment(&self, aft: PartId) -> Option<Compartment> {
        let joint = self.recovery_joints().into_iter().find(|j| j.between.1 == aft && j.eligible())?;
        let holders: Vec<PartId> = self.recovery_plan().joint_by_aft(aft).into_iter().flat_map(|j| j.opened_by.iter().copied()).collect();
        let packed_in = |id: PartId| self.internals.iter().any(|p| holders.contains(&p.id) && p.parent == id);
        let (fore, aft_side) = (self.compartment_on(&joint, true), self.compartment_on(&joint, false));
        match (fore, aft_side) {
            (Some(f), Some(a)) => {
                let (in_fore, in_aft) = (packed_in(f.part), packed_in(a.part));
                // The side the device is packed in; else the longer one.
                Some(if in_aft != in_fore {
                    if in_aft {
                        a
                    } else {
                        f
                    }
                } else if a.free_length > f.free_length {
                    a
                } else {
                    f
                })
            }
            (f, a) => f.or(a),
        }
    }

    /// The compartment on one side of `joint`: the tube there from where the gas starts to the nearest closed end.
    fn compartment_on(&self, joint: &RecoveryJoint, fore: bool) -> Option<Compartment> {
        let (id, piston) = if fore { (joint.between.0, joint.between.1) } else { (joint.between.1, joint.between.0) };
        let i = self.index_of(id)?;
        let part = &self.parts[i];
        if !matches!(part.kind, crate::PartKind::BodyTube { .. }) {
            // Only a tube holds a charge; a cone or transition is the end of one.
            return None;
        }
        let stations = self.stations();
        let (tube_fore, tube_aft) = (stations[i], stations[i + 1]);
        let station = joint.station;
        let inner = part.inner_diameter_at(if fore { part.kind.length() } else { 0.0 });
        if inner <= 0.0 {
            return None;
        }

        // A coupler running through the joint is what the gas starts behind, and what slides out.
        let spanning = self
            .internals
            .iter()
            .filter(|p| matches!(p.kind, InternalKind::Coupler { .. }))
            .filter_map(|p| self.part_span(p.id).map(|s| (p.id, s)))
            .find(|&(_, (a, b))| a < station - TOL && b > station + TOL);
        // A closed bay end's cap stands outside the coupler's end: the gas starts at its outer face, and the cap slides out too.
        let cap = |id: PartId, side: BaySide| self.internal(id).map_or(0.0, |p| p.kind.bay_cap(side));
        let (start, stroke) = match spanning {
            Some((id, (a, _))) if fore => {
                let a = a - cap(id, BaySide::Fore);
                (a.max(tube_fore), station - a)
            }
            Some((id, (_, b))) => {
                let b = b + cap(id, BaySide::Aft);
                (b.min(tube_aft), b - station)
            }
            None => (station, self.shoulder(piston, !fore).map_or(0.0, |s| s.length)),
        };

        // The nearest closed end beyond the start, in the tube.
        let mut end = if fore { tube_fore } else { tube_aft };
        for p in self.internals.iter().filter(|p| p.parent == id && Some(p.id) != spanning.map(|s| s.0)) {
            let closed = match p.kind {
                InternalKind::Bulkhead { .. } | InternalKind::Coupler { .. } => true,
                InternalKind::CenteringRing { inner_diameter, .. } => {
                    inner_diameter.is_some_and(|d| d <= 0.0)
                        || (inner_diameter.is_none() && !self.internals.iter().any(|q| q.parent == id && matches!(q.kind, InternalKind::InnerTube { .. })))
                }
                _ => false,
            };
            // A bay is closed at its outer faces, where its caps are.
            let Some((a, b)) = self.bay_span(p.id).or_else(|| self.part_span(p.id)).filter(|_| closed) else { continue };
            if fore && b <= start + TOL && b > end {
                end = b;
            } else if !fore && a >= start - TOL && a < end {
                end = a;
            }
        }
        let free_length = (start - end).abs();
        Some(Compartment { part: id, fore, inner_diameter: inner, free_length, start, stroke: stroke.max(0.0) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{NoseShape, PartKind};
    use crate::internal::{DeployEvent, Deployment};
    use crate::recovery::JointChoice;

    /// A nose cone (0.3 m) with a 40 mm shoulder, an upper tube (0.5 m, 76.2 mm outer, 2 mm wall), the main-chute tube (0.5 m) and
    /// a booster tube (0.5 m). A coupler (0.2 m) sits in the upper tube's aft end, running 0.1 m into the main tube.
    fn rocket() -> (Rocket, [PartId; 4]) {
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let main = r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let booster = r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        (r, [nose, upper, main, booster])
    }

    fn chute(r: &mut Rocket, parent: PartId, offset: f64) -> PartId {
        let kind = InternalKind::Parachute {
            diameter: 0.6,
            cd: 0.8,
            line_count: 6,
            line_length: 0.6,
            line_material: crate::MaterialId::BRAIDED_NYLON_3MM,
            packed_length: 0.1,
            packed_diameter: None,
            deploy: Deployment { event: DeployEvent::Apogee, delay: 0.0 },
        };
        r.attach_internal(parent, offset, kind).unwrap()
    }

    fn charge(r: &mut Rocket, parent: PartId, offset: f64, setup: ChargeSetup) -> PartId {
        r.attach_internal(parent, offset, InternalKind::EjectionCharge { setup }).unwrap()
    }

    #[test]
    fn the_standard_constants_agree_with_the_published_calculators() {
        // R T in in lbf per gram: 22.16 ft lbf/(lbm degR) x 12 x 3307 degR / 453.59 g/lbm = 1938.
        let per_gram_in_lbf = 22.16 * 12.0 * 3307.0 / 453.592_37;
        assert!((BP_ENERGY / 1000.0 / (LBF * 0.0254) - per_gram_in_lbf).abs() < 2.0, "{per_gram_in_lbf}");
        // The usual worked example: a 4 in by 12 in compartment at 15 psi takes about 1.2 g.
        let v = std::f64::consts::FRAC_PI_4 * 0.1016_f64.powi(2) * 0.3048;
        let g = charge_mass(15.0 * PSI, v);
        assert!((g * 1000.0 - 1.17).abs() < 0.03, "{g}");
        assert!((charge_pressure(g, v) / PSI - 15.0).abs() < 1e-9);
    }

    #[test]
    fn a_pin_preset_has_a_lower_and_an_upper_bound() {
        // Lower: 9 600 psi on the minor area (Fetter Table 6-1); upper: Feretich's 10 500 psi on the pitch area.
        for (kind, lower, upper) in [(PinKind::Nylon256, 31.0, 46.0), (PinKind::Nylon440, 49.8, 76.0), (PinKind::Nylon632, 74.9, 114.0)] {
            assert!((kind.lower() / LBF - lower).abs() < 0.3, "{kind:?} lower {}", kind.lower() / LBF);
            assert!((kind.upper() / LBF - upper).abs() < 0.5, "{kind:?} upper {}", kind.upper() / LBF);
            assert!(kind.lower() < kind.upper());
        }
        assert_eq!((PinKind::Custom(300.0).lower(), PinKind::Custom(300.0).upper()), (300.0, 300.0));
    }

    #[test]
    fn a_charge_fires_the_end_of_its_tube_where_its_chute_opens() {
        let (mut r, [_, upper, main, _]) = rocket();
        let c = chute(&mut r, upper, 0.1);
        r.set_device_joint(c, JointChoice::Joint(main));
        let ch = charge(&mut r, upper, 0.45, ChargeSetup::default());
        assert_eq!(r.charge_joint(ch).map(|j| j.between), Some((upper, main)), "the chute's joint");
        assert_eq!(r.charge_joint_options(ch).len(), 2);
        // The user can pick the other end.
        assert!(r.set_charge_setup(ch, ChargeSetup { joint: Some(upper), ..Default::default() }));
        assert_eq!(r.charge_joint(ch).unwrap().between.1, upper);
        // A joint that is not an end of its tube is ignored.
        assert!(r.set_charge_setup(ch, ChargeSetup { joint: Some(9999), ..Default::default() }));
        assert_eq!(r.charge_joint(ch).unwrap().between.1, main);
    }

    #[test]
    fn the_compartment_is_the_charges_tube() {
        let (mut r, [_, upper, main, _]) = rocket();
        let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), ..Default::default() });
        let e = r.charge(ch).expect("a compartment");
        assert_eq!(e.compartment.part, upper);
        assert!(e.compartment.fore);
        assert!((e.compartment.free_length - 0.5).abs() < 1e-9, "{}", e.compartment.free_length);
        // A bulkhead ends it.
        r.attach_internal(upper, 0.1, InternalKind::Bulkhead { diameter: None, thickness: 0.01 }).unwrap();
        assert!((r.charge(ch).unwrap().compartment.free_length - 0.39).abs() < 1e-9);
    }

    #[test]
    fn a_coupler_through_the_joint_starts_the_gas_behind_its_end_and_is_the_stroke() {
        let (mut r, [_, upper, main, _]) = rocket();
        r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        let ch = charge(&mut r, upper, 0.05, ChargeSetup { joint: Some(main), ..Default::default() });
        let comp = r.charge(ch).unwrap().compartment;
        assert!(comp.fore);
        assert!((comp.start - 0.7).abs() < 1e-9);
        assert!((comp.stroke - 0.1).abs() < 1e-9);
        assert!((comp.free_length - 0.4).abs() < 1e-9, "from the coupler's end to the tube's fore end: {}", comp.free_length);
    }

    #[test]
    fn a_closed_bay_end_bounds_the_chamber_at_its_cap() {
        let (mut r, [_, upper, main, _]) = rocket();
        let cp = r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        let ch = charge(&mut r, upper, 0.05, ChargeSetup { joint: Some(main), ..Default::default() });
        let plain = r.charge(ch).unwrap().compartment;
        // A bay with a stepped fore end: the gas starts at the cap's outer face, and the cap slides out with the coupler.
        let mut bay = crate::Bay::default_for(0.07);
        bay.fore.closure = crate::Closure::Stepped { plug: 0.00635, cap: 0.0032 };
        assert!(r.set_bay(cp, bay.clone()));
        let comp = r.charge(ch).unwrap().compartment;
        assert!((comp.start - (plain.start - 0.0032)).abs() < 1e-9, "{} vs {}", comp.start, plain.start);
        assert!((comp.stroke - (plain.stroke + 0.0032)).abs() < 1e-9);
        assert!((comp.free_length - (plain.free_length - 0.0032)).abs() < 1e-9);
        // An open or flat end behaves as a plain coupler's.
        for closure in [crate::Closure::Open, crate::Closure::Flat { thickness: 0.006 }] {
            bay.fore.closure = closure;
            assert!(r.set_bay(cp, bay.clone()));
            let comp = r.charge(ch).unwrap().compartment;
            assert!((comp.start - plain.start).abs() < 1e-9 && (comp.free_length - plain.free_length).abs() < 1e-9);
        }
    }

    #[test]
    fn a_bay_wholly_in_the_tube_ends_the_chamber_at_its_outer_face() {
        let (mut r, [_, upper, main, _]) = rocket();
        let cp = r.attach_internal(upper, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
        let ch = charge(&mut r, upper, 0.4, ChargeSetup { joint: Some(main), ..Default::default() });
        let plain = r.charge(ch).unwrap().compartment;
        assert!(r.set_bay(cp, crate::Bay::default_for(0.07)));
        let comp = r.charge(ch).unwrap().compartment;
        // The aft cap's outer face is 3.2 mm behind the coupler's aft end: the chamber is that much shorter.
        assert!((comp.free_length - (plain.free_length - 0.0032)).abs() < 1e-9, "{} vs {}", comp.free_length, plain.free_length);
    }

    #[test]
    fn the_numbers_follow_from_the_volume_and_the_pins() {
        let (mut r, [_, upper, main, _]) = rocket();
        let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), ..Default::default() });
        let e = r.charge(ch).unwrap();
        let d = e.compartment.inner_diameter;
        let volume = std::f64::consts::FRAC_PI_4 * d * d * 0.5;
        assert!((e.volume - volume).abs() < 1e-12);
        assert!((e.recommended - 15.0 * PSI * volume / BP_ENERGY).abs() < 1e-9);
        assert!((e.charge - e.recommended).abs() < 1e-12, "no stored charge takes the calculator's");
        assert!((e.pressure / PSI - 15.0).abs() < 1e-9);
        assert!((e.force - 15.0 * PSI * e.area).abs() < 1e-6);
        // Two 2-56 pins: the margin is against their upper bound.
        let mut s = r.charge_setup(ch).unwrap().clone();
        s.pins = 2;
        assert!(r.set_charge_setup(ch, s.clone()));
        let e = r.charge(ch).unwrap();
        assert!((e.required - (2.0 * PinKind::Nylon256.upper() + FRICTION_NORMAL)).abs() < 1e-9);
        assert!((e.holds - (2.0 * PinKind::Nylon256.lower() + FRICTION_NORMAL)).abs() < 1e-9);
        assert!((e.margin - e.force / e.required).abs() < 1e-12);
        // Entered grams give the reverse: half the charge, half the pressure.
        s.charge = Some(e.recommended / 2.0);
        assert!(r.set_charge_setup(ch, s));
        let half = r.charge(ch).unwrap();
        assert!((half.pressure / PSI - 7.5).abs() < 1e-9);
        assert!(half.stored && half.margin < e.margin);
    }

    #[test]
    fn sizing_by_force_gives_the_margin_over_the_strongest_pins() {
        let (mut r, [_, upper, main, _]) = rocket();
        let setup = ChargeSetup { joint: Some(main), pins: 3, pin: PinKind::Nylon440, size_by: SizeBy::Force, margin: 1.5, ..Default::default() };
        let ch = charge(&mut r, upper, 0.45, setup);
        let e = r.charge(ch).unwrap();
        let wanted = (3.0 * PinKind::Nylon440.upper() + FRICTION_NORMAL) * 1.5;
        assert!((e.force - wanted).abs() < 1e-6 * wanted, "{} vs {wanted}", e.force);
        assert!((e.margin - 1.5).abs() < 1e-9);
        assert!(e.breaks());
        // No pins: the floor pressure still pushes the gear out.
        let none = ChargeSetup { joint: Some(main), size_by: SizeBy::Force, ..Default::default() };
        assert!(r.set_charge_setup(ch, none));
        assert!((r.charge(ch).unwrap().sized_pressure - MIN_SIZED_PRESSURE).abs() < 1e-9);
    }

    #[test]
    fn a_backup_is_a_fifth_or_half_a_gram_more_than_its_primary() {
        assert!((backup_mass(0.0100) - 0.0120).abs() < 1e-12, "a fifth more of a large charge");
        assert!((backup_mass(0.0010) - 0.0015).abs() < 1e-12, "half a gram more of a small one");
        let (mut r, [_, upper, main, _]) = rocket();
        let primary = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), pins: 2, ..Default::default() });
        let backup = charge(&mut r, upper, 0.40, ChargeSetup { joint: Some(main), role: ChargeRole::Backup, ..Default::default() });
        let (p, b) = (r.charge(primary).unwrap(), r.charge(backup).unwrap());
        assert!((b.recommended - backup_mass(p.charge)).abs() < 1e-12);
        assert_eq!((b.pins, b.pin), (2, PinKind::Nylon256), "the pins are the primary's");
        assert_eq!(r.charges_at(main), vec![primary, backup]);
        assert_eq!(r.joint_ejection(main).unwrap().part, Some(primary), "the joint is the primary's");
        // The primary's entered charge carries to the backup.
        let mut s = r.charge_setup(primary).unwrap().clone();
        s.charge = Some(0.01);
        r.set_charge_setup(primary, s);
        assert!((r.charge(backup).unwrap().charge - 0.012).abs() < 1e-12);
    }

    #[test]
    fn a_charge_weighs_its_powder_and_a_holder() {
        let (mut r, [_, upper, main, _]) = rocket();
        let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), charge: Some(0.002), ..Default::default() });
        let m = r.component_mass(ch).unwrap().mass;
        assert!((m - (HOLDER_MASS + 0.002)).abs() < 1e-9, "{m}");
    }

    #[test]
    fn a_joint_with_no_charge_part_still_has_the_suggestion() {
        let (mut r, [_, upper, main, _]) = rocket();
        let c = chute(&mut r, upper, 0.1);
        r.set_device_joint(c, JointChoice::Joint(main));
        let e = r.joint_ejection(main).expect("the suggestion");
        assert_eq!(e.part, None);
        assert!((e.pressure / PSI - 15.0).abs() < 1e-9);
        assert!(r.charge_parts().is_empty());
    }

    #[test]
    fn pins_are_sized_for_the_load_with_a_safety_and_at_least_two() {
        // With no friction credited: the old rule.
        assert_eq!(pins_for(10.0, 138.0, 0.0), 2);
        assert_eq!(pins_for(400.0, 138.0, 0.0), 6);
        assert_eq!(pins_for(f64::NAN, 138.0, 0.0), MIN_PINS);
        assert_eq!(pins_for(1e9, 138.0, 0.0), MAX_PINS);
        // The friction hold counts toward the pins' share, but two pins are the fewest that are fitted.
        assert_eq!(pins_for(400.0, 138.0, 414.0), 3);
        assert_eq!(pins_for(400.0, 138.0, 138.0), 5);
        assert_eq!(pins_for(300.0, 138.0, 500.0), MIN_PINS);
    }

    #[test]
    fn friction_that_holds_the_load_with_the_safety_needs_no_pins() {
        let f = FRICTION_NORMAL;
        // Exactly at the threshold: load x safety = friction.
        assert!(friction_enough(f / PIN_SAFETY, f));
        assert_eq!(pins_for(f / PIN_SAFETY, 138.0, f), 0);
        // Just over it: pins are needed, and at least the symmetric two.
        assert!(!friction_enough(f / PIN_SAFETY * 1.01, f));
        assert_eq!(pins_for(f / PIN_SAFETY * 1.01, 138.0, f), MIN_PINS);
        // No load at all, or no friction to count on.
        assert_eq!(pins_for(0.0, 138.0, f), 0);
        assert_eq!(pins_for(0.0, 138.0, 0.0), MIN_PINS);
        assert!(!friction_enough(f64::NAN, f));
    }

    #[test]
    fn a_tighter_fit_holds_more_and_leaks_less() {
        let (mut r, [_, upper, main, _]) = rocket();
        let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), ..Default::default() });
        let at = |r: &mut Rocket, fit: JointFit, friction: Option<f64>| {
            let mut s = r.charge_setup(ch).unwrap().clone();
            s.fit = fit;
            s.friction = friction;
            r.set_charge_setup(ch, s);
            r.charge(ch).unwrap()
        };
        let [tight, normal, loose] = JointFit::ALL.map(|f| at(&mut r, f, None));
        assert!(tight.friction > normal.friction && normal.friction > loose.friction);
        assert!((normal.friction - 10.0 * LBF).abs() < 1e-9 && !normal.friction_stored);
        assert!(tight.leak_area < normal.leak_area && normal.leak_area < loose.leak_area);
        // The share of the bore's circumference times the effective gap.
        let d = normal.compartment.inner_diameter;
        assert!((normal.leak_area - std::f64::consts::PI * d * LEAK_SHARE * LEAK_GAP_NORMAL).abs() < 1e-12, "{}", normal.leak_area);
        // A typed friction hold overrides the fit's and sets the recommendation's threshold.
        let typed = at(&mut r, JointFit::Normal, Some(100.0));
        assert!((typed.friction - 100.0).abs() < 1e-9 && typed.friction_stored);
        assert!(typed.pin_check(49.0).friction_enough && !typed.pin_check(51.0).friction_enough);
        assert_eq!(typed.pin_check(49.0).recommended, 0);
        // The pins add to it.
        let mut s = r.charge_setup(ch).unwrap().clone();
        s.pins = 2;
        r.set_charge_setup(ch, s);
        let both = r.charge(ch).unwrap();
        assert!((both.holds - (2.0 * both.pin.lower() + 100.0)).abs() < 1e-9);
    }

    #[test]
    fn the_energy_splits_by_mass_and_stops_when_the_joint_does_not_break() {
        // 15 psi on 18 cm^2 over 0.1 m stroke is about 19 J.
        let (p, a, v, s) = (15.0 * PSI, 0.0018, 0.0009, 0.1);
        let e = separation_energy(p, v, a, s, 0.0, 0.0);
        assert!(e > 0.9 * p * a * s * 0.9 && e < p * a * s, "{e}");
        assert!(separation_energy(p, v, a, s, 400.0, 0.0) == 0.0, "pins that the pressure cannot shear");
        assert!(separation_energy(p, v, a, s, 100.0, 0.0) < e);
        // Momentum: m1 v1 = m2 v2 and the relative speed is v1 + v2.
        let rel = relative_speed(e, 1.0, 3.0);
        let (v1, v2) = (rel * 3.0 / 4.0, rel / 4.0);
        assert!((0.5 * v1 * v1 * 1.0 + 0.5 * v2 * v2 * 3.0 - e).abs() < 1e-9);
        assert_eq!(relative_speed(0.0, 1.0, 1.0), 0.0);
    }

    #[test]
    fn a_setup_round_trips_and_bad_numbers_are_dropped() {
        let (mut r, [_, upper, main, _]) = rocket();
        let setup = ChargeSetup {
            charge: Some(0.0015),
            role: ChargeRole::Backup,
            joint: Some(main),
            pins: 3,
            pin: PinKind::Custom(150.0),
            size_by: SizeBy::Force,
            pressure: Some(10.0 * PSI),
            margin: 1.8,
            packing: Packing::Piston,
            fit: JointFit::Tight,
            friction: Some(60.0),
            tests: vec![TestShot { date: "2026-12-03".into(), charge: 0.002, passed: true, note: "clean".into() }],
        };
        let ch = charge(&mut r, upper, 0.45, setup.clone());
        assert!(!r.set_charge_setup(ch, setup.clone()), "the same setup changes nothing");
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.charge_setup(ch), Some(&setup));
        assert!(!r.set_charge_setup(9999, setup), "no such charge");
        let bad = ChargeSetup { charge: Some(f64::NAN), pins: 200, pressure: Some(-1.0), margin: f64::NAN, pin: PinKind::Custom(-3.0), ..Default::default() }
            .sanitized();
        assert_eq!((bad.charge, bad.pins, bad.pressure, bad.margin, bad.pin), (None, MAX_PINS, None, DEFAULT_MARGIN, PinKind::Nylon256));
    }

    #[test]
    fn a_document_that_stored_setups_per_joint_still_loads() {
        // The earlier shape kept an `ejection` map in the recovery choices; serde ignores what it no longer has.
        use ciborium::Value;
        let (r, _) = rocket();
        let mut value: Value = ciborium::from_reader(&*{
            let mut out = Vec::new();
            ciborium::into_writer(&r, &mut out).unwrap();
            out
        })
        .unwrap();
        if let Value::Map(entries) = &mut value {
            let old = Value::Map(vec![(Value::Text("ejection".into()), Value::Map(vec![(Value::Integer(7.into()), Value::Map(vec![(Value::Text("pins".into()), Value::Integer(2.into()))]))]))]);
            entries.push((Value::Text("recovery".into()), old));
        }
        let mut bytes = Vec::new();
        ciborium::into_writer(&value, &mut bytes).unwrap();
        let back: Rocket = ciborium::from_reader(&*bytes).unwrap();
        assert!(back.recovery.is_empty());
    }

    #[test]
    fn removing_the_charge_part_removes_its_mass_and_setup() {
        let (mut r, [_, upper, main, _]) = rocket();
        let before = r.dry_mass().mass;
        let ch = charge(&mut r, upper, 0.45, ChargeSetup { joint: Some(main), ..Default::default() });
        assert!(r.dry_mass().mass > before);
        r.remove_internal(ch);
        assert!((r.dry_mass().mass - before).abs() < 1e-12);
    }
}
