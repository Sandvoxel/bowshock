//! The recovery rows of every body of a run: ejection charges, the landing-by-body table and the dropped stages' sections.

use bowshock_sim::flight::OpeningShock;
use bowshock_sim::{Branch, BranchSummary, EventKind, Summary};
use iced::widget::{row, text};
use iced::{Element, Fill, Widget};

use crate::simulate::flight::Run;
use crate::simulate::{format, CheckSite, CheckTarget, Message, OpenCheck};
use bowshock_app_core::checks::Id;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_2, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::accordion::Section;
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::glyph::Tone;

use super::rows::{badge, check_badge, line, part_badge, pointer, BadgeCtx};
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
        let (grams, unit) = units::num_scaled(e.charge, Quantity::Mass, units::charge_system(sys), 1);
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
            let target = e.part.unwrap_or_else(|| plan.joint_by_aft(report.aft).and_then(|j| j.opened_by.first().copied()).unwrap_or(report.aft));
            cells.push(part_badge(Severity::Warn, note, target, "Open in Build to edit shear pins and charge"));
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
    peak_shock: Option<String>,
}

/// Formatted opening-shock row for one canopy deployment (Knacke 1992 s. 5.4).
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningShockRow {
    /// Row label (`<device> shock`, or `Opening shock`).
    pub label: String,
    /// Peak force number in the active unit system (`312` or `70`).
    pub force: String,
    /// Force unit symbol (`N` or `lbf`).
    pub unit: &'static str,
    /// Peak opening deceleration chip (`14.2 g`), `None` when not known.
    pub decel: Option<String>,
    /// Deployment time (s) for plot seeking.
    pub time: Option<f64>,
}

/// `<device> shock` as a row label, truncated to match [`super::sections::descent_label`].
pub fn opening_shock_label(device: &str) -> String {
    const MAX: usize = 16;
    let trimmed = device.trim();
    if trimmed.is_empty() {
        "Opening shock".to_string()
    } else if trimmed.chars().count() > MAX {
        format!("{}… shock", trimmed.chars().take(MAX - 1).collect::<String>().trim_end())
    } else {
        format!("{trimmed} shock")
    }
}

fn shock_row(s: &OpeningShock, label: String, sys: units::UnitSystem) -> OpeningShockRow {
    let (force, unit) = units::num_scaled(s.peak_force, Quantity::Force, sys, 0);
    let decel = (s.peak_decel_g > 0.0).then(|| format!("{:.1} g", s.peak_decel_g));
    OpeningShockRow { label, force, unit, decel, time: Some(s.t) }
}

fn opening_shock_rows_for(shocks: &[OpeningShock], fallback_peak: f64, sys: units::UnitSystem) -> Vec<OpeningShockRow> {
    let rows: Vec<OpeningShockRow> = shocks.iter().filter(|s| s.peak_force > 0.0).map(|s| shock_row(s, opening_shock_label(&s.device), sys)).collect();
    if !rows.is_empty() {
        return rows;
    }
    if fallback_peak > 0.0 {
        let (force, unit) = units::num_scaled(fallback_peak, Quantity::Force, sys, 0);
        return vec![OpeningShockRow { label: "Opening shock".to_string(), force, unit, decel: None, time: None }];
    }
    Vec::new()
}

/// Opening-shock rows for each canopy deployed on the primary track (falls back to `peak_opening_shock` when `opening_shocks` is empty).
pub fn summary_opening_shock_rows_data(summary: &Summary, sys: units::UnitSystem) -> Vec<OpeningShockRow> {
    if !summary.opening_shocks.is_empty() {
        opening_shock_rows_for(&summary.opening_shocks, 0.0, sys)
    } else if let Some(peak) = &summary.peak_opening_shock {
        opening_shock_rows_for(std::slice::from_ref(peak), 0.0, sys)
    } else {
        Vec::new()
    }
}

/// Opening-shock rows for each canopy deployed on a branch (falls back to `peak_opening_shock` when per-canopy records are absent).
pub fn branch_opening_shock_rows_data(summary: &BranchSummary, sys: units::UnitSystem) -> Vec<OpeningShockRow> {
    opening_shock_rows_for(&summary.opening_shocks, summary.peak_opening_shock, sys)
}

