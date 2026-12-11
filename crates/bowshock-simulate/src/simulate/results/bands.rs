//! The 90 % range rows under the headline numbers, and the stability and out-of-envelope notes.

use iced::widget::{column, container, row, text};
use iced::{Element, Fill, Widget};

use crate::simulate::flight::Run;
use crate::simulate::Message;
use bowshock_app_core::uncertainty::{self, Band, Interval};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::tip::{self, Tip};

use super::rows::{badge, line, ROW_H};

/// What a band's number is, for [`band_line`]: how it is written.
#[derive(Clone, Copy)]
pub(super) enum BandFormat {
    /// A quantity in the app's units, `decimals` after the point in the first unit.
    In(Quantity, usize),
    /// A pure number with two decimals (Mach).
    Plain,
}

/// An interval as the band line writes it: `2,870\u{2013}3,230 ft`, `2.10\u{2013}2.45` for a Mach number.
pub(super) fn band_value(i: Interval, shown: BandFormat, sys: units::UnitSystem) -> String {
    match shown {
        BandFormat::In(q, decimals) => {
            let ((low, unit), (high, _)) = (units::num_scaled(i.low, q, sys, decimals), units::num_scaled(i.high, q, sys, decimals));
            format!("{low}\u{2013}{high} {unit}")
        }
        BandFormat::Plain => format!("{:.2}\u{2013}{:.2}", i.low, i.high),
    }
}

/// The 90 % band under a headline number, in smaller muted type: `90 % range  2,870–3,230 ft`, `computing…` while the study
/// runs and nothing when there is none. Hover says what it varies and what it leaves out.
pub(super) fn band_line<'a>(
    run: &Run,
    pick: fn(&Band) -> Interval,
    shown: BandFormat,
    sys: units::UnitSystem,
    stale: bool,
    landing: bool,
) -> Option<Element<'a, Message>> {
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
pub(super) fn descent_band_line<'a>(run: &Run, index: usize, name: &str, sys: units::UnitSystem, stale: bool) -> Option<Element<'a, Message>> {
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
    band_row(run, interval, BandFormat::In(Quantity::Velocity, 1), sys, stale, tip)
}

/// A band's row: `90 % range` and the interval, `computing\u{2026}` while the study runs without one, nothing when there is none.
fn band_row<'a>(run: &Run, interval: Option<Interval>, shown: BandFormat, sys: units::UnitSystem, stale: bool, tip: Tip) -> Option<Element<'a, Message>> {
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

/// The row saying the rocket lost stability: in this flight (it tumbled, so the apogee is the tumble's) or in some of the
/// dispersed ones (`9 of 100`: the low end of the apogee range). Nothing for a flight and band that stayed stable.
pub(super) fn lost_stability<'a>(run: &Run, stale: bool) -> Option<Element<'a, Message>> {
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
pub(super) fn notices<'a>(run: &Run) -> Option<Element<'a, Message>> {
    if run.notices.is_empty() {
        return None;
    }
    let mut cells: Vec<Element<'a, Message>> = vec![text("OUTSIDE THE TESTED DATA").font(MONO).size(TEXT_LABEL).style(theme::faint).boxed()];
    cells.extend(run.notices.iter().map(|n| tip::hover(badge(Severity::Info, n.label.clone()), n.detail.clone())));
    Some(container(column(cells).spacing(SPACE_1)).padding([SPACE_2, SPACE_3]).boxed())
}
