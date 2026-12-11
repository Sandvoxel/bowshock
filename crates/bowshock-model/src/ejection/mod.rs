//! Ejection charges: black powder that blows a recovery joint open, the shear pins that hold it shut, and what the two do to each other.
//! A charge is a part ([`InternalKind::EjectionCharge`](crate::InternalKind)); its compartment and results are derived from the parts on every call.

mod charge;
mod compartment;
mod formulas;
mod result;
mod setup;

#[cfg(test)]
mod tests;

pub use formulas::{backup_mass, friction_enough, pins_for, relative_speed};
pub use result::{Compartment, Ejection, PinCheck};
pub use setup::{leak_area, ChargeRole, ChargeSetup, JointFit, Packing, PinKind, SizeBy, TestShot};

/// One pound-force (N).
pub const LBF: f64 = 4.448_221_615;
/// One pound per square inch (Pa).
pub const PSI: f64 = 6_894.757_293;
/// Gas constant of black powder's combustion gas, `22.16 ft lbf / (lbm degR)` in `J / (kg K)`.
pub const BP_R: f64 = 119.23;
/// Combustion temperature of black powder at constant volume, `3307 degR` in K.
pub const BP_T: f64 = 1_837.2;
/// `R T` of black powder gas (J/kg): pressure above ambient times volume over mass. The constants every hobby calculator uses.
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
/// The share of a joint's circumference that leaks, the rest being in contact or taped: a calibration, not a measurement.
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
/// The share of the gas's work that becomes motion of the sections; the packed chute and its blanket take the rest (Fetter 2025).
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
