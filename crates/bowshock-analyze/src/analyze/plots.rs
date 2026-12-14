//! Plot data of the Analyze screen: turns an [`Output`] into the linked [`PlotGroup`] of its analysis (and the Monte Carlo's ground track and apogee histogram), y values in display units ([`Scale`] converts x back).
//! Hovering draws a guide line and a dot per curve, the At cursor panel has the values, the plot bar carries the persistent legend, and dashed reference lines carry inline labels.
use std::collections::HashSet;

use bowshock_model::{ConfigId, StabilityBands};
use bowshock_sim::{AlphaPoint, MachPoint};

use super::overlay::{Field, Overlay};
use super::readout::{active_run, config_color, drag_parts, other_visible, primary_run, DRAG_PARTS};
use bowshock_app_core::aero::{altitude_label, AltitudeCurve, Analysis, Data, Output, Run};
use bowshock_ui::units::{Quantity, Unit, UnitSystem};
use bowshock_ui::widgets::ground_track::{GroundTrack, Track, TrackPoint};
use bowshock_ui::widgets::plot::{Axis, EventMark, EventRole, HLine, LineStyle, Panel, PlotGroup, Series, SeriesColor, StackedFill, Tag, YTicks};

/// Bins of the apogee histogram over the narrowest configuration's range.
const BINS: usize = 12;

/// How the plots' x values relate to SI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    /// SI per plot unit (1 for Mach, π/180 for degrees, the altitude unit for flutter).
    pub x_si: f64,
}

impl Scale {
    /// The plots' x as SI.
    pub fn to_si(self, x: f64) -> f64 {
        x * self.x_si
    }
}

/// One configuration entry in the plot bar's legend strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegendRun {
    pub id: ConfigId,
    pub label: String,
    pub full_name: String,
    pub color: SeriesColor,
    pub active: bool,
    pub visible: bool,
    pub no_data: bool,
}

/// The plot bar's persistent legend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Legend {
    pub runs: Vec<LegendRun>,
    /// Active comparison overlay label (drawn dashed in muted ink) when it applies to this analysis.
    pub overlay: Option<String>,
    /// Line-style key for multi-configuration Flutter (`— flutter · -- speed`).
    pub style_hint: Option<&'static str>,
}

/// Everything the centre column draws.
#[derive(Debug, Clone)]
pub struct Built {
    /// The linked plots (for the Monte Carlo: the apogee histogram).
    pub group: PlotGroup,
    /// The landing scatter, for the Monte Carlo.
    pub ground: Option<GroundTrack>,
    /// x conversion.
    pub scale: Scale,
    /// Persistent legend for the plot bar.
    pub legend: Legend,
    /// What the shaded stretch at the right of the plots is (`beyond the flight · M 0.53`), said once above them, not on the plots.
    pub beyond: Option<String>,
    /// What the plots do not say themselves, one sentence a line: the dashed reference lines, the colours of the flutter plot.
    pub help: Vec<String>,
}
fn unit(q: Quantity, units: UnitSystem) -> &'static Unit {
    q.unit_for(units)
}

