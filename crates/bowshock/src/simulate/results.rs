//! The summary panel on the right of the Simulate screen: the results of the selected flight (01 APOGEE, 02 ASCENT, 03 RECOVERY,
//! collapsible cards) or, with several flights ticked, the comparison against the reference (SimulateCompare); and the key-numbers
//! strip at the top of the centre. Every number is a button that moves the plots' crosshair to the moment it happened.

use std::collections::HashSet;

use bowshock_sim::roll::MIN_SPIN_RATE;
use bowshock_sim::EventKind;
use iced::widget::{column, container, mouse_area, row, scrollable, text, Space};
use iced::{font, mouse, Element, Fill, Theme, Widget};

use super::flight::{lands_hard, Flight, Run, DELAY_TOLERANCE, MAX_GROUND_HIT, MAX_LANDING_ENERGY, MIN_OFF_RAIL_CAL, MIN_RAIL_EXIT};
use super::{format, Card, Message, State};
use crate::app::Ctx;
use crate::theme::{self, MONO, SANS_SEMIBOLD};
use crate::tokens::{text as scale, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use crate::units::{self, Quantity};
use crate::widgets::button::icon_button;
use crate::widgets::chip::{chip, Severity};
use crate::widgets::field::{card, rule, section};
use crate::widgets::glyph::Mark;
use crate::widgets::plot::SeriesColor;

/// Height of a result row.
const ROW_H: f32 = 22.0;
/// Width of the value column and of the unit column.
const VALUE_W: f32 = 52.0;
const UNIT_W: f32 = 30.0;
/// Height of the key-numbers strip.
const STRIP_H: f32 = 36.0;

/// A chip as an element.
fn badge<'a>(severity: Severity, label: impl Into<String>) -> Element<'a, Message> {
    chip(severity, label).into()
}

/// The whole panel.
pub(super) fn view<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let flight = state.selected_flight();
    let parts = if state.shown.compare { compare(state, ctx) } else { single(ctx, flight, state.stamp(ctx, &flight.spec), &state.cards_closed) };
    scrollable(column(parts).width(Fill)).direction(theme::thin_scrollbar()).style(theme::scroll).height(Fill).boxed()
}

/// One cell of the key-numbers strip: `label value unit`.
#[derive(Debug, Clone, PartialEq)]
struct KeyCell {
    label: String,
    value: String,
    unit: &'static str,
    /// The moment a click moves the crosshair to.
    seek: Option<f64>,
    /// Over a safe limit: the value reads in the warn colour.
    warn: bool,
    /// The order cells give way in when the strip is too narrow: the lowest goes first; `u8::MAX` never goes.
    keep: u8,
}

impl KeyCell {
    /// About how wide the cell draws, px: the label in the UI face at `TEXT_LABEL`, the value in mono at `TEXT_BODY`, the unit in
    /// mono at `TEXT_LABEL`, with their gaps.
    fn width(&self) -> f32 {
        let n = |s: &str| s.chars().count() as f32;
        n(&self.label) * TEXT_LABEL * 0.6 + n(&self.value) * TEXT_BODY * 0.62 + n(self.unit) * TEXT_LABEL * 0.62 + 2.0 * SPACE_1
    }
}

