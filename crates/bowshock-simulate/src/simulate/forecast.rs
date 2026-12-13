//! Hourly Open-Meteo forecast (https://open-meteo.com, no key, CC BY 4.0) at the launch site: 10 m ground wind
//! plus winds on pressure levels, at each level's geopotential height above the site.

use bowshock_model::{Location, SourceKind, ValueSource, WindLevel};
use bowshock_sim::{parse_sounding_table, SurfaceLayer, WindPoint};
use serde_json::Value;

/// The forecast endpoint.
const API: &str = "https://api.open-meteo.com/v1/forecast";
/// The pressure levels asked for (hPa), from the ground up to about 10 km.
const LEVELS_HPA: [u32; 14] = [1000, 975, 950, 925, 900, 850, 800, 700, 600, 500, 400, 300, 250, 200];
/// A level at most this far above the site (m) is left out: the 10 m wind is the ground's.
const MIN_LEVEL_AGL: f64 = 15.0;
/// Standard heights (m AGL) for a synthetic surface-layer wind profile from 10 m reference wind.
pub const SURFACE_LAYER_HEIGHTS: [f64; 7] = [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0];

/// A forecast wind profile and temperature for one hour.
#[derive(Debug, Clone, PartialEq)]
pub struct Forecast {
    /// The 10 m wind, as the wind at the ground (altitude 0).
    pub ground: WindLevel,
    /// The 2 m air temperature (K), when the forecast has one.
    pub temperature_k: Option<f64>,
    /// The pressure-level winds above the site, ascending.
    pub levels: Vec<WindLevel>,
    /// Where the values came from, for the flight to keep: the service, the hour they are for (site local time with its offset),
    /// the grid cell the service answered with and, once [`fetch`] has got them, the time of the fetch.
    pub source: ValueSource,
}

/// The `hourly` variables of the request.
fn variables() -> String {
    let mut v = vec!["wind_speed_10m".to_string(), "wind_direction_10m".to_string(), "temperature_2m".to_string()];
    for p in LEVELS_HPA {
        v.extend([format!("wind_speed_{p}hPa"), format!("wind_direction_{p}hPa"), format!("geopotential_height_{p}hPa")]);
    }
    v.join(",")
}

/// Whether `hour` reads `YYYY-MM-DDTHH:00`.
fn is_hour(hour: &str) -> bool {
    let b = hour.as_bytes();
    b.len() == 16
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 => *c == b':',
            14 | 15 => *c == b'0',
            _ => c.is_ascii_digit(),
        })
}

/// Fetches the forecast at `lat`/`lon` (degrees) for the site `site_altitude` m above sea level, for `local_hour`
/// (`YYYY-MM-DDTHH:00`, site time zone). Blocks up to 15 s: call off the UI thread.
pub fn fetch(lat: f64, lon: f64, site_altitude: f64, local_hour: &str) -> Result<Forecast, String> {
    let hour = local_hour.trim();
    if !is_hour(hour) {
        return Err("Enter the launch time as YYYY-MM-DDTHH:00 (site local time)".to_string());
    }
    let url = format!(
        "{API}?latitude={lat:.5}&longitude={lon:.5}&elevation={site_altitude:.0}&timezone=auto&wind_speed_unit=ms&start_hour={hour}&end_hour={hour}&hourly={}",
        variables()
    );
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        .user_agent(concat!("Bowshock/", env!("CARGO_PKG_VERSION"), " (rocket flight simulator)"))
        .build();
    let agent: ureq::Agent = config.into();
    let unavailable = |e: &dyn std::fmt::Display| format!("Forecast unavailable: {e}");
    let started = std::time::Instant::now();
    let fetched = (|| {
        let mut response = agent.get(&url).call().map_err(|e| unavailable(&e))?;
        let status = response.status().as_u16();
        let body = response.body_mut().read_to_string().map_err(|e| unavailable(&e))?;
        Ok::<_, String>((status, body))
    })();
    let ms = started.elapsed().as_millis();
    let body = match fetched {
        Ok((status, body)) => {
            log::info!(target: "bowshock::net", "GET {API} ({lat:.3}, {lon:.3}) at {hour}: HTTP {status}, {} bytes, {ms} ms", body.len());
            body
        }
        Err(e) => {
            log::warn!(target: "bowshock::net", "GET {API} ({lat:.3}, {lon:.3}) at {hour}: failed after {ms} ms: {e}");
            return Err(e);
        }
    };
    let mut forecast = parse(&body, site_altitude).inspect_err(|e| log::warn!(target: "bowshock::net", "forecast answer unusable: {e}"))?;
    forecast.source.fetched = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    Ok(forecast)
}