/// The largest opening-shock load across `branches`, formatted for the Recovery section when the primary track has none.
pub fn peak_branch_opening_shock_row(branches: &[Branch], sys: units::UnitSystem) -> Option<OpeningShockRow> {
    let mut best_force = 0.0_f64;
    let mut best_shock: Option<&OpeningShock> = None;
    for b in branches {
        for s in &b.summary.opening_shocks {
            if s.peak_force > best_force {
                best_force = s.peak_force;
                best_shock = Some(s);
            }
        }
        if b.summary.peak_opening_shock > best_force {
            best_force = b.summary.peak_opening_shock;
            best_shock = None;
        }
    }
    if best_force <= 0.0 {
        return None;
    }
    match best_shock {
        Some(s) => Some(shock_row(s, "Peak opening shock".to_string(), sys)),
        None => {
            let (force, unit) = units::num_scaled(best_force, Quantity::Force, sys, 0);
            Some(OpeningShockRow { label: "Peak opening shock".to_string(), force, unit, decel: None, time: None })
        }
    }
}

fn format_peak_shock_raw(shocks: &[OpeningShock], fallback_peak: f64, sys: units::UnitSystem) -> Option<String> {
    let best = shocks.iter().max_by(|a, b| a.peak_force.total_cmp(&b.peak_force));
    let (force, decel_g) = match best {
        Some(s) if s.peak_force >= fallback_peak && s.peak_force > 0.0 => (s.peak_force, (s.peak_decel_g > 0.0).then_some(s.peak_decel_g)),
        _ if fallback_peak > 0.0 => (fallback_peak, None),
        _ => return None,
    };
    let force_str = units::with_unit_scaled(force, Quantity::Force, sys, 0);
    Some(match decel_g {
        Some(g) => format!("{force_str} ({g:.1} g)"),
        None => force_str,
    })
}

/// Compact peak opening-shock note for the primary track (`312 N (14.2 g)` or `70 lbf (14.2 g)`), `None` without a shock.
pub fn format_summary_peak_shock(summary: &Summary, sys: units::UnitSystem) -> Option<String> {
    if !summary.opening_shocks.is_empty() {
        format_peak_shock_raw(&summary.opening_shocks, 0.0, sys)
    } else if let Some(peak) = &summary.peak_opening_shock {
        format_peak_shock_raw(std::slice::from_ref(peak), 0.0, sys)
    } else {
        None
    }
}

/// Compact peak opening-shock note for one branch (`312 N (14.2 g)` or `70 lbf (14.2 g)`), `None` without a shock.
pub fn format_branch_peak_shock(summary: &BranchSummary, sys: units::UnitSystem) -> Option<String> {
    format_peak_shock_raw(&summary.opening_shocks, summary.peak_opening_shock, sys)
}

/// Renders opening-shock rows as clickable result lines seeking each deployment instant.
pub fn opening_shock_rows<'a>(rows: Vec<OpeningShockRow>, stale: bool) -> Vec<Element<'a, Message>> {
    rows.into_iter().map(|r| line(r.label, r.decel.map(|d| badge(Severity::Info, d)), r.force, r.unit, stale, r.time)).collect()
}

/// The recovery table: a row per body (the flight's own, then each dropped stage and released body) with its landing speed against
/// the safe one and the energy limit, descent rate per phase, canopies, and where and when it lands. Rows seek the landing.
pub fn bodies_table<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool, open: Option<OpenCheck>) -> Vec<Element<'a, Message>> {
    let sys = ctx.units;
    let checks = ctx.effective_checks();
    let badge_ctx = BadgeCtx::of(&checks, ctx, open, 0.0);
    let s = &run.result.summary;
    let mut bodies = vec![BodyRow {
        name: &s.body,
        canopies: &s.canopies,
        phases: s.descent_rates.iter().map(|(n, r)| (n.as_str(), *r)).collect(),
        speed: s.ground_hit_velocity,
        mass: s.landing_mass,
        landing: s.landing,
        time: s.flight_time,
        peak_shock: format_summary_peak_shock(s, sys),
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
            peak_shock: format_branch_peak_shock(&b.summary, sys),
        });
    }
    let mut out: Vec<Element<'a, Message>> = vec![text("Landing by body").size(TEXT_LABEL).style(theme::faint).boxed()];
    for (i, b) in bodies.into_iter().enumerate() {
        let (hit, unit) = units::num_scaled(b.speed, Quantity::Velocity, sys, 1);
        let energy = 0.5 * b.mass * b.speed * b.speed;
        let over_speed = checks.on(Id::LandingSpeed) && b.speed > checks.landing_speed();
        let over_energy = checks.on(Id::LandingEnergy) && energy > checks.value(Id::LandingEnergy);
        let limit = units::num_scaled(checks.landing_speed(), Quantity::Velocity, sys, 1).0;
        let chip = if !over_speed && over_energy {
            Some(check_badge(
                Severity::Warn,
                format!("> {:.0} J", checks.value(Id::LandingEnergy)),
                OpenCheck::new(CheckSite::Body(i), CheckTarget::Check(Id::LandingEnergy)),
                badge_ctx,
            ))
        } else if checks.on(Id::LandingSpeed) {
            Some(check_badge(
                if over_speed { Severity::Warn } else { Severity::Ok },
                format!("{} {limit}", if over_speed { ">" } else { "<" }),
                OpenCheck::new(CheckSite::Body(i), CheckTarget::Check(Id::LandingSpeed)),
                badge_ctx,
            ))
        } else {
            None
        };
        let name = if b.name.is_empty() { "Rocket" } else { b.name };
        out.push(pointer(text(name).size(TEXT_LABEL).style(theme::ink).wrapping(text::Wrapping::Word).width(Fill).boxed(), Some(b.time)));
        out.push(line("Ground hit", chip, hit, unit, stale, Some(b.time)));
        let rates: Vec<String> = b
            .phases
            .iter()
            .map(|(n, r)| format!("{} {}", n.split_whitespace().next().unwrap_or(n), units::num_scaled(*r, Quantity::Velocity, sys, 1).0))
            .collect();
        let canopy = if b.canopies.is_empty() { "no canopy".to_string() } else { b.canopies.join(", ") };
        let mut detail = format!("{canopy} · {} {unit} · {} · {:.0} s", rates.join(" → "), format::landing(b.landing.0, b.landing.1, sys), b.time);
        if checks.on(Id::LandingEnergy) && energy > checks.value(Id::LandingEnergy) {
            detail.push_str(&format!(" · {energy:.0} J"));
        }
        if let Some(shock) = &b.peak_shock {
            detail.push_str(&format!(" · shock {shock}"));
        }
        out.push(pointer(text(detail).font(MONO).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::Word).width(Fill).boxed(), Some(b.time)));
    }
    out
}

