//! Descent validation: the recovery phase of a flight fixture flown with the fixture's own recovery devices and compared with the descent its log recorded.
//!
//! A fixture states a log's descent in `measured.descent` (the keys below; the extraction is `tools/flight-comparison/coast-logs/descent.py`, the provenance is in each
//! fixture). Nothing here flies a canopy the fixture does not describe: a device with no stated size or drag coefficient (a `cd_basis` of `auto`, OpenRocket's
//! default 0.8, is not a stated one), two sources that disagree about it, or a recovery that visibly did not work, is listed as **unscored** with its reason and
//! contributes to no statistic.
//!
//! ```text
//! measured.descent
//!   datum                 "barometric" (pressure altitude above the pad: the model's altitude is read the way the altimeter reads it, as the apogee is) or "gps" (geometric)
//!   descent_time_s        apogee to landing, as logged; descent_time_uncertainty_s
//!   canopies[]            {role "drogue" | "main", diameter_m, cd, cd_basis, source}: the parachutes of the fixture; diameter_m or cd null = not stated.
//!                         cd_basis: "stated" (a number of the design file or the source's report), "manufacturer" (the maker's published Cd and rated drag area of the
//!                         named canopy: scored), "auto" (the design file's `auto`, i.e. OpenRocket's default: NOT stated, the canopy counts as not described)
//!   devices.<role>        rate_ft_s (steady descent rate, positive down) and rate_uncertainty_ft_s, window_ft [high, low] (heights above the landing level over which both the
//!                         log's and the model's rate are the least-squares slope of altitude against time), deploy_alt_logged_ft, deploy_alt_design_ft,
//!                         deploy_alt_flown_ft (the altitude the model is flown at: see below), unscored (the reason, or absent)
//!   joints_tethered       true: every joint of the design's recovery plan is flown tied by a shock cord (a design that does not model its cords would let the model drop sections)
//!   unscored_time         reason the descent time is not scored, or absent
//!   landing               {distance_ft, bearing_deg, source, ...} measured landing point from the pad (reference only: the wind aloft is not logged)
//! ```
//!
//! The model flies the fixture's design recovery (an `.ork`'s own devices; the canopies of a non-`.ork` fixture) with one input taken from the log: the altitude of the
//! main deployment, which is a setting of the altimeter and not a result (`deploy_alt_flown_ft`, written next to the logged and the designed ones). Everything before
//! the apogee is the headline flight's, and the apogee of this flight is asserted equal to the headline's.

use bowshock_sim::{simulate, Deploy, EventKind, RecoveryDevice, SimInput};
use serde_json::Value;

use super::registry::Split;

const FT: f64 = 0.3048;

/// The recovery devices of a flight, by what they are: the one that deploys at apogee is the drogue, the one at an altitude the main.
pub const ROLES: [&str; 2] = ["drogue", "main"];

/// One device of one flight.
#[derive(Clone, Debug)]
pub struct DescentDevice {
    pub role: String,
    /// `Ø 0.61 m, Cd 1.6 (stated)`: what the fixture says the canopy is.
    pub canopy: String,
    /// Steady descent rate (ft/s, positive down) of the log and of the model over the same altitude window, `None` where the log has no steady phase for the device.
    pub measured_ft_s: Option<f64>,
    pub predicted_ft_s: Option<f64>,
    /// Diagnostic, never scored: the drogue's rate when the airframe's broadside (tumble) drag area, [`tumble_cda`], is added to it. `None` for the main.
    pub predicted_tumble_ft_s: Option<f64>,
    pub uncertainty_ft_s: f64,
    pub window_ft: Option<(f64, f64)>,
    /// The main's deployment altitude (ft above the pad): as logged, as designed, as flown by the model.
    pub deploy_logged_ft: Option<f64>,
    pub deploy_design_ft: Option<f64>,
    pub deploy_flown_ft: Option<f64>,
    /// Why the rate is not scored.
    pub unscored: Option<String>,
}

impl DescentDevice {
    /// Model against measured, percent; `None` when the rate is not scored.
    pub fn error_pct(&self) -> Option<f64> {
        match (&self.unscored, self.measured_ft_s, self.predicted_ft_s) {
            (None, Some(m), Some(p)) if m > 0.0 => Some(100.0 * (p / m - 1.0)),
            _ => None,
        }
    }
}

impl DescentDevice {
    /// [`DescentDevice::error_pct`] of the diagnostic rate with the airframe's tumble drag area added to the drogue.
    pub fn tumble_error_pct(&self) -> Option<f64> {
        match (&self.unscored, self.measured_ft_s, self.predicted_tumble_ft_s) {
            (None, Some(m), Some(p)) if m > 0.0 => Some(100.0 * (p / m - 1.0)),
            _ => None,
        }
    }
}

