//! The sections of one flight's results: apogee, ascent and recovery, with the descent rows they share.

use bowshock_sim::roll::MIN_SPIN_RATE;
use iced::widget::mouse_area;
use iced::{mouse, Element, Widget};

use crate::simulate::flight::Run;
use crate::simulate::{format, CheckSite, CheckTarget, Message, OpenCheck};
use bowshock_app_core::checks::Id;
use bowshock_app_core::past_flights::Correction;
use bowshock_app_core::Ctx;
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::accordion::Section;
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::glyph::Tone;
use bowshock_ui::widgets::tip;

use super::bands::{band_line, descent_band_line, lost_stability, BandFormat};
use super::bodies::{bodies_table, ejection_rows, opening_shock_rows, peak_branch_opening_shock_row, summary_opening_shock_rows_data};
use super::rows::{badge, check_badge, headline, landing_badge, line, BadgeCtx};

/// 01 APOGEE: the headline, when it happens and the delay the motor's optimum asks for.
///
/// `past` is the correction from the rocket's other recorded flights, `measured` the apogee this flight really reached.
pub(super) fn apogee_section<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool, past: Option<Correction>, measured: Option<f64>) -> Section<'a, Message> {
    let s = &run.result.summary;
    let sys = ctx.units;
    let off = run.delay - s.optimum_delay;
    let checks = ctx.effective_checks();
    let tolerance = checks.delay_tolerance();
    let tone = if checks.on(Id::EjectionDelay) && run.delay.is_finite() && off.abs() > tolerance { Tone::Warn } else { Tone::Faint };
    let summary = units::with_unit_scaled(s.apogee, Quantity::Altitude, sys, 0);
    Section::new("apogee", "Apogee", summary, move || {
        let t = &run.times;
        let (alt, alt_unit) = units::num_scaled(s.apogee, Quantity::Altitude, sys, 0);
        let delay_chip = if !run.delay.is_finite() || !checks.on(Id::EjectionDelay) {
            None
        } else if off > tolerance {
            Some(badge(Severity::Warn, format!("{off:.1} s late")))
        } else if off < -tolerance {
            Some(badge(Severity::Warn, format!("{:.1} s early", -off)))
        } else {
            None
        };
        let mut rows = vec![headline(alt, alt_unit, stale, t.apogee)];
        rows.extend(band_line(run, |b| b.apogee, BandFormat::In(Quantity::Altitude, 0), sys, stale, false));
        rows.extend(lost_stability(run, stale));
        if let Some(past) = past {
            let (corrected, corrected_unit) = units::num_scaled(past.apply(s.apogee), Quantity::Altitude, sys, 0);
            let side = if past.model_error_percent >= 0.0 { "high" } else { "low" };
            let tip_text = format!(
                "The simulated apogee corrected with {} other recorded flight{} of this rocket, on which the model read {:.0} % {side}. Each recorded flight \
                 counts a little less than in full, so one flight corrects by half of what it differed.",
                past.flights,
                if past.flights == 1 { "" } else { "s" },
                past.model_error_percent.abs(),
            );
            rows.push(tip::hover(line("From past flights", None, corrected, corrected_unit, stale, None), tip_text));
        }
        if let Some(measured) = measured {
            let (value, unit) = units::num_scaled(measured, Quantity::Altitude, sys, 0);
            let diff = (s.apogee / measured - 1.0) * 100.0;
            let chip = badge(Severity::Info, format!("sim {diff:+.0} %"));
            rows.push(tip::hover(
                line("Measured", Some(chip), value, unit, stale, None),
                "The apogee this flight really reached, and how far the simulation is from it.",
            ));
        }
        rows.push(line("Time to apogee", None, format!("{:.1}", s.time_to_apogee), "s", stale, Some(t.apogee)));
        // Read-only: the ejection delay is edited in the mount's Inspector, which the row opens.
        rows.push(tip::hover(
            mouse_area(line("Opt. delay ›", delay_chip, format!("{:.1}", s.optimum_delay), "s", stale, None))
                .on_press(Message::OpenDelay)
                .interaction(mouse::Interaction::Pointer)
                .boxed(),
            "The delay this flight asks for. Set the motor's ejection delay on its mount: Inspector, Motor and ejection.",
        ));
        rows
    })
    .tone(tone)
}

