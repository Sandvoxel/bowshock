//! The key-numbers strip over the centre view, shown while the summary panel is hidden.

use iced::widget::{column, container, row, text, Space};
use iced::{Element, Fill, Theme, Widget};

use crate::simulate::flight::Run;
use crate::simulate::{format, Message, State};
use bowshock_app_core::checks::Checks;
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::field::rule;

use super::rows::pointer;

/// Height of the key-numbers strip.
const STRIP_H: f32 = 36.0;

/// One cell of the key-numbers strip: `label value unit`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct KeyCell {
    pub(super) label: String,
    pub(super) value: String,
    pub(super) unit: &'static str,
    /// The moment a click moves the crosshair to.
    pub(super) seek: Option<f64>,
    /// Over a safe limit: the value reads in the warn colour.
    pub(super) warn: bool,
    /// The order cells give way in when the strip is too narrow: the lowest goes first; `u8::MAX` never goes.
    pub(super) keep: u8,
}

impl KeyCell {
    /// About how wide the cell draws, px: the label in the UI face at `TEXT_LABEL`, the value in mono at `TEXT_BODY`, the unit in
    /// mono at `TEXT_LABEL`, with their gaps.
    pub(super) fn width(&self) -> f32 {
        let n = |s: &str| s.chars().count() as f32;
        n(&self.label) * TEXT_LABEL * 0.6 + n(&self.value) * TEXT_BODY * 0.62 + n(self.unit) * TEXT_LABEL * 0.62 + 2.0 * SPACE_1
    }
}

/// The cells of the strip for `run`, in order: apogee, max speed, Mach, flight time, where it lands, the last descent rate, the
/// ground hit, then each dropped stage's ground hit (`Booster hit`), warn-coloured when it lands hard.
pub(super) fn key_cells(run: &Run, sys: units::UnitSystem, checks: &Checks) -> Vec<KeyCell> {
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
pub(super) fn fit_cells(cells: &[KeyCell], room: f32, gap: f32) -> Vec<bool> {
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

/// The reference flight's key numbers in one row along the top of the centre; a narrow centre drops the least important cells
/// (Mach first) and ellipsises the comparison's `· name (reference)`, never cutting a cell mid-word.
pub(in crate::simulate) fn key_strip<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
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