/// Builds the plots of `out` for `units`, the comparison `overlay` drawn dashed where it has the quantity. `active` is the document's active configuration
/// (drawn on top of overlapping curves; the Cd panels stack its drag by source); `cpcg` adds the CP and CG curves to the margin plots;
/// `hidden` excludes configurations from the plotted curves while keeping at least one visible.
pub fn build(
    out: &Output,
    units: UnitSystem,
    overlay: Option<&Overlay>,
    active: ConfigId,
    cpcg: bool,
    flutter_min: Option<f64>,
    hidden: &HashSet<ConfigId>,
) -> Built {
    let empty = HashSet::new();
    let hidden = if out.runs.len() <= 1 || out.runs.iter().all(|r| hidden.contains(&r.id)) { &empty } else { hidden };
    let primary = primary_run(out, active, hidden).map_or(active, |r| r.id);
    let (mut group, ground, scale) = match out.analysis {
        Analysis::Aerodynamics => (aero(out, units, overlay, primary, cpcg, hidden), None, Scale { x_si: 1.0 }),
        Analysis::Drag => (drag(out, overlay, primary, hidden), None, Scale { x_si: 1.0 }),
        Analysis::Altitude => (altitude(out, units, primary), None, Scale { x_si: 1.0 }),
        Analysis::Stability => (stability(out, units, overlay, primary, cpcg, hidden), None, Scale { x_si: std::f64::consts::PI / 180.0 }),
        Analysis::Flutter => (flutter(out, units, primary, flutter_min, hidden), None, Scale { x_si: 1.0 }),
        // The optimiser has no plot (it is parked; see `compute::Analysis::Optimize`).
        Analysis::Optimize => (PlotGroup::new(Axis::mach()), None, Scale { x_si: 1.0 }),
        Analysis::Dispersion => {
            let (hist, ground) = dispersion(out, units, primary, hidden);
            (hist, Some(ground), Scale { x_si: unit(Quantity::Altitude, units).to_si })
        }
    };
    let legend = build_legend(out, overlay, active, cpcg, hidden);
    group.y_ticks = YTicks::Even(5);
    // The numbers are the At cursor panel's: a hover draws the guide line and a dot on each curve, no tag and no tooltip.
    for panel in &mut group.panels {
        panel.tag = Tag::Off;
    }
    // The CFD table is zero-lift drag only: the drag panels are the solver's, and every other panel is the Extended method's,
    // except the margin, CP and normal-force panels when a fresh 3D stability solve feeds them. Each panel says which.
    #[cfg(feature = "cfd")]
    if out.cfd.is_some() {
        for panel in &mut group.panels {
            if panel.title.starts_with("Drag") || panel.title.starts_with("Share of drag") {
                panel.unit = format!("{} · CFD", panel.unit);
                continue;
            }
            let from_3d = out.lift_3d()
                && matches!(panel.title.as_str(), "Static margin" | "CP and CG" | "Normal-force slope CNα" | "Normal force CN" | "Pitching moment Cm");
            let source = if from_3d { bowshock_app_core::cfd_wording::PANEL_FROM_3D } else { bowshock_app_core::cfd_wording::PANEL_FROM_EXTENDED };
            if panel.value_unit.is_none() && !panel.unit.is_empty() && !panel.unit.contains(' ') {
                panel.value_unit = Some(panel.unit.clone());
            }
            panel.unit = if panel.unit.is_empty() { source.to_string() } else { format!("{} · {source}", panel.unit) };
        }
    }
    // Mach beyond what the nominal flight reaches is shaded (the worst case there is out of the envelope); the shading is named once,
    // above the plots, because a label on it meets the curves.
    let mut beyond = None;
    if matches!(out.analysis, Analysis::Aerodynamics | Analysis::Drag | Analysis::Altitude) {
        let flown = out.runs.iter().filter(|r| !hidden.contains(&r.id)).filter_map(|r| r.max_mach).fold(f64::NEG_INFINITY, f64::max);
        if flown.is_finite() && flown < out.conditions.mach.1 {
            group.beyond = Some((flown, String::new()));
            beyond = Some(format!("beyond the flight · M {flown:.2}"));
        }
        // Below the CFD table's first node the drag is scaled from Extended: shaded too.
        #[cfg(feature = "cfd")]
        if let Some(lo) = out.cfd.as_ref().and_then(|c| c.scaled_below) {
            if group.x_range.is_some_and(|(a, _)| a < lo) {
                group.before = Some((lo, format!("scaled from Extended · M < {lo:.2}")));
            }
        }
    }
    Built { group, ground, scale, legend, beyond, help: help(out, flutter_min) }
}

fn overlay_active(o: &Overlay, analysis: Analysis, cpcg: bool) -> bool {
    let has = |f| !o.points(analysis, f).is_empty();
    match analysis {
        Analysis::Aerodynamics => has(Field::Margin) || (cpcg && has(Field::Cp)),
        Analysis::Drag => has(Field::Cd),
        Analysis::Stability => has(Field::Margin) || has(Field::Cn) || (cpcg && has(Field::Cp)),
        _ => false,
    }
}

