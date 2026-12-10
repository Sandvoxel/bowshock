//! International Standard Atmosphere (ISA 1976, 0-84.852 km geopotential) with the launch site's own temperature.
//!
//! The site is described by its altitude above sea level and the ground temperature measured there. The air column above it is **hydrostatic**:
//!
//! * the pressure at the site is the ISA pressure of its altitude (the model has no barometer reading; a day's pressure is within about 1 % of it);
//! * the temperature is the ISA temperature plus the site's offset (ground temperature less the ISA temperature at the site), and the offset **fades linearly with
//!   geopotential height from the site to zero at the ISA tropopause, 11 km**; above it the temperature is the ISA's. Below the site the offset is the site's;
//! * the pressure at every height follows from `dp = -rho g dz` through that temperature, layer by layer in closed form, and the density from the ideal gas law.
//!
//! Until 2026-12 the pressure was the ISA pressure of the geometric height whatever the temperature, and the offset applied at every altitude. That column is not
//! hydrostatic: over a warm site the pressure aloft is higher than the ISA's (the scale height `R T / g` is larger), so the old density was too low everywhere above
//! the ground, and the reverse on a cold day. Against 1 534 afternoon radiosondes of eight US stations (NOAA IGRA v2: Reno, Las Vegas, Santa Teresa, Denver, Bismarck,
//! Buffalo, San Diego, Peachtree City; January, April, July and October 2010-2019, 00 UTC; `tools/supersonic-gap/atmosphere_soundings.py`), with the station's own
//! height and surface temperature as the site, the mean / rms density error at 5, 11 and 20 km above the site was:
//!
//! | ground against ISA | soundings | ISA pressure, offset at every height (before) | hydrostatic, offset at every height | hydrostatic, offset fading to 11 km (this model) |
//! |---|---|---|---|---|
//! | 10 K or more above | 715 | -5.3 / 5.8, -12.4 / 13.0, -11.5 / 12.1 % | -1.3 / 1.9, -2.5 / 3.1, +10.1 / 11.1 % | +1.2 / 1.5, -0.6 / 2.0, +0.4 / 2.3 % |
//! | within 10 K | 703 | -0.0 / 2.1, -2.2 / 5.6, -2.3 / 4.7 % | +0.5 / 1.5, -0.9 / 3.4, +0.6 / 3.8 % | +0.8 / 1.6, -0.6 / 3.2, -0.7 / 2.3 % |
//! | 10 K or more below | 116 | +7.4 / 8.0, +14.9 / 16.3, +12.7 / 13.7 % | +2.6 / 3.0, +1.8 / 4.8, -12.1 / 12.9 % | +0.2 / 1.4, +0.1 / 4.4, -1.8 / 2.7 % |
//!
//! A surface temperature anomaly is a property of the troposphere: the soundings' stratosphere does not follow it (holding the offset to 85 km puts the density 20-40 % off
//! at 25-30 km on a desert afternoon), which is why the offset fades. The linear fade and its top at the ISA tropopause are **own choices** among the profiles scored
//! (tops of 8, 11 and 15 km, and the offset held for the first 1.5 km: within 1-2 points of each other below 11 km). What is left: -5 % near 15 km on warm days (the real
//! tropopause is higher and colder than the ISA's over a warm troposphere), and an early-morning ground temperature under an inversion reads the column 1-2 % too dense
//! (1 538 soundings at 12 UTC).

/// Specific gas constant of dry air (J/(kg K)).
pub const R_AIR: f64 = 287.052_87;
/// Ratio of specific heats of air.
pub const GAMMA: f64 = 1.4;
const G0: f64 = 9.806_65;
const EARTH_R: f64 = 6_356_766.0;

