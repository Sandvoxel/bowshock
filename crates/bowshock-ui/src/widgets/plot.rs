//! Linked time/Mach plots (design/components/PlotZoom): the data model, zoom state and chrome. A [`PlotGroup`] is a stack of
//! [`Panel`]s sharing one x axis; the app keeps a [`PlotState`], draws with [`PlotView`] and routes [`PlotMessage`]s to [`PlotState::update`].

use iced::widget::{button, container, row, text, Space};
use iced::{Border, Color, Element, Length, Rectangle, Theme, Widget};

use crate::theme::{self, MONO};
use crate::tokens::{self, Tokens};

mod header;
mod panel;
mod state;
pub mod ticks;
mod view;

pub use header::{header, header_parts, legend, surface, zoom_crumbs};
pub use panel::{LegendItem, Panel, PanelAction, PanelEditor, RightAxis};
pub use state::{PlotMessage, PlotState};
pub use view::PlotView;

/// Smallest window or band, as a fraction of the full range. Narrower selections are ignored.
const MIN_SPAN_FRAC: f64 = 1e-6;
/// Headroom added above (and below) the data when y re-fits to the window, before the range is pushed out to a nice tick.
const HEADROOM: f64 = 0.04;
/// Headroom above a stacked area: the panel title sits on an inset over the top left, so a peak must clear it.
const STACKED_HEADROOM: f64 = 0.12;

/// A theme-independent colour role. Resolved against the active [`Tokens`] when drawn, so data never holds colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeriesColor {
    /// `ink`: the single series of a plot.
    Ink,
    /// `ink-muted`.
    Muted,
    /// `accent`: the thing being acted on.
    Accent,
    /// Categorical chart slot 1–4 (`series-1…4`), in fixed order; anything else clamps into range.
    Series(u8),
    /// Centre of gravity.
    Cg,
    /// Centre of pressure.
    Cp,
    /// `ok`: passing / stable.
    Ok,
    /// `warn`: marginal.
    Warn,
    /// `err`.
    Err,
    /// System colours, for flight phases.
    Propulsion,
    /// Recovery system colour.
    Recovery,
    /// Aero system colour.
    Aero,
    /// Step `i` of `n` along the ordered ramp through the four categorical slots (cyan to magenta), for a family of curves of one quantity at
    /// increasing values of another (the altitudes of an aerodynamic table): neighbours differ least, the ends most.
    Ramp(u8, u8),
}

impl SeriesColor {
    /// The colour of this role in `t`.
    pub fn resolve(self, t: &Tokens) -> Color {
        match self {
            SeriesColor::Ink => t.ink,
            SeriesColor::Muted => t.ink_muted,
            SeriesColor::Accent => t.accent,
            SeriesColor::Series(0 | 1) => t.series_1,
            SeriesColor::Series(2) => t.series_2,
            SeriesColor::Series(3) => t.series_3,
            SeriesColor::Series(_) => t.series_4,
            SeriesColor::Cg => t.cg,
            SeriesColor::Cp => t.cp,
            SeriesColor::Ok => t.ok,
            SeriesColor::Warn => t.warn,
            SeriesColor::Err => t.err,
            SeriesColor::Propulsion => t.sys_propulsion,
            SeriesColor::Recovery => t.sys_recovery,
            SeriesColor::Aero => t.sys_aero,
            SeriesColor::Ramp(i, n) => {
                let slots = [t.series_1, t.series_2, t.series_3, t.series_4];
                let at = if n < 2 { 0.0 } else { f32::from(i.min(n - 1)) / f32::from(n - 1) * 3.0 };
                let k = (at.floor() as usize).min(2);
                let f = at - k as f32;
                let (a, b) = (slots[k], slots[k + 1]);
                let mix = |x: f32, y: f32| x * (1.0 - f) + y * f;
                Color { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: mix(a.a, b.a) }
            }
        }
    }
}

/// How a line is stroked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LineStyle {
    /// A continuous line.
    #[default]
    Solid,
    /// Long dashes: thresholds, the second CG.
    Dashed,
    /// Dots: event lines.
    Dotted,
    /// Alternating dashes and dots: a fourth line in one plot.
    DashDot,
}

