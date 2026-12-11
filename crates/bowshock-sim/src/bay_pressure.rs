//! The air pressure of a vented bay along a flight: how far it lags the ambient air, and so the over-pressure on a joint's bulkhead ([`crate::joint_load`]).
//! Isothermal bay, sharp-edged isentropic orifice flow ([`DISCHARGE`]; Anderson), backward Euler in sub-steps of at most [`SUBSTEP`], solved by bisection.

use crate::atmosphere::{Atmosphere, GAMMA, R_AIR};
use crate::flight::Sample;

/// The discharge coefficient of a sharp-edged drilled hole.
pub const DISCHARGE: f64 = 0.62;

/// The longest sub-step the bay's pressure is integrated with (s).
pub const SUBSTEP: f64 = 0.01;

/// The most sub-steps one interval between samples is split into.
const MAX_SUBSTEPS: usize = 100;

/// The pressure ratio at which the flow through a hole chokes: `(2 / (g + 1))^(g / (g - 1))`.
pub fn choke_ratio() -> f64 {
    (2.0 / (GAMMA + 1.0)).powf(GAMMA / (GAMMA - 1.0))
}

/// A bay: its volume (m^3) and the total area of its vent holes (m^2; zero for a sealed bay).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bay {
    /// The volume of air (m^3).
    pub volume: f64,
    /// The total area of the holes (m^2).
    pub vent_area: f64,
}

/// The mass flow (kg/s) from air at `p_up` through the holes of area `area` (m^2) to `p_down` (Pa), at temperature `t` (K);
/// `p_up >= p_down`.
pub fn mass_flow(p_up: f64, p_down: f64, area: f64, t: f64) -> f64 {
    if area <= 0.0 || p_up <= 0.0 || p_up <= p_down {
        return 0.0;
    }
    let r = (p_down / p_up).max(0.0);
    let cda = DISCHARGE * area;
    if r <= choke_ratio() {
        cda * p_up * (GAMMA / (R_AIR * t)).sqrt() * (2.0 / (GAMMA + 1.0)).powf((GAMMA + 1.0) / (2.0 * (GAMMA - 1.0)))
    } else {
        let spread = r.powf(2.0 / GAMMA) - r.powf((GAMMA + 1.0) / GAMMA);
        cda * p_up * (2.0 * GAMMA / ((GAMMA - 1.0) * R_AIR * t) * spread.max(0.0)).sqrt()
    }
}

/// The net mass flow out of a bay at `p` into air at `ambient` (kg/s): negative when air flows in.
fn outflow(p: f64, ambient: f64, area: f64, t: f64) -> f64 {
    if p >= ambient {
        mass_flow(p, ambient, area, t)
    } else {
        -mass_flow(ambient, p, area, t)
    }
}

