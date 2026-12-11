use super::{BACKUP_EXTRA, BACKUP_FACTOR, BP_ENERGY, GAMMA, MAX_PINS, MIN_PINS, PIN_SAFETY, PIN_TRAVEL};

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

/// The work (J) of the adiabatic gas (exponent [`GAMMA`]) at `pressure` above ambient (Pa) in `volume` (m^3), pushing `area` (m^2)
/// over `stroke` (m) against the pins `pin_force` and `friction` (N); before the separation efficiency. Zero if the joint holds.
pub fn separation_energy(pressure: f64, volume: f64, area: f64, stroke: f64, pin_force: f64, friction: f64) -> f64 {
    if stroke <= 0.0 || volume <= 0.0 || area <= 0.0 || pressure * area <= pin_force + friction {
        return 0.0;
    }
    let ratio = volume / (volume + area * stroke);
    let work = pressure * volume / (GAMMA - 1.0) * (1.0 - ratio.powf(GAMMA - 1.0));
    (work - pin_force * PIN_TRAVEL - friction * stroke).max(0.0)
}

/// The speed (m/s) two bodies of `m1` and `m2` kg part at when `energy` joules go into their relative motion, momentum conserved:
/// `sqrt(2 E (1 / m1 + 1 / m2))`.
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

/// The pins of strength `pin` (N each) that hold a separating `load` (N) with [`PIN_SAFETY`] to spare together with the friction
/// hold `friction` (N): none when friction alone does ([`friction_enough`]), else `MIN_PINS` to [`MAX_PINS`].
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
