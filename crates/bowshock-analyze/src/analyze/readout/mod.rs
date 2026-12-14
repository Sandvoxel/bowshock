//! The right panel's "values at cursor" as data: sections of rows built from an [`Output`], the cursor position and the
//! unit system, so the numbers can be tested without a UI. `view.rs` draws them.

use std::collections::HashSet;

use bowshock_model::{ConfigId, StabilityBands};
use bowshock_sim::MachPoint;

use super::overlay::{Field, Overlay};
use bowshock_app_core::aero::{alpha_at, mach_at, Data, Output, Run};
use bowshock_ui::ui;
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::gauge::{Bands, Stability};
use bowshock_ui::widgets::glyph::Tone;
use bowshock_ui::widgets::plot::SeriesColor;

mod curves;
mod dispersion;
mod flutter;
mod help;
#[cfg(test)]
mod tests;

use curves::{alpha, altitude, mach};
use dispersion::dispersion;
use flutter::flutter;
use help::help;

/// What sits left of a row's value.
#[derive(Debug, Clone, PartialEq)]
pub enum Tag {
    /// A chip (`✓ M 0.1`).
    Chip(Severity, String),
    /// Muted mono text (`M 1.08`).
    Plain(String),
}

/// One `label … value unit` row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The label.
    pub label: String,
    /// The value, formatted.
    pub value: String,
    /// The unit after the value (may be empty).
    pub unit: String,
    /// A colour square before the label (series colour keys).
    pub swatch: Option<SeriesColor>,
    /// A chip or note between label and value.
    pub tag: Option<Tag>,
    /// The headline row of a section (20 px readout).
    pub big: bool,
    /// A one-sentence explanation, shown as the row's tooltip.
    pub help: Option<&'static str>,
    /// The row's share of the section's total (`44%`), muted before the value (drag sources).
    pub share: Option<String>,
    /// A secondary row: label and value in muted ink (the full-range extreme beside the in-flight worst case).
    pub muted: bool,
}

impl Row {
    fn new(label: impl Into<String>, value: impl Into<String>, unit: impl Into<String>) -> Self {
        let label = label.into();
        let help = help(&label);
        Row { label, value: value.into(), unit: unit.into(), swatch: None, tag: None, big: false, help, share: None, muted: false }
    }

    fn share(mut self, of_total: f64) -> Self {
        self.share = Some(format!("{:.0}%", 100.0 * of_total));
        self
    }

    fn muted(mut self) -> Self {
        self.muted = true;
        self
    }

    fn big(mut self) -> Self {
        self.big = true;
        self
    }

    fn swatch(mut self, color: SeriesColor) -> Self {
        self.swatch = Some(color);
        self
    }

    fn tag(mut self, tag: Tag) -> Self {
        self.tag = Some(tag);
        self
    }
}

/// One accordion section of the right panel (`Stability`).
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// The name that is remembered by the accordion (stable across cursor moves).
    pub id: &'static str,
    /// The title (shown upper-case).
    pub title: String,
    /// The one line shown while the section is closed.
    pub summary: String,
    /// The colour of the summary (`Warn` / `Err` when the section's headline needs attention).
    pub tone: Tone,
    /// Its rows.
    pub rows: Vec<Row>,
}

impl Section {
    pub fn new(id: &'static str, title: impl Into<String>, summary: impl Into<String>, rows: Vec<Row>) -> Self {
        Section { id, title: title.into(), summary: summary.into(), tone: Tone::Faint, rows }
    }

    fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// The whole right panel.
#[derive(Debug, Clone, PartialEq)]
pub struct Readout {
    /// The panel's heading: `At cursor` for the curves, `Summary` for a Monte Carlo.
    pub heading: &'static str,
    /// The cursor position in `accent` next to the heading (`M 1.10`); empty where there is no cursor.
    pub cursor: String,
    /// The sections.
    pub sections: Vec<Section>,
}

impl Readout {
    fn at_cursor(cursor: String, sections: Vec<Section>) -> Self {
        Readout { heading: "At cursor", cursor, sections }
    }

