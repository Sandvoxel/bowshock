//! The summary panel on the right of the Simulate screen: the results of the selected flight (an accordion: 01 APOGEE, 02 ASCENT,
//! 03 RECOVERY, one section open at a time, each closed one a line of its own summary) or, with several flights ticked, the
//! comparison against the reference (SimulateCompare: one table, a colour square a flight, the Flights list is the legend); and
//! the key-numbers strip at the top of the centre, shown only while this panel is hidden. Every number is a button that moves the
//! plots' crosshair to the moment it happened. A flight that has not run, or cannot fly, shows nothing here: the centre says so.

use bowshock_sim::roll::MIN_SPIN_RATE;
use bowshock_sim::EventKind;
use iced::widget::{column, container, mouse_area, row, scrollable, text, Space};
use iced::{font, mouse, Element, Fill, Theme, Widget};

use super::flight::{Flight, Run};
use super::{format, Message, State};
use bowshock_app_core::checks::{Checks, Id};
use bowshock_app_core::uncertainty::{self, Band, Interval};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO, SANS_SEMIBOLD};
use bowshock_ui::tokens::{text as scale, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::accordion::Section;
use bowshock_ui::widgets::button::icon_button;
use bowshock_ui::widgets::chip::{chip, Severity};
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::glyph::{Mark, Tone};
use bowshock_ui::widgets::plot::SeriesColor;
use bowshock_ui::widgets::tip::{self, Tip};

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
pub fn view<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    let flight = state.selected_flight();
    let parts = if state.shown.compare { compare(state, ctx) } else { single(state, ctx, flight) };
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
fn key_cells(run: &Run, sys: units::UnitSystem, checks: &Checks) -> Vec<KeyCell> {
    let (s, t) = (&run.result.summary, &run.times);
    let vel = |v: f64, decimals: usize| units::num_scaled(v, Quantity::Velocity, sys, decimals);
    let cell =
        |label: &str, (value, unit): (String, &'static str), seek: Option<f64>, keep: u8| KeyCell { label: label.into(), value, unit, seek, warn: false, keep };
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
    cells.push(KeyCell { warn: checks.lands_hard(s.ground_hit_velocity, s.landing_mass), ..cell("Hit", vel(s.ground_hit_velocity, 1), None, 6) });
    for b in run.result.branches.iter().filter(|b| b.kind == bowshock_sim::BranchKind::Stage) {
        let (speed, mass) = (b.summary.ground_hit_velocity, b.summary.landing_mass);
        cells.push(KeyCell { warn: checks.lands_hard(speed, mass), ..cell(&format!("{} hit", b.name), vel(speed, 1), Some(b.summary.flight_time), 4) });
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
    let strip =
        |cells: Element<'a, Message>| column![container(cells).height(STRIP_H).padding([SPACE_2, SPACE_3]).center_y(STRIP_H).clip(true), rule()].boxed();
    let Some(run) = &flight.run else {
        return Space::new().height(0).boxed();
    };
    let stale = flight.is_stale(state.stamp(ctx, &flight.spec));
    let cells = key_cells(run, ctx.units, &ctx.effective_checks());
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
                        text::Style {
                            color: Some(if stale {
                                tk.ink_faint
                            } else if warn {
                                tk.warn
                            } else {
                                tk.ink
                            }),
                            selection: None,
                        }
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
                items.push(
                    text(suffix.clone()).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::None).ellipsis(text::Ellipsis::End).width(Fill).boxed(),
                );
            }
            row(items).spacing(SPACE_3).align_y(iced::Center).boxed()
        })
        .boxed(),
    )
}

/// A panel head: the title, a note at the right and the button that collapses the panel.
fn header<'a>(title: Element<'a, Message>, aside: Option<Element<'a, Message>>) -> Element<'a, Message> {
    let hide: Element<'a, Message> = icon_button(Mark::ChevronRight, "Hide summary").on_press(Message::SummaryOpen(false)).width(22).into();
    let mut cells: Vec<Element<'a, Message>> = vec![title, Space::new().width(Fill).boxed()];
    cells.extend(aside);
    cells.push(hide);
    container(row(cells).spacing(SPACE_2).align_y(iced::Center)).padding([SPACE_3, SPACE_3]).boxed()
}

