//! The recovery rows of every body of a run: ejection charges, the landing-by-body table and the dropped stages' sections.

use bowshock_sim::EventKind;
use iced::widget::{row, text};
use iced::{Element, Fill, Widget};

use crate::simulate::flight::Run;
use crate::simulate::{format, Message};
use bowshock_app_core::checks::Id;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::accordion::Section;
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::glyph::Tone;

use super::rows::{badge, line, pointer};
use super::sections::{descent_rows, landing_coordinates};

/// One row per joint that opened: its charge (own or suggested) and, under it, the peak load with its cause and the pins that
/// hold it, with a muted note when something is off. Charges only plan, so none is a recovery issue. Rows seek the joint's opening.
pub fn ejection_rows<'a>(run: &'a Run, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    use bowshock_model::{HIGH_ALTITUDE, MIN_MARGIN};
    use bowshock_sim::joint_load::LoadCause;
    let sys = ctx.units;
    let rocket = ctx.doc.rocket();
    let plan = rocket.recovery_plan();
    let mut out = Vec::new();
    for report in crate::simulate::ejection::loads(run, ctx).iter() {
        let Some(e) = rocket.joint_ejection(report.aft) else { continue };
        let check = e.pin_check(report.load.peak);
        let name = plan.joint_by_aft(report.aft).and_then(|j| j.opened_by.first()).and_then(|id| plan.device(*id)).map_or("Separation", |d| d.name.as_str());
        let label = if e.part.is_some() { format!("Eject {name}") } else { format!("Eject {name} (suggested)") };
        let (grams, unit) = units::num_scaled(e.charge, Quantity::Mass, sys, 1);
        out.push(line(label, None, grams, unit, false, Some(report.open_at)));
        let cause = match report.load.cause {
            LoadCause::Drag => "drag",
            LoadCause::TrappedAir => "trapped air",
            LoadCause::Burnout => "burnout",
            LoadCause::OpeningShock => "opening shock",
            LoadCause::Hanging => "hanging",
        };
        let load = if report.load.peak > 0.0 {
            format!("{} {cause}", units::with_unit_scaled(report.load.peak, Quantity::Force, sys, 0))
        } else {
            "no separating load".to_string()
        };
        let pins = match check.recommended {
            0 => "friction fit is enough (no shear pins)".to_string(),
            1 => "1 pin".to_string(),
            n => format!("{n} pins"),
        };
        let note = if e.pins > 0 && e.margin < MIN_MARGIN {
            Some(format!("{:.1}× margin", e.margin))
        } else if !check.holds {
            Some("pins do not hold".to_string())
        } else if report.altitude > HIGH_ALTITUDE {
            Some(format!("fires at {}", units::with_unit_scaled(report.altitude, Quantity::Altitude, sys, 0)))
        } else {
            None
        };
        let detail = text(format!("{load} · {pins}")).font(MONO).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::Word).width(Fill);
        let mut cells: Vec<Element<'a, Message>> = vec![detail.boxed()];
        if let Some(note) = note {
            cells.push(badge(Severity::Warn, note));
        }
        out.push(pointer(row(cells).spacing(SPACE_2).align_y(iced::Center).boxed(), Some(report.open_at)));
    }
    out
}

/// One body's row of the recovery table: what it is, how it came down and where it landed.
struct BodyRow<'a> {
    name: &'a str,
    canopies: &'a [String],
    /// `(phase, descent rate m/s)`.
    phases: Vec<(&'a str, f64)>,
    speed: f64,
    mass: f64,
    landing: (f64, f64),
    time: f64,
}