/// `(geopotential base altitude m, base temperature K, lapse rate K/m, base pressure Pa)`.
const LAYERS: [(f64, f64, f64, f64); 7] = [
    (0.0, 288.15, -0.0065, 101_325.0),
    (11_000.0, 216.65, 0.0, 22_632.06),
    (20_000.0, 216.65, 0.001, 5_474.889),
    (32_000.0, 228.65, 0.0028, 868.018_7),
    (47_000.0, 270.65, 0.0, 110.906_3),
    (51_000.0, 270.65, -0.0028, 66.938_87),
    (71_000.0, 214.65, -0.002, 3.956_420),
];

/// Thermodynamic state of the air at one point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirState {
    /// Static temperature (K).
    pub temperature: f64,
    /// Static pressure (Pa).
    pub pressure: f64,
    /// Density (kg/m^3).
    pub density: f64,
    /// Speed of sound (m/s).
    pub speed_of_sound: f64,
    /// Dynamic viscosity, Sutherland's law (Pa s).
    pub viscosity: f64,
}

impl AirState {
    /// Kinematic viscosity (m^2/s).
    pub fn kinematic_viscosity(&self) -> f64 {
        self.viscosity / self.density
    }
}

/// Atmosphere for a launch site.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    /// Site altitude above sea level (m).
    pub site_altitude: f64,
    /// Temperature offset from ISA at the site (K): the whole offset at and below the site, fading to zero at [`OFFSET_TOP`] (see the module documentation).
    pub temperature_offset: f64,
}

/// Geopotential height (m) at which the site's temperature offset has faded to zero: the ISA tropopause. A site at or above it keeps its offset at every height.
pub const OFFSET_TOP: f64 = 11_000.0;

/// Geopotential height (m) of the geometric height `h` (m above sea level), inside the range of the ISA tables.
fn geopotential(h: f64) -> f64 {
    let h = h.clamp(-500.0, 84_000.0);
    EARTH_R * h / (EARTH_R + h)
}

/// ISA temperature (K) and lapse rate (K/m) at the geopotential height `hg`.
fn isa_layer(hg: f64) -> (f64, f64) {
    let (hb, tb, lb, _) = LAYERS.iter().rev().find(|l| hg >= l.0).copied().unwrap_or(LAYERS[0]);
    (tb + lb * (hg - hb), lb)
}

impl Default for Atmosphere {
    fn default() -> Self {
        Self::standard()
    }
}

/// ISA temperature and pressure at geometric altitude `h` (m above sea level).
fn isa(h: f64) -> (f64, f64) {
    let h = h.clamp(-500.0, 84_000.0);
    let hg = EARTH_R * h / (EARTH_R + h);
    let (hb, tb, lb, pb) = LAYERS.iter().rev().find(|l| hg >= l.0).copied().unwrap_or(LAYERS[0]);
    let dh = hg - hb;
    let t = tb + lb * dh;
    let p = if lb.abs() < 1e-12 { pb * (-G0 * dh / (R_AIR * tb)).exp() } else { pb * (t / tb).powf(-G0 / (R_AIR * lb)) };
    (t, p)
}

impl Atmosphere {
    /// Standard atmosphere at sea level (15 C ground temperature).
    pub fn standard() -> Self {
        Self { site_altitude: 0.0, temperature_offset: 0.0 }
    }

    /// Atmosphere for a site at `site_altitude` (m above sea level) whose ground temperature is
    /// `ground_temperature` (K).
    pub fn new(site_altitude: f64, ground_temperature: f64) -> Self {
        let (t_isa, _) = isa(site_altitude);
        Self { site_altitude, temperature_offset: ground_temperature - t_isa }
    }

    /// The share of the site's offset left at the geopotential height `hg`, and its slope (1/m), for a site at the geopotential height `site`.
    fn offset_share(site: f64, hg: f64) -> (f64, f64) {
        if site >= OFFSET_TOP || hg <= site {
            (1.0, 0.0)
        } else if hg >= OFFSET_TOP {
            (0.0, 0.0)
        } else {
            ((OFFSET_TOP - hg) / (OFFSET_TOP - site), -1.0 / (OFFSET_TOP - site))
        }
    }

