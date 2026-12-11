use super::*;

/// The colour a margin is shown in against the document's thresholds: `ok` in the stable band, `warn` when marginal or
/// over-stable, `err` when unstable.
pub fn margin_color(t: &Tokens, bands: StabilityBands, margin: f64) -> iced::Color {
    if margin < bands.marginal {
        t.err
    } else if margin < bands.stable || margin > bands.over {
        t.warn
    } else {
        t.ok
    }
}

/// Text in the `err` colour.
pub(super) fn err_text(t: &Theme) -> iced::widget::text::Style {
    iced::widget::text::Style { color: Some(bowshock_ui::theme::tokens(t).err), selection: None }
}

/// `value` (SI) as the number of `quantity`'s display unit, rounded for reading: whole from 10 up, one decimal from 1, two below,
/// and in thousands (`21.4k`) from 10 000 up, so the biggest motors still fit a column.
pub(super) fn coarse(value: f64, quantity: Quantity, units: UnitSystem) -> String {
    let shown = quantity.unit_for(units).from_si(value);
    let a = shown.abs();
    if a >= 10_000.0 && shown.is_finite() {
        return format!("{}k", number(shown / 1000.0, 1));
    }
    let decimals = if !shown.is_finite() || a >= 10.0 {
        0
    } else if a >= 1.0 {
        1
    } else {
        2
    };
    number(shown, decimals)
}

/// A rail exit speed as [`coarse`] shows it, but with one decimal within 1 m/s of the rail-exit minimum and rounded down under
/// it, so a speed just short of the minimum never reads as the minimum (14.96 shows 14.9).
pub(super) fn rail_speed(value: f64, units: UnitSystem, min: f64) -> String {
    if (value - min).abs() < 1.0 {
        let shown = Quantity::Velocity.unit_for(units).from_si(value);
        number(if value < min { (shown * 10.0).floor() / 10.0 } else { shown }, 1)
    } else {
        coarse(value, Quantity::Velocity, units)
    }
}

/// Like [`coarse`], three significant figures: for the smaller numbers (burn time, masses, calibers, delays).
pub(super) fn fine(value: f64, quantity: Quantity, units: UnitSystem) -> String {
    let shown = quantity.unit_for(units).from_si(value);
    let a = shown.abs();
    let decimals = if !shown.is_finite() || a >= 100.0 {
        0
    } else if a >= 10.0 {
        1
    } else if a >= 1.0 {
        2
    } else {
        3
    };
    number(shown, decimals)
}

/// `shown` to `decimals` places, with no `-0` and `—` for a number that is not finite.
pub(super) fn number(shown: f64, decimals: usize) -> String {
    if !shown.is_finite() {
        return "—".to_string();
    }
    let text = format!("{shown:.decimals$}");
    match text.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_string(),
        _ => text,
    }
}

/// The symbol of `quantity`'s display unit.
pub(super) fn symbol(quantity: Quantity, units: UnitSystem) -> &'static str {
    quantity.unit_for(units).symbol
}