fn title<'a>(name: impl text::IntoFragment<'a>) -> Element<'a, Message> {
    text(name).font(SANS_SEMIBOLD).size(scale::UI_TITLE.size).boxed()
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

/// What a band's number is, for [`band_line`]: how it is written.
#[derive(Clone, Copy)]
enum Shown {
    /// A quantity in the app's units, `decimals` after the point in the first unit.
    In(Quantity, usize),
    /// A pure number with two decimals (Mach).
    Plain,
}

/// An interval as the band line writes it: `2,870\u{2013}3,230 ft`, `2.10\u{2013}2.45` for a Mach number.
fn band_value(i: Interval, shown: Shown, sys: units::UnitSystem) -> String {
    match shown {
        Shown::In(q, decimals) => {
            let ((low, unit), (high, _)) = (units::num_scaled(i.low, q, sys, decimals), units::num_scaled(i.high, q, sys, decimals));
            format!("{low}\u{2013}{high} {unit}")
        }
        Shown::Plain => format!("{:.2}\u{2013}{:.2}", i.low, i.high),
    }
}

/// The 90 % band under a headline number, in smaller muted type: `90 % range  2,870–3,230 ft`, `computing…` while the study
/// runs and nothing when there is none. Hover says what it varies and what it leaves out.
fn band_line<'a>(run: &Run, pick: fn(&Band) -> Interval, shown: Shown, sys: units::UnitSystem, stale: bool, landing: bool) -> Option<Element<'a, Message>> {
    let runs = run.band.as_ref().map_or(uncertainty::RUNS, |b| b.runs);
    let mut tip = Tip::new(format!("90 % range \u{00B7} {runs} dispersed flights")).body(uncertainty::INCLUDES).line(uncertainty::LEAVES_OUT);
    if landing {
        tip = tip.line(uncertainty::LANDING_NOTE);
    }
    let tip = tip.line(uncertainty::HOLDS).line(uncertainty::MORE);
    band_row(run, run.band.as_ref().map(pick), shown, sys, stale, tip)
}

/// The 90 % band under a descent row: the rate under the canopy at position `index` of the flight's descent phases, named `name`. Nothing when
/// the study that finished has no canopy there (the dispersed flights flew another recovery).
fn descent_band_line<'a>(run: &Run, index: usize, name: &str, sys: units::UnitSystem, stale: bool) -> Option<Element<'a, Message>> {
    let interval = match &run.band {
        Some(b) => Some(b.descent.get(index).filter(|(n, _)| n == name)?.1),
        None => None,
    };
    let runs = run.band.as_ref().map_or(uncertainty::RUNS, |b| b.runs);
    let tip = Tip::new(format!("90 % range \u{00B7} {runs} dispersed flights"))
        .body(uncertainty::DESCENT_VARIES)
        .line(uncertainty::DESCENT_LEAVES_OUT)
        .line(uncertainty::DESCENT_HOLDS)
        .line(uncertainty::DESCENT_MORE);
    band_row(run, interval, Shown::In(Quantity::Velocity, 1), sys, stale, tip)
}

/// A band's row: `90 % range` and the interval, `computing\u{2026}` while the study runs without one, nothing when there is none.
fn band_row<'a>(run: &Run, interval: Option<Interval>, shown: Shown, sys: units::UnitSystem, stale: bool, tip: Tip) -> Option<Element<'a, Message>> {
    let value = match (interval, run.band_running) {
        (Some(i), _) => band_value(i, shown, sys),
        (None, true) => "computing\u{2026}".to_string(),
        (None, false) => return None,
    };
    let faded = stale || interval.is_none();
    let cells = row![
        text("90 % range").size(TEXT_LABEL).style(theme::faint).width(Fill).wrapping(text::Wrapping::None),
        text(value).font(MONO).size(TEXT_LABEL).style(if faded { theme::faint } else { theme::muted }).wrapping(text::Wrapping::None),
    ]
    .spacing(SPACE_2)
    .align_y(iced::Center)
    .height(ROW_H - 4.0);
    Some(tip.over(cells.boxed(), iced::widget::tooltip::Position::Left))
}

