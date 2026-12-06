//! The words for the recovery plan, shared by the inspector and Station Lanes: what an event is called and what opens a joint.

use bowshock_model::{DeployEvent, Deployment, OpenedJoint, RecoveryPlan};

use bowshock_ui::units::{self, Quantity, UnitSystem};

/// An event in a few words: "apogee", "ejection", "200 m".
pub fn event_word(event: DeployEvent, units: UnitSystem) -> String {
    match event {
        DeployEvent::Apogee => "apogee".into(),
        DeployEvent::Ejection => "ejection".into(),
        DeployEvent::TimeFromLaunch => "launch".into(),
        DeployEvent::Altitude(h) => units::with_unit(h, Quantity::Altitude, units),
        DeployEvent::SpeedBelow(v) => format!("below {}", units::with_unit(v, Quantity::Velocity, units)),
        DeployEvent::TiltAbove(a) => format!("tilt {}", units::with_unit(a, Quantity::Angle, units)),
    }
}

/// The event with its delay: "apogee", "apogee +1.5 s".
pub fn when(d: Deployment, units: UnitSystem) -> String {
    if d.delay > 1e-9 {
        format!("{} +{}", event_word(d.event, units), units::with_unit(d.delay, Quantity::Time, units))
    } else {
        event_word(d.event, units)
    }
}

/// When an opened joint opens and what opens it: `("apogee", Some("Drogue"))`, `("ejection", Some("Parachute +1"))` (a second
/// device that opens it is counted, not named).
pub fn joint_words(plan: &RecoveryPlan, joint: &OpenedJoint, units: UnitSystem) -> (String, Option<String>) {
    let by = joint.opened_by.first().and_then(|id| plan.device(*id)).map(|first| match joint.opened_by.len() {
        1 => first.name.clone(),
        n => format!("{} +{}", first.name, n - 1),
    });
    (when(joint.trigger, units), by)
}
