use super::*;

/// What a click on a panel's chrome asks for (see [`PanelEditor`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelAction {
    /// The title was clicked: pick the panel's primary data source.
    Pick,
    /// `+ series`: overlay another source.
    AddSeries,
    /// `+ right axis`: plot another source against a second y axis.
    AddRight,
    /// Move the panel up one place.
    MoveUp,
    /// Move the panel down one place.
    MoveDown,
    /// Remove the panel.
    Remove,
}

/// One legend entry of an editable panel: a short stroke in the line's style and the source's name.
#[derive(Debug, Clone)]
pub struct LegendItem {
    /// Stroke style of the line.
    pub style: LineStyle,
    /// Colour role of the stroke.
    pub color: SeriesColor,
    /// Source name.
    pub text: String,
}

/// Makes a panel editable: its title becomes a picker button, small controls (`+ series`, move, remove) sit at the top right
/// and a legend follows. Clicks arrive as [`PlotMessage::Panel`] with the chip's rectangle.
#[derive(Debug, Clone, Default)]
pub struct PanelEditor {
    /// `+ series` is available.
    pub can_add: bool,
    /// The panel can move up.
    pub can_up: bool,
    /// The panel can move down.
    pub can_down: bool,
    /// The panel can be removed.
    pub can_remove: bool,
    /// `+ right axis` is available.
    pub can_add_right: bool,
    /// Names of the panel's sources with their line styles (drawn only when there are two or more).
    pub legend: Vec<LegendItem>,
}

/// One plot of a [`PlotGroup`]: a title, its series and its reference lines. y is never shared between panels.
#[derive(Debug, Clone)]
pub struct Panel {
    /// Title, drawn upper-case at the top left inside the plot (`ALTITUDE · m`).
    pub title: String,
    /// Unit text after the title.
    pub unit: String,
    /// Lines and stacked layers.
    pub series: Vec<Series>,
    /// Horizontal reference lines (included in the y fit).
    pub hlines: Vec<HLine>,
    /// Share of the group's height relative to the other panels.
    pub weight: f32,
    /// Hover tag behaviour.
    pub tag: Tag,
    /// Anchor y = 0 at the bottom: no headroom below zero-based data. Implied by stacked fills.
    pub zero_base: bool,
    /// Unit written after values in hover tags, when `unit` is a description (`mm from tip` → `mm`). Defaults to `unit`
    /// when that is a single word.
    pub value_unit: Option<String>,
    /// Editing chrome (picker title, controls, legend), for panels the user composes.
    pub editor: Option<PanelEditor>,
    /// A compact key of the line styles in the panel (stroke sample and word), drawn muted at the bottom right inside the plot.
    pub key: Vec<(LineStyle, String)>,
    /// Names of the panel's series, right-aligned in its title row (a colour square, or the stroke of a dashed line, and the
    /// name). What does not fit folds into `+N`. Empty by default; a panel that sets it keeps its labels out of the right margin.
    pub legend: Vec<LegendItem>,
    /// A second y axis at the right, with its own lines and range.
    pub right: Option<RightAxis>,
}

impl Panel {
    /// An empty panel titled `title` with y in `unit`.
    pub fn new(title: impl Into<String>, unit: impl Into<String>) -> Self {
        Panel {
            title: title.into(),
            unit: unit.into(),
            series: Vec::new(),
            hlines: Vec::new(),
            weight: 1.0,
            tag: Tag::Auto,
            zero_base: false,
            value_unit: None,
            editor: None,
            key: Vec::new(),
            legend: Vec::new(),
            right: None,
        }
    }

    /// Adds a series.
    pub fn with(mut self, series: Series) -> Self {
        self.series.push(series);
        self
    }

    /// Adds a reference line.
    pub fn hline(mut self, line: HLine) -> Self {
        self.hlines.push(line);
        self
    }

    /// Sets the height weight.
    pub fn weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    /// Sets the hover tag behaviour.
    pub fn tag(mut self, tag: Tag) -> Self {
        self.tag = tag;
        self
    }

    /// Anchors y = 0 at the bottom of the plot.
    pub fn zero_based(mut self) -> Self {
        self.zero_base = true;
        self
    }

    /// Sets the unit written after hover-tag values.
    pub fn value_unit(mut self, unit: impl Into<String>) -> Self {
        self.value_unit = Some(unit.into());
        self
    }

    /// Makes the panel editable (see [`PanelEditor`]).
    pub fn editable(mut self, editor: PanelEditor) -> Self {
        self.editor = Some(editor);
        self
    }

    /// Sets the line-style key (see [`Panel::key`]).
    pub fn key(mut self, key: Vec<(LineStyle, String)>) -> Self {
        self.key = key;
        self
    }

    /// Whether any series is a stacked layer.
    pub fn is_stacked(&self) -> bool {
        self.series.iter().any(|s| s.fill.is_some())
    }

    /// The x samples the stacked layers share: those of the first layer within the window, plus the window's ends.
    pub(crate) fn stack_xs(&self, w0: f64, w1: f64) -> Vec<f64> {
        let Some(first) = self.series.iter().find(|s| s.fill.is_some()) else { return Vec::new() };
        window_points(&first.points, w0, w1).into_iter().map(|p| p.0).collect()
    }