/// The row that says plainly when the rocket lost stability: in this flight (its centre of pressure crossed its centre of gravity and it
/// tumbled, so the apogee is the tumble's) or in some of the dispersed ones (`9 of 100`: the low end of the apogee range is those
/// flights). Nothing for a flight and a band that stayed stable.
fn lost_stability<'a>(run: &Run, stale: bool) -> Option<Element<'a, Message>> {
    let nominal = run.result.summary.peak_angle_of_attack > uncertainty::LOST_STABILITY_ANGLE;
    let some = run.band.as_ref().filter(|b| b.unstable > 0);
    if !nominal && some.is_none() {
        return None;
    }
    let (value, chip) = match (nominal, some) {
        (true, _) => ("this flight".to_string(), badge(Severity::Err, "tumbled")),
        (false, Some(b)) => (format!("{} of {} runs", b.unstable, b.runs), badge(Severity::Warn, "unstable")),
        (false, None) => return None,
    };
    let why = if nominal {
        "The rocket turned over in flight: its centre of pressure went aft of the centre of gravity (usually at the highest Mach numbers, where \
         the centre of pressure moves forward), so the apogee is a tumble's. See Stability in the Inspector and the margin plot."
    } else {
        "Some dispersed flights turned over: within the aerodynamic model's own measured error of the centre of pressure, the rocket's margin \
         at its highest Mach number can be negative. Their low apogees are the low end of the 90 % range. A larger margin at that speed, or \
         a lower top speed, removes them."
    };
    Some(tip::hover(line("Lost stability", Some(chip), value, "", stale, None), why))
}

/// One Info chip per way this flight leaves what the model has data for, each with its reason on hover, under a small label;
/// nothing for a flight inside it. Notices, never errors: they do not touch the flight's severity or the run report.
fn notices<'a>(run: &Run) -> Option<Element<'a, Message>> {
    if run.notices.is_empty() {
        return None;
    }
    let mut cells: Vec<Element<'a, Message>> = vec![text("OUTSIDE THE VALIDATED RANGE").font(MONO).size(TEXT_LABEL).style(theme::faint).boxed()];
    cells.extend(run.notices.iter().map(|n| tip::hover(badge(Severity::Info, n.label.clone()), n.detail.clone())));
    Some(container(column(cells).spacing(SPACE_1)).padding([SPACE_2, SPACE_3]).boxed())
}

/// The selected flight's results: its name (hover for the solver's numbers), whether the result is out of date, and the accordion.
/// Before a run, or when the flight cannot fly, only the head: the centre says which.
fn single<'a>(state: &'a State, ctx: &'a Ctx, flight: &'a Flight) -> Vec<Element<'a, Message>> {
    let stale = flight.is_stale(state.stamp(ctx, &flight.spec));
    let name = match &flight.run {
        Some(run) => {
            let solver = format!(
                "Flown in {:.2} s · RK4 · {} ms step{}",
                run.took.as_secs_f64(),
                trim(run.dt * 1000.0),
                if run.flat_ground { " · flat ground (terrain had not arrived)" } else { "" }
            );
            tip::hover(title(flight.name.as_str()), solver)
        }
        None => title(flight.name.as_str()),
    };
    let aside: Option<Element<'a, Message>> = if flight.running {
        Some(aside("running…".to_string()))
    } else if stale {
        Some(badge(Severity::Warn, "Changed · run again"))
    } else {
        None
    };
    let mut parts = vec![header(name, aside), rule()];
    let Some(run) = &flight.run else { return parts };
    let mut sections = vec![apogee_section(run, ctx, stale), ascent_section(run, ctx, stale), recovery_section(run, ctx, stale)];
    sections.extend(branch_sections(run, ctx, stale));
    parts.push(state.results.view("results", Some("apogee"), sections, Message::Section));
    parts.extend(notices(run));
    if let Some(error) = &flight.error {
        parts.push(container(badge(Severity::Err, error.clone())).padding([0.0, SPACE_3]).boxed());
    }
    parts
}