/// The ids of the sections of dropped stages (an accordion's ids are static); a ninth stage shares the last.
const BRANCH_IDS: [&str; 8] = ["branch1", "branch2", "branch3", "branch4", "branch5", "branch6", "branch7", "branch8"];

/// One section per dropped stage: separation, fastest speed, descent (canopy rate, or vertical speed with no device), ground hit with
/// the safe-speed chip, landing time and place with the in-field chip. Every number seeks its moment.
pub fn branch_sections<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool, open: Option<OpenCheck>, field_radius: f64) -> Vec<Section<'a, Message>> {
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
            let tone =
                if checks.lands_hard(s.ground_hit_velocity, s.landing_mass) || (checks.on(Id::OutsideField) && !in_field) { Tone::Warn } else { Tone::Faint };
            Section::new(BRANCH_IDS[i.min(BRANCH_IDS.len() - 1)], b.name.as_str(), summary, move || {
                let landing_t = s.flight_time;
                let vel = |v: f64, decimals: usize| units::num_scaled(v, Quantity::Velocity, sys, decimals);
                let fastest = b.trajectory.samples.iter().max_by(|x, y| x.speed.total_cmp(&y.speed)).map_or(b.start, |p| p.t);
                let deploy = b.trajectory.events.iter().find(|e| matches!(e.kind, EventKind::Deploy(_))).map(|e| e.t);
                let mut rows: Vec<Element<'a, Message>> = vec![line("Separation", None, format!("{:.1}", b.start), "s", stale, Some(b.start))];
                let (max_v, v_unit) = vel(s.max_velocity, 0);
                rows.push(line("Max velocity", None, max_v, v_unit, stale, Some(fastest)));
                let checks = ctx.effective_checks();
                let badge_ctx = BadgeCtx::of(&checks, ctx, open, field_radius);
                let site = CheckSite::Branch(i);
                rows.extend(descent_rows(
                    None,
                    &s.descent_rates,
                    Some(s.descent_rate),
                    s.ground_hit_velocity,
                    s.landing_mass,
                    deploy,
                    landing_t,
                    stale,
                    site,
                    badge_ctx,
                ));
                rows.extend(opening_shock_rows(branch_opening_shock_rows_data(s, sys), stale));
                rows.push(line("Flight time", None, format!("{landing_t:.1}"), "s", stale, Some(landing_t)));
                let lands = checks.on(Id::OutsideField).then(|| {
                    check_badge(
                        if in_field { Severity::Ok } else { Severity::Warn },
                        if in_field { "in field" } else { "outside field" },
                        OpenCheck::new(site, CheckTarget::FieldRadius),
                        badge_ctx,
                    )
                });
                rows.push(line("Lands", lands, format::landing(s.landing.0, s.landing.1, sys), "", stale, Some(landing_t)));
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
