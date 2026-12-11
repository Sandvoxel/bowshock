//! Motor lookup and the motor copies a document carries.

use bowshock_model as model;
use bowshock_model::MotorRef;
use bowshock_motors::{Motor, MotorDb};

/// The motor `reference` names in `motors`: the exact curve by id when the reference has one the database knows, else by
/// designation and manufacturer (see [`MotorDb::resolve`]).
pub fn find_motor<'a>(motors: &'a MotorDb, reference: &MotorRef) -> Option<&'a Motor> {
    motors.resolve(&reference.id, &reference.designation, &reference.manufacturer)
}

/// Index in `motors` of [`find_motor`]'s motor.
pub fn find_motor_index(motors: &MotorDb, reference: &MotorRef) -> Option<usize> {
    motors.resolve_position(&reference.id, &reference.designation, &reference.manufacturer)
}

/// The document's reference to `motor`: its designation, manufacturer and id, so the same curve is found again even when
/// another motor shares its designation.
pub fn motor_ref(motor: &Motor) -> MotorRef {
    MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()).with_id(motor.id.clone())
}

/// The copy of `motor` a document carries (see [`model::Carried`]): everything a flight needs, nothing of where it came from.
pub fn motor_copy(m: &Motor) -> model::MotorCopy {
    model::MotorCopy {
        id: m.id.clone(),
        designation: m.designation.clone(),
        manufacturer: m.manufacturer.clone(),
        common_name: m.common_name.clone(),
        diameter: m.diameter,
        length: m.length,
        delays: m.delays.clone(),
        propellant_mass: m.propellant_mass,
        total_mass: m.total_mass,
        points: m.points.clone(),
        approximated: m.approximated,
        listed_impulse: m.thrustcurve.as_ref().map_or(0.0, |i| i.listed_impulse),
    }
}

/// The motor a carried copy describes: no comments or offers, and of the ThrustCurve metadata only the certified impulse the curve is flown at
/// (so the copy flies as the original did).
pub fn motor_from_copy(c: &model::MotorCopy) -> Motor {
    Motor {
        id: c.id.clone(),
        thrustcurve: (c.listed_impulse > 0.0).then(|| bowshock_motors::ThrustCurveInfo { listed_impulse: c.listed_impulse, ..Default::default() }),
        designation: c.designation.clone(),
        manufacturer: c.manufacturer.clone(),
        common_name: c.common_name.clone(),
        diameter: c.diameter,
        length: c.length,
        delays: c.delays.clone(),
        propellant_mass: c.propellant_mass,
        total_mass: c.total_mass,
        points: c.points.clone(),
        approximated: c.approximated,
        comments: Vec::new(),
        offers: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::stage_motor::thrust_curve;
    use super::*;

    #[test]
    fn motor_copy_round_trips_the_curve_and_masses() {
        let m = bowshock_motors::parse_eng("H128W 29 194 14 0.09408 0.2016 AT\n0.024 102.4\n0.5 180\n1.29 0\n").unwrap().remove(0);
        let back = motor_from_copy(&motor_copy(&m));
        assert_eq!(back.id, m.id);
        assert_eq!(back.points, m.points);
        assert_eq!((back.propellant_mass, back.total_mass, back.diameter, back.length), (m.propellant_mass, m.total_mass, m.diameter, m.length));
        assert_eq!(back.delays, m.delays);
        assert_eq!(back.content_hash(), m.content_hash());
    }

    /// A catalogue motor's copy flies the certified impulse, as the motor does: the J570W file holds 1033.8 N·s and the motor is certified at 973.1.
    #[test]
    fn a_copy_of_a_listed_motor_flies_the_certified_impulse() {
        let db = MotorDb::bundled();
        let m = db.find("J570W").unwrap();
        let back = motor_from_copy(&motor_copy(m));
        assert!((m.certified_scale() - 0.9413).abs() < 1e-4 && back.certified_scale() == m.certified_scale());
        assert_eq!(back.flown_points(), m.flown_points());
        assert!((back.total_impulse() - 973.1).abs() < 1e-3);
        // and the flight's curve is the motor's own figures: what the motor picker shows is what flies
        let curve = thrust_curve(m);
        assert!((curve.total_impulse() - m.total_impulse()).abs() < 1e-9 && (curve.thrust(0.5) - m.thrust(0.5)).abs() < 1e-9);
        assert_eq!(curve.points, thrust_curve(&back).points);
    }
}
