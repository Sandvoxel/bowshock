use serde::{Deserialize, Serialize};

use super::{
    DEFAULT_MARGIN, FRICTION_LOOSE, FRICTION_NORMAL, FRICTION_TIGHT, LBF, LEAK_GAP_LOOSE, LEAK_GAP_NORMAL, LEAK_GAP_TIGHT, LEAK_SHARE, MAX_CHARGE,
    MAX_FRICTION, MAX_PINS, MAX_TESTS, NYLON_SHEAR_LOWER, NYLON_SHEAR_UPPER,
};
use crate::PartId;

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

    /// The force that shears one pin of strength `shear` (psi) over the area `pi/4 (d - k p)^2`, N; a custom pin's own force.
    fn shear_force(self, shear: f64, k: f64) -> f64 {
        match (self.thread(), self) {
            (Some((d, tpi)), _) => shear * LBF * std::f64::consts::FRAC_PI_4 * (d - k / tpi).powi(2),
            (None, PinKind::Custom(n)) => n,
            (None, _) => 0.0,
        }
    }

    /// The force that shears one pin at the **lower** bound, N: `NYLON_SHEAR_LOWER` over the minor-diameter area
    /// `pi/4 (d - 1.22687 p)^2`. What to check that the pins hold with.
    pub fn lower(self) -> f64 {
        self.shear_force(NYLON_SHEAR_LOWER, 1.226_87)
    }

    /// The force that shears one pin at the **upper** bound, N: `NYLON_SHEAR_UPPER` over the pitch-diameter area
    /// `pi/4 (d - 0.6495 p)^2`. What to size a charge that has to break them with.
    pub fn upper(self) -> f64 {
        self.shear_force(NYLON_SHEAR_UPPER, 0.649_5)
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

/// How snug a coupler or shoulder sits in its tube: sets the default friction hold and the air-leak gap. Both are the model's own
/// estimates, not measurements; the friction can be typed over per joint ([`ChargeSetup::friction`]).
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

/// The equivalent area (m^2) of the leak of a joint of inner `diameter` (m) with `fit`: the `LEAK_SHARE` of its circumference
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

/// What the parachute is packed with against the charge's flame; it only changes the note on the charge.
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

/// An ejection charge part's settings ([`InternalKind::EjectionCharge`](crate::InternalKind)). The defaults are the calculator's
/// charge at [`DEFAULT_PRESSURE`](super::DEFAULT_PRESSURE), on the joint its tube faces, with no pins.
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
    /// [`DEFAULT_PRESSURE`](super::DEFAULT_PRESSURE).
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
    /// The setup with every number made finite and in range: charges `0..=``MAX_CHARGE`, at most [`MAX_PINS`] pins, positive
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