    fn none() -> Self {
        Self::at_cursor(String::new(), Vec::new())
    }
}

/// The colour of the `i`-th configuration (categorical slots ordered for hue separation).
pub fn config_color(i: usize) -> SeriesColor {
    const ORDER: [SeriesColor; 4] = [SeriesColor::Series(1), SeriesColor::Series(4), SeriesColor::Series(2), SeriesColor::Series(3)];
    ORDER[i.min(3)]
}

/// The colour keys of a drag breakdown, in stacking order.
pub const DRAG_PARTS: [(&str, SeriesColor); 4] =
    [("Skin friction", SeriesColor::Series(1)), ("Pressure", SeriesColor::Series(2)), ("Base", SeriesColor::Series(3)), ("Fins", SeriesColor::Series(4))];

fn severity(bands: StabilityBands, margin: f64) -> Severity {
    match Bands::from(bands).classify(margin as f32) {
        Stability::Unstable => Severity::Err,
        Stability::Marginal | Stability::OverStable => Severity::Warn,
        Stability::Stable => Severity::Ok,
    }
}

fn length(m: f64, units: UnitSystem) -> (String, String) {
    let (v, u) = ui::readout(m, Quantity::Length, units);
    (v, u.to_string())
}

fn cal(v: f64) -> String {
    format!("{v:.2}")
}

fn cd(v: f64) -> String {
    format!("{v:.3}")
}

/// The run to show values of: the active configuration's, else the first.
pub fn active_run(out: &Output, active: ConfigId) -> Option<&Run> {
    out.runs.iter().find(|r| r.id == active).or_else(|| out.runs.first())
}

/// The primary visible run: `active` when visible, else the first visible run, else [`active_run`].
pub fn primary_run<'a>(out: &'a Output, active: ConfigId, hidden: &HashSet<ConfigId>) -> Option<&'a Run> {
    out.runs
        .iter()
        .find(|r| r.id == active && !hidden.contains(&r.id))
        .or_else(|| out.runs.iter().find(|r| !hidden.contains(&r.id)))
        .or_else(|| active_run(out, active))
}

/// The Mach number the cursor starts at: the maximum Mach of the configuration's nominal flight when it has one inside the
/// sweep, else Mach 0.3; zero angle of attack; the altitude of maximum velocity.
pub fn default_cursor(out: &Output, active: ConfigId) -> f64 {
    let Some(run) = active_run(out, active) else { return 0.0 };
    match &run.data {
        Data::Mach(p) => {
            let (lo, hi) = (p.first().map_or(0.0, |p| p.mach), p.last().map_or(0.0, |p| p.mach));
            run.max_mach.unwrap_or(bowshock_app_core::aero::BALANCE_MACH).clamp(lo, hi.max(lo))
        }
        Data::Altitude(c) => {
            let p = c.first().map(|c| c.points.as_slice()).unwrap_or_default();
            let (lo, hi) = (p.first().map_or(0.0, |p| p.mach), p.last().map_or(0.0, |p| p.mach));
            run.max_mach.unwrap_or(bowshock_app_core::aero::BALANCE_MACH).clamp(lo, hi.max(lo))
        }
        Data::Alpha(_) => 0.0,
        Data::Flutter(f) => f.as_ref().map_or(0.0, |f| f.trace.worst().t),
        Data::Dispersion(_) => 0.0,
    }
}

/// Whether the drag breakdown shows protuberances (lugs, rail buttons) as their own `Other` layer: only above 5 % of the
/// sweep's summed drag; below that they are folded into Pressure.
pub fn other_visible(points: &[MachPoint]) -> bool {
    let (other, total) = points.iter().fold((0.0, 0.0), |(o, t), p| (o + p.drag.protuberances, t + p.drag.total));
    other > 0.05 * total
}

/// Skin friction, pressure, base and fins of `d`, with the protuberances added to pressure unless `show_other`.
pub fn drag_parts(d: &bowshock_sim::DragBreakdown, show_other: bool) -> [f64; 4] {
    [d.friction, if show_other { d.pressure } else { d.pressure + d.protuberances }, d.base, d.fins]
}