/// The cells of the strip for `run`, in order: apogee, max speed, Mach, flight time, where it lands, the last descent rate, the
/// ground hit, then each dropped stage's ground hit (`Booster hit`), warn-coloured when it lands hard.
fn key_cells(run: &Run, sys: units::UnitSystem) -> Vec<KeyCell> {
    let (s, t) = (&run.result.summary, &run.times);
    let vel = |v: f64, decimals: usize| units::num_scaled(v, Quantity::Velocity, sys, decimals);
    let cell = |label: &str, (value, unit): (String, &'static str), seek: Option<f64>, keep: u8| KeyCell { label: label.into(), value, unit, seek, warn: false, keep };
    let mut cells = vec![
        cell("Apogee", units::num_scaled(s.apogee, Quantity::Altitude, sys, 0), Some(t.apogee), u8::MAX),
        cell("Max v", vel(s.max_velocity, 0), Some(t.max_speed), 3),
        cell("Mach", (format!("{:.2}", s.max_mach), ""), None, 0),
        cell("Flight", (format!("{:.1}", s.flight_time), "s"), None, 1),
        cell("Lands", (format::landing(s.landing.0, s.landing.1, sys), ""), None, 5),
    ];
    if let Some((_, rate)) = s.descent_rates.last() {
        cells.push(cell("Descent", vel(*rate, 1), None, 2));
    }
    cells.push(KeyCell { warn: lands_hard(s.ground_hit_velocity, s.landing_mass), ..cell("Hit", vel(s.ground_hit_velocity, 1), None, 6) });
    for b in run.result.branches.iter().filter(|b| b.kind == bowshock_sim::BranchKind::Stage) {
        let (speed, mass) = (b.summary.ground_hit_velocity, b.summary.landing_mass);
        cells.push(KeyCell { warn: lands_hard(speed, mass), ..cell(&format!("{} hit", b.name), vel(speed, 1), Some(b.summary.flight_time), 4) });
    }
    cells
}

/// Which of `cells` fit in `room` px with `gap` between them: the ones with the lowest `keep` give way first, so a narrow strip
/// loses whole cells and never cuts one mid-word.
fn fit_cells(cells: &[KeyCell], room: f32, gap: f32) -> Vec<bool> {
    let mut shown = vec![true; cells.len()];
    let total = |shown: &[bool]| cells.iter().zip(shown).filter(|(_, s)| **s).map(|(c, _)| c.width() + gap).sum::<f32>();
    let mut order: Vec<usize> = (0..cells.len()).filter(|&i| cells[i].keep != u8::MAX).collect();
    order.sort_by_key(|&i| cells[i].keep);
    for i in order {
        if total(&shown) <= room {
            break;
        }
        shown[i] = false;
    }
    shown
}

/// The key numbers of the reference flight (the selected one, or the comparison's reference) in one row along the top of the
/// centre: apogee, max speed, Mach, flight time, where it lands, the last descent rate, the ground hit and each dropped stage's
/// ground hit. Apogee and max speed move the crosshair to their moment. A narrow centre drops the least important cells (Mach,
/// then the flight time, ...) and cuts the comparison's `· name (reference)` with an ellipsis, never a cell mid-word.
pub(super) fn key_strip<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let flight = if state.shown.compare {
        state.shown.ids.get(state.shown.reference).and_then(|id| state.flight(*id)).unwrap_or_else(|| state.selected_flight())
    } else {
        state.selected_flight()
    };
    let strip = |cells: Element<'a, Message>| column![container(cells).height(STRIP_H).padding([SPACE_2, SPACE_3]).center_y(STRIP_H).clip(true), rule()].boxed();
    let Some(run) = &flight.run else {
        return strip(text("No result yet").size(TEXT_BODY).style(theme::muted).boxed());
    };
    let stale = flight.is_stale(state.stamp(ctx, &flight.spec));
    let cells = key_cells(run, ctx.units);
    let suffix = state.shown.compare.then(|| format!("· {} (reference)", flight.name));
    strip(
        iced::widget::responsive(move |size| {
            // The suffix keeps room for a few words before it is cut; the cells give way first.
            let suffix_room = if suffix.is_some() { 120.0 } else { 0.0 };
            let shown = fit_cells(&cells, size.width - suffix_room, SPACE_3);
            let mut items: Vec<Element<'a, Message>> = cells
                .iter()
                .zip(shown)
                .filter(|(_, s)| *s)
                .map(|(c, _)| {
                    let warn = c.warn;
                    let style = move |th: &Theme| {
                        let tk = theme::tokens(th);
                        text::Style { color: Some(if stale { tk.ink_faint } else if warn { tk.warn } else { tk.ink }), selection: None }
                    };
                    let cells = row![
                        text(c.label.clone()).size(TEXT_LABEL).style(theme::muted).wrapping(text::Wrapping::None),
                        text(c.value.clone()).font(MONO).size(TEXT_BODY).style(style).wrapping(text::Wrapping::None),
                        text(c.unit).font(MONO).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::None)
                    ]
                    .spacing(SPACE_1)
                    .align_y(iced::Center);
                    pointer(cells.boxed(), c.seek)
                })
                .collect();
            if let Some(suffix) = &suffix {
                items.push(text(suffix.clone()).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).width(Fill).boxed());
            }
            row(items).spacing(SPACE_3).align_y(iced::Center).boxed()
        })
        .boxed(),
    )
}

/// A panel head: the title, a note at the right and the button that collapses the panel.
fn header<'a>(title: impl text::IntoFragment<'a>, aside: Element<'a, Message>) -> Element<'a, Message> {
    let hide: Element<'a, Message> = icon_button(Mark::ChevronRight, "Hide summary").on_press(Message::SummaryOpen(false)).width(22).into();
    container(row![text(title).font(SANS_SEMIBOLD).size(scale::UI_TITLE.size), Space::new().width(Fill), aside, hide].spacing(SPACE_2).align_y(iced::Center))
        .padding([SPACE_3, SPACE_3])
        .boxed()
}

fn aside<'a>(s: String) -> Element<'a, Message> {
    text(s).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed()
}