/// The recovery table: a row per body (the flight's own, then each dropped stage and released body) with its landing speed against
/// the safe one and the energy limit, descent rate per phase, canopies, and where and when it lands. Rows seek the landing.
pub fn bodies_table<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool) -> Vec<Element<'a, Message>> {
    let sys = ctx.units;
    let checks = &ctx.effective_checks();
    let s = &run.result.summary;
    let mut bodies = vec![BodyRow {
        name: &s.body,
        canopies: &s.canopies,
        phases: s.descent_rates.iter().map(|(n, r)| (n.as_str(), *r)).collect(),
        speed: s.ground_hit_velocity,
        mass: s.landing_mass,
        landing: s.landing,
        time: s.flight_time,
    }];
    for b in &run.result.branches {
        let mut phases: Vec<(&str, f64)> = b.summary.descent_rates.iter().map(|(n, r)| (n.as_str(), *r)).collect();
        if phases.is_empty() {
            phases.push(("Tumble", b.summary.descent_rate));
        }
        bodies.push(BodyRow {
            name: &b.name,
            canopies: &b.canopies,
            phases,
            speed: b.summary.ground_hit_velocity,
            mass: b.summary.landing_mass,
            landing: b.summary.landing,
            time: b.summary.flight_time,
        });
    }
    let mut out: Vec<Element<'a, Message>> = vec![text("Landing by body").size(TEXT_LABEL).style(theme::faint).boxed()];
    for b in bodies {
        let (hit, unit) = units::num_scaled(b.speed, Quantity::Velocity, sys, 1);
        let hard = checks.lands_hard(b.speed, b.mass);
        let limit = units::num_scaled(checks.landing_speed(), Quantity::Velocity, sys, 1).0;
        let chip = checks
            .on(Id::LandingSpeed)
            .then(|| badge(if hard { Severity::Warn } else { Severity::Ok }, format!("{} {limit}", if b.speed > checks.landing_speed() { ">" } else { "<" })));
        let name = if b.name.is_empty() { "Rocket" } else { b.name };
        out.push(line(name, chip, hit, unit, stale, Some(b.time)));
        let rates: Vec<String> = b
            .phases
            .iter()
            .map(|(n, r)| format!("{} {}", n.split_whitespace().next().unwrap_or(n), units::num_scaled(*r, Quantity::Velocity, sys, 1).0))
            .collect();
        let canopy = if b.canopies.is_empty() { "no canopy".to_string() } else { b.canopies.join(", ") };
        let energy = 0.5 * b.mass * b.speed * b.speed;
        let mut detail = format!("{canopy} · {} {unit} · {} · {:.0} s", rates.join(" → "), format::landing(b.landing.0, b.landing.1, sys), b.time);
        if checks.on(Id::LandingEnergy) && energy > checks.value(Id::LandingEnergy) {
            detail.push_str(&format!(" · {energy:.0} J"));
        }
        out.push(pointer(text(detail).font(MONO).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::Word).boxed(), Some(b.time)));
    }
    out
}

/// The ids of the sections of dropped stages (an accordion's ids are static); a ninth stage shares the last.
const BRANCH_IDS: [&str; 8] = ["branch1", "branch2", "branch3", "branch4", "branch5", "branch6", "branch7", "branch8"];

/// One section per dropped stage: separation, fastest speed, descent (canopy rate, or vertical speed with no device), ground hit with
/// the safe-speed chip, landing time and place with the in-field chip. Every number seeks its moment.
pub fn branch_sections<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool) -> Vec<Section<'a, Message>> {
    let sys = ctx.units;
    run.result
        .branches
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let s = &b.summary;
            let in_field = s.landing.0 <= run.spec.field_radius;
            let summary =
                format!("{} · {}", units::with_unit_scaled(s.ground_hit_velocity, Quantity::Velocity, sys, 1), format::landing(s.landing.0, s.landing.1, sys));
            let checks = &ctx.effective_checks();
            let tone = if (checks.on(Id::LandingSpeed) && s.ground_hit_velocity > checks.landing_speed()) || (checks.on(Id::OutsideField) && !in_field) {
                Tone::Warn
            } else {
                Tone::Faint
            };
            Section::new(BRANCH_IDS[i.min(BRANCH_IDS.len() - 1)], b.name.as_str(), summary, move || {
                let landing_t = s.flight_time;
                let vel = |v: f64, decimals: usize| units::num_scaled(v, Quantity::Velocity, sys, decimals);
                let fastest = b.trajectory.samples.iter().max_by(|x, y| x.speed.total_cmp(&y.speed)).map_or(b.start, |p| p.t);
                let deploy = b.trajectory.events.iter().find(|e| matches!(e.kind, EventKind::Deploy(_))).map(|e| e.t);
                let mut rows: Vec<Element<'a, Message>> = vec![line("Separation", None, format!("{:.1}", b.start), "s", stale, Some(b.start))];
                let (max_v, v_unit) = vel(s.max_velocity, 0);
                rows.push(line("Max velocity", None, max_v, v_unit, stale, Some(fastest)));
                rows.extend(descent_rows(
                    None,
                    &s.descent_rates,
                    Some(s.descent_rate),
                    s.ground_hit_velocity,
                    deploy,
                    landing_t,
                    sys,
                    stale,
                    &ctx.effective_checks(),
                ));
                rows.push(line("Flight time", None, format!("{landing_t:.1}"), "s", stale, Some(landing_t)));
                let lands = badge(if in_field { Severity::Ok } else { Severity::Warn }, if in_field { "in field" } else { "outside field" });
                rows.push(line("Lands", Some(lands), format::landing(s.landing.0, s.landing.1, sys), "", stale, Some(landing_t)));
                if let Some(at) = run.spec.location {
                    let (lat, lon) = landing_coordinates(at, s.landing_position);
                    rows.push(line("Landing at", None, format!("{lat:.5}°, {lon:.5}°").replace('-', "−"), "", stale, Some(landing_t)));
                }
                rows
            })
            .tone(tone)
        })
        .collect()
}