/// The right panel for `out` at `x_si` (Mach, radians or seconds by analysis; `None` = the default cursor) for `active`.
/// `overlays`: whether the CP and CG curves are plotted; `hidden`: configurations excluded from multi-config rows.
pub fn readout(
    out: &Output,
    x_si: Option<f64>,
    active: ConfigId,
    units: UnitSystem,
    overlays: bool,
    flutter_min: Option<f64>,
    hidden: &HashSet<ConfigId>,
) -> Readout {
    let empty = HashSet::new();
    let hidden = if out.runs.len() <= 1 || out.runs.iter().all(|r| hidden.contains(&r.id)) { &empty } else { hidden };
    let Some(run) = primary_run(out, active, hidden) else { return Readout::none() };
    let x = x_si.unwrap_or_else(|| default_cursor(out, run.id));
    match &run.data {
        Data::Mach(points) => mach(out, run, points, x, units, overlays, hidden),
        Data::Altitude(curves) => altitude(out, run, curves, x, units),
        Data::Alpha(_) => alpha(out, run, x, units, overlays, hidden),
        Data::Flutter(f) => flutter(out, run, f.as_ref(), x, units, flutter_min, hidden),
        Data::Dispersion(_) => dispersion(out, units, hidden),
    }
}

/// The "Compare" section: the comparison's value of each quantity it has at the cursor, with the difference to ours
/// (`theirs − ours`) next to it. `None` for analyses without an overlay or when nothing is shared.
pub fn compare_section(out: &Output, overlay: &Overlay, x_si: Option<f64>, active: ConfigId, units: UnitSystem) -> Option<Section> {
    let run = active_run(out, active)?;
    let x = x_si.unwrap_or_else(|| default_cursor(out, active));
    let (margin, cp, cd_total, cn) = match &run.data {
        Data::Mach(p) => {
            let a = mach_at(p, x)?;
            (a.margin_cal, a.cp, a.drag.total, None)
        }
        Data::Alpha(p) => {
            let a = alpha_at(p, x)?;
            (a.margin_cal, a.cp, a.drag.total, Some(a.cn))
        }
        _ => return None,
    };
    let an = out.analysis;
    let sign = |d: f64| if d < 0.0 { '−' } else { '+' };
    let color = SeriesColor::Muted;
    let mut rows = Vec::new();
    if let Some(t) = overlay.at(an, Field::Margin, x) {
        let d = t - margin;
        rows.push(Row::new("Margin", cal(t), "cal").swatch(color).tag(Tag::Plain(format!("Δ {}{:.2} · ours {}", sign(d), d.abs(), cal(margin)))));
    }
    if let Some(t) = overlay.at(an, Field::Cp, x) {
        let d = t - cp;
        let (v, u) = length(t, units);
        let (dv, _) = length(d.abs(), units);
        let (mine, _) = length(cp, units);
        rows.push(Row::new("CP", v, u).swatch(color).tag(Tag::Plain(format!("Δ {}{dv} · ours {mine}", sign(d)))));
    }
    if let Some(t) = overlay.at(an, Field::Cd, x) {
        let d = t - cd_total;
        rows.push(Row::new("Cd", cd(t), "").swatch(color).tag(Tag::Plain(format!("Δ {}{:.3} · ours {}", sign(d), d.abs(), cd(cd_total)))));
    }
    if let (Some(t), Some(mine)) = (overlay.at(an, Field::Cn, x), cn) {
        let d = t - mine;
        rows.push(Row::new("CN", format!("{t:.3}"), "").swatch(color).tag(Tag::Plain(format!("Δ {}{:.3} · ours {mine:.3}", sign(d), d.abs()))));
    }
    (!rows.is_empty()).then(|| Section::new("compare", format!("Compare · {}", overlay.label), "", rows))
}

/// The colour of a section's closed summary for a stability verdict: quiet while fine.
fn tone_of(severity: Severity) -> Tone {
    match severity {
        Severity::Err => Tone::Err,
        Severity::Warn => Tone::Warn,
        _ => Tone::Faint,
    }
}

/// `title`, with the configuration's name after it when several are drawn (the panel shows the active one's numbers).
fn named(title: impl Into<String>, out: &Output, run: &Run) -> String {
    let title = title.into();
    if out.runs.len() > 1 {
        format!("{title} · {}", run.name)
    } else {
        title
    }
}