/// 01 APOGEE: the headline, when it happens and the delay the motor's optimum asks for.
fn apogee_section<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool) -> Section<'a, Message> {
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
        rows.extend(band_line(run, |b| b.apogee, Shown::In(Quantity::Altitude, 0), sys, stale, false));
        rows.extend(lost_stability(run, stale));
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
fn ascent_section<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool) -> Section<'a, Message> {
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
        let rail_chip = checks.on(Id::RailExit).then(|| {
            badge(if rail_ok { Severity::Ok } else { Severity::Warn }, format!("{} {}", if rail_ok { "≥" } else { "<" }, vel(checks.rail_exit(), 0).0))
        });
        let stab_chip = checks.on(Id::OffRail).then(|| {
            let min = checks.value(Id::OffRail);
            badge(if stable { Severity::Ok } else { Severity::Err }, format!("{} {min:.1}", if stable { "≥" } else { "<" }))
        });
        let mut rows = vec![line("Max velocity", None, max_v, v_unit, stale, Some(t.max_speed))];
        rows.extend(band_line(run, |b| b.max_speed, Shown::In(Quantity::Velocity, 0), sys, stale, false));
        rows.push(line("Max Mach", None, format!("{:.2}", s.max_mach), "", stale, Some(t.max_mach)));
        rows.extend(band_line(run, |b| b.max_mach, Shown::Plain, sys, stale, false));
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
fn recovery_section<'a>(run: &'a Run, ctx: &'a Ctx, stale: bool) -> Section<'a, Message> {
    let s = &run.result.summary;
    let sys = ctx.units;
    let checks = ctx.effective_checks();
    let tone = if (checks.on(Id::LandingSpeed) && s.ground_hit_velocity > checks.landing_speed()) || (checks.on(Id::OutsideField) && !run.in_field()) {
        Tone::Warn
    } else {
        Tone::Faint
    };
    let summary =
        format!("{} · {}", units::with_unit_scaled(s.ground_hit_velocity, Quantity::Velocity, sys, 1), format::landing(s.landing.0, s.landing.1, sys));
    Section::new("recovery", "Recovery", summary, move || {
        let t = &run.times;
        let mut rows = descent_rows(Some(run), &s.descent_rates, None, s.ground_hit_velocity, t.deploy, t.landing, sys, stale, &checks);
        rows.push(line("Flight time", None, format!("{:.1}", s.flight_time), "s", stale, Some(t.landing)));
        let lands = checks
            .on(Id::OutsideField)
            .then(|| badge(if run.in_field() { Severity::Ok } else { Severity::Warn }, if run.in_field() { "in field" } else { "outside field" }));
        rows.push(line("Lands", lands, format::landing(s.landing.0, s.landing.1, sys), "", stale, Some(t.landing)));
        rows.extend(band_line(run, |b| b.landing, Shown::In(Quantity::Altitude, 0), sys, stale, true));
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
        rows
    })
    .tone(tone)
}