/// Reads an Open-Meteo answer for one hour (see [`fetch`]) for a site `site_altitude` metres above sea level.
pub fn parse(json: &str, site_altitude: f64) -> Result<Forecast, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("Forecast unavailable: {e}"))?;
    if v.get("error").and_then(Value::as_bool) == Some(true) {
        let reason = v.get("reason").and_then(Value::as_str).unwrap_or("the service refused the request");
        return Err(format!("Forecast unavailable: {reason}"));
    }
    let hourly = v.get("hourly").ok_or("Forecast unavailable: the answer has no hourly data")?;
    let first = |name: &str| hourly.get(name).and_then(|a| a.get(0)).and_then(Value::as_f64);
    let level = |altitude: f64, speed: f64, from_deg: f64| WindLevel { altitude, speed, from: from_deg.to_radians().rem_euclid(std::f64::consts::TAU) };
    let (Some(speed), Some(from)) = (first("wind_speed_10m"), first("wind_direction_10m")) else {
        return Err("Forecast unavailable: no wind for that hour".to_string());
    };
    let mut levels: Vec<WindLevel> = LEVELS_HPA
        .iter()
        .filter_map(|p| {
            let (speed, from, height) =
                (first(&format!("wind_speed_{p}hPa"))?, first(&format!("wind_direction_{p}hPa"))?, first(&format!("geopotential_height_{p}hPa"))?);
            let agl = height - site_altitude;
            (agl > MIN_LEVEL_AGL).then(|| level(agl, speed, from))
        })
        .collect();
    levels.sort_by(|a, b| a.altitude.total_cmp(&b.altitude));
    Ok(Forecast {
        ground: level(0.0, speed, from),
        temperature_k: first("temperature_2m").map(|c| c + 273.15),
        levels,
        source: ValueSource {
            kind: SourceKind::Forecast,
            service: "Open-Meteo".to_string(),
            valid: valid_time(&v),
            grid: grid_point(&v),
            ..ValueSource::default()
        },
    })
}

/// Builds an ascending [`WindPoint`] surface-layer profile at `altitudes` (m AGL) from a 10 m reference wind `(speed_10m, from_rad)`.
pub fn surface_layer_profile(layer: SurfaceLayer, speed_10m: f64, from_rad: f64, altitudes: &[f64]) -> Vec<WindPoint> {
    let from = if from_rad.is_finite() { from_rad.rem_euclid(std::f64::consts::TAU) } else { 0.0 };
    layer.profile(speed_10m, from, altitudes)
}

/// Same as [`surface_layer_profile`], returning document [`WindLevel`]s for the Simulate wind editor.
pub fn surface_layer_levels(layer: SurfaceLayer, speed_10m: f64, from_rad: f64, altitudes: &[f64]) -> Vec<WindLevel> {
    wind_levels(&surface_layer_profile(layer, speed_10m, from_rad, altitudes))
}

/// Parses an upper-air sounding / winds-aloft table (`altitude_m`, `speed_ms`, `direction_deg`) into ascending [`WindPoint`] levels.
pub fn import_sounding_points(text: &str) -> Result<Vec<WindPoint>, String> {
    let points = parse_sounding_table(text)?;
    if points.is_empty() {
        return Err("Sounding table has no wind levels".to_string());
    }
    Ok(points)
}

