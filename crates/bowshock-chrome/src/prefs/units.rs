//! Preferences > Units: the display unit set, the only place it is set. A named set is one choice; below it each quantity can be
//! given its own unit, which makes the set custom (the select then reads `Custom`).

use std::fmt;

use iced::widget::{container, row, text};
use iced::{Center, Element, Fill, Widget};

use super::{card, group, setting, Message};
use bowshock_app_core::Ctx;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::SPACE_3;
use bowshock_ui::ui;
use bowshock_ui::units::{Family, Quantity, UnitSystem};
use bowshock_ui::widgets::field;
use bowshock_ui::widgets::segmented::{segmented_dense, Dense};

/// The name shown in the unit-set control; custom mixes are made in the per-quantity controls, not selected from the menu.
#[derive(Debug, Clone, Copy, PartialEq)]
struct SystemLabel(UnitSystem);

impl fmt::Display for SystemLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.preset().unwrap_or("Custom"))
    }
}

/// Select a named set while still showing when the current mix is custom.
fn units_select<'a>(current: UnitSystem) -> Element<'a, Message> {
    field::select(UnitSystem::PRESETS.map(SystemLabel), Some(SystemLabel(current)), |s| Message::Units(s.0))
}

/// One selector per quantity family (`mm cm m in ft`…) with its label, so lengths can be in inches and masses in kilograms at once;
/// `on` turns the chosen set into a message (Preferences and the welcome both use them).
pub fn unit_strips<'a, M: Clone + 'a>(units: UnitSystem, on: impl Fn(UnitSystem) -> M + Copy + 'a) -> Vec<(&'static str, Element<'a, M>)> {
    let dense = Dense { height: 22.0, pad: 6.0, size: 11.5 };
    Family::ALL
        .into_iter()
        .map(|family| {
            let options: Vec<(usize, &'static str)> = family.quantity().units().iter().enumerate().map(|(i, u)| (i, u.symbol)).collect();
            let current = family.quantity().unit_index(units.unit(family));
            (family.label(), segmented_dense(&options, current, move |i| on(units.with(family, family.quantity().units()[i].symbol)), dense, false))
        })
        .collect()
}

/// The per-quantity selectors, a row of a card each.
fn unit_rows<'a>(units: UnitSystem) -> Element<'a, Message> {
    card(unit_strips(units, Message::Units).into_iter().map(|(label, strip)| setting(label, None, strip)).collect())
}

/// How values read in the current set: a length, a mass, a speed and a pressure.
fn sample<'a>(units: UnitSystem) -> Element<'a, Message> {
    let values = [(1.142, Quantity::Length), (0.8505, Quantity::Mass), (312.0, Quantity::Velocity), (101_325.0, Quantity::Pressure)]
        .map(|(value, quantity)| ui::with_unit(value, quantity, units))
        .join(" · ");
    let body = row![ui::label("SAMPLE"), text(values).font(MONO).size(12.0).style(theme::muted).width(Fill)].spacing(SPACE_3).align_y(Center);
    container(body).padding(SPACE_3).width(Fill).boxed()
}

/// The unit set select, with a sample of how values read in it.
pub fn unit_set(ctx: &Ctx) -> Element<'_, Message> {
    let select = container(units_select(ctx.settings.units)).width(220);
    group(
        "UNIT SET",
        card(vec![setting("Unit set", Some("Choose a preset or set each quantity separately."), select.boxed()), sample(ctx.settings.units)]),
        None,
    )
}

/// One unit selector per quantity.
pub fn per_quantity(ctx: &Ctx) -> Element<'_, Message> {
    group("PER QUANTITY", unit_rows(ctx.settings.units), Some("Areas and roughness follow length; angles are degrees, time is seconds."))
}