/// How a body came down: a row per descent phase and the ground hit against the safe speed. A body with one phase whose rate is
/// the speed it hits the ground at has one row (`Parachute descent`, with the chip), not two that read the same number.
/// `fallback` is the rate of a body with no recovery device, which falls at one speed. `band_of` is the run whose 90 % range goes under each
/// canopy's row ([`descent_band_line`]): the flight's own, not a dropped stage's, which the study does not fly.
fn descent_rows<'a>(
    band_of: Option<&Run>,
    rates: &'a [(String, f64)],
    fallback: Option<f64>,
    hit: f64,
    deploy: Option<f64>,
    landing: f64,
    sys: units::UnitSystem,
    stale: bool,
    checks: &Checks,
) -> Vec<Element<'a, Message>> {
    let vel = |v: f64| units::num_scaled(v, Quantity::Velocity, sys, 1);
    let hard = checks.on(Id::LandingSpeed) && hit > checks.landing_speed();
    let hit_chip = || {
        checks
            .on(Id::LandingSpeed)
            .then(|| badge(if hard { Severity::Warn } else { Severity::Ok }, format!("{} {}", if hard { ">" } else { "<" }, vel(checks.landing_speed()).0)))
    };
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

/// A millisecond count without a trailing `.0`.
fn trim(ms: f64) -> String {
    if ms.fract().abs() < 1e-9 {
        format!("{ms:.0}")
    } else {
        format!("{ms}")
    }
}

/// One row per joint that opened in the run: the charge that opens it (its own mass, or the suggested one where the joint has no
/// charge part), and under it the flight's peak load on the joint with its cause and the pins that hold it, with one muted note
/// when something is off (a charge that may not break its pins, pins that do not hold, a charge fired high up). Charges only
/// plan: nothing here is a recovery issue. Each row moves the plots' crosshair to the moment the joint opens.
pub fn ejection_rows<'a>(run: &'a Run, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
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
/// recovery), each with its landing speed against the safe one ([`MAX_GROUND_HIT`](bowshock_app_core::checks::MAX_GROUND_HIT), and the kinetic energy limit
/// [`MAX_LANDING_ENERGY`](bowshock_app_core::checks::MAX_LANDING_ENERGY)), the descent rate under each phase, its canopies, and where and when it lands. Every row moves the
/// plots' crosshair to its landing.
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

/// One section per dropped stage of the run, after the sustainer's recovery: the separation, the fastest the stage flew, how it came
/// down (the canopy's descent rate, or the vertical speed of a stage with no device), the ground hit with the same safe-speed chip as
/// the main recovery, the time of the landing and where it lands with the in-field chip. Every number moves the plots' crosshair to
/// its moment.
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

/// Width of a column of the comparison table.
const CELL_W: f32 = 56.0;

