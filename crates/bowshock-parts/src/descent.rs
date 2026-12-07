//! Descent rates of recovery devices.

/// Sea-level air density, kg/m³.
pub const RHO: f64 = 1.225;
/// Standard gravity, m/s².
pub const G: f64 = 9.80665;
/// Default target band of a drogue, m/s.
pub const DROGUE_BAND: (f64, f64) = (15.0, 30.0);

/// The descended mass under one device and the band its rate should fall in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Descent {
    /// kg.
    pub mass: f64,
    /// Whether `mass` is the dry-mass fallback rather than back-solved from the flight's rate.
    pub mass_estimated: bool,
    /// m/s, (low, high).
    pub target: (f64, f64),
}

/// Terminal descent rate, m/s, of `mass` kg under a canopy of `diameter` m with drag coefficient `cd`.
pub fn rate(mass: f64, diameter: f64, cd: f64) -> f64 {
    (2.0 * mass * G / (RHO * cd * area(diameter))).sqrt()
}

/// Area of a canopy of `diameter` m, m².
fn area(diameter: f64) -> f64 {
    std::f64::consts::PI * (diameter / 2.0).powi(2)
}

/// The Cd of a canopy: `dims.cd`, else the shape default; and whether it is estimated.
pub fn cd_of(dims: &crate::catalog::Dims) -> (f64, bool) {
    if let Some(cd) = dims.cd {
        return (cd, false);
    }
    let shape = dims.shape.as_deref().unwrap_or("").to_ascii_lowercase();
    let cd = match shape.as_str() {
        "annular" | "toroidal" => 2.2,
        "elliptical" => 1.5,
        "hemispherical" | "parasheet" => 0.75,
        "cruciform" | "x" => 0.6,
        _ => 0.8,
    };
    (cd, true)
}

/// The descended mass: back-solved from the flight's `rate` under the design canopy, else `fallback` (estimated).
pub fn descended_mass(rate: Option<f64>, diameter: f64, cd: f64, fallback: f64) -> (f64, bool) {
    match rate {
        Some(r) if r > 0.0 => (r * r * RHO * cd * area(diameter) / (2.0 * G), false),
        _ => (fallback, true),
    }
}

/// 0 inside the band, else the distance to the nearer edge, m/s.
pub fn rank(rate: f64, target: (f64, f64)) -> f64 {
    (target.0 - rate).max(rate - target.1).max(0.0)
}

/// The default target band: up to `landing_speed` for a main, [`DROGUE_BAND`] for a drogue, m/s.
pub fn default_target(drogue: bool, landing_speed: f64) -> (f64, f64) {
    if drogue {
        DROGUE_BAND
    } else {
        (0.0, landing_speed)
    }
}