/// Marks a series as one layer of a stacked area. Fill series of a panel stack in order, bottom first, sharing the x
/// samples of the first one; their `points` are the layer's own value, not the running total.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StackedFill {
    /// Fill opacity, 0–1.
    pub alpha: f32,
}

impl Default for StackedFill {
    fn default() -> Self {
        StackedFill { alpha: 1.0 }
    }
}

/// Where a series' direct label goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelAt {
    /// In the right margin ([`PlotGroup::right_margin`]) at the series' value at the right edge, with a colour square.
    Margin,
    /// Inside the plot, right-aligned above the line.
    Inside,
    /// A small muted label at the series' last point (`boost`, `coast`, `descent` on a parametric curve), kept inside the plot.
    End,
}

/// One line (or one stacked layer) of a panel. `points` are `(x, y)` in SI units, sorted by ascending x.
#[derive(Debug, Clone)]
pub struct Series {
    /// Name used in labels and in the hover tooltip.
    pub name: String,
    /// `(x, y)` samples, ascending in x.
    pub points: Vec<(f64, f64)>,
    /// Colour role.
    pub color: SeriesColor,
    /// Stroke style.
    pub style: LineStyle,
    /// Stacked area fill; see [`StackedFill`].
    pub fill: Option<StackedFill>,
    /// Direct label, if any.
    pub label: Option<LabelAt>,
    /// Text of the direct label when it should differ from `name` (`Total` for a series that reads `Cd` in the tag).
    pub label_text: Option<String>,
}

impl Series {
    /// A solid `ink` line.
    pub fn new(name: impl Into<String>, points: Vec<(f64, f64)>) -> Self {
        Series { name: name.into(), points, color: SeriesColor::Ink, style: LineStyle::Solid, fill: None, label: None, label_text: None }
    }

    /// Sets the colour role.
    pub fn color(mut self, color: SeriesColor) -> Self {
        self.color = color;
        self
    }

    /// Sets the stroke style.
    pub fn style(mut self, style: LineStyle) -> Self {
        self.style = style;
        self
    }

    /// Makes this series a layer of the panel's stacked area.
    pub fn filled(mut self) -> Self {
        self.fill = Some(StackedFill::default());
        self
    }

    /// Labels the series in the right margin.
    pub fn label_margin(mut self) -> Self {
        self.label = Some(LabelAt::Margin);
        self
    }

    /// Labels the series inside the plot.
    pub fn label_inside(mut self) -> Self {
        self.label = Some(LabelAt::Inside);
        self
    }

    /// Labels the series with `text` (instead of its name) at `at`.
    pub fn label_as(mut self, text: impl Into<String>, at: LabelAt) -> Self {
        self.label = Some(at);
        self.label_text = Some(text.into());
        self
    }

    /// The linearly interpolated value at `x`; `None` outside the data (so a flight that has landed has no dot).
    pub fn value_at(&self, x: f64) -> Option<f64> {
        let p = &self.points;
        let (first, last) = (p.first()?, p.last()?);
        if !x.is_finite() || x < first.0 || x > last.0 {
            return None;
        }
        let i = p.partition_point(|q| q.0 <= x);
        if i >= p.len() {
            return Some(last.1);
        }
        let (a, b) = (p[i - 1], p[i]);
        if b.0 == a.0 {
            Some(b.1)
        } else {
            Some(a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0))
        }
    }
}

/// A horizontal reference line with a right-aligned label (`MIN 1.0`, `OVER-STABLE 3.0`).
#[derive(Debug, Clone)]
pub struct HLine {
    /// The y value.
    pub y: f64,
    /// Label, drawn upper-case.
    pub label: String,
    /// Colour role (`ok`, `warn`).
    pub color: SeriesColor,
    /// Stroke style.
    pub style: LineStyle,
}

impl HLine {
    /// A dashed reference line.
    pub fn dashed(y: f64, label: impl Into<String>, color: SeriesColor) -> Self {
        HLine { y, label: label.into(), color, style: LineStyle::Dashed }
    }
}

/// What the hover tag of a panel shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tag {
    /// One framed `value unit @ x` tag for a single line; a tooltip listing every line's value for several.
    #[default]
    Auto,
    /// One framed tag `name value unit` for the line at this index; the others only get their dot.
    Only(usize),
    /// Dots only.
    Off,
}