fn build_legend(out: &Output, overlay: Option<&Overlay>, active: ConfigId, cpcg: bool, hidden: &HashSet<ConfigId>) -> Legend {
    let multi = out.runs.len() > 1;
    let names: Vec<&str> = out.runs.iter().map(|r| r.name.as_str()).collect();
    let labels = short_names(&names);
    let runs = out
        .runs
        .iter()
        .zip(labels)
        .enumerate()
        .map(|(i, (run, label))| {
            let color = if multi {
                config_color(i)
            } else if out.analysis == Analysis::Dispersion {
                config_color(0)
            } else {
                SeriesColor::Ink
            };
            let no_data = matches!(run.data, Data::Flutter(None) | Data::Dispersion(None));
            LegendRun { id: run.id, label, full_name: run.name.clone(), color, active: run.id == active, visible: !hidden.contains(&run.id), no_data }
        })
        .collect();
    Legend {
        runs,
        overlay: overlay.filter(|o| overlay_active(o, out.analysis, cpcg)).map(|o| o.label.clone()),
        style_hint: (out.analysis == Analysis::Flutter && multi).then_some("— flutter · -- speed"),
    }
}

/// Filters out `hidden` runs and moves `primary` last so its curves draw on top.
fn order_runs<'a, T>(mut runs: Vec<(usize, &'a Run, T)>, primary: ConfigId, hidden: &HashSet<ConfigId>) -> Vec<(usize, &'a Run, T)> {
    if !hidden.is_empty() {
        runs.retain(|(_, r, _)| !hidden.contains(&r.id));
    }
    if let Some(pos) = runs.iter().position(|(_, r, _)| r.id == primary) {
        let act = runs.remove(pos);
        runs.push(act);
    }
    runs
}

/// What the plots leave unsaid (the panel's rows carry the colours of the curves).
fn help(out: &Output, flutter_min: Option<f64>) -> Vec<String> {
    match out.analysis {
        Analysis::Aerodynamics | Analysis::Stability => {
            vec![format!(
                "Dashed lines in the margin plot: stable from {:.1} cal (green), over-stable above {:.1} cal (amber).",
                out.bands.stable, out.bands.over
            )]
        }
        Analysis::Flutter => {
            let mut lines = Vec::new();
            if let Some(min) = flutter_min {
                lines.push(format!("Dashed line in the margin plot: the minimum, {min:.2}×. The marker is the lowest margin (Min)."));
            }
            lines.push(
                "Speed plot: the dashed amber line is Mach 1.5, where Martin's data end; green shading is room, red is where the rocket is faster than the estimated flutter speed."
                    .to_string(),
            );
            lines
        }
        Analysis::Dispersion => vec!["Each line counts the runs whose apogee falls in a bin, one line per flight, on the same bins.".to_string()],
        Analysis::Altitude => vec![
            "One curve per altitude, cyan at the ground to magenta at 12 km; a dashed curve is the launch site's own air. Hover to read each one in the right panel.".to_string(),
            "Only the Reynolds number differs between the curves. The power-on panel has the first stage's motor burning at its average thrust.".to_string(),
        ],
        Analysis::Drag | Analysis::Optimize => Vec::new(),
    }
}

/// `label`, marked as from the 3D solve when the output's stability is.
#[cfg(feature = "cfd")]
fn label3d(out: &Output, label: &str) -> String {
    if out.lift_3d() {
        format!("{label}{}", bowshock_app_core::cfd_wording::LIFT_LABEL)
    } else {
        label.to_string()
    }
}

/// `label`: without the CFD table method no stability is from a 3D solve.
#[cfg(not(feature = "cfd"))]
fn label3d(_out: &Output, label: &str) -> String {
    label.to_string()
}

fn mach_runs(out: &Output) -> Vec<(usize, &Run, &[MachPoint])> {
    out.runs.iter().enumerate().filter_map(|(i, r)| if let Data::Mach(p) = &r.data { Some((i, r, p.as_slice())) } else { None }).collect()
}

fn curve(points: &[MachPoint], f: impl Fn(&MachPoint) -> f64) -> Vec<(f64, f64)> {
    points.iter().map(|p| (p.mach, f(p))).collect()
}

fn margin_panel(series: Vec<Series>, bands: StabilityBands) -> Panel {
    let mut panel = Panel::new("Static margin", "cal")
        .hline(HLine::dashed(bands.over, format!("{:.1} cal", bands.over), SeriesColor::Warn))
        .hline(HLine::dashed(bands.stable, format!("{:.1} cal", bands.stable), SeriesColor::Ok));
    panel.series = series;
    panel
}