/// 02 ASCENT: the fastest it flew, the rail exit and the stability off the rail, and the spin of a rocket with canted fins.
pub(super) fn ascent_section<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool, open: Option<OpenCheck>) -> Section<'a, Message> {
    let s = &run.result.summary;
    let sys = ctx.units;
    let checks = ctx.effective_checks();
    let stable = !checks.on(Id::OffRail) || s.stability_off_rail_cal >= checks.value(Id::OffRail);
    let rail_ok = !checks.on(Id::RailExit) || s.rail_exit_velocity >= checks.rail_exit();
    let tone = if !stable {
        Tone::Err
    } else if !rail_ok {
        Tone::Warn
    } else {
        Tone::Faint
    };
    let summary = format!("{} · {:.2} cal off rail", units::with_unit_scaled(s.max_velocity, Quantity::Velocity, sys, 0), s.stability_off_rail_cal);
    Section::new("ascent", "Ascent", summary, move || {
        let t = &run.times;
        let vel = |v: f64, decimals: usize| units::num_scaled(v, Quantity::Velocity, sys, decimals);
        let (max_v, v_unit) = vel(s.max_velocity, 0);
        let (rail, rail_unit) = vel(s.rail_exit_velocity, 1);
        let badge_ctx = BadgeCtx::of(&checks, ctx, open, 0.0);
        let rail_chip = checks.on(Id::RailExit).then(|| {
            check_badge(
                if rail_ok { Severity::Ok } else { Severity::Warn },
                format!("{} {}", if rail_ok { "≥" } else { "<" }, vel(checks.rail_exit(), 0).0),
                OpenCheck::new(CheckSite::Summary, CheckTarget::Check(Id::RailExit)),
                badge_ctx,
            )
        });
        let stab_chip = checks.on(Id::OffRail).then(|| {
            let min = checks.value(Id::OffRail);
            check_badge(
                if stable { Severity::Ok } else { Severity::Err },
                format!("{} {min:.1}", if stable { "≥" } else { "<" }),
                OpenCheck::new(CheckSite::Summary, CheckTarget::Check(Id::OffRail)),
                badge_ctx,
            )
        });
        let mut rows = vec![line("Max velocity", None, max_v, v_unit, stale, Some(t.max_speed))];
        rows.extend(band_line(run, |b| b.max_speed, BandFormat::In(Quantity::Velocity, 0), sys, stale, false));
        rows.push(line("Max Mach", None, format!("{:.2}", s.max_mach), "", stale, Some(t.max_mach)));
        rows.extend(band_line(run, |b| b.max_mach, BandFormat::Plain, sys, stale, false));
        rows.extend([
            line("Max accel", None, format!("{:.1}", s.max_acceleration_g), "g", stale, Some(t.max_accel)),
            line("Rail exit", rail_chip, rail, rail_unit, stale, Some(t.rail_exit)),
            line("Stability off rail", stab_chip, format!("{:.2}", s.stability_off_rail_cal), "cal", stale, Some(t.rail_exit)),
        ]);
        // Canted fins: how fast the rocket spins, and whether the spin meets its pitch frequency on the way.
        if let Some(spin) = Spin::of(s) {
            let peak = badge(Severity::Info, format!("{:.0} rpm {}", spin.max_rpm, spin.sense));
            rows.push(line("Max spin", Some(peak), format!("{:.1}", spin.max_hz), "Hz", stale, Some(t.max_roll)));
            rows.push(line("Spin at burnout", None, format!("{:.1}", spin.burnout_hz), "Hz", stale, Some(t.burnout)));
            rows.push(line("Spin at apogee", None, format!("{:.1}", spin.apogee_hz), "Hz", stale, Some(t.apogee)));
            if let Some(r) = &spin.resonance {
                let chip = badge(Severity::Warn, r.chip.clone());
                rows.push(line(r.label, Some(chip), format!("{:.1}", r.time), "s", stale, Some(r.time)));
            }
        }
        rows
    })
    .tone(tone)
}