/// The measured landing point and what is known of it (reference only).
#[derive(Clone, Debug)]
pub struct LandingRef {
    pub drift_ft: Option<f64>,
    pub distance_ft: f64,
    pub bearing_deg: f64,
    pub source: String,
}

/// The descent of one flight.
#[derive(Clone, Debug)]
pub struct DescentRow {
    pub id: String,
    pub name: String,
    pub split: Split,
    pub barometric: bool,
    pub devices: Vec<DescentDevice>,
    /// Apogee to landing (s): logged and the model's, and the reason the pair is not scored.
    pub time_measured_s: f64,
    pub time_predicted_s: f64,
    /// Diagnostic, never scored: the descent time with the airframe's broadside drag area added to the drogue (see [`tumble_cda`]).
    pub time_predicted_tumble_s: Option<f64>,
    pub time_uncertainty_s: f64,
    pub time_unscored: Option<String>,
    /// The logged landing point (reference only).
    pub landing: Option<LandingRef>,
    pub confidence: String,
}

impl DescentRow {
    pub fn time_error_pct(&self) -> Option<f64> {
        (self.time_unscored.is_none() && self.time_measured_s > 0.0).then_some(100.0 * (self.time_predicted_s / self.time_measured_s - 1.0))
    }

    /// [`DescentRow::time_error_pct`] of the diagnostic descent time.
    pub fn time_tumble_error_pct(&self) -> Option<f64> {
        let p = self.time_predicted_tumble_s?;
        (self.time_unscored.is_none() && self.time_measured_s > 0.0).then_some(100.0 * (p / self.time_measured_s - 1.0))
    }

    pub fn device(&self, role: &str) -> Option<&DescentDevice> {
        self.devices.iter().find(|d| d.role == role)
    }
}

/// The drag area of the airframe lying broadside, `Cd A = 0.56 A_profile + 1.42 A_fin`: OpenRocket's measured values for a tumbling body (Niskanen 2013, drop tests of
/// tubes and fins), `bowshock_model::TUMBLE_CD_BODY` and `TUMBLE_CD_FIN`, on the profile area of the body (length times mean diameter) and the planform of every fin. Used only
/// by the diagnostic of the drogue (a rocket hangs under a small drogue broadside, not end-on).
pub fn tumble_cda(v: &bowshock_sim::Vehicle) -> f64 {
    let profile: f64 = v.body.iter().map(|b| b.length * (b.fore_radius + b.aft_radius)).sum();
    let fins: f64 = v.fin_sets.iter().map(|f| f64::from(f.count) * 0.5 * (f.root_chord + f.tip_chord) * f.span).sum();
    bowshock_model::TUMBLE_CD_BODY * profile + bowshock_model::TUMBLE_CD_FIN * fins
}

fn num(v: &Value, key: &str) -> Option<f64> {
    v.get(key).and_then(Value::as_f64)
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

/// The role of a model device from its trigger.
fn role_of(d: &Deploy) -> Option<&'static str> {
    match d {
        Deploy::Apogee => Some("drogue"),
        Deploy::Altitude(_) => Some("main"),
        _ => None,
    }
}

/// The least-squares slope of `(t, z)` pairs, positive down; `None` for fewer than 5 points or no time span.
fn rate_of(pts: &[(f64, f64)]) -> Option<f64> {
    if pts.len() < 5 {
        return None;
    }
    let n = pts.len() as f64;
    let (mt, mz) = (pts.iter().map(|p| p.0).sum::<f64>() / n, pts.iter().map(|p| p.1).sum::<f64>() / n);
    let (sxx, sxz) = pts.iter().fold((0.0, 0.0), |(a, b), p| (a + (p.0 - mt).powi(2), b + (p.0 - mt) * (p.1 - mz)));
    (sxx > 0.0).then_some(-sxz / sxx)
}