/// A result row: `label … [chip] value unit`. With `seek` the whole row moves the plots' crosshair to that time.
fn line<'a>(
    label: impl text::IntoFragment<'a>,
    chip: Option<Element<'a, Message>>,
    value: String,
    unit: &'a str,
    stale: bool,
    seek: Option<f64>,
) -> Element<'a, Message> {
    let mut cells: Vec<Element<'a, Message>> =
        vec![text(label).size(TEXT_BODY).style(theme::muted).width(Fill).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).boxed()];
    if let Some(chip) = chip {
        cells.push(chip);
    }
    // A value that is a phrase (`104 m · 068°`) takes the room it needs on one line instead of the number column; the label
    // gives way (ellipsis) rather than the phrase wrapping at its dot.
    let phrase = unit.is_empty() && value.chars().count() > 6;
    let value = text(value).font(MONO).size(scale::NUM_BODY.size).style(if stale { theme::faint } else { theme::ink }).wrapping(text::Wrapping::None);
    if phrase {
        cells.push(value.boxed());
    } else {
        cells.push(container(value).width(VALUE_W).align_right(VALUE_W).boxed());
        cells.push(container(text(unit).font(MONO).size(TEXT_LABEL).style(theme::faint)).width(UNIT_W).boxed());
    }
    pointer(row(cells).spacing(SPACE_2).align_y(iced::Center).height(ROW_H).boxed(), seek)
}

fn pointer<'a>(element: Element<'a, Message>, seek: Option<f64>) -> Element<'a, Message> {
    match seek {
        Some(t) => mouse_area(element).on_press(Message::Seek(t)).interaction(mouse::Interaction::Pointer).boxed(),
        None => element,
    }
}

/// The apogee as the headline: the big readout.
fn headline<'a>(value: String, unit: &'a str, stale: bool, seek: f64) -> Element<'a, Message> {
    let big = text(value).font(MONO.weight(font::Weight::Semibold)).size(scale::NUM_READOUT.size).style(if stale { theme::faint } else { theme::ink });
    let cells = row![
        text("Apogee").size(TEXT_BODY).style(theme::muted).width(Fill),
        container(big).width(VALUE_W).align_right(VALUE_W),
        container(text(unit).font(MONO).size(TEXT_LABEL).style(theme::faint)).width(UNIT_W),
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center)
    .height(28);
    pointer(cells.boxed(), Some(seek))
}

/// What the screen says when the selected flight has no result: the reason or the way to get one.
fn waiting<'a>(flight: &'a Flight) -> Element<'a, Message> {
    let body: Element<'a, Message> = if flight.running {
        text("Running…").size(TEXT_BODY).style(theme::muted).boxed()
    } else if let Some(error) = &flight.error {
        badge(Severity::Err, error.clone())
    } else {
        text("Press Run (F5) to see this flight's apogee, ascent and recovery.").size(TEXT_BODY).style(theme::muted).boxed()
    };
    container(body).padding(SPACE_3).boxed()
}

fn single<'a>(ctx: &'a Ctx, flight: &'a Flight, revision: u64, closed: &HashSet<Card>) -> Vec<Element<'a, Message>> {
    let info = match (&flight.run, flight.running) {
        (_, true) => aside("running…".to_string()),
        // A run flown before its site's terrain arrived says so (it goes stale when the terrain lands).
        (Some(run), _) => aside(format!(
            "run {:.2} s · RK4 · {} ms{}",
            run.took.as_secs_f64(),
            trim(run.dt * 1000.0),
            if run.flat_ground { " · flat ground" } else { "" }
        )),
        _ => aside(String::new()),
    };
    let mut parts = vec![header(flight.name.as_str(), info), rule()];
    let Some(run) = &flight.run else {
        parts.push(waiting(flight));
        return parts;
    };
    let stale = flight.is_stale(revision);
    parts.extend(sections(run, ctx, stale, closed));
    parts.extend(branch_sections(run, ctx, stale, 4, closed));
    if let Some(error) = &flight.error {
        parts.push(container(badge(Severity::Err, error.clone())).padding([0.0, SPACE_3]).boxed());
    }
    parts
}

/// A millisecond count without a trailing `.0`.
fn trim(ms: f64) -> String {
    if ms.fract().abs() < 1e-9 {
        format!("{ms:.0}")
    } else {
        format!("{ms}")
    }
}