/// The comparison: one table against the reference, a row per flight, each named on its row beside its colour square (the
/// Flights list's): the reference's row has the numbers, every other row the difference from it. A `!` after a landing marks a
/// landing outside the field radius; a line under the table says so.
fn compare<'a>(state: &'a State, ctx: &'a Ctx) -> Vec<Element<'a, Message>> {
    let sys = ctx.units;
    let flights: Vec<&Flight> = state.shown.ids.iter().filter_map(|id| state.flight(*id)).collect();
    let Some(reference) = flights.get(state.shown.reference).copied() else { return Vec::new() };
    let Some(ref_run) = reference.run.as_ref() else { return Vec::new() };
    let stale = flights.iter().any(|f| f.is_stale(state.stamp(ctx, &f.spec)));

    let aside = Some(aside(format!("Δ against {}", reference.name)));
    let mut parts = vec![header(title("Compare"), aside), rule()];

    let altitude = Quantity::Altitude.unit_for(sys);
    let velocity = Quantity::Velocity.unit_for(sys);
    let column_head = |label: &str, unit: &str| -> Element<'a, Message> {
        container(text(format!("{label} {unit}")).font(MONO).size(TEXT_LABEL).style(theme::faint).wrapping(text::Wrapping::None))
            .width(CELL_W)
            .align_right(CELL_W)
            .boxed()
    };
    let head =
        row![Space::new().width(Fill), column_head("APOGEE", altitude.symbol), column_head("MAX V", velocity.symbol), column_head("LANDS", altitude.symbol)]
            .spacing(SPACE_2)
            .align_y(iced::Center);
    let mut rows: Vec<Element<'a, Message>> = vec![head.boxed()];
    for f in &flights {
        let Some(run) = f.run.as_ref() else { continue };
        let faded = f.is_stale(state.stamp(ctx, &f.spec));
        let is_ref = f.id == reference.id;
        // The reference's value, then each other flight's difference from it.
        let cell = |value: String, seek: f64, diff: bool| -> Element<'a, Message> {
            let style = if faded || diff { theme::muted } else { theme::ink };
            let text = text(value).font(MONO).size(scale::NUM_BODY.size).style(style).wrapping(text::Wrapping::None);
            pointer(container(text).width(CELL_W).align_right(CELL_W).boxed(), Some(seek))
        };
        let measured = |q: Quantity, value: fn(&Run) -> f64, decimals: usize| -> (String, bool) {
            let unit = q.unit_for(sys);
            if is_ref {
                (units::num_scaled(value(run), q, sys, decimals).0, false)
            } else {
                (units::signed(unit.from_si(value(run)) - unit.from_si(value(ref_run)), decimals), true)
            }
        };
        let (apogee, apogee_diff) = measured(Quantity::Altitude, |r| r.result.summary.apogee, 0);
        let (max_v, max_v_diff) = measured(Quantity::Velocity, |r| r.result.summary.max_velocity, 0);
        let (lands, lands_diff) = measured(Quantity::Altitude, |r| r.result.summary.landing.0, 0);
        let lands_cell = {
            // A landing outside the field gets a `!` after the number: the number worth a second look, without a colour that
            // is some flight's.
            let outside = ctx.effective_checks().on(Id::OutsideField) && !run.in_field();
            let style = if faded {
                theme::faint
            } else if lands_diff {
                theme::muted
            } else {
                theme::ink
            };
            let value = text(lands).font(MONO).size(scale::NUM_BODY.size).style(style).wrapping(text::Wrapping::None);
            let mut parts: Vec<Element<'a, Message>> = vec![value.boxed()];
            if outside {
                parts.push(tip::hover(text("!").font(MONO).size(scale::NUM_BODY.size).style(theme::colored(|t| t.warn)).boxed(), "Outside the field radius"));
            }
            let cell = container(row(parts).spacing(2).align_y(iced::Center)).width(CELL_W).align_right(CELL_W);
            pointer(cell.boxed(), Some(run.times.landing))
        };
        let cells = row![
            tip::hover(
                row![
                    swatch(f),
                    text(f.name.as_str())
                        .size(TEXT_BODY)
                        .style(if is_ref { theme::ink } else { theme::muted })
                        .width(Fill)
                        .wrapping(text::Wrapping::None)
                        .ellipsis(text::Ellipsis::End)
                ]
                .spacing(SPACE_2)
                .align_y(iced::Center)
                .width(Fill)
                .boxed(),
                if is_ref { format!("{} · reference", f.name) } else { f.name.clone() },
            ),
            cell(apogee, run.times.apogee, apogee_diff),
            cell(max_v, run.times.max_speed, max_v_diff),
            lands_cell,
        ]
        .spacing(SPACE_2)
        .align_y(iced::Center)
        .height(ROW_H);
        rows.push(cells.boxed());
    }
    if flights.iter().any(|f| f.run.as_ref().is_some_and(|r| ctx.effective_checks().on(Id::OutsideField) && !r.in_field())) {
        rows.push(text("! lands outside the field radius").size(TEXT_LABEL).style(theme::faint).boxed());
    }
    if stale {
        rows.push(badge(Severity::Warn, "Changed · run again"));
    }
    parts.push(container(column(rows).spacing(SPACE_1)).padding([SPACE_2, SPACE_3]).boxed());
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

