//! The recorded trajectories as the simulation reads them, and the gusts the pieces fall through.

use bowshock_sim::Sample;
use glam::DVec3;

use super::{GUST_MODES, GUST_WAVELENGTHS, GUST_WINDOW};

/// A trajectory at one moment.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Air {
    /// Position (ENU, m).
    pub(super) pos: DVec3,
    /// Ground velocity (m/s).
    pub(super) vel: DVec3,
    /// Estimated wind (m/s): the ground velocity's horizontal direction at the recorded wind speed, never faster than it.
    pub(super) wind: DVec3,
    /// Air density (kg/m^3).
    pub(super) rho: f64,
}

/// One recorded trajectory, as the simulation reads it.
#[derive(Debug, Clone, Default)]
pub(super) struct Track {
    /// Sample times (s).
    t: Vec<f64>,
    /// By sample.
    air: Vec<Air>,
    /// When it ends (`rig::landed_at`).
    pub(super) land: f64,
    /// The gusts the pieces fall through.
    pub(super) gusts: Gusts,
}

impl Track {
    /// Trajectory `samples`, ending at `land`, its gusts seeded by `seed`.
    pub(super) fn new(samples: &[Sample], land: f64, seed: u64) -> Self {
        let air = samples
            .iter()
            .map(|s| {
                let vel = DVec3::from_array(s.velocity);
                let flat = DVec3::new(vel.x, vel.y, 0.0);
                let drift = flat.length();
                let wind = if drift > 1e-6 { flat * (s.wind_speed.min(drift) / drift) } else { DVec3::ZERO };
                Air { pos: DVec3::from_array(s.position), vel, wind, rho: s.air_density }
            })
            .collect();
        Track { t: samples.iter().map(|s| s.t).collect(), air, land, gusts: Gusts::new(gust_sigma(samples), seed) }
    }

    /// The trajectory at `t`, interpolated linearly (clamped to its first and last samples); still air without samples.
    pub(super) fn at(&self, t: f64) -> Air {
        let (Some(&first), Some(&last)) = (self.t.first(), self.t.last()) else { return Air::default() };
        if t <= first {
            return self.air[0];
        }
        if t >= last {
            return self.air[self.air.len() - 1];
        }
        let i = self.t.partition_point(|&s| s <= t);
        let (a, b) = (self.air[i - 1], self.air[i]);
        let span = self.t[i] - self.t[i - 1];
        let k = if span > 0.0 { (t - self.t[i - 1]) / span } else { 0.0 };
        Air { pos: a.pos.lerp(b.pos, k), vel: a.vel.lerp(b.vel, k), wind: a.wind.lerp(b.wind, k), rho: a.rho + (b.rho - a.rho) * k }
    }
}

/// The gusts of a trajectory: frozen turbulence, a sum of spatial sine waves, so nearby pieces feel nearly the same gust and
/// pieces metres apart different ones, each seeing them come and go as it falls.
#[derive(Debug, Clone, Default)]
pub(super) struct Gusts {
    /// By wave: wavevector (rad/m), amplitude (m/s, across the wavevector) and phase (rad).
    modes: Vec<(DVec3, DVec3, f64)>,
}

impl Gusts {
    /// Gusts of standard deviation `sigma` (m/s per axis) from `seed`: [`GUST_MODES`] waves log-spaced over [`GUST_WAVELENGTHS`]
    /// with Kolmogorov `-5/3` amplitudes (cube root of wavelength). None in still air.
    fn new(sigma: f64, seed: u64) -> Self {
        if sigma <= 0.0 {
            return Gusts::default();
        }
        let mut state = seed;
        let mut next = || {
            state = splitmix(state);
            (state >> 11) as f64 / (1u64 << 53) as f64
        };
        let unit = |u: f64, v: f64| {
            let (z, phi) = (2.0 * u - 1.0, std::f64::consts::TAU * v);
            let r = (1.0 - z * z).max(0.0).sqrt();
            DVec3::new(r * phi.cos(), r * phi.sin(), z)
        };
        let (short, long) = GUST_WAVELENGTHS;
        let mut weights = 0.0;
        let mut modes: Vec<(DVec3, DVec3, f64)> = (0..GUST_MODES)
            .map(|i| {
                let wavelength = short * (long / short).powf(i as f64 / (GUST_MODES - 1) as f64);
                let along = unit(next(), next());
                let across = along.cross(unit(next(), next())).try_normalize().unwrap_or_else(|| along.any_orthonormal_vector());
                let weight = wavelength.cbrt();
                weights += weight * weight;
                (along * (std::f64::consts::TAU / wavelength), across * weight, next() * std::f64::consts::TAU)
            })
            .collect();
        // A wave of amplitude `a` has variance `a^2 / 2`: together they make `sigma^2` on each of the three axes.
        let scale = (6.0 * sigma * sigma / weights).sqrt();
        for mode in &mut modes {
            mode.1 *= scale;
        }
        Gusts { modes }
    }

    /// The gust (m/s) at `p` (ENU, m).
    pub(super) fn at(&self, p: DVec3) -> DVec3 {
        self.modes.iter().map(|&(k, a, phase)| a * (k.dot(p) + phase).sin()).sum()
    }
}

/// The standard deviation (m/s) of the quick part of the recorded wind speed: its departure from its average over
/// [`GUST_WINDOW`] either side, which keeps the flight's gusts and drops the slow changes with height.
fn gust_sigma(samples: &[Sample]) -> f64 {
    if samples.len() < 2 {
        return 0.0;
    }
    let mut sums = Vec::with_capacity(samples.len() + 1);
    sums.push(0.0);
    for s in samples {
        sums.push(sums[sums.len() - 1] + s.wind_speed);
    }
    let (mut lo, mut hi, mut total) = (0, 0, 0.0);
    for s in samples {
        while samples[lo].t < s.t - GUST_WINDOW {
            lo += 1;
        }
        while hi < samples.len() && samples[hi].t <= s.t + GUST_WINDOW {
            hi += 1;
        }
        let mean = (sums[hi] - sums[lo]) / (hi - lo).max(1) as f64;
        total += (s.wind_speed - mean).powi(2);
    }
    (total / samples.len() as f64).sqrt()
}

/// A step of the SplitMix64 generator: a well-mixed `u64` from `x`.
pub(super) fn splitmix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}