/// Where [`PlotView::readout`] writes the value of the line under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Readout {
    /// In every panel, as each panel's [`Tag`] says.
    #[default]
    Each,
    /// In the panel under the pointer only; the other panels get their dots.
    Hovered,
    /// Nowhere: the guide line and the dots alone (the screen prints the numbers in its own panel).
    Off,
}

/// What an event is, which decides the colour and stroke of its line, its tag on the plots and its tick on the events strip
/// (PlotZoom: events are dotted verticals with short tags; SimulateScreen: the timeline names them in the same colours).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EventRole {
    /// A motor ignited (later stages): `sys-propulsion`.
    Ignition,
    /// A motor's ignition was held off by its tilt lockout: `sys-propulsion`, dashed.
    IgnitionInhibited,
    /// The rocket left the rail: `sys-aero`.
    RailExit,
    /// A motor burned out: `warn`.
    Burnout,
    /// A stage separated: `ink`, dash-dot.
    Separation,
    /// Apogee: `accent`, dashed.
    Apogee,
    /// A recovery device deployed: `sys-recovery`.
    Deploy,
    /// Ground contact: `ink-muted`.
    Landing,
    /// The thing an analysis points at (its worst margin): `accent`.
    Highlight,
    /// Any other event: `ink-muted`.
    #[default]
    Other,
}

impl EventRole {
    /// The colour role of the event's line, tag and strip tick.
    pub fn color(self) -> SeriesColor {
        match self {
            EventRole::Ignition | EventRole::IgnitionInhibited => SeriesColor::Propulsion,
            EventRole::RailExit => SeriesColor::Aero,
            EventRole::Burnout => SeriesColor::Warn,
            EventRole::Separation => SeriesColor::Ink,
            EventRole::Apogee | EventRole::Highlight => SeriesColor::Accent,
            EventRole::Deploy => SeriesColor::Recovery,
            EventRole::Landing | EventRole::Other => SeriesColor::Muted,
        }
    }

    /// How the event's line is stroked: dotted, except the apogee and an ignition held off (dashed) and a separation (dash-dot).
    pub fn style(self) -> LineStyle {
        match self {
            EventRole::Apogee | EventRole::Highlight | EventRole::IgnitionInhibited => LineStyle::Dashed,
            EventRole::Separation => LineStyle::DashDot,
            _ => LineStyle::Dotted,
        }
    }
}

/// An event on the x axis: a coloured vertical line across every panel, a tag over the first panel and a tick on the events strip.
#[derive(Debug, Clone)]
pub struct EventMark {
    /// Position on the x axis.
    pub x: f64,
    /// Name (`Burnout`); the tag shortens it, the strip draws it upper-case, the hover tooltip spells it out.
    pub label: String,
    /// What kind of event it is (its colour and stroke).
    pub role: EventRole,
    /// Other quantities at the event, already formatted (`629 m`), written after the name and x in the hover tooltip.
    pub detail: Option<String>,
}

impl EventMark {
    /// An event at `x`.
    pub fn new(x: f64, label: impl Into<String>) -> Self {
        EventMark { x, label: label.into(), role: EventRole::Other, detail: None }
    }

    /// Sets the kind of event.
    pub fn role(mut self, role: EventRole) -> Self {
        self.role = role;
        self
    }