/// A run whose result holds `n` dropped stages, `Stage 1`, `Stage 2`, ...
#[cfg(any(test, feature = "test-support"))]
pub fn run_with(n: usize) -> Run {
    use super::flight::Times;
    use bowshock_app_core::flight::Spec;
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
        ticket: 0,
        notices: Vec::new(),
        band: None,
        band_running: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_sim::{RollResonance, Summary};

    #[test]
    fn a_band_reads_low_to_high_in_the_unit_set() {
        let apogee = Interval { low: 874.0, high: 985.0 };
        assert_eq!(band_value(apogee, Shown::In(Quantity::Altitude, 0), units::UnitSystem::MM_G_S), "874\u{2013}985 m");
        assert!(band_value(apogee, Shown::In(Quantity::Altitude, 0), units::UnitSystem::FT_LB_S).ends_with(" ft"));
        assert_eq!(band_value(Interval { low: 2.1, high: 2.456 }, Shown::Plain, units::UnitSystem::MM_G_S), "2.10\u{2013}2.46");
    }

    #[test]
    fn a_run_without_a_study_has_no_band_line_and_one_that_runs_says_so() {
        let mut run = run_with(0);
        let line = |run: &Run| band_line(run, |b| b.apogee, Shown::In(Quantity::Altitude, 0), units::UnitSystem::MM_G_S, false, false).is_some();
        assert!(!line(&run));
        run.band_running = true;
        assert!(line(&run));
        run.band_running = false;
        run.band = Some(Band { runs: 100, apogee: Interval { low: 1.0, high: 2.0 }, ..Band::default() });
        assert!(line(&run));
    }

    #[test]
    fn each_canopy_row_carries_the_range_of_its_own_rate() {
        let sys = units::UnitSystem::MM_G_S;
        let mut run = run_with(0);
        let two = [("Drogue".to_string(), 25.0), ("Main".to_string(), 5.3)];
        let rows = |run: &Run| descent_rows(Some(run), &two, None, 5.3, None, 100.0, sys, false, &Checks::default()).len();
        // No study: a row for the drogue, one for the main and the ground hit.
        assert_eq!(rows(&run), 3);
        run.band_running = true;
        assert_eq!(rows(&run), 5, "computing: a line under each canopy");
        run.band_running = false;
        let at = |name: &str, low: f64, high: f64| (name.to_string(), Interval { low, high });
        run.band = Some(Band { runs: 100, descent: vec![at("Drogue", 22.0, 30.0), at("Main", 4.6, 6.4)], ..Band::default() });
        assert_eq!(rows(&run), 5);
        assert!(descent_band_line(&run, 1, "Main", sys, false).is_some());
        // A study of another recovery (another device at that position): no line, not a wrong one.
        assert!(descent_band_line(&run, 1, "Drogue", sys, false).is_none() && descent_band_line(&run, 2, "Main", sys, false).is_none());
        // A dropped stage's rows have none.
        assert_eq!(descent_rows(None, &two, None, 5.3, None, 100.0, sys, false, &Checks::default()).len(), 3);
    }

    #[test]
    fn a_row_says_when_the_flight_or_some_dispersed_flights_lost_stability() {
        let mut run = run_with(0);
        assert!(lost_stability(&run, false).is_none());
        run.band = Some(Band { runs: 100, ..Band::default() });
        assert!(lost_stability(&run, false).is_none());
        run.band = Some(Band { runs: 100, unstable: 9, ..Band::default() });
        assert!(lost_stability(&run, false).is_some());
        run.band = None;
        std::sync::Arc::make_mut(&mut run.result).summary.peak_angle_of_attack = 2.0;
        assert!(lost_stability(&run, false).is_some());
    }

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

    #[test]
    fn a_body_with_one_descent_phase_at_its_ground_hit_speed_has_one_row_for_both() {
        let rates = [("Parachute".to_string(), 5.3)];
        // Descent and ground hit are one number: one row; a drogue then main, or a different hit, keep the ground hit apart.
        assert_eq!(descent_rows(None, &rates, None, 5.3, None, 100.0, units::UnitSystem::default(), false, &Checks::default()).len(), 1);
        assert_eq!(descent_rows(None, &rates, None, 9.0, None, 100.0, units::UnitSystem::default(), false, &Checks::default()).len(), 2);
        let two = [("Drogue".to_string(), 25.0), ("Main".to_string(), 5.3)];
        assert_eq!(descent_rows(None, &two, None, 5.3, None, 100.0, units::UnitSystem::default(), false, &Checks::default()).len(), 3);
        // Nothing to descend under: the ground hit alone, or with the fallback rate of a tumbling stage.
        assert_eq!(descent_rows(None, &[], None, 22.0, None, 9.0, units::UnitSystem::default(), false, &Checks::default()).len(), 1);
        assert_eq!(descent_rows(None, &[], Some(20.0), 22.0, None, 9.0, units::UnitSystem::default(), false, &Checks::default()).len(), 2);
    }
}

