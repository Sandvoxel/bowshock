//! The words for the recovery plan, shared by the inspector and Station Lanes: what an event is called, how an opened joint is
//! summed up and what a hover says about it.

use bowshock_model::{DeployEvent, Deployment, OpenedJoint, RecoveryPlan};

use crate::units::{self, Quantity, UnitSystem};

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

/// "Separates · apogee (Drogue)": what the name column says of an opened joint.
pub fn joint_label(plan: &RecoveryPlan, joint: &OpenedJoint, units: UnitSystem) -> String {
    let mut text = format!("Separates · {}", when(joint.trigger, units));
    if let Some(first) = joint.opened_by.first().and_then(|id| plan.device(*id)) {
        text.push_str(&format!(" ({}", first.name));
        if joint.opened_by.len() > 1 {
            text.push_str(&format!(" +{}", joint.opened_by.len() - 1));
        }
        text.push(')');
    }
    text
}

/// The same in less room: "apogee · Drogue".
pub fn joint_short(plan: &RecoveryPlan, joint: &OpenedJoint, units: UnitSystem) -> String {
    match joint.opened_by.first().and_then(|id| plan.device(*id)) {
        Some(first) => format!("{} · {}", when(joint.trigger, units), first.name),
        None => when(joint.trigger, units),
    }
}

/// What hovering a joint says: when and by what it opens, and whether the pieces stay tied.
pub fn joint_tip(plan: &RecoveryPlan, joint: &OpenedJoint, units: UnitSystem) -> String {
    format!("{} · {}", joint_short(plan, joint, units), if joint.tethered { "tied by cord" } else { "not tied" })
}