/// The stacked Cd layers of one run: skin friction, pressure, base, fins, and "Other" only when launch lugs and rail buttons
/// are over 5 % of the drag (otherwise they are part of Pressure; see [`other_visible`]).
fn stacked(points: &[MachPoint]) -> Vec<Series> {
    let show_other = other_visible(points);
    let mut layers: Vec<Series> = DRAG_PARTS
        .iter()
        .enumerate()
        .map(|(i, (name, color))| Series::new(*name, points.iter().map(|p| (p.mach, drag_parts(&p.drag, show_other)[i])).collect()).color(*color).filled())
        .collect();
    if show_other {
        layers.push(Series::new("Other", curve(points, |p| p.drag.protuberances)).color(SeriesColor::Muted).filled());
    }
    layers
}

/// Short names for configurations: the last stage's motor of `O5500X-PS → M1939W` (`M1939W`), or the whole name
/// when that would make two names equal.
pub(crate) fn short_names(names: &[&str]) -> Vec<String> {
    let last = |n: &str| n.rsplit(" → ").next().unwrap_or(n).to_string();
    let short: Vec<String> = names.iter().map(|n| last(n)).collect();
    names.iter().zip(&short).map(|(n, s)| if short.iter().filter(|o| *o == s).count() > 1 { (*n).to_string() } else { s.clone() }).collect()
}

/// Adds the comparison's `field` to `panel` as a dashed series in its own colour, named for its source; `fx` / `fy` map
/// the overlay's SI x and y to the plot's.
fn overlaid(panel: Panel, overlay: Option<&Overlay>, analysis: Analysis, field: Field, fx: impl Fn(f64) -> f64, fy: impl Fn(f64) -> f64) -> Panel {
    let Some(o) = overlay else { return panel };
    let points: Vec<(f64, f64)> = o.points(analysis, field).into_iter().map(|(x, y)| (fx(x), fy(y))).collect();
    if points.is_empty() {
        return panel;
    }
    // Ink-muted: a colour the stack (series 0..3) and the configuration lines never use, so a comparison is never mistaken for
    // the pressure layer or another configuration.
    panel.with(Series::new(o.label.clone(), points).color(SeriesColor::Muted).style(LineStyle::Dashed))
}

/// The Cd panel of the Drag breakdown: the active configuration's drag stacked by source (`active` indexes `runs`) with its total as an `ink` line on top; every
/// other configuration is its total Cd as a dashed line in its own colour, added over the stack, never replacing it.
fn cd_panel(runs: &[(usize, &Run, &[MachPoint])], active: usize, single: bool) -> Panel {
    let Some((_, run, points)) = runs.get(active) else { return Panel::new("Drag coefficient Cd", "") };
    let subtitle = if single { "stacked by source".to_string() } else { format!("stacked by source · {}", run.name) };
    let mut panel = Panel::new("Drag coefficient Cd", subtitle).weight(1.4);
    let layers = stacked(points);
    panel.series = layers;
    panel.series.push(Series::new("Cd", curve(points, |p| p.drag.total)));
    for (i, run, points) in runs.iter().enumerate().filter_map(|(k, r)| (k != active).then_some(r)) {
        panel.series.push(Series::new(run.name.clone(), curve(points, |p| p.drag.total)).color(config_color(*i)).style(LineStyle::Dashed));
    }
    panel
}