    /// Temperature (K) at the geopotential height `hg` and its lapse rate (K/m) just above it (`upward`) or just below it.
    fn temperature(&self, site: f64, hg: f64, upward: bool) -> (f64, f64) {
        // the lapse rate of the side asked for: a breakpoint belongs to the layer above it
        let probe = if upward { hg } else { hg - 1e-6 };
        let (_, lapse) = isa_layer(probe);
        let (t_isa, _) = isa_layer(hg);
        let (share, _) = Self::offset_share(site, hg);
        let (_, slope) = Self::offset_share(site, if upward { hg + 1e-6 } else { hg - 1e-6 });
        (t_isa + self.temperature_offset * share, lapse + self.temperature_offset * slope)
    }

    /// `ln(p(to) / p(from))` of the hydrostatic column between two geopotential heights: `d ln p = -g0 / (R T) dh` with the temperature linear in each stretch between
    /// the breakpoints (the ISA layer bases, the site and [`OFFSET_TOP`]), so each stretch is `-(g0 / (R L)) ln(T2 / T1)`, or `-g0 dh / (R T)` where it is isothermal.
    fn ln_pressure_ratio(&self, site: f64, from: f64, to: f64) -> f64 {
        let upward = to >= from;
        let mut sum = 0.0;
        let mut h = from;
        while (to - h).abs() > 1e-9 {
            // the next breakpoint on the way
            let mut next = to;
            for b in LAYERS.iter().map(|l| l.0).chain([site, OFFSET_TOP]) {
                if (upward && b > h + 1e-9 && b < next) || (!upward && b < h - 1e-9 && b > next) {
                    next = b;
                }
            }
            let (t1, lapse) = self.temperature(site, h, upward);
            let t1 = t1.max(100.0);
            let t2 = (t1 + lapse * (next - h)).max(100.0);
            sum -= if (t2 - t1).abs() < 1e-9 { G0 * (next - h) / (R_AIR * t1) } else { G0 * (next - h) / (R_AIR * (t2 - t1)) * (t2 / t1).ln() };
            h = next;
        }
        sum
    }

    /// State at altitude `h` metres above sea level.
    pub fn at_msl(&self, h: f64) -> AirState {
        let (t_isa, p_isa) = isa(h);
        let (temperature, p) = if self.temperature_offset == 0.0 {
            (t_isa, p_isa)
        } else {
            let (site, hg) = (geopotential(self.site_altitude), geopotential(h));
            let (share, _) = Self::offset_share(site, hg);
            let (_, p_site) = isa(self.site_altitude);
            ((t_isa + self.temperature_offset * share).max(100.0), p_site * self.ln_pressure_ratio(site, site, hg).exp())
        };
        let density = p / (R_AIR * temperature);
        let speed_of_sound = (GAMMA * R_AIR * temperature).sqrt();
        let viscosity = 1.458e-6 * temperature.powf(1.5) / (temperature + 110.4);
        AirState { temperature, pressure: p, density, speed_of_sound, viscosity }
    }