/// 01 APOGEE, 02 ASCENT, 03 RECOVERY of one run.
fn sections<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool, closed: &HashSet<Card>) -> Vec<Element<'a, Message>> {
    let s = &run.result.summary;
    let t = &run.times;
    let sys = ctx.units;
    let vel = |v: f64, decimals: usize| units::num_scaled(v, Quantity::Velocity, sys, decimals);

    // 01 APOGEE
    let (alt, alt_unit) = units::num_scaled(s.apogee, Quantity::Altitude, sys, 0);
    let off = run.delay - s.optimum_delay;
    let delay_chip = if !run.delay.is_finite() {
        None
    } else if off > DELAY_TOLERANCE {
        Some(badge(Severity::Warn, format!("{off:.1} s late")))
    } else if off < -DELAY_TOLERANCE {
        Some(badge(Severity::Warn, format!("{:.1} s early", -off)))
    } else {
        None
    };
    let apogee = card(
        1,
        "Apogee",
        !closed.contains(&Card::Apogee),
        Message::ToggleCard(Card::Apogee),
        vec![
            headline(alt, alt_unit, stale, t.apogee),
            line("Time to apogee", None, format!("{:.1}", s.time_to_apogee), "s", stale, Some(t.apogee)),
            line("Opt. delay", delay_chip, format!("{:.1}", s.optimum_delay), "s", stale, Some(t.apogee)),
        ],
    );

    // 02 ASCENT
    let (max_v, v_unit) = vel(s.max_velocity, 0);
    let (rail, rail_unit) = vel(s.rail_exit_velocity, 1);
    let rail_ok = s.rail_exit_velocity >= MIN_RAIL_EXIT;
    let rail_chip = badge(if rail_ok { Severity::Ok } else { Severity::Warn }, format!("{} {}", if rail_ok { "≥" } else { "<" }, vel(MIN_RAIL_EXIT, 0).0));
    let stable = s.stability_off_rail_cal >= MIN_OFF_RAIL_CAL;
    let stab_chip = badge(if stable { Severity::Ok } else { Severity::Err }, format!("{} {MIN_OFF_RAIL_CAL:.1}", if stable { "≥" } else { "<" }));
    let mut ascent_rows = vec![
        line("Max velocity", None, max_v, v_unit, stale, Some(t.max_speed)),
        line("Max Mach", None, format!("{:.2}", s.max_mach), "", stale, Some(t.max_mach)),
        line("Max accel", None, format!("{:.1}", s.max_acceleration_g), "g", stale, Some(t.max_accel)),
        line("Rail exit", Some(rail_chip), rail, rail_unit, stale, Some(t.rail_exit)),
        line("Stability off rail", Some(stab_chip), format!("{:.2}", s.stability_off_rail_cal), "cal", stale, Some(t.rail_exit)),
    ];
    // Canted fins: how fast the rocket spins, and whether the spin meets its pitch frequency on the way.
    if let Some(spin) = Spin::of(s) {
        let peak = badge(Severity::Info, format!("{:.0} rpm {}", spin.max_rpm, spin.sense));
        ascent_rows.push(line("Max spin", Some(peak), format!("{:.1}", spin.max_hz), "Hz", stale, Some(t.max_roll)));
        ascent_rows.push(line("Spin at burnout", None, format!("{:.1}", spin.burnout_hz), "Hz", stale, Some(t.burnout)));
        ascent_rows.push(line("Spin at apogee", None, format!("{:.1}", spin.apogee_hz), "Hz", stale, Some(t.apogee)));
        if let Some(r) = &spin.resonance {
            let chip = badge(Severity::Warn, r.chip.clone());
            ascent_rows.push(line(r.label, Some(chip), format!("{:.1}", r.time), "s", stale, Some(r.time)));
        }
    }
    let ascent = card(2, "Ascent", !closed.contains(&Card::Ascent), Message::ToggleCard(Card::Ascent), ascent_rows);

    // 03 RECOVERY
    let mut rows: Vec<Element<'a, Message>> = Vec::new();
    for (name, rate) in &s.descent_rates {
        let (n, u) = vel(*rate, 1);
        rows.push(line(descent_label(name), None, n, u, stale, t.deploy));
    }
    let (hit, hit_unit) = vel(s.ground_hit_velocity, 1);
    let hard = s.ground_hit_velocity > MAX_GROUND_HIT;
    let hit_chip = badge(if hard { Severity::Warn } else { Severity::Ok }, format!("{} {}", if hard { ">" } else { "<" }, vel(MAX_GROUND_HIT, 1).0));
    rows.push(line("Ground hit", Some(hit_chip), hit, hit_unit, stale, Some(t.landing)));
    rows.push(line("Flight time", None, format!("{:.1}", s.flight_time), "s", stale, Some(t.landing)));
    let lands = badge(if run.in_field() { Severity::Ok } else { Severity::Warn }, if run.in_field() { "in field" } else { "outside field" });
    rows.push(line("Lands", Some(lands), format::landing(s.landing.0, s.landing.1, sys), "", stale, Some(t.landing)));
    if let Some(at) = run.spec.location {
        let (lat, lon) = landing_coordinates(at, s.landing_position);
        rows.push(line("Landing at", None, format!("{lat:.5}°, {lon:.5}°").replace('-', "−"), "", stale, Some(t.landing)));
    }
    if run.result.summary.descent_rates.len() > 1 || !run.result.branches.is_empty() {
        rows.extend(bodies_table(run, ctx, stale));
    }
    if !stale {
        rows.extend(ejection_rows(run, ctx));
    }
    let recovery = card(3, "Recovery", !closed.contains(&Card::Recovery), Message::ToggleCard(Card::Recovery), rows);

    vec![apogee, rule(), ascent, rule(), recovery]
}

