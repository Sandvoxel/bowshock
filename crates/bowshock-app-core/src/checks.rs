//! The checks the app raises (issues, Inspector notes, chips, verdicts) as data: each can be switched off and most have a threshold.
//! A user setting (Preferences > Checks); [`Checks::limits`] feeds `bowshock_sim::from_model`, the rest is read by its producer. Flight-blocking checks are locked on.

use std::collections::{BTreeMap, BTreeSet};

use bowshock_sim::from_model::{self, Check, Limits};

use bowshock_model::Rocket;
use bowshock_ui::units::Quantity;

/// Rail exit speed (m/s) a flight should have to be stable off the rail (the kit's `ok` chip, "≥ 15").
pub const MIN_RAIL_EXIT: f64 = 15.0;
/// Ground-hit speed (m/s) a landing must stay under: 20 ft/s, the design kit's "< 6.1". A common hobby rule of thumb (mains are
/// usually sized for 15-20 ft/s), not a figure of the NAR or Tripoli safety codes, which ask only for a safe descent.
pub const MAX_GROUND_HIT: f64 = 6.1;
/// Kinetic energy (J) a body may land with: 75 ft-lbf, the limit the NASA Student Launch handbook puts on every section of a
/// recovered rocket.
pub const MAX_LANDING_ENERGY: f64 = 101.69;
/// Static margin (calibers) off the rail that counts as stable.
pub const MIN_OFF_RAIL_CAL: f64 = 1.0;
/// Flutter velocity over the flight's speed below which a fin set is flagged as marginal (a 25 % allowance on a
/// preliminary-design estimate); below 1.0 the estimate says it flutters.
pub const FLUTTER_MIN_MARGIN: f64 = 1.25;
/// Within this of the optimum the delay is fine, s: the default of the ejection-delay tolerance (Preferences > Checks), and the
/// slack the drilling advice of the inspector allows.
pub const DELAY_OK: f64 = 0.5;

/// One check, a row of Preferences > Checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Id {
    /// The rocket has no parts. Locked.
    NoParts,
    /// The active configuration holds no motor. Locked.
    NoMotor,
    /// A motor the database does not know. Locked.
    UnknownMotor,
    /// Unstable, marginal or over-stable (the document's bands).
    Stability,
    /// No nose cone.
    NoNose,
    /// No motor mount.
    NoMotorMount,
    /// A stage that holds no motor.
    StageEmpty,
    /// Several motors in one stage.
    Cluster,
    /// A motor wider or longer than its mount.
    MotorFit,
    /// A motor sticking out of the front of its mount into something solid.
    MotorClash,
    /// A coupler too short in a tube.
    CouplerDepth,
    /// No joint behind the upper motor.
    NoJoint,
    /// Thrust-to-weight.
    ThrustToWeight,
    /// No recovery device.
    NoRecovery,
    /// A device waits on an ejection charge that is not there.
    EjectionCharge,
    /// An avionics bay's open end faces a compartment with an ejection charge.
    BayOpenEnd,
    /// How the airframe comes apart.
    RecoveryPlan,
    /// A fin tab that does not fit.
    FinTab,
    /// A parachute that does not pack in its tube.
    Packing,
    /// Fin flutter margin.
    Flutter,
    /// Ejection delay far from the optimum.
    EjectionDelay,
    /// Rail exit speed.
    RailExit,
    /// Stability off the rail.
    OffRail,
    /// Landing speed (Simulate, and each device's descent rate in the Inspector).
    LandingSpeed,
    /// Landing kinetic energy.
    LandingEnergy,
    /// A landing outside the field.
    OutsideField,
}

/// What a check's threshold is: a quantity (so it reads in the user's units), its default in SI and what it is called.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Threshold {
    /// The unit family of the value.
    pub quantity: Quantity,
    /// The default, SI.
    pub default: f64,
    /// What the value is ("Minimum margin").
    pub label: &'static str,
    /// The smallest value accepted, SI.
    pub min: f64,
    /// The unit shown beside a value with no unit family ("×", ":1", "J").
    pub suffix: &'static str,
}

/// What a rocket says about whether a check runs for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stance {
    /// No override: the user's setting decides.
    Follow,
    /// Runs for this rocket whatever the setting says.
    On,
    /// Off for this rocket whatever the setting says.
    Off,
}

/// The page a check is listed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// Raised by the rocket as built (the status strip).
    Build,
    /// Judged by flying it (the strip, the Inspector).
    Flight,
    /// The verdicts of the Simulate results.
    Simulate,
}

