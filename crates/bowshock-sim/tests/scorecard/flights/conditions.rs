//! Launch conditions and the altimeter model behind the indicated apogee.

use bowshock_sim::{Atmosphere, Launch};
use serde_json::Value;

use super::fixture::{need, num};
use super::{FT, MPH};

pub(super) fn launch(f: &Value) -> Result<Launch, String> {
    let s = &f["site"];
    // an `ork` fixture may not have recorded some of them (null): the standard day at sea level, a 1.5 m rail
    let ork = f["kind"] == "ork";
    let get = |key: &str, default: f64| if ork { Ok(num(s, key).unwrap_or(default)) } else { need(s, key, "site") };
    Ok(Launch {
        rail_length: get("rod_length_ft", 1.5 / FT)? * FT,
        angle_from_vertical: num(s, "rod_angle_deg").unwrap_or(0.0).to_radians(),
        site_altitude: get("altitude_ft", 0.0)? * FT,
        ground_temperature: (get("temperature_f", 59.0)? - 32.0) / 1.8 + 273.15,
        wind_speed: num(s, "wind_mph").unwrap_or(0.0) * MPH,
        ..Launch::default()
    })
}

/// The altitude a barometric altimeter reads above the pad at `z` metres: the ISA height of the site's hydrostatic pressure ratio, from a cached table ([`Altimeter`]);
/// [`indicated_above_pad_direct`] beyond it.
pub fn indicated_above_pad(launch: &Launch, z: f64) -> f64 {
    use std::collections::HashMap;
    use std::sync::{Arc, LazyLock, Mutex, PoisonError};
    static SITES: LazyLock<Mutex<HashMap<(u64, u64), Arc<Altimeter>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
    let key = (launch.site_altitude.to_bits(), launch.ground_temperature.to_bits());
    let cached = SITES.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
    let alt = cached.unwrap_or_else(|| {
        let a = Arc::new(Altimeter::new(launch));
        SITES.lock().unwrap_or_else(PoisonError::into_inner).insert(key, a.clone());
        a
    });
    alt.indicated(z).unwrap_or_else(|| indicated_above_pad_direct(launch, z))
}

/// The site's column every [`Altimeter::STEP`] metres up to [`Altimeter::TOP`] above the pad: the cumulative `ln(p/p_pad)` (midpoint rule, the temperature of the
/// site's atmosphere) and `ln p` of the ISA at the same heights above the pad's altitude.
pub(super) struct Altimeter {
    ln_ratio: Vec<f64>,
    isa_ln_p: Vec<f64>,
}

impl Altimeter {
    const STEP: f64 = 5.0;
    const TOP: f64 = 120_000.0;

    fn new(launch: &Launch) -> Altimeter {
        let atm = Atmosphere::new(launch.site_altitude, launch.ground_temperature);
        let isa = Atmosphere::standard();
        let site = launch.site_altitude;
        let n = (Self::TOP / Self::STEP) as usize;
        let mut ln_ratio = Vec::with_capacity(n + 1);
        let mut sum = 0.0;
        ln_ratio.push(0.0);
        for i in 0..n {
            sum -= 9.806_65 / 287.052_87 * Self::STEP / atm.at_msl(site + (i as f64 + 0.5) * Self::STEP).temperature;
            ln_ratio.push(sum);
        }
        // the ISA heights may run above the rocket's in a cold atmosphere: three times the column, as the bisection of the direct form allowed
        let isa_ln_p = (0..=3 * n).map(|i| isa.at_msl(site + i as f64 * Self::STEP).pressure.ln()).collect();
        Altimeter { ln_ratio, isa_ln_p }
    }

    /// The reading at `z`, `None` outside the table.
    fn indicated(&self, z: f64) -> Option<f64> {
        let at = |v: &[f64], x: f64| {
            let k = (x as usize).min(v.len() - 2);
            v[k] + (v[k + 1] - v[k]) * (x - k as f64)
        };
        let x = z / Self::STEP;
        if !(0.0..(self.ln_ratio.len() - 1) as f64).contains(&x) {
            return None;
        }
        let target = self.isa_ln_p[0] + at(&self.ln_ratio, x);
        // the ISA's ln p falls with height: the last point still above the target
        let j = self.isa_ln_p.partition_point(|&lp| lp >= target);
        if j == 0 || j >= self.isa_ln_p.len() {
            return None;
        }
        let (hi, lo) = (self.isa_ln_p[j - 1], self.isa_ln_p[j]);
        Some(((j - 1) as f64 + (hi - target) / (hi - lo)) * Self::STEP)
    }
}

#[test]
fn the_altimeter_table_reads_as_the_direct_integral() {
    for (alt_ft, temp_f) in [(0.0, 59.0), (4300.0, 95.0), (1300.0, 20.0)] {
        let launch = Launch { site_altitude: alt_ft * FT, ground_temperature: (temp_f - 32.0) / 1.8 + 273.15, ..Launch::default() };
        for z in [0.0, 3.7, 450.0, 3000.0, 18_000.0, 95_000.0] {
            let (table, direct) = (indicated_above_pad(&launch, z), indicated_above_pad_direct(&launch, z));
            assert!((table - direct).abs() < 0.01, "{alt_ft} ft, {temp_f} F, z {z}: {table} vs {direct}");
        }
    }
}

/// [`indicated_above_pad`] by direct integration (2000 midpoint steps) and bisection.
pub fn indicated_above_pad_direct(launch: &Launch, z: f64) -> f64 {
    let atm = Atmosphere::new(launch.site_altitude, launch.ground_temperature);
    let site = launch.site_altitude;
    let n = 2000;
    let dz = z / f64::from(n);
    let mut ln_ratio = 0.0;
    for i in 0..n {
        let t = atm.at_msl(site + (f64::from(i) + 0.5) * dz).temperature;
        ln_ratio -= 9.806_65 / 287.052_87 * dz / t;
    }
    let isa = Atmosphere::standard();
    let p = isa.at_msl(site).pressure * ln_ratio.exp();
    let (mut lo, mut hi) = (site, site + 3.0 * z + 1000.0);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if isa.at_msl(mid).pressure > p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi) - site
}