/// One row per joint that opened in the run: the charge that opens it (its own mass, or the suggested one where the joint has no
/// charge part), and under it the flight's peak load on the joint with its cause and the pins that hold it, with one muted note
/// when something is off (a charge that may not break its pins, pins that do not hold, a charge fired high up). Charges only
/// plan: nothing here is a recovery issue. Each row moves the plots' crosshair to the moment the joint opens.
pub(super) fn ejection_rows<'a>(run: &'a Run, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    use bowshock_model::{HIGH_ALTITUDE, MIN_MARGIN};
    use bowshock_sim::joint_load::LoadCause;
    let sys = ctx.units;
    let rocket = ctx.doc.rocket();
    let plan = rocket.recovery_plan();
    let mut out = Vec::new();
    for report in super::ejection::loads(run, ctx).iter() {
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

/// The recovery table: a row per body of the run (the flight's own first, then every dropped stage and body released under
/// recovery), each with its landing speed against the safe one ([`MAX_GROUND_HIT`], and the kinetic energy limit
/// [`MAX_LANDING_ENERGY`]), the descent rate under each phase, its canopies, and where and when it lands. Every row moves the
/// plots' crosshair to its landing.
fn bodies_table<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool) -> Vec<Element<'a, Message>> {
    let sys = ctx.units;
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
        let hard = lands_hard(b.speed, b.mass);
        let limit = units::num_scaled(MAX_GROUND_HIT, Quantity::Velocity, sys, 1).0;
        let chip = badge(if hard { Severity::Warn } else { Severity::Ok }, format!("{} {limit}", if b.speed > MAX_GROUND_HIT { ">" } else { "<" }));
        let name = if b.name.is_empty() { "Rocket" } else { b.name };
        out.push(line(name, Some(chip), hit, unit, stale, Some(b.time)));
        let rates: Vec<String> = b
            .phases
            .iter()
            .map(|(n, r)| format!("{} {}", n.split_whitespace().next().unwrap_or(n), units::num_scaled(*r, Quantity::Velocity, sys, 1).0))
            .collect();
        let canopy = if b.canopies.is_empty() { "no canopy".to_string() } else { b.canopies.join(", ") };
        let energy = 0.5 * b.mass * b.speed * b.speed;
        let mut detail = format!("{canopy} · {} {unit} · {} · {:.0} s", rates.join(" → "), format::landing(b.landing.0, b.landing.1, sys), b.time);
        if energy > MAX_LANDING_ENERGY {
            detail.push_str(&format!(" · {energy:.0} J"));
        }
        out.push(pointer(text(detail).font(MONO).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::Word).boxed(), Some(b.time)));
    }
    out
}

/// One section per dropped stage of the run, numbered from `first`, after the sustainer's recovery: the separation, the fastest
/// the stage flew, how it came down (the canopy's descent rate, or the vertical speed of a stage with no device), the ground hit
/// with the same safe-speed chip as the main recovery, the time of the landing and where it lands with the in-field chip. Every
/// number moves the plots' crosshair to its moment.
fn branch_sections<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool, first: usize, closed: &HashSet<Card>) -> Vec<Element<'a, Message>> {
    let sys = ctx.units;
    let vel = |v: f64, decimals: usize| units::num_scaled(v, Quantity::Velocity, sys, decimals);
    run.result
        .branches
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let s = &b.summary;
            let landing_t = s.flight_time;
            let fastest = b.trajectory.samples.iter().max_by(|x, y| x.speed.total_cmp(&y.speed)).map_or(b.start, |p| p.t);
            let deploy = b.trajectory.events.iter().find(|e| matches!(e.kind, EventKind::Deploy(_))).map(|e| e.t);
            let mut rows: Vec<Element<'a, Message>> = vec![line("Separation", None, format!("{:.1}", b.start), "s", stale, Some(b.start))];
            let (max_v, v_unit) = vel(s.max_velocity, 0);
            rows.push(line("Max velocity", None, max_v, v_unit, stale, Some(fastest)));
            if s.descent_rates.is_empty() {
                let (n, u) = vel(s.descent_rate, 1);
                rows.push(line("Descent rate", None, n, u, stale, Some(landing_t)));
            }
            for (name, rate) in &s.descent_rates {
                let (n, u) = vel(*rate, 1);
                rows.push(line(descent_label(name), None, n, u, stale, deploy));
            }
            let (hit, hit_unit) = vel(s.ground_hit_velocity, 1);
            let hard = s.ground_hit_velocity > MAX_GROUND_HIT;
            let hit_chip = badge(if hard { Severity::Warn } else { Severity::Ok }, format!("{} {}", if hard { ">" } else { "<" }, vel(MAX_GROUND_HIT, 1).0));
            rows.push(line("Ground hit", Some(hit_chip), hit, hit_unit, stale, Some(landing_t)));
            rows.push(line("Flight time", None, format!("{landing_t:.1}"), "s", stale, Some(landing_t)));
            let in_field = s.landing.0 <= run.spec.field_radius;
            let lands = badge(if in_field { Severity::Ok } else { Severity::Warn }, if in_field { "in field" } else { "outside field" });
            rows.push(line("Lands", Some(lands), format::landing(s.landing.0, s.landing.1, sys), "", stale, Some(landing_t)));
            if let Some(at) = run.spec.location {
                let (lat, lon) = landing_coordinates(at, s.landing_position);
                rows.push(line("Landing at", None, format!("{lat:.5}°, {lon:.5}°").replace('-', "−"), "", stale, Some(landing_t)));
            }
            let open = !closed.contains(&Card::Branch(i));
            column![rule(), card(first + i, &b.name, open, Message::ToggleCard(Card::Branch(i)), rows)].boxed()
        })
        .collect()
}