/// Imports a sounding table as a [`Forecast`] (`ground` from the lowest level, upper levels above [`MIN_LEVEL_AGL`], imported provenance).
pub fn import_sounding(text: &str) -> Result<Forecast, String> {
    let points = import_sounding_points(text)?;
    let first = &points[0];
    let ground = WindLevel { altitude: 0.0, speed: first.speed, from: first.from };
    let levels = points.iter().filter(|p| p.altitude > MIN_LEVEL_AGL).map(|p| WindLevel { altitude: p.altitude, speed: p.speed, from: p.from }).collect();
    Ok(Forecast { ground, temperature_k: None, levels, source: ValueSource::imported("Sounding") })
}

/// Converts simulator [`WindPoint`]s to document [`WindLevel`]s.
pub fn wind_levels(points: &[WindPoint]) -> Vec<WindLevel> {
    points.iter().map(|p| WindLevel { altitude: p.altitude, speed: p.speed, from: p.from }).collect()
}

/// The hour of an answer as RFC 3339 with the site's UTC offset (`2026-11-16T01:00:00-08:00`); empty when the answer lacks either.
fn valid_time(answer: &Value) -> String {
    let hour = answer.get("hourly").and_then(|h| h.get("time")).and_then(|t| t.get(0)).and_then(Value::as_str);
    let offset = answer.get("utc_offset_seconds").and_then(Value::as_i64);
    let (Some(hour), Some(offset)) = (hour.filter(|h| is_hour(h)), offset) else { return String::new() };
    let sign = if offset < 0 { '-' } else { '+' };
    let minutes = offset.abs() / 60;
    format!("{hour}:00{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}

/// The centre of the grid cell the service answered for.
fn grid_point(answer: &Value) -> Option<Location> {
    let at = |name: &str| answer.get(name).and_then(Value::as_f64).filter(|v| v.is_finite());
    Some(Location { latitude: at("latitude")?, longitude: at("longitude")? })
}

/// The next whole hour of this computer's local time, as `YYYY-MM-DDTHH:00`: the launch hour the forecast row starts from (the
/// site's time when the computer is at the field).
pub fn next_local_hour() -> String {
    hour_after(chrono::Local::now().naive_local())
}

/// The whole hour after `t`, as `YYYY-MM-DDTHH:00`.
fn hour_after(t: chrono::NaiveDateTime) -> String {
    use chrono::Timelike;
    let next = t.with_minute(0).and_then(|t| t.with_second(0)).and_then(|t| t.with_nanosecond(0)).unwrap_or(t) + chrono::Duration::hours(1);
    next.format("%Y-%m-%dT%H:00").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECORDED: &str = include_str!("../../../bowshock/tests/data/openmeteo.json");

    #[test]
    fn a_recorded_answer_reads_as_a_sorted_profile_above_the_site() {
        let f = parse(RECORDED, 622.0).unwrap();
        assert_eq!(f.ground.altitude, 0.0);
        assert!(f.temperature_k.is_some_and(|t| (200.0..330.0).contains(&t)));
        assert!(!f.levels.is_empty());
        assert!(f.levels.windows(2).all(|w| w[0].altitude < w[1].altitude));
        // The 1000, 975 and 950 hPa surfaces lie below a 622 m site: left out.
        assert!(f.levels.iter().all(|l| l.altitude > MIN_LEVEL_AGL));
        assert!(f.levels.len() < LEVELS_HPA.len());
        assert!(f.levels.iter().all(|l| (0.0..std::f64::consts::TAU).contains(&l.from) && l.speed >= 0.0));
    }

    #[test]
    fn a_recorded_answer_says_where_and_for_when_it_is() {
        let s = parse(RECORDED, 622.0).unwrap().source;
        assert_eq!((s.kind, s.service.as_str()), (SourceKind::Forecast, "Open-Meteo"));
        assert_eq!(s.valid, "2026-11-16T01:00:00-08:00", "the hour in the site's own time with its offset");
        assert_eq!(s.grid, Some(Location { latitude: 35.352352, longitude: -117.818504 }));
        assert!(s.fetched.is_empty(), "the fetch time is stamped by fetch, not by reading an answer");
    }

    #[test]
    fn an_error_answer_and_a_bad_hour_say_why() {
        let e = parse(r#"{"error":true,"reason":"Parameter 'start_hour' is out of range"}"#, 0.0).unwrap_err();
        assert_eq!(e, "Forecast unavailable: Parameter 'start_hour' is out of range");
        assert!(fetch(35.0, -117.0, 600.0, "tomorrow").unwrap_err().starts_with("Enter the launch time"));
    }

    #[test]
    fn the_next_hour_is_a_whole_local_hour() {
        let t = chrono::NaiveDate::from_ymd_opt(2024, 2, 29).unwrap().and_hms_opt(23, 30, 0).unwrap();
        assert_eq!(hour_after(t), "2024-03-01T00:00");
        assert!(is_hour(&next_local_hour()));
    }

    #[test]
    fn surface_layer_profile_builds_ascending_points_and_levels_from_10m_wind() {
        let log = SurfaceLayer::LogLaw { roughness_m: bowshock_sim::ROUGHNESS_OPEN };
        let pts = surface_layer_profile(log, 5.0, -std::f64::consts::FRAC_PI_2, &[500.0, 10.0, 100.0, 0.0]);
        assert_eq!(pts.len(), 3, "non-positive altitudes are dropped and the rest sorted");
        assert_eq!((pts[0].altitude, pts[1].altitude, pts[2].altitude), (10.0, 100.0, 500.0));
        assert!((pts[0].speed - 5.0).abs() < 1e-12, "exact reference wind at 10 m");
        assert!(pts[0].speed < pts[1].speed && pts[1].speed < pts[2].speed);
        assert!((pts[0].from - 1.5 * std::f64::consts::PI).abs() < 1e-12, "direction wrapped to [0, 2pi)");

        let power = SurfaceLayer::PowerLaw { exponent: bowshock_sim::POWER_LAW_EXPONENT };
        let levels = surface_layer_levels(power, 6.0, 1.0, &SURFACE_LAYER_HEIGHTS);
        assert_eq!(levels.len(), SURFACE_LAYER_HEIGHTS.len());
        assert!(levels.windows(2).all(|w| w[0].altitude < w[1].altitude && w[0].speed < w[1].speed));
    }

    #[test]
    fn import_sounding_parses_table_into_points_and_forecast() {
        let table = "\
# Upper-air sounding
altitude_m, speed_ms, dir_deg
500, 12.5, 270
10,  4.0,  240
100, 7.5,  255 # boundary layer
500, 13.0, 275
";
        let pts = import_sounding_points(table).expect("valid sounding");
        assert_eq!(pts.len(), 3, "sorted and duplicate 500 m keeps last entry");
        assert_eq!((pts[0].altitude, pts[1].altitude, pts[2].altitude), (10.0, 100.0, 500.0));
        assert!((pts[2].speed - 13.0).abs() < 1e-12);

        let f = import_sounding(table).expect("sounding as forecast");
        assert_eq!((f.ground.altitude, f.ground.speed), (0.0, 4.0));
        assert_eq!(f.levels.len(), 2, "10 m level becomes ground; 100 m and 500 m remain aloft");
        assert_eq!((f.levels[0].altitude, f.levels[1].altitude), (100.0, 500.0));
        assert_eq!((f.source.kind, f.source.service.as_str()), (SourceKind::Imported, "Sounding"));

        assert!(import_sounding_points("# only comments\n").is_err());
        assert!(import_sounding("100, bad_speed, 270").is_err());
    }
}