    /// State at `h` metres above the launch site.
    pub fn at_agl(&self, h: f64) -> AirState {
        self.at_msl(self.site_altitude + h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, rel: f64) {
        assert!((a - b).abs() <= rel * b.abs(), "{a} vs {b}");
    }

    #[test]
    fn isa_sea_level_and_aloft() {
        // ISA 1976 tables.
        let a = Atmosphere::standard();
        let s = a.at_msl(0.0);
        close(s.pressure, 101_325.0, 1e-6);
        close(s.density, 1.2250, 1e-3);
        close(s.speed_of_sound, 340.294, 1e-4);
        close(s.viscosity, 1.7894e-5, 2e-3);
        // Geometric altitudes of the 11 km and 20 km geopotential levels.
        let s = a.at_msl(11_019.0);
        close(s.temperature, 216.65, 1e-3);
        close(s.pressure, 22_632.0, 2e-3);
        let s = a.at_msl(20_000.0);
        close(s.pressure, 5529.3, 3e-3);
        close(s.density, 0.08891, 5e-3);
    }

    #[test]
    fn site_offset() {
        let a = Atmosphere::new(1500.0, 303.15);
        let s = a.at_agl(0.0);
        close(s.temperature, 303.15, 1e-9);
        // Hotter than standard means thinner air than the ISA profile at the ground, at the ISA pressure of the site.
        let isa = Atmosphere::standard();
        assert!(s.density < isa.at_msl(1500.0).density);
        close(s.pressure, isa.at_msl(1500.0).pressure, 1e-12);
    }

    #[test]
    fn the_column_over_a_site_is_hydrostatic() {
        // dp/dz = -rho g at every height, for a hot and a cold site: the finite difference of the pressure over 20 m against the density between
        for (site, ground) in [(1200.0, 300.0), (0.0, 258.15), (250.0, 288.15 + 12.0)] {
            let a = Atmosphere::new(site, ground);
            for z in [site + 10.0, 3000.0, 8000.0, 10_990.0, 11_050.0, 15_000.0, 24_000.0, 40_000.0, 60_000.0] {
                let (lo, mid, hi) = (a.at_msl(z - 10.0), a.at_msl(z), a.at_msl(z + 10.0));
                let g = G0 * (EARTH_R / (EARTH_R + z)).powi(2);
                close((lo.pressure - hi.pressure) / 20.0, mid.density * g, 2e-3);
            }
        }
    }

    #[test]
    fn a_warm_troposphere_raises_the_pressure_aloft_and_the_stratosphere_keeps_the_isa_temperature() {
        // a desert afternoon: 80 F at 3750 ft (the Black Rock fixtures), 19 K above the ISA
        let a = Atmosphere::new(1143.0, 299.82);
        let isa = Atmosphere::standard();
        // the offset fades: all of it at the ground, none from the tropopause up
        close(a.at_msl(1143.0).temperature - isa.at_msl(1143.0).temperature, 19.10, 5e-3);
        close(a.at_msl(11_100.0).temperature, 216.65, 1e-9);
        close(a.at_msl(25_000.0).temperature, isa.at_msl(25_000.0).temperature, 1e-12);
        // a warm column is taller: the pressure aloft is above the ISA's, by the same ratio at every height above the tropopause
        let ratio = |z: f64| a.at_msl(z).pressure / isa.at_msl(z).pressure;
        assert!(ratio(6000.0) > 1.02 && ratio(6000.0) < 1.045, "{}", ratio(6000.0));
        assert!(ratio(11_100.0) > 1.04 && ratio(11_100.0) < 1.06, "{}", ratio(11_100.0));
        close(ratio(30_000.0), ratio(11_100.0), 1e-5);
        // so the density aloft is above the ISA's there (it was 8 % below it at every height with the ISA pressure)
        assert!(a.at_msl(20_000.0).density > isa.at_msl(20_000.0).density);
        // continuous through the site and the tropopause
        for z in [1143.0, 11_019.0] {
            close(a.at_msl(z - 0.01).density, a.at_msl(z + 0.01).density, 1e-5);
        }
        // a cold day is the mirror image
        let cold = Atmosphere::new(300.0, 258.15);
        assert!(cold.at_msl(15_000.0).pressure < isa.at_msl(15_000.0).pressure);
        // below the site the offset is the site's
        close(a.at_msl(0.0).temperature - 288.15, 19.10, 5e-3);
        assert!(a.at_msl(0.0).pressure > a.at_msl(1143.0).pressure);
    }

    #[test]
    fn no_offset_is_the_isa_exactly() {
        let (a, isa) = (Atmosphere::new(1500.0, Atmosphere::standard().at_msl(1500.0).temperature), Atmosphere::standard());
        for z in [0.0, 1500.0, 9000.0, 30_000.0] {
            assert_eq!(a.at_msl(z), isa.at_msl(z));
        }
    }
}