/// The latitude and longitude (degrees) of the point `[east, north]` metres from the pad at `at`, on a sphere of the Earth's mean
/// radius (6 371 km): small offsets, so the local flat-Earth conversion holds.
fn landing_coordinates(at: bowshock_model::Location, offset: [f64; 2]) -> (f64, f64) {
    const R: f64 = 6_371_000.0;
    let lat = at.latitude + (offset[1] / R).to_degrees();
    let lon = at.longitude + (offset[0] / (R * at.latitude.to_radians().cos().max(1e-6))).to_degrees();
    (lat, (lon + 180.0).rem_euclid(360.0) - 180.0)
}

/// The spin of one run as the results column reads it: the fastest turn, the turn at burnout and at apogee (turns per second), and
/// where the spin rate meets the pitch frequency (see [`bowshock_sim::roll`]). Present only for a run that spins.
#[derive(Debug, Clone, PartialEq)]
struct Spin {
    /// The largest roll rate, rev/s and rpm.
    max_hz: f64,
    max_rpm: f64,
    /// Which way it turns seen from behind (`CW` or `CCW`).
    sense: &'static str,
    /// The roll rate at the last burnout and at apogee, rev/s.
    burnout_hz: f64,
    apogee_hz: f64,
    /// Where it meets the pitch frequency.
    resonance: Option<SpinResonance>,
}

/// A roll–pitch resonance as a results row: the label, the chip text and the time.
#[derive(Debug, Clone, PartialEq)]
struct SpinResonance {
    label: &'static str,
    chip: String,
    time: f64,
}