    /// Each stacked layer at `xs`: `(series index, [(x, lower, upper)])`, bottom layer first. A layer with no data at `x`
    /// counts as zero.
    pub(crate) fn stack_layers(&self, xs: &[f64]) -> Vec<(usize, Vec<(f64, f64, f64)>)> {
        let mut base = vec![0.0; xs.len()];
        let mut layers = Vec::new();
        for (i, s) in self.series.iter().enumerate().filter(|(_, s)| s.fill.is_some()) {
            let mut run = Vec::with_capacity(xs.len());
            for (k, &x) in xs.iter().enumerate() {
                let top = base[k] + s.value_at(x).unwrap_or(0.0);
                run.push((x, base[k], top));
                base[k] = top;
            }
            layers.push((i, run));
        }
        layers
    }

    /// The running total of the stacked layers at `x`.
    pub fn stack_total_at(&self, x: f64) -> Option<f64> {
        let mut any = false;
        let mut sum = 0.0;
        for v in self.series.iter().filter(|s| s.fill.is_some()).filter_map(|s| s.value_at(x)) {
            any = true;
            sum += v;
        }
        any.then_some(sum)
    }

    /// The min and max of everything drawn in `[w0, w1]` (lines, stacked totals, reference lines).
    pub fn y_extent(&self, w0: f64, w1: f64) -> Option<(f64, f64)> {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        let mut take = |y: f64| {
            if y.is_finite() {
                lo = lo.min(y);
                hi = hi.max(y);
            }
        };
        for s in self.series.iter().filter(|s| s.fill.is_none()) {
            for p in window_points(&s.points, w0, w1) {
                take(p.1);
            }
        }
        if self.is_stacked() {
            let xs = self.stack_xs(w0, w1);
            for (_, run) in self.stack_layers(&xs) {
                for (_, a, b) in run {
                    take(a);
                    take(b);
                }
            }
        }
        for l in &self.hlines {
            take(l.y);
        }
        (lo <= hi).then_some((lo, hi))
    }

    /// The y range to draw for the window `[w0, w1]`: the data in view plus 4 % headroom, pushed out to the next "nice" tick,
    /// so the data is always inside. Zero-based panels keep y = 0 at the bottom.
    pub fn y_range(&self, w0: f64, w1: f64) -> (f64, f64) {
        fit_y(self.y_extent(w0, w1), self.zero_base || self.is_stacked(), self.is_stacked())
    }

    /// Adds a second y axis at the right of the panel.
    pub fn right(mut self, axis: RightAxis) -> Self {
        self.right = Some(axis);
        self
    }
}

/// Fits a drawn y range around `extent` (see [`Panel::y_range`]): headroom, then out to the next nice tick. `anchored` keeps
/// y = 0 at the bottom for non-negative data; `stacked` uses the stacked headroom.
fn fit_y(extent: Option<(f64, f64)>, anchored: bool, stacked: bool) -> (f64, f64) {
    let Some((mut lo, mut hi)) = extent else { return (0.0, 1.0) };
    if anchored && lo >= 0.0 {
        lo = 0.0;
    }
    if hi - lo < 1e-12 * hi.abs().max(1.0) {
        let e = if hi == 0.0 { 1.0 } else { hi.abs() * 0.1 };
        hi += e;
        if !(anchored && lo == 0.0) {
            lo -= e;
        }
    }
    let floor_at_zero = anchored && lo == 0.0;
    let pad = if stacked { STACKED_HEADROOM } else { HEADROOM } * (hi - lo);
    hi += pad;
    if !floor_at_zero {
        lo -= pad;
    }
    let step = ticks::nice_step(hi - lo, 5);
    hi = (hi / step - 1e-9).ceil() * step;
    if !floor_at_zero {
        lo = (lo / step + 1e-9).floor() * step;
    }
    (lo, hi)
}

/// A second y axis at the right of a panel: its own lines, unit and range, with tick labels in the right gutter.
#[derive(Debug, Clone)]
pub struct RightAxis {
    /// Axis name, drawn upper-case at the bottom right inside the plot (`SPEED · m/s`).
    pub title: String,
    /// Unit of the axis values.
    pub unit: String,
    /// Lines drawn against this axis (no stacked fills).
    pub series: Vec<Series>,
    /// Anchor y = 0 at the bottom for non-negative data.
    pub zero_base: bool,
}

impl RightAxis {
    /// An empty right axis titled `title` in `unit`.
    pub fn new(title: impl Into<String>, unit: impl Into<String>) -> Self {
        RightAxis { title: title.into(), unit: unit.into(), series: Vec::new(), zero_base: false }
    }

    /// Adds a line.
    pub fn with(mut self, series: Series) -> Self {
        self.series.push(series);
        self
    }

    /// Anchors y = 0 at the bottom.
    pub fn zero_based(mut self) -> Self {
        self.zero_base = true;
        self
    }

    /// The y range to draw for the window `[w0, w1]`, fitted like [`Panel::y_range`].
    pub fn y_range(&self, w0: f64, w1: f64) -> (f64, f64) {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for s in &self.series {
            for (_, y) in window_points(&s.points, w0, w1) {
                if y.is_finite() {
                    lo = lo.min(y);
                    hi = hi.max(y);
                }
            }
        }
        fit_y((lo <= hi).then_some((lo, hi)), self.zero_base, false)
    }
}
