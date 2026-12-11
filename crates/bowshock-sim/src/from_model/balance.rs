//! Static balance of a rocket: mass, CG, CP and stability margin.

use bowshock_model::Rocket;
use bowshock_motors::MotorDb;

use super::stage_motor::flown_motors;
use super::{vehicle, BridgeError, Phase};
use crate::aero::Aero;
use crate::atmosphere::Atmosphere;

/// Static mass, CG and CP of the vehicle: what the status strip shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Balance {
    /// Total mass, kg (dry parts plus motors, see [`balance`]).
    pub mass: f64,
    /// Length of the flown stack, m.
    pub length: f64,
    /// Reference diameter (largest body diameter), m.
    pub reference_diameter: f64,
    /// Centre of gravity, station from the nose tip, m.
    pub cg: f64,
    /// Centre of pressure, station from the nose tip, m.
    pub cp: f64,
    /// Static margin `(cp - cg) / reference diameter`, calibers (positive is stable). `cp` is at `mach` in standard sea-level air (the Reynolds number
    /// only enters the viscous crossflow lift, at `alpha != 0`).
    pub margin_cal: f64,
    /// Normal-force slope `CN_alpha` (per radian, on the reference area).
    pub cn_alpha: f64,
    /// Mass of the motors included in `mass` and `cg`, kg.
    pub motor_mass: f64,
}

/// Balance of the vehicle that flies `phase`: stage dry masses plus motors, and the Barrowman CP at `mach` and `alpha` (rad).
/// `with_motor` takes loaded motors (liftoff), else empty casings; each motor counts at the middle of its length behind its mount's aft end.
pub fn balance(rocket: &Rocket, motors: &MotorDb, phase: Phase, mach: f64, alpha: f64, with_motor: bool) -> Result<Balance, BridgeError> {
    let v = vehicle(rocket, motors, phase)?;
    let mut items: Vec<(f64, f64)> = v.stages.iter().map(|s| (s.dry.mass, s.dry.cg)).collect();
    let (config, mounts) = (rocket.active_configuration(), rocket.motor_mounts());
    let mut motor_items: Vec<(f64, f64)> = Vec::new();
    for stage in rocket.stages().iter().filter(|s| s.index >= phase.first_stage()) {
        for p in flown_motors(rocket, config, motors, &mounts, stage)? {
            let mass = if with_motor { p.motor.total_mass } else { p.motor.total_mass - p.motor.propellant_mass };
            motor_items.push((f64::from(p.copies) * mass, p.cg_station()));
        }
    }
    items.extend(&motor_items);
    let mass: f64 = items.iter().map(|i| i.0).sum();
    let cg = if mass > 0.0 { items.iter().map(|i| i.0 * i.1).sum::<f64>() / mass } else { 0.0 };
    // The builder's readout has no flight condition: the Reynolds number is that of standard sea-level air at `mach` (it only enters at `alpha != 0`).
    let air = Atmosphere::standard().at_agl(0.0);
    let stability = Aero::new(&v).stability(mach, mach * air.speed_of_sound / air.kinematic_viscosity(), alpha);
    let d = v.reference_diameter;
    Ok(Balance {
        mass,
        length: v.length(),
        reference_diameter: d,
        cg,
        cp: stability.cp,
        margin_cal: if d > 0.0 { (stability.cp - cg) / d } else { 0.0 },
        cn_alpha: stability.cn_alpha,
        motor_mass: motor_items.iter().map(|i| i.0).sum(),
    })
}