/// One backward Euler step of `h` seconds from the bay pressure `p0` into air at `ambient`.
fn step(p0: f64, ambient: f64, h: f64, bay: Bay, t: f64) -> f64 {
    let k = h * R_AIR * t / bay.volume;
    let g = |p: f64| p - p0 + k * outflow(p, ambient, bay.vent_area, t);
    let (mut lo, mut hi) = (p0.min(ambient), p0.max(ambient));
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if g(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// The over-pressure of the bay (Pa; negative on descent) at each of `samples` up to time `until`, from the ambient pressure at the first sample.
/// A bay with no holes (or no volume) keeps that pressure; the air is at the ground temperature.
pub fn overpressure(samples: &[Sample], until: f64, bay: Bay) -> Vec<f64> {
    let Some(first) = samples.first() else { return Vec::new() };
    let kept: Vec<&Sample> = samples.iter().take_while(|s| s.t <= until).collect();
    let ground = first.air_pressure;
    if bay.vent_area <= 0.0 || bay.volume <= 0.0 {
        return kept.iter().map(|s| ground - s.air_pressure).collect();
    }
    let t = Atmosphere::standard().at_msl(first.altitude_msl).temperature;
    let mut p = ground;
    let mut out = Vec::with_capacity(kept.len());
    for (i, s) in kept.iter().enumerate() {
        if i > 0 {
            let prev = kept[i - 1];
            let dt = s.t - prev.t;
            if dt > 0.0 {
                let n = ((dt / SUBSTEP).ceil() as usize).clamp(1, MAX_SUBSTEPS);
                let h = dt / n as f64;
                for j in 1..=n {
                    let ambient = prev.air_pressure + (s.air_pressure - prev.air_pressure) * j as f64 / n as f64;
                    p = step(p, ambient, h, bay, t);
                }
            }
        }
        out.push(p - s.air_pressure);
    }
    out
}

/// The largest over-pressure in `delta` (Pa) and the time of `samples` it falls at; zero at the first sample when it is never
/// positive.
pub fn peak(samples: &[Sample], delta: &[f64]) -> (f64, f64) {
    let mut best = (0.0, samples.first().map_or(0.0, |s| s.t));
    for (s, d) in samples.iter().zip(delta) {
        if *d > best.0 {
            best = (*d, s.t);
        }
    }
    best
}

/// The fewest holes of `diameter` (m) that keep the over-pressure at or under `limit` (Pa) up to `until`, by bisection on the count; `base_area` (m^2) is the
/// joint's own leak. `Some(0)` when the leak alone suffices, `None` when even `max` holes do not.
pub fn holes_for_limit(samples: &[Sample], until: f64, volume: f64, base_area: f64, diameter: f64, limit: f64, max: u32) -> Option<u32> {
    let area = |n: u32| base_area + f64::from(n) * std::f64::consts::FRAC_PI_4 * diameter * diameter;
    let ok = |n: u32| peak(samples, &overpressure(samples, until, Bay { volume, vent_area: area(n) })).0 <= limit;
    if ok(0) {
        return Some(0);
    }
    if max == 0 || !ok(max) {
        return None;
    }
    let (mut lo, mut hi) = (1, max);
    while lo < hi {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    Some(lo)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A climb from the pad at 101.3 kPa to 60 kPa over 10 s, sampled every 0.1 s.
    fn climb() -> Vec<Sample> {
        (0..=100)
            .map(|i| {
                let f = f64::from(i) / 100.0;
                Sample { t: 10.0 * f, air_pressure: 101_325.0 - 41_325.0 * f, altitude_msl: 4_000.0 * f, ..Sample::default() }
            })
            .collect()
    }

    fn bay(area: f64) -> Bay {
        Bay { volume: 0.005, vent_area: area }
    }

    #[test]
    fn a_sealed_bay_keeps_the_ground_pressure() {
        let s = climb();
        let d = overpressure(&s, 10.0, bay(0.0));
        assert!((d[100] - 41_325.0).abs() < 1e-9 && d[0] == 0.0);
        // Only up to `until`.
        assert_eq!(overpressure(&s, 5.0, bay(0.0)).len(), 51);
    }

    #[test]
    fn huge_vents_follow_the_ambient_air() {
        let s = climb();
        let d = overpressure(&s, 10.0, bay(0.01));
        assert!(peak(&s, &d).0 < 50.0, "{}", peak(&s, &d).0);
    }

    #[test]
    fn undersized_vents_give_a_load_between_sealed_and_open() {
        let s = climb();
        let peaks: Vec<f64> = [0.0, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2].iter().map(|a| peak(&s, &overpressure(&s, 10.0, bay(*a))).0).collect();
        assert!(peaks.windows(2).all(|w| w[1] < w[0]), "{peaks:?}");
        assert!(peaks[0] > 41_000.0 && peaks[5] < 50.0);
        assert!(peaks[2] > 0.0 && peaks[3] < peaks[2]);
    }

    #[test]
    fn the_flow_is_continuous_across_the_choke() {
        let (t, a, up) = (288.15, 1e-4, 100_000.0);
        let r = choke_ratio();
        assert!((r - 0.5283).abs() < 1e-3);
        let (above, below) = (mass_flow(up, up * (r + 1e-9), a, t), mass_flow(up, up * (r - 1e-9), a, t));
        assert!((above - below).abs() / below < 1e-6, "{above} {below}");
        // Flow rises as the outside pressure drops, up to the choke, and no further.
        assert!(mass_flow(up, 0.9 * up, a, t) < mass_flow(up, 0.7 * up, a, t));
        assert_eq!(mass_flow(up, 0.2 * up, a, t), mass_flow(up, 0.0, a, t));
        assert_eq!(mass_flow(up, up, a, t), 0.0);
    }

    #[test]
    fn air_flows_in_on_descent() {
        let s: Vec<Sample> = (0..=50)
            .map(|i| Sample { t: f64::from(i) * 0.1, air_pressure: 60_000.0 + 400.0 * f64::from(i), altitude_msl: 4_000.0, ..Sample::default() })
            .collect();
        let d = overpressure(&s, 5.0, bay(1e-4));
        assert!(d[50] < 0.0 && d[50] > -20_000.0, "{}", d[50]);
    }

    #[test]
    fn the_same_flight_gives_the_same_numbers() {
        let s = climb();
        assert_eq!(overpressure(&s, 10.0, bay(2e-5)), overpressure(&s, 10.0, bay(2e-5)));
    }

    #[test]
    fn the_hole_count_for_a_limit_is_the_fewest_that_keep_under_it() {
        let s = climb();
        let d = 0.004;
        let n = holes_for_limit(&s, 10.0, 0.005, 0.0, d, 3_447.0, 24).expect("some count holds it");
        let at = |n: u32| peak(&s, &overpressure(&s, 10.0, Bay { volume: 0.005, vent_area: f64::from(n) * std::f64::consts::FRAC_PI_4 * d * d })).0;
        assert!(at(n) <= 3_447.0 && (n == 1 || at(n - 1) > 3_447.0), "{n}");
        assert_eq!(holes_for_limit(&s, 10.0, 0.005, 0.0, 1e-6, 3_447.0, 24), None);
        // The joint's own leak counts: a leak alone that keeps it under needs no holes, and one that helps needs fewer.
        assert_eq!(holes_for_limit(&s, 10.0, 0.005, 1e-3, d, 3_447.0, 24), Some(0));
        let some = holes_for_limit(&s, 10.0, 0.005, 2e-5, d, 3_447.0, 24).expect("some count holds it");
        assert!(some < n, "{some} with a leak against {n} without");
    }
}