impl Spin {
    /// The spin of a run, `None` when it hardly turns (no canted fins, or a point-mass flight).
    fn of(s: &bowshock_sim::Summary) -> Option<Spin> {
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

/// A key result of the comparison table: its title, quantity, decimals, the number in SI and when it happened.
struct Table {
    title: &'static str,
    quantity: Quantity,
    decimals: usize,
    value: fn(&Run) -> f64,
    time: fn(&Run) -> f64,
}

/// The comparison: one row per flight with its colour square, value and difference from the reference.
fn compare<'a>(state: &'a State, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    let sys = ctx.units;
    let flights: Vec<&Flight> = state.shown.ids.iter().filter_map(|id| state.flight(*id)).collect();
    let Some(reference) = flights.get(state.shown.reference).copied() else { return vec![waiting(state.selected_flight())] };
    let ref_run = reference.run.as_ref();

    let mut parts = vec![header("Compare", aside(format!("Δ against {}", reference.name))), rule()];

    let tables = [
        Table { title: "Apogee", quantity: Quantity::Altitude, decimals: 0, value: |r| r.result.summary.apogee, time: |r| r.times.apogee },
        Table { title: "Max velocity", quantity: Quantity::Velocity, decimals: 0, value: |r| r.result.summary.max_velocity, time: |r| r.times.max_speed },
    ];
    for (i, table) in tables.iter().enumerate() {
        let unit = table.quantity.unit_for(sys);
        let rows = flights
            .iter()
            .filter_map(|f| {
                let run = f.run.as_ref()?;
                let (n, u) = units::num_scaled((table.value)(run), table.quantity, sys, table.decimals);
                let diff = match ref_run {
                    _ if f.id == reference.id => "ref".to_string(),
                    Some(r) => units::signed(unit.from_si((table.value)(run)) - unit.from_si((table.value)(r)), table.decimals),
                    None => String::new(),
                };
                Some(compare_row(f, n, diff, u, f.is_stale(state.stamp(ctx, &f.spec)), Some((table.time)(run))))
            })
            .collect();
        parts.push(section(i + 1, table.title, i > 0, rows));
    }

    let landing = flights
        .iter()
        .filter_map(|f| {
            let run = f.run.as_ref()?;
            let stale = f.is_stale(state.stamp(ctx, &f.spec));
            let verdict = badge(if run.in_field() { Severity::Ok } else { Severity::Warn }, if run.in_field() { "in" } else { "out" });
            let value = text(format::landing(run.result.summary.landing.0, run.result.summary.landing.1, sys))
                .font(MONO)
                .size(scale::NUM_BODY.size)
                .style(if stale { theme::faint } else { theme::ink });
            let cells = row![swatch(f), text(f.name.as_str()).size(TEXT_BODY).width(Fill).wrapping(text::Wrapping::None), value, verdict]
                .spacing(SPACE_2)
                .align_y(iced::Center)
                .height(ROW_H);
            Some(pointer(cells.boxed(), Some(run.times.landing)))
        })
        .collect();
    parts.push(section(3, "Landing", true, landing));
    parts
}

/// The flight's colour square.
fn swatch<'a>(flight: &Flight) -> Element<'a, Message> {
    let slot = flight.slot.unwrap_or(1);
    container(Space::new())
        .width(8)
        .height(8)
        .style(move |theme: &Theme| container::Style {
            background: Some(SeriesColor::Series(slot).resolve(theme::tokens(theme)).into()),
            ..container::Style::default()
        })
        .boxed()
}

fn compare_row<'a>(flight: &'a Flight, value: String, diff: String, unit: &'a str, stale: bool, seek: Option<f64>) -> Element<'a, Message> {
    let value = text(value).font(MONO).size(scale::NUM_BODY.size).style(if stale { theme::faint } else { theme::ink });
    let cells = row![
        swatch(flight),
        text(flight.name.as_str()).size(TEXT_BODY).width(Fill).wrapping(text::Wrapping::None),
        container(value).width(VALUE_W).align_right(VALUE_W),
        container(text(diff).font(MONO).size(scale::NUM_BODY.size).style(theme::muted)).width(VALUE_W).align_right(VALUE_W),
        container(text(unit).font(MONO).size(TEXT_LABEL).style(theme::faint)).width(UNIT_W),
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center)
    .height(ROW_H);
    pointer(cells.boxed(), seek)
}

/// `<device> descent` as a row label: an imported device can carry a sentence for a name, and the row has one line beside its
/// value, so the name is cut to its first words.
fn descent_label(name: &str) -> String {
    const MAX: usize = 16;
    if name.chars().count() > MAX {
        format!("{}… descent", name.chars().take(MAX - 1).collect::<String>().trim_end())
    } else {
        format!("{name} descent")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_sim::{RollResonance, Summary};

    #[test]
    fn a_run_that_does_not_spin_has_no_spin_rows() {
        assert_eq!(Spin::of(&Summary::default()), None);
        // A drift of a hundredth of a turn per second is not a spin.
        assert_eq!(Spin::of(&Summary { max_roll_rate: 0.01, ..Summary::default() }), None);
    }

    #[test]
    fn the_spin_reads_in_rev_per_s_and_rpm_with_its_sense_and_the_resonance_it_meets() {
        let tau = std::f64::consts::TAU;
        let summary = Summary {
            max_roll_rate: 20.0 * tau,
            roll_rate_at_burnout: 19.5 * tau,
            roll_rate_at_apogee: 4.0 * tau,
            roll_resonance: Some(RollResonance { time: 0.62, roll_rate: 2.4 * tau, pitch_frequency: 2.4 * tau, crossed: true }),
            ..Summary::default()
        };
        let spin = Spin::of(&summary).expect("spins");
        assert!((spin.max_hz - 20.0).abs() < 1e-9 && (spin.max_rpm - 1200.0).abs() < 1e-9 && spin.sense == "CW");
        assert!((spin.burnout_hz - 19.5).abs() < 1e-9 && (spin.apogee_hz - 4.0).abs() < 1e-9);
        assert_eq!(spin.resonance, Some(SpinResonance { label: "Spin crosses pitch", chip: "2.4 Hz".into(), time: 0.62 }));
        // The other way, and only coming near the pitch frequency.
        let back = Summary {
            max_roll_rate: -3.0 * tau,
            roll_resonance: Some(RollResonance { time: 3.0, roll_rate: 2.7 * tau, pitch_frequency: 3.0 * tau, crossed: false }),
            ..Summary::default()
        };
        let spin = Spin::of(&back).expect("spins");
        assert_eq!((spin.sense, spin.max_hz.round() as i32), ("CCW", 3));
        assert_eq!(spin.resonance.map(|r| (r.label, r.chip)), Some(("Spin near pitch", "10 % off 3.0 Hz".to_string())));
    }

    /// A run whose result holds `n` dropped stages, `Stage 1`, `Stage 2`, ...
    pub(super) fn run_with(n: usize) -> Run {
        use super::super::flight::{Spec, Times};
        use bowshock_sim::{Branch, BranchSummary, FlightResult};
        let branch = |i: usize| Branch {
            name: format!("Stage {}", i + 1),
            stage: i,
            start: 2.0,
            summary: BranchSummary {
                max_velocity: 80.0,
                descent_rate: 20.0,
                ground_hit_velocity: 22.0,
                flight_time: 9.0,
                landing: (120.0, 40.0),
                ..BranchSummary::default()
            },
            ..Branch::default()
        };
        let result = FlightResult { branches: (0..n).map(branch).collect(), ..FlightResult::default() };
        Run {
            spec: Spec::default(),
            revision: 0,
            flat_ground: false,
            result: std::sync::Arc::new(result),
            took: std::time::Duration::ZERO,
            dt: 0.001,
            delay: 4.0,
            times: Times::default(),
        }
    }

    #[test]
    fn a_dropped_stage_gets_a_section_after_the_recovery_and_a_single_stage_flight_none() {
        let app = crate::app::App::with_example();
        let none = HashSet::new();
        assert!(branch_sections(&run_with(0), app.ctx(), false, 4, &none).is_empty());
        assert_eq!(branch_sections(&run_with(1), app.ctx(), false, 4, &none).len(), 1);
        // One section per separation, numbered on from the recovery.
        assert_eq!(branch_sections(&run_with(2), app.ctx(), true, 4, &none).len(), 2);
    }

    #[test]
    fn the_recovery_table_has_a_row_and_a_detail_line_per_body_and_flags_hard_landings() {
        use bowshock_sim::{Branch, BranchKind, BranchSummary, FlightResult, Summary};
        let app = crate::app::App::with_example();
        let mut run = run_with(0);
        let nose = Branch {
            kind: BranchKind::Body,
            name: "Nose cone".into(),
            summary: BranchSummary {
                ground_hit_velocity: 13.8,
                landing_mass: 0.07,
                flight_time: 51.0,
                landing: (16.0, 249.0),
                descent_rate: 13.8,
                ..BranchSummary::default()
            },
            ..Branch::default()
        };
        let summary = Summary {
            body: "Booster + Drogue".into(),
            canopies: vec!["Drogue".into()],
            descent_rates: vec![("Drogue".into(), 5.0)],
            ground_hit_velocity: 5.0,
            landing_mass: 0.7,
            ..Summary::default()
        };
        run.result = std::sync::Arc::new(FlightResult { summary, branches: vec![nose], ..FlightResult::default() });
        // A caption, then two elements (the row and its detail) for each of the two bodies.
        assert_eq!(bodies_table(&run, app.ctx(), false).len(), 1 + 2 * 2);
        // Slow with a canopy lands softly; fast, or heavy enough that the energy is over 75 ft-lbf, lands hard.
        assert!(!lands_hard(5.0, 0.7) && lands_hard(13.8, 0.07) && lands_hard(6.0, 6.0));
        assert!(lands_hard(6.2, 0.1) && !lands_hard(6.0, 5.0));
    }
}

#[cfg(test)]
mod strip_tests {
    use super::*;
    use bowshock_sim::{Branch, BranchKind, BranchSummary, FlightResult, Summary};

    /// A two-stage run: the sustainer lands softly, the booster tumbles in at 37 m/s.
    fn staged() -> Run {
        let mut run = super::tests::run_with(0);
        let booster = Branch { name: "Booster".into(), summary: BranchSummary { ground_hit_velocity: 37.2, landing_mass: 0.5, flight_time: 29.0, ..BranchSummary::default() }, ..Branch::default() };
        let nose = Branch { kind: BranchKind::Body, name: "Nose".into(), ..Branch::default() };
        let summary = Summary { ground_hit_velocity: 5.5, landing_mass: 0.7, max_mach: 0.89, flight_time: 170.1, ..Summary::default() };
        run.result = std::sync::Arc::new(FlightResult { summary, branches: vec![booster, nose], ..FlightResult::default() });
        run
    }

    #[test]
    fn a_dropped_stage_gets_a_booster_hit_cell_in_warn_when_it_lands_hard() {
        let cells = key_cells(&staged(), units::UnitSystem::default());
        let booster = cells.iter().find(|c| c.label == "Booster hit").expect("a booster hit cell");
        assert_eq!((booster.value.as_str(), booster.warn, booster.seek), ("37.2", true, Some(29.0)));
        assert!(!cells.iter().find(|c| c.label == "Hit").expect("the flight's hit").warn);
        // A released body is not a stage: no cell.
        assert!(cells.iter().all(|c| c.label != "Nose hit"));
        assert!(key_cells(&super::tests::run_with(0), units::UnitSystem::default()).iter().all(|c| !c.label.ends_with(" hit")));
    }

    #[test]
    fn a_narrow_strip_drops_mach_then_flight_and_keeps_the_apogee() {
        let cells = key_cells(&staged(), units::UnitSystem::default());
        let all: f32 = cells.iter().map(|c| c.width() + SPACE_3).sum();
        assert!(fit_cells(&cells, all, SPACE_3).iter().all(|s| *s));
        let label = |shown: &[bool]| cells.iter().zip(shown).filter(|(_, s)| **s).map(|(c, _)| c.label.as_str()).collect::<Vec<_>>();
        let one_less = label(&fit_cells(&cells, all - 1.0, SPACE_3));
        assert!(!one_less.contains(&"Mach") && one_less.contains(&"Flight"));
        let mach = cells.iter().find(|c| c.label == "Mach").map_or(0.0, |c| c.width() + SPACE_3);
        let two_less = label(&fit_cells(&cells, all - mach - 1.0, SPACE_3));
        assert!(!two_less.contains(&"Flight") && two_less.contains(&"Booster hit"));
        assert_eq!(label(&fit_cells(&cells, 0.0, SPACE_3)), vec!["Apogee"]);
    }
}