/// Flies the descent of fixture `f` and compares it with `measured.descent`. `input` is the headline flight's input (not changed), `apogee` its geometric apogee (m),
/// `read` converts a geometric height above the pad to what the log's instrument reads. `None` when the fixture has no `measured.descent`; `Err` when the block is
/// inconsistent with the design it describes.
pub fn evaluate(f: &Value, id: &str, split: Split, input: &SimInput, apogee: f64, read: &dyn Fn(f64) -> f64) -> Result<Option<DescentRow>, String> {
    let d = &f["measured"]["descent"];
    if !d.is_object() {
        return Ok(None);
    }
    let barometric = d["datum"].as_str() == Some("barometric");
    let canopies = d["canopies"].as_array().cloned().unwrap_or_default();
    let canopy = |role: &str| canopies.iter().find(|c| c["role"].as_str() == Some(role));
    let cd_area_of = |c: &Value| match (num(c, "diameter_m"), num(c, "cd")) {
        (Some(dia), Some(cd)) => Some(cd * std::f64::consts::PI * dia * dia / 4.0),
        _ => None,
    };

    // the devices flown: the design's own, with the main at the altitude the log shows it was set to
    let mut flown = input.clone();
    // a fixture that is not an `.ork` has no design to import: its devices are its canopies (stage 0, the drogue at apogee, the main at an altitude)
    if flown.recovery.is_empty() {
        for role in ROLES {
            let Some(c) = canopy(role) else { continue };
            let Some(cd_area) = cd_area_of(c) else { continue };
            let m = &d["devices"][role];
            let deploy = if role == "drogue" {
                Deploy::Apogee
            } else {
                Deploy::Altitude(
                    num(m, "deploy_alt_flown_ft").or_else(|| num(m, "deploy_alt_design_ft")).ok_or("measured.descent: the main has no deployment altitude")?
                        * FT,
                )
            };
            flown.recovery.push(RecoveryDevice { name: role.to_string(), stage: 0, cd_area, deploy, delay: num(c, "deploy_delay_s").unwrap_or(0.0) });
        }
    }
    for dev in &mut flown.recovery {
        let Some(role) = role_of(&dev.deploy) else { continue };
        let Some(c) = canopy(role) else { return Err(format!("`measured.descent.canopies` has no {role} for the design's device `{}`", dev.name)) };
        if let Some(area) = cd_area_of(c) {
            let rel = (area - dev.cd_area).abs() / dev.cd_area.max(1e-9);
            if rel > 1e-3 {
                return Err(format!("{role}: the fixture's canopy gives Cd A {area:.4} m^2, the design's device `{}` {:.4} m^2", dev.name, dev.cd_area));
            }
        }
        if role == "main" {
            if let Some(h) = num(&d["devices"]["main"], "deploy_alt_flown_ft") {
                dev.deploy = Deploy::Altitude(h * FT);
            }
        }
    }
    // the sections of the rocket as flown are tied together: a design file that does not model its shock cords would otherwise let the model break the rocket into
    // bodies of their own (`Descent::groups`), and the log's altimeter bay would come down under a part of the mass
    if d["joints_tethered"].as_bool() == Some(true) {
        if let Some(plan) = flown.descent.as_mut() {
            plan.joints.iter_mut().for_each(|j| j.tethered = true);
        }
    }
    // a canopy the fixture does not describe fully is not flown on a guess: the flight is not simulated and every rate of it is unscored. A Cd that is the design
    // program's default (`cd_basis: "auto"`, OpenRocket's 0.8) is not a description of the canopy either
    let incomplete: Vec<String> = ROLES
        .iter()
        .filter_map(|r| {
            let c = canopy(r)?;
            let missing: Vec<&str> = ["diameter_m", "cd"].into_iter().filter(|k| num(c, k).is_none()).collect();
            if !missing.is_empty() {
                Some(format!("{r}: the fixture does not state the canopy's {}", missing.join(" or ")))
            } else if c["cd_basis"].as_str() == Some("auto") {
                Some(format!("{r}: Cd is OpenRocket's default, not stated"))
            } else {
                None
            }
        })
        .collect();
    let all_known = incomplete.is_empty();

    let result = simulate(&flown);
    if (result.summary.apogee - apogee).abs() > 1e-9 {
        return Err(format!("the descent flight's apogee {:.6} m differs from the headline's {apogee:.6} m", result.summary.apogee));
    }
    let apogee_t = result.trajectory.events.iter().find(|e| e.kind == EventKind::Apogee).map_or(result.summary.time_to_apogee, |e| e.t);
    let landing_t = result.trajectory.events.iter().rev().find(|e| e.kind == EventKind::Landing).map_or(f64::NAN, |e| e.t);

    // the diagnostic flight: the same, with the airframe's broadside drag area on the drogue
    let tumble = tumble_cda(&flown.vehicle);
    let mut broadside = flown.clone();
    if let Some(d) = broadside.recovery.iter_mut().find(|d| role_of(&d.deploy) == Some("drogue")) {
        d.cd_area += tumble;
    }
    let broadside = (all_known && tumble > 0.0).then(|| simulate(&broadside));
    let mut devices = Vec::new();
    for role in ROLES {
        let Some(c) = canopy(role) else { continue };
        let m = &d["devices"][role];
        let window = m["window_ft"].as_array().and_then(|w| Some((w.first()?.as_f64()?, w.get(1)?.as_f64()?)));
        let measured = num(m, "rate_ft_s");
        let model_rate = |r: &bowshock_sim::FlightResult| {
            let t0 = r.trajectory.events.iter().find(|e| e.kind == EventKind::Apogee).map_or(r.summary.time_to_apogee, |e| e.t);
            window.and_then(|(hi, lo)| {
                let pts: Vec<(f64, f64)> =
                    r.trajectory.samples.iter().filter(|s| s.t > t0).map(|s| (s.t, read(s.altitude) / FT)).filter(|&(_, z)| z <= hi && z >= lo).collect();
                rate_of(&pts)
            })
        };
        let predicted = model_rate(&result);
        let predicted_tumble = if role == "drogue" { broadside.as_ref().and_then(model_rate) } else { None };
        let unscored = text(m, "unscored")
            .or_else(|| incomplete.iter().find(|s| s.starts_with(role)).cloned())
            .or_else(|| (!all_known).then(|| "the other canopy of this flight is not described fully, so the model's descent is not the flight's".to_string()))
            .or_else(|| (measured.is_none()).then(|| "no steady descent under this device in the log".to_string()));
        let basis = text(c, "cd_basis").unwrap_or_default();
        let desc = match (num(c, "diameter_m"), num(c, "cd")) {
            (Some(dia), Some(cd)) => format!("{dia:.2} m, Cd {cd:.2} ({basis})"),
            _ => "size or Cd not stated".to_string(),
        };
        devices.push(DescentDevice {
            role: role.to_string(),
            canopy: desc,
            measured_ft_s: measured,
            predicted_ft_s: if all_known { predicted } else { None },
            predicted_tumble_ft_s: predicted_tumble,
            uncertainty_ft_s: num(m, "rate_uncertainty_ft_s").unwrap_or(0.0),
            window_ft: window,
            deploy_logged_ft: num(m, "deploy_alt_logged_ft"),
            deploy_design_ft: num(m, "deploy_alt_design_ft"),
            deploy_flown_ft: num(m, "deploy_alt_flown_ft"),
            unscored,
        });
    }
    let landing = d["landing"].as_object().and_then(|_| {
        Some(LandingRef {
            drift_ft: num(&d["landing"], "apogee_to_landing_ft"),
            distance_ft: num(&d["landing"], "distance_ft")?,
            bearing_deg: num(&d["landing"], "bearing_deg")?,
            source: text(&d["landing"], "source").unwrap_or_default(),
        })
    });
    Ok(Some(DescentRow {
        id: id.to_string(),
        name: f["name"].as_str().unwrap_or(id).to_string(),
        split,
        barometric,
        devices,
        time_measured_s: need(d, "descent_time_s")?,
        time_predicted_s: landing_t - apogee_t,
        time_predicted_tumble_s: broadside.as_ref().map(|r| {
            let ev = |k: EventKind| r.trajectory.events.iter().find(|e| e.kind == k).map_or(f64::NAN, |e| e.t);
            r.trajectory.events.iter().rev().find(|e| e.kind == EventKind::Landing).map_or(f64::NAN, |e| e.t) - ev(EventKind::Apogee)
        }),
        time_uncertainty_s: num(d, "descent_time_uncertainty_s").unwrap_or(0.0),
        time_unscored: text(d, "unscored_time").or_else(|| (!all_known).then(|| incomplete.join("; "))),
        landing,
        confidence: f["confidence"].as_str().unwrap_or("").to_string(),
    }))
}