impl Id {
    /// Every check, in the order of the page: locked ones first.
    pub const ALL: [Id; 26] = [
        Id::NoParts,
        Id::NoMotor,
        Id::UnknownMotor,
        Id::Stability,
        Id::NoNose,
        Id::NoMotorMount,
        Id::StageEmpty,
        Id::Cluster,
        Id::MotorFit,
        Id::MotorClash,
        Id::CouplerDepth,
        Id::NoJoint,
        Id::ThrustToWeight,
        Id::NoRecovery,
        Id::EjectionCharge,
        Id::BayOpenEnd,
        Id::RecoveryPlan,
        Id::FinTab,
        Id::Packing,
        Id::Flutter,
        Id::EjectionDelay,
        Id::RailExit,
        Id::OffRail,
        Id::LandingSpeed,
        Id::LandingEnergy,
        Id::OutsideField,
    ];

    /// The name in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Id::NoParts => "no_parts",
            Id::NoMotor => "no_motor",
            Id::UnknownMotor => "unknown_motor",
            Id::Stability => "stability",
            Id::NoNose => "no_nose",
            Id::NoMotorMount => "no_motor_mount",
            Id::StageEmpty => "stage_empty",
            Id::Cluster => "cluster",
            Id::MotorFit => "motor_fit",
            Id::MotorClash => "motor_clash",
            Id::CouplerDepth => "coupler_depth",
            Id::NoJoint => "no_joint",
            Id::ThrustToWeight => "thrust_to_weight",
            Id::NoRecovery => "no_recovery",
            Id::EjectionCharge => "ejection_charge",
            Id::BayOpenEnd => "bay_open_end",
            Id::RecoveryPlan => "recovery_plan",
            Id::FinTab => "fin_tab",
            Id::Packing => "packing",
            Id::Flutter => "flutter",
            Id::EjectionDelay => "ejection_delay",
            Id::RailExit => "rail_exit",
            Id::OffRail => "off_rail",
            Id::LandingSpeed => "landing_speed",
            Id::LandingEnergy => "landing_energy",
            Id::OutsideField => "outside_field",
        }
    }

    /// The id named `key` in a settings or document file; `None` for one this build does not know.
    pub fn from_key(key: &str) -> Option<Id> {
        Id::ALL.into_iter().find(|id| id.key() == key)
    }

    /// Whether the check cannot be switched off: without it the rocket cannot fly at all.
    pub fn locked(self) -> bool {
        matches!(self, Id::NoParts | Id::NoMotor | Id::UnknownMotor)
    }

    /// Where the page lists it.
    pub fn group(self) -> Group {
        match self {
            Id::NoParts
            | Id::NoMotor
            | Id::UnknownMotor
            | Id::Stability
            | Id::NoNose
            | Id::NoMotorMount
            | Id::StageEmpty
            | Id::Cluster
            | Id::MotorFit
            | Id::MotorClash
            | Id::CouplerDepth
            | Id::NoJoint
            | Id::ThrustToWeight
            | Id::NoRecovery
            | Id::EjectionCharge
            | Id::BayOpenEnd
            | Id::RecoveryPlan
            | Id::FinTab => Group::Build,
            Id::Packing | Id::Flutter | Id::EjectionDelay => Group::Flight,
            Id::RailExit | Id::OffRail | Id::LandingSpeed | Id::LandingEnergy | Id::OutsideField => Group::Simulate,
        }
    }

    /// The name of the row.
    pub fn label(self) -> &'static str {
        match self {
            Id::NoParts => "Rocket has no parts",
            Id::NoMotor => "No motor",
            Id::UnknownMotor => "Motor not in the database",
            Id::Stability => "Stability margin",
            Id::NoNose => "No nose cone",
            Id::NoMotorMount => "No motor mount",
            Id::StageEmpty => "Stage without a motor",
            Id::Cluster => "Motor cluster",
            Id::MotorFit => "Motor fit",
            Id::MotorClash => "Motor against solid parts",
            Id::CouplerDepth => "Coupler depth",
            Id::NoJoint => "No joint behind the upper motor",
            Id::ThrustToWeight => "Thrust to weight",
            Id::NoRecovery => "No recovery device",
            Id::EjectionCharge => "Deploys on ejection without a charge",
            Id::BayOpenEnd => "Bay open to an ejection charge",
            Id::RecoveryPlan => "How the airframe comes apart",
            Id::FinTab => "Fin tab fit",
            Id::Packing => "Recovery device packing",
            Id::Flutter => "Fin flutter",
            Id::EjectionDelay => "Ejection delay",
            Id::RailExit => "Rail exit speed",
            Id::OffRail => "Stability off the rail",
            Id::LandingSpeed => "Landing speed",
            Id::LandingEnergy => "Landing energy",
            Id::OutsideField => "Landing outside the field",
        }
    }

    /// One line under the name: what the check says is wrong.
    pub fn note(self) -> &'static str {
        match self {
            Id::NoParts => "Nothing to fly. Always on.",
            Id::NoMotor => "A flight needs a motor in the active configuration. Always on.",
            Id::UnknownMotor => "A motor the database cannot load cannot be flown. Always on.",
            Id::Stability => "Unstable, marginal or over-stable at liftoff. The bands are set per rocket.",
            Id::NoNose => "The front is blunt, so the margin is optimistic.",
            Id::NoMotorMount => "The airframe has nowhere to hold a motor.",
            Id::StageEmpty => "A stage holds no motor while another does.",
            Id::Cluster => "Several motors in one stage: only the first is simulated.",
            Id::MotorFit => "A motor wider or longer than its mount by more than the tolerance.",
            Id::MotorClash => {
                "A motor sticking out of the front of its mount into a bulkhead, tube, bay, mass or the airframe's wall. Under 1 mm is a warning."
            }
            Id::CouplerDepth => "A coupler that goes less than this far into a tube it joins.",
            Id::NoJoint => "A staged rocket with no joint behind the upper motor.",
            Id::ThrustToWeight => "Liftoff thrust over weight below the minimum.",
            Id::NoRecovery => "No parachute or streamer.",
            Id::EjectionCharge => "A device deploys on ejection in a stage whose motor has no charge.",
            Id::BayOpenEnd => "An avionics bay has an open end facing a compartment with an ejection charge: the gas goes into the bay.",
            Id::RecoveryPlan => "Loose parts and unconnected sections after separation.",
            Id::FinTab => "A through-the-wall tab that does not fit its slot.",
            Id::Packing => "A parachute or cord that is wider than its tube or past its end.",
            Id::Flutter => "Fin flutter speed over rocket speed below the minimum. Under 1× is an error.",
            Id::EjectionDelay => "The ejection delay is off the optimum by more than the tolerance (an error beyond six times it).",
            Id::RailExit => "Leaves the rail slower than the minimum.",
            Id::OffRail => "Stability margin off the rail below the minimum. An error.",
            Id::LandingSpeed => "Hits the ground faster than this; also each device's descent rate (an error beyond 1.5 times it).",
            Id::LandingEnergy => "A body lands with more kinetic energy than this (75 ft·lbf, the NASA Student Launch limit).",
            Id::OutsideField => "The landing is farther than the flight's field radius.",
        }
    }

    /// The threshold, for the checks that have one.
    pub fn threshold(self) -> Option<Threshold> {
        let t = |quantity, default, label, min, suffix| Some(Threshold { quantity, default, label, min, suffix });
        match self {
            Id::MotorFit => t(Quantity::Length, from_model::FIT_TOL, "Tolerance", 0.0, ""),
            Id::CouplerDepth => t(Quantity::Scalar, from_model::COUPLER_DEPTH, "Minimum depth, body diameters", 0.0, "×"),
            Id::ThrustToWeight => t(Quantity::Scalar, from_model::MIN_THRUST_TO_WEIGHT, "Minimum", 0.0, ":1"),
            Id::Flutter => t(Quantity::Scalar, FLUTTER_MIN_MARGIN, "Minimum margin", 1.0, "×"),
            Id::EjectionDelay => t(Quantity::Time, DELAY_OK, "Tolerance", 0.05, ""),
            Id::RailExit => t(Quantity::Velocity, MIN_RAIL_EXIT, "Minimum speed", 0.0, ""),
            Id::OffRail => t(Quantity::Calibers, MIN_OFF_RAIL_CAL, "Minimum margin", 0.0, ""),
            Id::LandingSpeed => t(Quantity::Velocity, MAX_GROUND_HIT, "Maximum speed", 0.5, ""),
            Id::LandingEnergy => t(Quantity::Scalar, MAX_LANDING_ENERGY, "Maximum energy", 1.0, "J"),
            _ => None,
        }
    }

    /// The check of the health list this one is, if it is one.
    fn sim(self) -> Option<Check> {
        Some(match self {
            Id::Stability => Check::Stability,
            Id::NoNose => Check::NoNose,
            Id::NoMotorMount => Check::NoMotorMount,
            Id::StageEmpty => Check::StageEmpty,
            Id::Cluster => Check::Cluster,
            Id::MotorFit => Check::MotorFit,
            Id::MotorClash => Check::MotorClash,
            Id::CouplerDepth => Check::CouplerDepth,
            Id::NoJoint => Check::NoJoint,
            Id::ThrustToWeight => Check::ThrustToWeight,
            Id::NoRecovery => Check::NoRecovery,
            Id::EjectionCharge => Check::EjectionCharge,
            Id::BayOpenEnd => Check::BayOpenEnd,
            Id::RecoveryPlan => Check::RecoveryPlan,
            Id::FinTab => Check::FinTab,
            Id::Flutter => Check::Flutter,
            Id::EjectionDelay => Check::EjectionDelay,
            _ => return None,
        })
    }

    /// What `rocket` overrides about whether this check runs.
    pub fn stance(self, rocket: &Rocket) -> Stance {
        match rocket.check_override(self.key()).and_then(|o| o.enabled) {
            None => Stance::Follow,
            Some(true) => Stance::On,
            Some(false) => Stance::Off,
        }
    }

    /// The threshold `rocket` overrides for this check, SI.
    pub fn threshold_override(self, rocket: &Rocket) -> Option<f64> {
        rocket.check_override(self.key()).and_then(|o| o.threshold)
    }

    /// Whether `rocket` overrides anything about this check.
    pub fn overridden(self, rocket: &Rocket) -> bool {
        rocket.check_override(self.key()).is_some()
    }

    /// The check that raises a health-list line tagged `check`.
    pub fn of_check(check: Check) -> Id {
        Id::ALL.into_iter().find(|id| id.sim() == Some(check)).expect("every health-list check has an id")
    }

    /// Whether this check is enabled by default (`LandingEnergy` is opt-in; ground hit defaults to speed only).
    pub fn default_on(self) -> bool {
        self != Id::LandingEnergy
    }
}