fn aero(out: &Output, units: UnitSystem, overlay: Option<&Overlay>, primary: ConfigId, cpcg: bool, hidden: &HashSet<ConfigId>) -> PlotGroup {
    let single = out.runs.len() == 1;
    let runs = order_runs(mach_runs(out), primary, hidden);
    let len = unit(Quantity::Length, units);
    let to = |m: f64| m / len.to_si;

    let margin: Vec<Series> = if single {
        runs.iter().map(|(_, _, p)| Series::new(label3d(out, "Margin"), curve(p, |p| p.margin_cal))).collect()
    } else {
        runs.iter().map(|(i, r, p)| Series::new(r.name.clone(), curve(p, |p| p.margin_cal)).color(config_color(*i))).collect()
    };

    let id = |x: f64| x;
    let a = Analysis::Aerodynamics;
    let mut group = PlotGroup::new(Axis::mach()).panel(overlaid(margin_panel(margin, out.bands), overlay, a, Field::Margin, id, id));
    if cpcg {
        let mut cpcg = Panel::new("CP and CG", format!("{} from tip", len.symbol)).value_unit(len.symbol);
        let burnout = out.conditions.burnout;
        if let Some((_, first, p)) = runs.last() {
            cpcg.series.push(Series::new(label3d(out, "CP"), curve(p, |p| to(p.cp))).color(SeriesColor::Cp));
            if single {
                // The CG the margin uses (the Conditions' "CG for margin").
                let cg = to(first.cg(burnout));
                cpcg.series.push(Series::new("CG", p.iter().map(|q| (q.mach, cg)).collect()).color(SeriesColor::Cg));
            } else {
                let short = short_names(&out.runs.iter().map(|r| r.name.as_str()).collect::<Vec<_>>());
                for (i, run, q) in &runs {
                    let pts = q.iter().map(|m| (m.mach, to(run.cg(burnout)))).collect::<Vec<_>>();
                    cpcg.series.push(Series::new(format!("CG · {}", short[*i]), pts).color(config_color(*i)));
                }
            }
        }
        group = group.panel(overlaid(cpcg, overlay, a, Field::Cp, id, to));
    }
    let mut cna = Panel::new("Normal-force slope CNα", "/rad").value_unit("/rad");
    let mut cmq = Panel::new("Pitch damping Cmq", "/rad").value_unit("/rad").hline(HLine::dashed(0.0, "0", SeriesColor::Muted));
    for (i, run, points) in &runs {
        let cna_line = Series::new(if single { label3d(out, "CNα") } else { run.name.clone() }, curve(points, |p| p.cn_alpha));
        let cmq_line = Series::new(if single { "Cmq".to_string() } else { run.name.clone() }, curve(points, |p| p.cmq));
        cna = cna.with(if single { cna_line } else { cna_line.color(config_color(*i)) });
        cmq = cmq.with(if single { cmq_line } else { cmq_line.color(config_color(*i)) });
    }
    #[cfg(feature = "cfd")]
    if out.cfd.as_ref().and_then(|c| c.lift.as_ref()).is_some_and(|l| l.bands) {
        if let Some((_, _, points)) = runs.last() {
            let bound = |hi: bool| {
                curve(points, |p| {
                    let b = bowshock_cfd::uncertainty::cn_alpha_band(p.mach);
                    p.cn_alpha * if hi { 1.0 + b.high } else { 1.0 - b.low }
                })
            };
            cna = cna
                .with(Series::new("CNα low", bound(false)).color(SeriesColor::Muted).style(LineStyle::Dashed))
                .with(Series::new("CNα high", bound(true)).color(SeriesColor::Muted).style(LineStyle::Dashed));
        }
    }
    group = group.panel(cna).panel(cmq);
    group.x_range = Some(out.conditions.mach);
    group
}

/// The family of curves of the Altitude analysis, one per altitude, for the active configuration: Cd power-off, Cd power-on (when its first stage has a motor),
/// `CNα` and the CP station. The colour runs along [`SeriesColor::Ramp`] with the altitude, the launch site dashed.
fn altitude(out: &Output, units: UnitSystem, primary: ConfigId) -> PlotGroup {
    let len = unit(Quantity::Length, units);
    let run = active_run(out, primary);
    let curves: &[AltitudeCurve] = match run.map(|r| &r.data) {
        Some(Data::Altitude(c)) => c,
        _ => &[],
    };
    let of = run.filter(|_| out.runs.len() > 1).map_or_else(String::new, |r| format!(" · {}", r.name));
    let mut off = Panel::new("Drag coefficient Cd", format!("power-off{of}")).weight(1.4).zero_based();
    let mut on = Panel::new("Cd with the motor burning", format!("average thrust{of}")).zero_based();
    let mut cna = Panel::new("Normal force slope CNα", format!("/rad{of}")).value_unit("/rad");
    let mut xcp = Panel::new("Centre of pressure", format!("{} from tip{of}", len.symbol)).value_unit(len.symbol);
    let n = curves.len() as u8;
    for (k, c) in curves.iter().enumerate() {
        let (name, color) = (altitude_label(c, units), SeriesColor::Ramp(k as u8, n));
        let style = if c.site { LineStyle::Dashed } else { LineStyle::Solid };
        let line = |points: Vec<(f64, f64)>| Series::new(name.clone(), points).color(color).style(style);
        off.series.push(line(curve(&c.points, |p| p.drag.total)));
        if let Some(v) = &c.cd_power_on {
            on.series.push(line(c.points.iter().zip(v).map(|(p, cd)| (p.mach, *cd)).collect()));
        }
        cna.series.push(line(curve(&c.points, |p| p.cn_alpha)));
        xcp.series.push(line(curve(&c.points, |p| p.cp / len.to_si)));
    }
    let mut group = PlotGroup::new(Axis::mach()).panel(off);
    if !on.series.is_empty() {
        group = group.panel(on);
    }
    group = group.panel(cna).panel(xcp);
    group.x_range = Some(out.conditions.mach);
    group
}