fn need(v: &Value, key: &str) -> Result<f64, String> {
    num(v, key).ok_or_else(|| format!("measured.descent: missing number `{key}`"))
}

/// `(n, mean |e| %, bias %, worst |e| %)` of the scored errors of `what` (`"drogue"`, `"main"`, `"time"`, or `"drogue+tumble"` and `"time+tumble"` for the diagnostics) over the rows of `split` (all splits when `None`).
pub fn stats(rows: &[DescentRow], split: Option<Split>, what: &str) -> Option<(usize, f64, f64, f64)> {
    let e: Vec<f64> = rows
        .iter()
        .filter(|r| split.is_none_or(|s| r.split == s))
        .filter_map(|r| match what {
            "time" => r.time_error_pct(),
            "drogue+tumble" => r.device("drogue").and_then(DescentDevice::tumble_error_pct),
            "time+tumble" => r.time_tumble_error_pct(),
            _ => r.device(what).and_then(DescentDevice::error_pct),
        })
        .collect();
    if e.is_empty() {
        return None;
    }
    let n = e.len() as f64;
    Some((e.len(), e.iter().map(|x| x.abs()).sum::<f64>() / n, e.iter().sum::<f64>() / n, e.iter().map(|x| x.abs()).fold(0.0, f64::max)))
}