/// Which checks differ from their default enabled state and which thresholds were changed; everything else is the default.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Checks {
    off: BTreeSet<Id>,
    on: BTreeSet<Id>,
    values: BTreeMap<Id, f64>,
}

impl Checks {
    /// Whether `id` runs: a locked check always does.
    pub fn on(&self, id: Id) -> bool {
        id.locked() || if id.default_on() { !self.off.contains(&id) } else { self.on.contains(&id) }
    }

    /// The threshold of `id`, SI. Zero for a check without one.
    pub fn value(&self, id: Id) -> f64 {
        self.values.get(&id).copied().or_else(|| id.threshold().map(|t| t.default)).unwrap_or(0.0)
    }

    /// Switches `id` on or off; a locked check stays on.
    pub fn set_on(&mut self, id: Id, on: bool) {
        if id.locked() {
            return;
        }
        if id.default_on() {
            if on {
                self.off.remove(&id);
            } else {
                self.off.insert(id);
            }
        } else if on {
            self.on.insert(id);
        } else {
            self.on.remove(&id);
        }
    }

    /// Sets the threshold of `id` (SI), kept to its smallest accepted value; a value that is not a number is ignored.
    pub fn set_value(&mut self, id: Id, value: f64) {
        let Some(t) = id.threshold().filter(|_| value.is_finite()) else { return };
        let value = value.max(t.min);
        if (value - t.default).abs() < 1e-12 {
            self.values.remove(&id);
        } else {
            self.values.insert(id, value);
        }
    }