    /// Sets the text the tooltip adds after the name and x.
    #[cfg(test)]
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Whether the event is drawn in `accent` and always labelled on the strip (apogee, an analysis' worst point).
    pub fn is_key(&self) -> bool {
        matches!(self.role, EventRole::Apogee | EventRole::Highlight)
    }
}

/// A flight phase bar on the events strip (propulsion while burning, recovery under canopy).
#[derive(Debug, Clone, Copy)]
pub struct Phase {
    /// Start on the x axis.
    pub from: f64,
    /// End on the x axis.
    pub to: f64,
    /// Bar colour role.
    pub color: SeriesColor,
}

/// A thin row of the events strip under the main one: a dropped stage's own flight from its separation to its landing, with the
/// events of that flight (the separation, its apogee, a deployment, the landing). Drawn only with [`PlotGroup::timeline`].
#[derive(Debug, Clone)]
pub struct StripRow {
    /// The row's name (`Booster`, `Windy · Booster` in a comparison), written upper-case at the left of the strip.
    pub name: String,
    /// Start (the separation) on the x axis.
    pub from: f64,
    /// End (the landing) on the x axis.
    pub to: f64,
    /// Bar colour role (the flight's).
    pub color: SeriesColor,
    /// The row's own phase bars (burning, under canopy), coloured over its bar as the events strip colours the flight's.
    pub phases: Vec<Phase>,
    /// The row's own events: a tick each in the event's colour, named beside it.
    pub events: Vec<EventMark>,
}

/// The shared x axis: how its values and ranges are written.
#[derive(Debug, Clone)]
pub struct Axis {
    /// Name used in breadcrumbs when the unit is empty (`Mach 0.10 – 3.00`).
    pub label: String,
    /// Unit suffix (`s`); empty for dimensionless axes.
    pub unit: String,
    /// Prefix of single readouts (`M ` → `M 1.10`).
    pub prefix: String,
    /// Decimal places of readouts.
    pub decimals: usize,
}

impl Axis {
    /// Time in seconds: `4.20 s`, `0 – 96 s`.
    pub fn time() -> Self {
        Axis { label: "Time".into(), unit: "s".into(), prefix: String::new(), decimals: 2 }
    }

    /// Mach number: `M 1.10`, `Mach 0.10 – 3.00`.
    pub fn mach() -> Self {
        Axis { label: "Mach".into(), unit: String::new(), prefix: "M ".into(), decimals: 2 }
    }

    /// The axis title written under the bottom plot: what the x axis measures and in what unit, `Time · s`, `Altitude · ft`,
    /// `Angle of attack · °`; a dimensionless axis gets its name alone (`Mach number`, for the label `Mach`).
    pub fn title(&self) -> String {
        let label = if self.label == "Mach" { "Mach number" } else { self.label.as_str() };
        if self.unit.is_empty() {
            label.to_string()
        } else {
            format!("{label} · {}", self.unit)
        }
    }

    /// `x` as a readout: `4.20 s`, `M 1.10`.
    pub fn format(&self, x: f64) -> String {
        let n = format!("{}{}", self.prefix, ticks::fmt_fixed(x, self.decimals));
        if self.unit.is_empty() {
            n
        } else {
            format!("{n} {}", self.unit)
        }
    }

    /// A width as a readout: `2.70 s` (no prefix, since a width is not a position).
    pub fn format_width(&self, w: f64) -> String {
        let n = ticks::fmt_fixed(w, self.decimals);
        if self.unit.is_empty() {
            n
        } else {
            format!("{n} {}", self.unit)
        }
    }

    /// `lo` and `hi` as a range at the span's natural precision, one place when a wide range has fractional ends:
    /// `0 – 96 s`, `2.10 – 4.80 s`, `Mach 0.10 – 3.00`.
    pub fn format_range(&self, lo: f64, hi: f64) -> String {
        let mut d = ticks::range_decimals(hi - lo);
        if d == 0 && (lo.fract().abs() > 1e-9 || hi.fract().abs() > 1e-9) {
            d = 1;
        }
        let body = format!("{} – {}", ticks::fmt_fixed(lo, d), ticks::fmt_fixed(hi, d));
        if !self.unit.is_empty() {
            format!("{body} {}", self.unit)
        } else if !self.label.is_empty() {
            format!("{} {body}", self.label)
        } else {
            body
        }
    }
}

/// How a group chooses its y ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum YTicks {
    /// 1-2-5 multiples inside the range, labels right-aligned against the plot (the time plots).
    #[default]
    Nice,
    /// This many evenly spaced ticks from the bottom to the top of each panel, labels left-aligned in the gutter (the
    /// AnalyzeScreen's: `0.8 1.4 2.0 2.6 3.2`).
    Even(usize),
}