fn drag(out: &Output, overlay: Option<&Overlay>, primary: ConfigId, hidden: &HashSet<ConfigId>) -> PlotGroup {
    let single = out.runs.len() == 1;
    let runs = order_runs(mach_runs(out), primary, hidden);
    let active = runs.len().saturating_sub(1);
    // The shares are the active (or soloed) configuration's, like the stack above them.
    let shares_of = match runs.get(active) {
        Some((_, run, _)) if !single => format!("% of total · {}", run.name),
        _ => "% of total".to_string(),
    };
    let mut shares = Panel::new("Share of drag", shares_of).value_unit("%").zero_based();
    if let Some((_, _, points)) = runs.get(active) {
        let show_other = other_visible(points);
        let part = |i: usize| move |p: &MachPoint| 100.0 * drag_parts(&p.drag, show_other)[i] / p.drag.total.max(1e-12);
        for (i, (name, color)) in DRAG_PARTS.iter().enumerate() {
            shares.series.push(Series::new(*name, curve(points, part(i))).color(*color));
        }
        if show_other {
            shares.series.push(Series::new("Other", curve(points, |p| 100.0 * p.drag.protuberances / p.drag.total.max(1e-12))).color(SeriesColor::Muted));
        }
    }
    let id = |x: f64| x;
    let cd = overlaid(cd_panel(&runs, active, single).weight(1.6), overlay, Analysis::Drag, Field::Cd, id, id);
    let mut group = PlotGroup::new(Axis::mach()).panel(cd).panel(shares);
    group.x_range = Some(out.conditions.mach);
    group
}

fn stability(out: &Output, units: UnitSystem, overlay: Option<&Overlay>, primary: ConfigId, cpcg_on: bool, hidden: &HashSet<ConfigId>) -> PlotGroup {
    let len = unit(Quantity::Length, units);
    let to = |m: f64| m / len.to_si;
    let single = out.runs.len() == 1;
    let alpha_runs: Vec<(usize, &Run, &[AlphaPoint])> =
        out.runs.iter().enumerate().filter_map(|(i, r)| if let Data::Alpha(p) = &r.data { Some((i, r, p.as_slice())) } else { None }).collect();
    let alpha_runs = order_runs(alpha_runs, primary, hidden);
    let deg = |p: &AlphaPoint, y: f64| (p.alpha.to_degrees(), y);

    let mut margin = Vec::new();
    let mut cn = Panel::new("Normal force CN", "");
    let mut cm = Panel::new("Pitching moment Cm", "").hline(HLine::dashed(0.0, "0", SeriesColor::Muted));
    let mut cpcg = Panel::new("CP and CG", format!("{} from tip", len.symbol)).value_unit(len.symbol);
    if let Some((_, _, points)) = alpha_runs.last() {
        cpcg = cpcg.with(Series::new(label3d(out, "CP"), points.iter().map(|p| deg(p, to(p.cp))).collect()).color(SeriesColor::Cp));
    }
    let short = short_names(&out.runs.iter().map(|r| r.name.as_str()).collect::<Vec<_>>());
    for (i, run, points) in &alpha_runs {
        let color = config_color(*i);
        let cg = to(run.cg(out.conditions.burnout));
        let m: Vec<_> = points.iter().map(|p| deg(p, p.margin_cal)).collect();
        let cn_pts: Vec<_> = points.iter().map(|p| deg(p, p.cn)).collect();
        let cm_pts: Vec<_> = points.iter().map(|p| deg(p, -p.cn * p.margin_cal)).collect();
        if single {
            margin.push(Series::new(label3d(out, "Margin"), m));
            cn = cn.with(Series::new("CN", cn_pts));
            cm = cm.with(Series::new("Cm", cm_pts));
        } else {
            margin.push(Series::new(run.name.clone(), m).color(color));
            cn = cn.with(Series::new(run.name.clone(), cn_pts).color(color));
            cm = cm.with(Series::new(run.name.clone(), cm_pts).color(color));
        }
        let name = if single { "CG".to_string() } else { format!("CG · {}", short[*i]) };
        cpcg = cpcg.with(Series::new(name, points.iter().map(|p| deg(p, cg)).collect()).color(if single { SeriesColor::Cg } else { color }));
    }
    let axis = Axis { label: "Angle of attack".into(), unit: "°".into(), prefix: "α ".into(), decimals: 1 };
    let a = Analysis::Stability;
    let (deg, id) = (f64::to_degrees, |y: f64| y);
    let mut group = PlotGroup::new(axis).panel(overlaid(margin_panel(margin, out.bands), overlay, a, Field::Margin, deg, id));
    if cpcg_on {
        group = group.panel(overlaid(cpcg, overlay, a, Field::Cp, deg, to));
    }
    group = group.panel(overlaid(cn, overlay, a, Field::Cn, deg, id)).panel(cm);
    group.x_range = Some((0.0, out.conditions.alpha_max.to_degrees()));
    group
}

