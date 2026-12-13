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

/// An entry of the unit select: a named set, or the custom mix. The custom entry reads `Custom…` while a named set is current;
/// while a custom mix is current it stays `Custom`. It has nothing to open: the per-quantity strips are on the page.
#[derive(Debug, Clone, Copy, PartialEq)]
enum SystemLabel {
    Preset(UnitSystem),
    Custom(UnitSystem),
}

impl fmt::Display for SystemLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SystemLabel::Preset(set) => f.write_str(&set.label()),
            SystemLabel::Custom(set) if set.preset().is_some() => f.write_str("Custom…"),
            SystemLabel::Custom(_) => f.write_str("Custom"),
        }
    }
}

/// The unit system select: the named sets and `Custom`.
fn units_select<'a>(current: UnitSystem) -> Element<'a, Message> {
    let mut systems: Vec<SystemLabel> = UnitSystem::PRESETS.iter().copied().map(SystemLabel::Preset).collect();
    systems.push(SystemLabel::Custom(current));
    let shown = if current.preset().is_some() { SystemLabel::Preset(current) } else { SystemLabel::Custom(current) };
    field::select(systems, Some(shown), move |s| match s {
        SystemLabel::Preset(set) => Message::Units(set),
        SystemLabel::Custom(_) => Message::Nothing,
    })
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
    let select = container(units_select(ctx.units)).width(220);
    group("UNIT SET", card(vec![setting("Unit set", None, select.boxed()), sample(ctx.units)]), None)
}

/// One unit selector per quantity.
pub fn per_quantity(ctx: &Ctx) -> Element<'_, Message> {
    group("PER QUANTITY", unit_rows(ctx.units), Some("Areas and roughness follow length; angles are degrees, time is seconds."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custom_mix_reads_custom_and_a_named_set_offers_it() {
        let named = UnitSystem::MM_G_S;
        assert_eq!(SystemLabel::Custom(named).to_string(), "Custom…");
        let mix = named.with(Family::Length, "in");
        assert!(mix.preset().is_none());
        assert_eq!(SystemLabel::Custom(mix).to_string(), "Custom");
    }
}