/// 03 RECOVERY: how it came down (one row where the descent rate is the ground hit), where it lands and the bodies' table.
pub(super) fn recovery_section<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool, open: Option<OpenCheck>, field_radius: f64) -> Section<'a, Message> {
    let s = &run.result.summary;
    let sys = ctx.units;
    let checks = ctx.effective_checks();
    let tone =
        if checks.lands_hard(s.ground_hit_velocity, s.landing_mass) || (checks.on(Id::OutsideField) && !run.in_field()) { Tone::Warn } else { Tone::Faint };
    let summary =
        format!("{} · {}", units::with_unit_scaled(s.ground_hit_velocity, Quantity::Velocity, sys, 1), format::landing(s.landing.0, s.landing.1, sys));
    Section::new("recovery", "Recovery", summary, move || {
        let t = &run.times;
        let badge_ctx = BadgeCtx::of(&checks, ctx, open, field_radius);
        let mut rows =
            descent_rows(Some(run), &s.descent_rates, None, s.ground_hit_velocity, s.landing_mass, t.deploy, t.landing, stale, CheckSite::Summary, badge_ctx);
        let shocks = summary_opening_shock_rows_data(s, sys);
        if !shocks.is_empty() {
            rows.extend(opening_shock_rows(shocks, stale));
        } else if let Some(shock) = peak_branch_opening_shock_row(&run.result.branches, sys) {
            rows.extend(opening_shock_rows(vec![shock], stale));
        }
        rows.push(line("Flight time", None, format!("{:.1}", s.flight_time), "s", stale, Some(t.landing)));
        let lands = checks.on(Id::OutsideField).then(|| {
            check_badge(
                if run.in_field() { Severity::Ok } else { Severity::Warn },
                if run.in_field() { "in field" } else { "outside field" },
                OpenCheck::new(CheckSite::Summary, CheckTarget::FieldRadius),
                badge_ctx,
            )
        });
        rows.push(line("Lands", lands, format::landing(s.landing.0, s.landing.1, sys), "", stale, Some(t.landing)));
        rows.extend(band_line(run, |b| b.landing, BandFormat::In(Quantity::Altitude, 0), sys, stale, true));
        if let Some(at) = run.spec.location {
            let (lat, lon) = landing_coordinates(at, s.landing_position);
            rows.push(line("Landing at", None, format!("{lat:.5}°, {lon:.5}°").replace('-', "−"), "", stale, Some(t.landing)));
        }
        if !run.result.branches.is_empty() {
            rows.extend(bodies_table(run, ctx, stale, open));
        }
        if !stale {
            rows.extend(ejection_rows(run, ctx));
        }
        rows
    })
    .tone(tone)
}

/// How a body came down: a row per descent phase and the ground hit against the safe speed (one row when a single phase's rate is
/// the ground hit). `fallback` is the rate of a body with no device; `band_of` the run whose 90 % range goes under each canopy's row.
pub(super) fn descent_rows<'a>(
    band_of: Option<&Run>,
    rates: &'a [(String, f64)],
    fallback: Option<f64>,
    hit: f64,
    landing_mass: f64,
    deploy: Option<f64>,
    landing: f64,
    stale: bool,
    site: CheckSite,
    badge: BadgeCtx<'_>,
) -> Vec<Element<'a, Message>> {
    let sys = badge.units;
    let checks = badge.checks;
    let vel = |v: f64| units::num_scaled(v, Quantity::Velocity, sys, 1);
    let hit_chip =
        || landing_badge(hit, landing_mass, checks, sys).map(|(sev, label)| check_badge(sev, label, OpenCheck::new(site, CheckTarget::Landing), badge));
    let merged = rates.len() == 1 && (rates[0].1 - hit).abs() < 0.05;
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    if rates.is_empty() {
        if let Some(rate) = fallback {
            let (n, u) = vel(rate);
            rows.push(line("Descent rate", None, n, u, stale, Some(landing)));
        }
    }
    for (i, (name, rate)) in rates.iter().enumerate() {
        let (n, u) = vel(*rate);
        rows.push(line(descent_label(name), if merged { hit_chip() } else { None }, n, u, stale, deploy));
        rows.extend(band_of.and_then(|run| descent_band_line(run, i, name, sys, stale)));
    }
    if !merged {
        let (n, u) = vel(hit);
        rows.push(line("Ground hit", hit_chip(), n, u, stale, Some(landing)));
    }
    rows
}