/// The highest margin the margin panel draws (a rocket nearly at rest has an unbounded one).
const MARGIN_CAP: f64 = 5.0;

fn flutter(out: &Output, units: UnitSystem, primary: ConfigId, flutter_min: Option<f64>, hidden: &HashSet<ConfigId>) -> PlotGroup {
    let vel = unit(Quantity::Velocity, units);
    let single = out.runs.len() == 1;
    let mut speed = Panel::new("Speed and flutter speed", vel.symbol).value_unit(vel.symbol).zero_based();
    let mut margin = Panel::new("Flutter margin", "flutter speed ÷ speed").value_unit("×");
    if let Some(min) = flutter_min {
        margin = margin.hline(HLine::dashed(min, format!("min {min:.2}×"), SeriesColor::Warn));
    }
    let runs: Vec<_> = out.runs.iter().enumerate().filter_map(|(i, r)| if let Data::Flutter(Some(f)) = &r.data { Some((i, r, f)) } else { None }).collect();
    let runs = order_runs(runs, primary, hidden);
    let mut group_events = Vec::new();
    let mut end: f64 = 0.0;
    for (i, run, f) in runs {
        let points = &f.trace.points;
        let color = if single { SeriesColor::Ink } else { config_color(i) };
        let vf: Vec<(f64, f64)> = points.iter().map(|p| (p.t, p.flutter_velocity / vel.to_si)).collect();
        let v: Vec<(f64, f64)> = points.iter().map(|p| (p.t, p.speed / vel.to_si)).collect();
        end = end.max(points.last().map_or(0.0, |p| p.t));
        if single {
            // The gap between the two speeds, shaded: green where the fins have room, red where the rocket is faster than the
            // estimated flutter speed. Layer one (the lower of the two) is invisible; the gap layers stack on it.
            let low: Vec<(f64, f64)> = vf.iter().zip(&v).map(|(a, b)| (a.0, a.1.min(b.1))).collect();
            let room: Vec<(f64, f64)> = vf.iter().zip(&v).map(|(a, b)| (a.0, (a.1 - b.1).max(0.0))).collect();
            let over: Vec<(f64, f64)> = vf.iter().zip(&v).map(|(a, b)| (a.0, (b.1 - a.1).max(0.0))).collect();
            let layer = |name: &str, pts: Vec<(f64, f64)>, color: SeriesColor, alpha: f32| {
                let mut s = Series::new(name, pts).color(color);
                s.fill = Some(StackedFill { alpha });
                s
            };
            speed = speed.with(layer("Lower of the two", low, SeriesColor::Muted, 0.0)).with(layer("Room", room, SeriesColor::Ok, 0.22)).with(layer(
                "Over",
                over,
                SeriesColor::Err,
                0.4,
            ));
            speed = speed.with(Series::new("Flutter speed", vf).color(SeriesColor::Ok)).with(Series::new("Rocket speed", v).color(SeriesColor::Ink));
            // Mach 1.5, where Martin's data end, at the air of each sample.
            let mach: Vec<(f64, f64)> = points.iter().map(|p| (p.t, 1.5 * f.trace.atmosphere.at_agl(p.altitude).speed_of_sound / vel.to_si)).collect();
            speed = speed.with(Series::new("Mach 1.5", mach).color(SeriesColor::Warn).style(LineStyle::Dashed));
            // The one marker of the lowest margin; its number is the panel's.
            group_events.push(EventMark::new(f.trace.worst().t, "Min").role(EventRole::Highlight));
        } else {
            speed = speed.with(Series::new(format!("{} flutter", run.name), vf).color(color));
            speed = speed.with(Series::new(format!("{} speed", run.name), v).color(color).style(LineStyle::Dashed));
        }
        let capped: Vec<(f64, f64)> = points.iter().filter(|p| p.margin().is_finite()).map(|p| (p.t, p.margin().min(MARGIN_CAP))).collect();
        margin = margin.with(Series::new(run.name.clone(), capped).color(color));
    }
    let axis = Axis { label: "Time".into(), unit: "s".into(), prefix: String::new(), decimals: 1 };
    let mut group = PlotGroup::new(axis).panel(speed).panel(margin);
    group.events = group_events;
    if end > 0.0 {
        group.x_range = Some((0.0, end));
    }
    group
}

