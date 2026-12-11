use super::formulas::{charge_mass, friction_enough, pins_for};
use super::setup::{ChargeRole, JointFit, PinKind, SizeBy};
use super::{MAX_PINS, MIN_MARGIN, PIN_SAFETY, TEST_LADDER};
use crate::recovery::RecoveryJoint;
use crate::PartId;

/// The compartment a charge fires into: the tube from where the gas starts (the joint, or the far end of a coupler through it) to
/// the nearest closed end (a bulkhead, solid ring or coupler, else the tube's far end).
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

/// A charge worked out: pressure `P = m R T / V` above ambient (not scaled for altitude), force `F = P A` on the bulkhead, and the
/// margin of `F` over the pins at their upper bound plus the friction hold.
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
    /// The energy that parts the two sides, J (see `separation_energy`(super::formulas::separation_energy)).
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
    /// ([`pins_for`]): what to fit. Zero when [`friction_enough`](Self::friction_enough); otherwise at least `MIN_PINS`(super::MIN_PINS).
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