#[cfg(test)]
mod strip_tests {
    use super::*;
    use bowshock_sim::{Branch, BranchKind, BranchSummary, FlightResult, Summary};

    /// A two-stage run: the sustainer lands softly, the booster tumbles in at 37 m/s.
    fn staged() -> Run {
        let mut run = super::run_with(0);
        let booster = Branch {
            name: "Booster".into(),
            summary: BranchSummary { ground_hit_velocity: 37.2, landing_mass: 0.5, flight_time: 29.0, ..BranchSummary::default() },
            ..Branch::default()
        };
        let nose = Branch { kind: BranchKind::Body, name: "Nose".into(), ..Branch::default() };
        let summary = Summary { ground_hit_velocity: 5.5, landing_mass: 0.7, max_mach: 0.89, flight_time: 170.1, ..Summary::default() };
        run.result = std::sync::Arc::new(FlightResult { summary, branches: vec![booster, nose], ..FlightResult::default() });
        run
    }

    /// A flight's verdict follows which checks are on and their thresholds.
    #[test]
    fn a_runs_verdict_follows_the_checks() {
        let run = staged();
        let mut checks = Checks::default();
        assert_eq!(run.severity(&checks), Severity::Err, "no stability off the rail in the fixture");
        checks.set_on(Id::OffRail, false);
        assert_eq!(run.severity(&checks), Severity::Warn, "the rail exit and the booster's landing are slow and hard");
        for id in [Id::RailExit, Id::LandingSpeed, Id::LandingEnergy, Id::OutsideField] {
            checks.set_on(id, false);
        }
        assert_eq!(run.severity(&checks), Severity::Ok, "every simulate check is off");
        checks.set_on(Id::RailExit, true);
        checks.set_value(Id::RailExit, 0.0);
        assert_eq!(run.severity(&checks), Severity::Ok, "a rail exit of zero meets a zero minimum");
        checks.set_value(Id::RailExit, 1.0);
        assert_eq!(run.severity(&checks), Severity::Warn, "a higher minimum fails it");
    }

    #[test]
    fn a_dropped_stage_gets_a_booster_hit_cell_in_warn_when_it_lands_hard() {
        let cells = key_cells(&staged(), units::UnitSystem::default(), &Checks::default());
        let booster = cells.iter().find(|c| c.label == "Booster hit").expect("a booster hit cell");
        assert_eq!((booster.value.as_str(), booster.warn, booster.seek), ("37.2", true, Some(29.0)));
        assert!(!cells.iter().find(|c| c.label == "Hit").expect("the flight's hit").warn);
        // A released body is not a stage: no cell.
        assert!(cells.iter().all(|c| c.label != "Nose hit"));
        assert!(key_cells(&super::run_with(0), units::UnitSystem::default(), &Checks::default()).iter().all(|c| !c.label.ends_with(" hit")));
    }

    #[test]
    fn a_narrow_strip_drops_mach_then_flight_and_keeps_the_apogee() {
        let cells = key_cells(&staged(), units::UnitSystem::default(), &Checks::default());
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