    /// Whether `id` is as shipped: at its default enabled state and threshold.
    pub fn is_default(&self, id: Id) -> bool {
        self.on(id) == id.default_on() && !self.values.contains_key(&id)
    }

    /// Whether every check is as shipped.
    pub fn all_default(&self) -> bool {
        self.off.is_empty() && self.on.is_empty() && self.values.is_empty()
    }
    /// These checks with `rocket`'s overrides applied: an override switches a check on or off (a locked one stays on) and replaces its threshold.
    /// An id this build does not know is skipped.
    pub fn with_overrides(&self, rocket: &Rocket) -> Checks {
        let mut out = self.clone();
        for (key, over) in rocket.check_overrides() {
            let Some(id) = Id::from_key(key) else { continue };
            if let Some(on) = over.enabled {
                out.set_on(id, on);
            }
            if let (Some(t), Some(v)) = (id.threshold(), over.threshold.filter(|v| v.is_finite())) {
                out.values.insert(id, v.max(t.min));
            }
        }
        out
    }

    /// Puts `id` back to on, at its default threshold.
    pub fn reset(&mut self, id: Id) {
        self.off.remove(&id);
        self.on.remove(&id);
        self.values.remove(&id);
    }

    /// Puts every check back.
    pub fn reset_all(&mut self) {
        *self = Checks::default();
    }