/// The latitude and longitude (degrees) of the point `[east, north]` metres from the pad at `at`, on a sphere of the Earth's mean
/// radius (6 371 km): small offsets, so the local flat-Earth conversion holds.
pub(super) fn landing_coordinates(at: bowshock_model::Location, offset: [f64; 2]) -> (f64, f64) {
    const R: f64 = 6_371_000.0;
    let lat = at.latitude + (offset[1] / R).to_degrees();
    let lon = at.longitude + (offset[0] / (R * at.latitude.to_radians().cos().max(1e-6))).to_degrees();
    (lat, (lon + 180.0).rem_euclid(360.0) - 180.0)
}

/// `<device> descent` as a row label: an imported device can carry a sentence for a name, and the row has one line beside its
/// value, so the name is cut to its first words.
pub(super) fn descent_label(name: &str) -> String {
    const MAX: usize = 16;
    if name.chars().count() > MAX {
        format!("{}… descent", name.chars().take(MAX - 1).collect::<String>().trim_end())
    } else {
        format!("{name} descent")
    }
}

/// The spin of one run as the results column reads it: the fastest turn, the turn at burnout and at apogee (turns per second), and
/// where the spin rate meets the pitch frequency (see [`bowshock_sim::roll`]). Present only for a run that spins.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Spin {
    /// The largest roll rate, rev/s and rpm.
    pub(super) max_hz: f64,
    pub(super) max_rpm: f64,
    /// Which way it turns seen from behind (`CW` or `CCW`).
    pub(super) sense: &'static str,
    /// The roll rate at the last burnout and at apogee, rev/s.
    pub(super) burnout_hz: f64,
    pub(super) apogee_hz: f64,
    /// Where it meets the pitch frequency.
    pub(super) resonance: Option<SpinResonance>,
}

/// A roll–pitch resonance as a results row: the label, the chip text and the time.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SpinResonance {
    pub(super) label: &'static str,
    pub(super) chip: String,
    pub(super) time: f64,
}

impl Spin {
    /// The spin of a run, `None` when it hardly turns (no canted fins, or a point-mass flight).
    pub(super) fn of(s: &bowshock_sim::Summary) -> Option<Spin> {
        if s.max_roll_rate.abs() < MIN_SPIN_RATE {
            return None;
        }
        let resonance = s.roll_resonance.map(|r| {
            let pitch = r.pitch_frequency / std::f64::consts::TAU;
            if r.crossed {
                SpinResonance { label: "Spin crosses pitch", chip: format!("{pitch:.1} Hz"), time: r.time }
            } else {
                SpinResonance {
                    label: "Spin near pitch",
                    chip: format!("{:.0} % off {pitch:.1} Hz", 100.0 * (r.roll_rate / r.pitch_frequency - 1.0).abs()),
                    time: r.time,
                }
            }
        });
        Some(Spin {
            max_hz: format::rev_per_s(s.max_roll_rate),
            max_rpm: format::rpm(s.max_roll_rate),
            sense: format::spin_sense(s.max_roll_rate),
            burnout_hz: format::rev_per_s(s.roll_rate_at_burnout),
            apogee_hz: format::rev_per_s(s.roll_rate_at_apogee),
            resonance,
        })
    }
}