fn dispersion(out: &Output, units: UnitSystem, primary: ConfigId, hidden: &HashSet<ConfigId>) -> (PlotGroup, GroundTrack) {
    let len = unit(Quantity::Altitude, units);
    let mut tracks = Vec::new();
    let disp_runs: Vec<_> =
        out.runs.iter().enumerate().filter_map(|(i, r)| if let Data::Dispersion(Some(d)) = &r.data { Some((i, r, d)) } else { None }).collect();
    let spreads: Vec<(f64, f64)> =
        disp_runs.iter().map(|(_, _, d)| d.apogees.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &a| (lo.min(a), hi.max(a)))).collect();
    let (lo, hi) = spreads.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &(a, b)| (lo.min(a), hi.max(b)));
    // One bin width and one set of edges whatever is drawn: the narrowest configuration's range over [`BINS`], so a configuration
    // alone and the same one beside another are binned alike and the lines can be compared.
    let narrowest = spreads.iter().map(|&(a, b)| b - a).filter(|w| *w > 0.0).fold(f64::INFINITY, f64::min);
    let width = if narrowest.is_finite() { narrowest / BINS as f64 } else { 1.0 };
    let bins = if hi > lo { ((hi - lo) / width).floor() as usize + 1 } else { 1 };

    let mut hist = Panel::new("Apogee", "runs per bin").value_unit("runs").zero_based();
    for (i, run, d) in order_runs(disp_runs, primary, hidden) {
        let color = config_color(i);
        let points = d.nominal.iter().map(|&(t, east, north, alt)| TrackPoint { t, east, north, alt }).collect();
        tracks.push(Track::new(color, points).with_scatter(d.landings.iter().map(|l| (l[0], l[1])).collect()));
        // Each other piece (a dropped stage, a released body): its nominal track dashed from the separation, its landing a hollow
        // square labelled with its name, and its own scatter and ellipse, in the configuration's colour.
        let of = tracks.len() - 1;
        for b in &d.bodies {
            let points = b.nominal.iter().map(|&(t, east, north, alt)| TrackPoint { t, east, north, alt }).collect();
            tracks.push(Track::dropped(color, points, b.name.clone(), of).with_scatter(b.landings.iter().map(|l| (l[0], l[1])).collect()));
        }

        // A frequency polygon: the count of each bin at its centre, closed to zero one bin beyond either end.
        let mut counts = vec![0usize; bins];
        for &a in &d.apogees {
            counts[(((a - lo) / width) as usize).min(bins - 1)] += 1;
        }
        let mut pts = vec![((lo - 0.5 * width) / len.to_si, 0.0)];
        pts.extend(counts.iter().enumerate().map(|(k, &c)| ((lo + (k as f64 + 0.5) * width) / len.to_si, c as f64)));
        pts.push(((lo + (bins as f64 + 0.5) * width) / len.to_si, 0.0));
        hist = hist.with(Series::new(run.name.clone(), pts).color(color));
    }
    let axis = Axis { label: "Apogee altitude".into(), unit: len.symbol.into(), prefix: String::new(), decimals: 0 };
    let group = PlotGroup::new(axis).panel(hist);
    // The wind is a Conditions field ("Mean wind"); the map does not repeat it.
    (group, GroundTrack { tracks, wind: None, field_radius: None, units })
}

#[cfg(test)]
mod tests;