    /// What the health list of `bowshock_sim::from_model` runs and judges by.
    pub fn limits(&self) -> Limits {
        Limits {
            off: Id::ALL.into_iter().filter(|id| !self.on(*id)).filter_map(Id::sim).collect(),
            fit_tol: self.value(Id::MotorFit),
            coupler_depth: self.value(Id::CouplerDepth),
            min_thrust_to_weight: self.value(Id::ThrustToWeight),
        }
    }

    /// Minimum fin flutter margin, `V_f / V`.
    pub fn flutter_min(&self) -> f64 {
        self.value(Id::Flutter)
    }

    /// How far the ejection delay may be off the optimum, s.
    pub fn delay_tolerance(&self) -> f64 {
        self.value(Id::EjectionDelay)
    }

    /// An error beyond this far off the optimum, s.
    pub fn delay_error(&self) -> f64 {
        self.delay_tolerance() * 6.0
    }

    /// How much larger than a mount a motor may be, m; unbounded while the motor-fit check is off.
    pub fn fit_tolerance(&self) -> f64 {
        if self.on(Id::MotorFit) {
            self.value(Id::MotorFit)
        } else {
            f64::INFINITY
        }
    }

    /// The landing speed limit, m/s.
    pub fn landing_speed(&self) -> f64 {
        self.value(Id::LandingSpeed)
    }

    /// An error beyond this descent rate, m/s.
    pub fn descent_error(&self) -> f64 {
        self.landing_speed() * 1.5
    }

    /// Minimum rail exit speed, m/s.
    pub fn rail_exit(&self) -> f64 {
        self.value(Id::RailExit)
    }

    /// Whether a body of `mass` kg landing at `speed` m/s lands hard: over the speed limit or the energy limit, each when its
    /// check is on.
    pub fn lands_hard(&self, speed: f64, mass: f64) -> bool {
        (self.on(Id::LandingSpeed) && speed > self.landing_speed())
            || (self.on(Id::LandingEnergy) && 0.5 * mass * speed * speed > self.value(Id::LandingEnergy))
    }

    /// The settings-file form: `{"off": [keys], "on": [keys], "values": {key: SI value}}`.
    pub fn to_json(&self) -> serde_json::Value {
        let values: serde_json::Map<String, serde_json::Value> = self.values.iter().map(|(id, v)| (id.key().to_string(), (*v).into())).collect();
        let mut obj = serde_json::Map::new();
        obj.insert("off".into(), serde_json::json!(self.off.iter().map(|id| id.key()).collect::<Vec<_>>()));
        if !self.on.is_empty() {
            obj.insert("on".into(), serde_json::json!(self.on.iter().map(|id| id.key()).collect::<Vec<_>>()));
        }
        obj.insert("values".into(), serde_json::Value::Object(values));
        serde_json::Value::Object(obj)
    }