/// Panels that share one x axis, with the events drawn across them.
#[derive(Debug, Clone)]
pub struct PlotGroup {
    /// The shared x axis.
    pub x: Axis,
    /// Plots, top to bottom.
    pub panels: Vec<Panel>,
    /// Vertical event lines (the reference flight's only), tagged above the first panel.
    pub events: Vec<EventMark>,
    /// Phase bars of the events strip.
    pub phases: Vec<Phase>,
    /// Thin rows under the strip, one per dropped stage (see [`StripRow`]).
    pub rows: Vec<StripRow>,
    /// Show the events strip (Simulate) above the plots, always. Otherwise a minimap appears only while zoomed.
    pub timeline: bool,
    /// A line the event tooltip ends with (`Reference flight · Nominal` in a comparison, whose lines are the reference's only).
    pub events_note: Option<String>,
    /// Pixels kept clear at the right of every plot for direct labels, so the x axes stay aligned.
    pub right_margin: f32,
    /// The full x range; `None` takes the extent of the data.
    pub x_range: Option<(f64, f64)>,
    /// How the y ticks of every panel are chosen.
    pub y_ticks: YTicks,
    /// Shade the x range from this value to the end of the axis as lying outside the flown envelope, labelled with the text
    /// (`beyond flight · M 0.53`) at the bottom-left of the band in the first panel.
    pub beyond: Option<(f64, String)>,
    /// Shade the x range from the start of the axis to this value, labelled with the text at the bottom-left of the band in the
    /// last panel (so it does not meet `beyond`'s label in the first); the drag there is scaled from another method.
    pub before: Option<(f64, String)>,
}

impl PlotGroup {
    /// An empty group on `x`.
    pub fn new(x: Axis) -> Self {
        PlotGroup {
            x,
            panels: Vec::new(),
            events: Vec::new(),
            phases: Vec::new(),
            rows: Vec::new(),
            timeline: false,
            events_note: None,
            right_margin: 0.0,
            x_range: None,
            y_ticks: YTicks::Nice,
            beyond: None,
            before: None,
        }
    }

    /// Adds a panel below the others.
    pub fn panel(mut self, panel: Panel) -> Self {
        self.panels.push(panel);
        self
    }

    /// The full x range: [`PlotGroup::x_range`] or the extent of every series.
    pub fn x_extent(&self) -> (f64, f64) {
        if let Some(r) = self.x_range {
            return r;
        }
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for s in self.panels.iter().flat_map(|p| &p.series) {
            if let (Some(a), Some(b)) = (s.points.first(), s.points.last()) {
                lo = lo.min(a.0);
                hi = hi.max(b.0);
            }
        }
        if lo < hi {
            (lo, hi)
        } else {
            (0.0, 1.0)
        }
    }

    /// The interpolated value of series `series` of panel `panel` at `x` (for "values at cursor" panels).
    #[cfg(test)]
    pub fn value_at(&self, panel: usize, series: usize, x: f64) -> Option<f64> {
        self.panels.get(panel)?.series.get(series)?.value_at(x)
    }
}

/// The samples of `points` within `[w0, w1]`, plus the interpolated values at the window's ends when they fall inside
/// the data, so a line enters and leaves the plot exactly at its edges.
pub(crate) fn window_points(points: &[(f64, f64)], w0: f64, w1: f64) -> Vec<(f64, f64)> {
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return Vec::new() };
    if w1 < first.0 || w0 > last.0 {
        return Vec::new();
    }
    let a = points.partition_point(|p| p.0 < w0);
    let b = points.partition_point(|p| p.0 <= w1);
    let inner = &points[a..b];
    let at = |x: f64| -> Option<(f64, f64)> {
        let i = points.partition_point(|p| p.0 <= x);
        if i == 0 || i >= points.len() {
            return None;
        }
        let (p, q) = (points[i - 1], points[i]);
        let y = if q.0 == p.0 { q.1 } else { p.1 + (q.1 - p.1) * (x - p.0) / (q.0 - p.0) };
        Some((x, y))
    };
    let mut out = Vec::with_capacity(inner.len() + 2);
    if inner.first().is_none_or(|p| p.0 > w0) {
        out.extend(at(w0));
    }
    out.extend_from_slice(inner);
    if inner.last().is_none_or(|p| p.0 < w1) {
        out.extend(at(w1));
    }
    out
}

#[cfg(test)]
mod tests;