    /// Reads [`to_json`](Self::to_json); a key this build does not know, or a value that is not a number, is skipped.
    pub fn from_json(value: &serde_json::Value) -> Checks {
        let mut checks = Checks::default();
        for key in value.get("off").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str()) {
            if let Some(id) = Id::from_key(key) {
                checks.set_on(id, false);
            }
        }
        for key in value.get("on").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_str()) {
            if let Some(id) = Id::from_key(key) {
                checks.set_on(id, true);
            }
        }
        for (key, v) in value.get("values").and_then(|v| v.as_object()).into_iter().flatten() {
            if let (Some(id), Some(v)) = (Id::from_key(key), v.as_f64()) {
                checks.set_value(id, v);
            }
        }
        checks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_checks_cannot_be_switched_off() {
        let mut checks = Checks::default();
        for id in [Id::NoParts, Id::NoMotor, Id::UnknownMotor] {
            checks.set_on(id, false);
            assert!(checks.on(id), "{id:?}");
        }
        checks.set_on(Id::Flutter, false);
        assert!(!checks.on(Id::Flutter) && !checks.all_default());
        checks.reset(Id::Flutter);
        assert!(checks.all_default());
    }

    #[test]
    fn thresholds_are_clamped_and_defaults_are_not_stored() {
        let mut checks = Checks::default();
        assert_eq!(checks.flutter_min(), 1.25);
        checks.set_value(Id::Flutter, 0.2);
        assert_eq!(checks.flutter_min(), 1.0, "under the smallest accepted");
        checks.set_value(Id::Flutter, 1.25);
        assert!(checks.all_default());
        checks.set_value(Id::Flutter, f64::NAN);
        assert!(checks.all_default());
        checks.set_value(Id::NoNose, 3.0);
        assert!(checks.all_default(), "a check without a threshold has no value");
    }

    #[test]
    fn the_limits_carry_what_is_off_and_the_thresholds() {
        let mut checks = Checks::default();
        checks.set_on(Id::ThrustToWeight, false);
        checks.set_on(Id::Flutter, false);
        checks.set_on(Id::BayOpenEnd, false);
        checks.set_value(Id::MotorFit, 0.002);
        let limits = checks.limits();
        assert_eq!(limits.off, vec![Check::ThrustToWeight, Check::BayOpenEnd, Check::Flutter]);
        assert_eq!(limits.fit_tol, 0.002);
        assert_eq!(limits.coupler_depth, from_model::COUPLER_DEPTH);
    }

    #[test]
    fn a_hard_landing_follows_its_two_checks() {
        let mut checks = Checks::default();
        assert!(!checks.on(Id::LandingEnergy));
        assert!(!checks.lands_hard(5.0, 0.7) && checks.lands_hard(13.8, 0.07) && !checks.lands_hard(6.0, 6.0));
        checks.set_on(Id::LandingEnergy, true);
        assert!(checks.lands_hard(6.0, 6.0));
        checks.set_on(Id::LandingEnergy, false);
        assert!(!checks.lands_hard(6.0, 6.0));
        checks.set_value(Id::LandingSpeed, 4.0);
        assert!(checks.lands_hard(5.0, 0.7));
        checks.set_on(Id::LandingSpeed, false);
        assert!(!checks.lands_hard(50.0, 10.0));
    }

    #[test]
    fn the_checks_survive_the_settings_file_form() {
        let mut checks = Checks::default();
        checks.set_on(Id::NoNose, false);
        checks.set_value(Id::RailExit, 20.0);
        let back = Checks::from_json(&checks.to_json());
        assert_eq!(back, checks);
        assert!(!Checks::from_json(&serde_json::json!({"off": ["from_the_future", "no_nose"], "values": {"rail_exit": "fast"}})).on(Id::NoNose));
        assert_eq!(Checks::from_json(&serde_json::json!(7)), Checks::default());
    }

    #[test]
    fn a_rocket_overrides_the_install_checks_for_itself() {
        use bowshock_model::CheckOverride;
        let mut checks = Checks::default();
        checks.set_on(Id::NoNose, false);
        checks.set_value(Id::RailExit, 20.0);
        let mut rocket = Rocket::default();
        assert_eq!(checks.with_overrides(&rocket), checks);
        rocket.set_check_override("flutter", CheckOverride { enabled: Some(false), threshold: None });
        rocket.set_check_override("no_nose", CheckOverride { enabled: Some(true), threshold: None });
        rocket.set_check_override("rail_exit", CheckOverride { enabled: None, threshold: Some(MIN_RAIL_EXIT) });
        rocket.set_check_override("no_parts", CheckOverride { enabled: Some(false), threshold: None });
        rocket.set_check_override("from_the_future", CheckOverride { enabled: Some(false), threshold: Some(1.0) });
        let mine = checks.with_overrides(&rocket);
        assert!(!mine.on(Id::Flutter) && mine.on(Id::NoNose) && mine.on(Id::NoParts));
        assert_eq!(mine.rail_exit(), MIN_RAIL_EXIT, "an override equal to the shipped default still beats the install value");
        assert!(!checks.on(Id::NoNose) && checks.on(Id::Flutter), "the install checks are untouched");
    }

    #[test]
    fn a_health_line_names_its_check() {
        assert_eq!(Id::of_check(Check::Flutter), Id::Flutter);
        for id in Id::ALL {
            if let Some(c) = id.sim() {
                assert_eq!(Id::of_check(c), id);
            }
        }
    }
}
