//! Plot data of the Analyze screen: turns an [`Output`] into the linked [`PlotGroup`] of its analysis (and the ground track
//! and apogee histogram of the Monte Carlo). All y values are converted to the display unit here, so everything below the
//! view stays SI; [`Scale`] converts the plots' x back.
//!
//! The plots carry no numbers and no names: hovering draws the guide line and a dot on each curve, the values are the At cursor panel's,
//! and its rows (with a colour square) are the legend. What a curve or a dashed line is, where the panel cannot say, is [`Built::help`].

use bowshock_model::{ConfigId, StabilityBands};
use bowshock_sim::{AlphaPoint, MachPoint};

use super::overlay::{Field, Overlay};
use super::readout::{active_run, config_color, drag_parts, other_visible, DRAG_PARTS};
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

/// Everything the centre column draws.
#[derive(Debug, Clone)]
pub struct Built {
    /// The linked plots (for the Monte Carlo: the apogee histogram).
    pub group: PlotGroup,
    /// The landing scatter, for the Monte Carlo.
    pub ground: Option<GroundTrack>,
    /// x conversion.
    pub scale: Scale,
    /// What the shaded stretch at the right of the plots is (`beyond the flight · M 0.53`), said once above them, not on the plots.
    pub beyond: Option<String>,
    /// What the plots do not say themselves, one sentence a line: the dashed reference lines, the colours of the flutter plot.
    pub help: Vec<String>,
}

fn unit(q: Quantity, units: UnitSystem) -> &'static Unit {
    q.unit_for(units)
}

/// Builds the plots of `out` for `units`, with the comparison `overlay` drawn dashed where it has the quantity. `active` is
/// the document's active configuration: the Cd panels stack its drag by source whatever else is drawn. `cpcg` adds the CP and CG
/// curves to the margin plots (the margin is their difference, so they are an overlay, off until asked for).
pub fn build(out: &Output, units: UnitSystem, overlay: Option<&Overlay>, active: ConfigId, cpcg: bool, flutter_min: Option<f64>) -> Built {
    let (mut group, ground, scale) = match out.analysis {
        Analysis::Aerodynamics => (aero(out, units, overlay, active, cpcg), None, Scale { x_si: 1.0 }),
        Analysis::Drag => (drag(out, overlay, active), None, Scale { x_si: 1.0 }),
        Analysis::Altitude => (altitude(out, units, active), None, Scale { x_si: 1.0 }),
        Analysis::Stability => (stability(out, units, overlay, cpcg), None, Scale { x_si: std::f64::consts::PI / 180.0 }),
        Analysis::Flutter => (flutter(out, units, flutter_min), None, Scale { x_si: 1.0 }),
        // The optimiser has no plot (it is parked; see `compute::Analysis::Optimize`).
        Analysis::Optimize => (PlotGroup::new(Axis::mach()), None, Scale { x_si: 1.0 }),
        Analysis::Dispersion => {
            let (hist, ground) = dispersion(out, units);
            (hist, Some(ground), Scale { x_si: unit(Quantity::Altitude, units).to_si })
        }
    };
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
            let from_3d = out.lift_3d() && matches!(panel.title.as_str(), "Static margin" | "CP and CG" | "Normal force CN");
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
        let flown = out.runs.iter().filter_map(|r| r.max_mach).fold(f64::NEG_INFINITY, f64::max);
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
    Built { group, ground, scale, beyond, help: help(out, flutter_min) }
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
        Analysis::Dispersion => vec!["Each line counts the runs whose apogee falls in a bin, one line per configuration, on the same bins.".to_string()],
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
    let mut panel =
        Panel::new("Static margin", "cal").hline(HLine::dashed(bands.over, "", SeriesColor::Warn)).hline(HLine::dashed(bands.stable, "", SeriesColor::Ok));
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

/// The Cd panel of the Drag breakdown: the active configuration's drag stacked by source (`active` indexes `runs`) with its total as
/// an `ink` line on top, whatever else is drawn. Every other configuration is its total Cd as a dashed line in its own colour (the
/// one of its margin and CP lines); they are added over the stack and never replace it.
fn cd_panel(runs: &[(usize, &Run, &[MachPoint])], active: usize) -> Panel {
    let Some((_, run, points)) = runs.get(active) else { return Panel::new("Drag coefficient Cd", "") };
    let subtitle = if runs.len() == 1 { "stacked by source".to_string() } else { format!("stacked by source · {}", run.name) };
    let mut panel = Panel::new("Drag coefficient Cd", subtitle).weight(1.4);
    let layers = stacked(points);
    panel.series = layers;
    panel.series.push(Series::new("Cd", curve(points, |p| p.drag.total)));
    for (i, run, points) in runs.iter().enumerate().filter_map(|(k, r)| (k != active).then_some(r)) {
        panel.series.push(Series::new(run.name.clone(), curve(points, |p| p.drag.total)).color(config_color(*i)).style(LineStyle::Dashed));
    }
    panel
}

/// The Cd panel of Aerodynamics: the total Cd, a line per configuration. The sources are the Drag breakdown's (one home).
fn cd_total_panel(runs: &[(usize, &Run, &[MachPoint])]) -> Panel {
    let single = runs.len() == 1;
    let mut panel = Panel::new("Drag coefficient Cd", "").weight(1.4).zero_based();
    for (i, run, points) in runs {
        let line = Series::new(if single { "Cd".to_string() } else { run.name.clone() }, curve(points, |p| p.drag.total));
        panel = panel.with(if single { line } else { line.color(config_color(*i)) });
    }
    panel
}

/// Where the active configuration's run is in `runs` (the first when it is not among them).
fn active_index(runs: &[(usize, &Run, &[MachPoint])], active: ConfigId) -> usize {
    runs.iter().position(|(_, r, _)| r.id == active).unwrap_or(0)
}

fn aero(out: &Output, units: UnitSystem, overlay: Option<&Overlay>, active: ConfigId, cpcg: bool) -> PlotGroup {
    let runs = mach_runs(out);
    let active = active_index(&runs, active);
    let len = unit(Quantity::Length, units);
    let to = |m: f64| m / len.to_si;
    let single = runs.len() == 1;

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
        if let Some((_, first, p)) = runs.get(active) {
            cpcg.series.push(Series::new(label3d(out, "CP"), curve(p, |p| to(p.cp))).color(SeriesColor::Cp));
            if single {
                // The CG the margin uses (the Conditions' "CG for margin").
                let cg = to(first.cg(burnout));
                cpcg.series.push(Series::new("CG", p.iter().map(|q| (q.mach, cg)).collect()).color(SeriesColor::Cg));
            } else {
                let short = short_names(&runs.iter().map(|(_, r, _)| r.name.as_str()).collect::<Vec<_>>());
                for ((i, run, q), short) in runs.iter().zip(&short) {
                    let pts = q.iter().map(|m| (m.mach, to(run.cg(burnout)))).collect::<Vec<_>>();
                    cpcg.series.push(Series::new(format!("CG · {short}"), pts).color(config_color(*i)));
                }
            }
        }
        group = group.panel(overlaid(cpcg, overlay, a, Field::Cp, id, to));
    }
    group = group.panel(overlaid(cd_total_panel(&runs), overlay, a, Field::Cd, id, id));
    group.x_range = Some(out.conditions.mach);
    group
}

/// The family of curves of the Altitude analysis, one per altitude, for the active configuration: Cd power-off, Cd power-on (when its first stage has a motor),
/// `CNα` and the CP station. The colour runs along [`SeriesColor::Ramp`] with the altitude, the launch site dashed.
fn altitude(out: &Output, units: UnitSystem, active: ConfigId) -> PlotGroup {
    let len = unit(Quantity::Length, units);
    let run = active_run(out, active);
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

fn drag(out: &Output, overlay: Option<&Overlay>, active: ConfigId) -> PlotGroup {
    let runs = mach_runs(out);
    let active = active_index(&runs, active);
    // The shares are the active configuration's, like the stack above them: the other configurations only add their totals.
    let shares_of = match runs.get(active) {
        Some((_, run, _)) if runs.len() > 1 => format!("% of total · {}", run.name),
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
    let cd = overlaid(cd_panel(&runs, active).weight(1.6), overlay, Analysis::Drag, Field::Cd, id, id);
    let mut group = PlotGroup::new(Axis::mach()).panel(cd).panel(shares);
    group.x_range = Some(out.conditions.mach);
    group
}

fn stability(out: &Output, units: UnitSystem, overlay: Option<&Overlay>, cpcg_on: bool) -> PlotGroup {
    let len = unit(Quantity::Length, units);
    let to = |m: f64| m / len.to_si;
    let single = out.runs.len() == 1;
    let alpha_runs: Vec<(usize, &Run, &[AlphaPoint])> =
        out.runs.iter().enumerate().filter_map(|(i, r)| if let Data::Alpha(p) = &r.data { Some((i, r, p.as_slice())) } else { None }).collect();
    let deg = |p: &AlphaPoint, y: f64| (p.alpha.to_degrees(), y);

    let mut margin = Vec::new();
    let mut cn = Panel::new("Normal force CN", "");
    let mut cpcg = Panel::new("CP and CG", format!("{} from tip", len.symbol)).value_unit(len.symbol);
    let short = short_names(&alpha_runs.iter().map(|(_, r, _)| r.name.as_str()).collect::<Vec<_>>());
    for ((i, run, points), short) in alpha_runs.iter().zip(&short) {
        let color = config_color(*i);
        let cg = to(run.cg(out.conditions.burnout));
        let m: Vec<_> = points.iter().map(|p| deg(p, p.margin_cal)).collect();
        let cn_pts: Vec<_> = points.iter().map(|p| deg(p, p.cn)).collect();
        if single {
            margin.push(Series::new(label3d(out, "Margin"), m));
            cn = cn.with(Series::new("CN", cn_pts));
        } else {
            margin.push(Series::new(run.name.clone(), m).color(color));
            cn = cn.with(Series::new(run.name.clone(), cn_pts).color(color));
        }
        if *i == 0 {
            cpcg = cpcg.with(Series::new(label3d(out, "CP"), points.iter().map(|p| deg(p, to(p.cp))).collect()).color(SeriesColor::Cp));
        }
        let name = if single { "CG".to_string() } else { format!("CG · {short}") };
        cpcg = cpcg.with(Series::new(name, points.iter().map(|p| deg(p, cg)).collect()).color(if single { SeriesColor::Cg } else { color }));
    }
    let axis = Axis { label: "Angle of attack".into(), unit: "°".into(), prefix: "α ".into(), decimals: 1 };
    let a = Analysis::Stability;
    let (deg, id) = (f64::to_degrees, |y: f64| y);
    let mut group = PlotGroup::new(axis).panel(overlaid(margin_panel(margin, out.bands), overlay, a, Field::Margin, deg, id));
    if cpcg_on {
        group = group.panel(overlaid(cpcg, overlay, a, Field::Cp, deg, to));
    }
    group = group.panel(overlaid(cn, overlay, a, Field::Cn, deg, id));
    group.x_range = Some((0.0, out.conditions.alpha_max.to_degrees()));
    group
}

/// The highest margin the margin panel draws (a rocket nearly at rest has an unbounded one).
const MARGIN_CAP: f64 = 5.0;

fn flutter(out: &Output, units: UnitSystem, flutter_min: Option<f64>) -> PlotGroup {
    let vel = unit(Quantity::Velocity, units);
    let single = out.runs.len() == 1;
    let mut speed = Panel::new("Speed and flutter speed", vel.symbol).value_unit(vel.symbol);
    let mut margin = Panel::new("Flutter margin", "flutter speed ÷ speed").value_unit("×");
    if let Some(min) = flutter_min {
        margin = margin.hline(HLine::dashed(min, "", SeriesColor::Warn));
    }
    let mut group_events = Vec::new();
    let mut end: f64 = 0.0;
    for (i, run) in out.runs.iter().enumerate() {
        let Data::Flutter(Some(f)) = &run.data else { continue };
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

fn dispersion(out: &Output, units: UnitSystem) -> (PlotGroup, GroundTrack) {
    let len = unit(Quantity::Altitude, units);
    let mut tracks = Vec::new();
    let spreads: Vec<(f64, f64)> = out
        .runs
        .iter()
        .filter_map(|r| {
            if let Data::Dispersion(Some(d)) = &r.data {
                Some(d.apogees.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &a| (lo.min(a), hi.max(a))))
            } else {
                None
            }
        })
        .collect();
    let (lo, hi) = spreads.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &(a, b)| (lo.min(a), hi.max(b)));
    // One bin width and one set of edges whatever is drawn: the narrowest configuration's range over [`BINS`], so a configuration
    // alone and the same one beside another are binned alike and the lines can be compared.
    let narrowest = spreads.iter().map(|&(a, b)| b - a).filter(|w| *w > 0.0).fold(f64::INFINITY, f64::min);
    let width = if narrowest.is_finite() { narrowest / BINS as f64 } else { 1.0 };
    let bins = if hi > lo { ((hi - lo) / width).floor() as usize + 1 } else { 1 };

    let mut hist = Panel::new("Apogee", "runs per bin").value_unit("runs").zero_based();
    for (i, run) in out.runs.iter().enumerate() {
        let Data::Dispersion(Some(d)) = &run.data else { continue };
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
mod tests {
    use super::super::overlay::Sample;
    use super::*;
    use bowshock_app_core::aero::{compute, jobs, Conditions, Method, Request};
    use bowshock_model::Rocket;
    use bowshock_motors::MotorDb;
    use bowshock_sim::from_model::Phase;

    const NAMES: [&str; 4] = ["Alpha", "Bravo", "Charlie", "Delta"];

    /// The example with `configs` configurations named [`NAMES`] (copies of the first), the first active.
    fn example(configs: usize) -> Rocket {
        let mut rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        for _ in 1..configs {
            rocket.duplicate_configuration(rocket.active_config_id());
        }
        let ids: Vec<_> = rocket.configurations().iter().map(|c| c.id).collect();
        for (id, name) in ids.into_iter().zip(NAMES) {
            rocket.rename_configuration(id, name);
        }
        rocket
    }

    /// The plots of `analysis` for `rocket` (Extended method), the way the screen builds them.
    fn plots_of(rocket: &Rocket, analysis: Analysis, overlay: Option<&Overlay>) -> Built {
        plots_in(rocket, analysis, overlay, false)
    }

    /// [`plots_of`] with the CP and CG overlay on or off.
    fn plots_in(rocket: &Rocket, analysis: Analysis, overlay: Option<&Overlay>, cpcg: bool) -> Built {
        let (jobs, _) = jobs(rocket, &MotorDb::bundled(), Phase::Full).unwrap();
        let bands = rocket.stability_bands();
        let out = compute(&Request {
            analysis,
            method: Method::Extended,
            conditions: Conditions { runs: 8, ..Conditions::default() },
            jobs,
            bands,
            #[cfg(feature = "cfd")]
            cfd: None,
            #[cfg(feature = "cfd")]
            drag_tables: Vec::new(),
        });
        build(&out, UnitSystem::MM_G_S, overlay, rocket.active_config_id(), cpcg, Some(1.25))
    }

    fn built(analysis: Analysis, configs: usize) -> Built {
        plots_of(&example(configs), analysis, None)
    }

    /// An overlay of a made-up Cd (what an imported OpenRocket / RASAero file gives).
    fn imported_overlay() -> Overlay {
        let s = |x: f64, cd: f64| Sample { x, margin: Some(2.0), cp: Some(0.8), cd: Some(cd), cn_alpha: None, cn: None };
        Overlay { label: "OpenRocket".into(), mach: vec![s(0.1, 0.55), s(1.0, 0.7), s(3.0, 0.5)], alpha: Vec::new() }
    }

    /// The kit's stack: skin friction, pressure, base and fins as filled layers that add up to the total line on top, none empty.
    fn assert_stack(panel: &Panel) {
        let layers: Vec<&Series> = panel.series.iter().filter(|s| s.fill.is_some()).collect();
        let names: Vec<&str> = layers.iter().map(|s| s.name.as_str()).collect();
        assert!(names.len() >= 4 && names[..4] == ["Skin friction", "Pressure", "Base", "Fins"], "stacked layers: {names:?}");
        assert!(panel.is_stacked());
        for layer in &layers {
            assert!(layer.points.iter().any(|p| p.1 > 0.0), "{} is empty", layer.name);
        }
        let total = panel.series.iter().find(|s| s.name == "Cd").expect("the total line");
        assert_eq!(panel.series.iter().position(|s| s.name == "Cd"), Some(layers.len()), "the total follows the layers");
        for (k, &(mach, cd)) in total.points.iter().enumerate() {
            let sum: f64 = layers.iter().map(|s| s.points[k].1).sum();
            assert!((sum - cd).abs() < 1e-9, "the layers add up to the total at M {mach}: {sum} vs {cd}");
        }
    }

    /// The Cd panel of `b` (first of the Drag breakdown, last of Aerodynamics).
    fn cd_panel_of(b: &Built) -> &Panel {
        b.group.panels.iter().find(|p| p.title == "Drag coefficient Cd").expect("a Cd panel")
    }

    /// The lines drawn over the stack (everything that is neither a layer nor the total).
    fn lines_over(panel: &Panel) -> Vec<&Series> {
        panel.series.iter().filter(|s| s.fill.is_none() && s.name != "Cd").collect()
    }

    #[test]
    fn short_names_use_the_last_stage_unless_that_is_ambiguous() {
        assert_eq!(short_names(&["O5500X-PS → M1939W", "O5500X-PS → M1800FJ"]), ["M1939W", "M1800FJ"]);
        assert_eq!(short_names(&["A → M1", "B → M1"]), ["A → M1", "B → M1"]);
        assert_eq!(short_names(&["Windy day"]), ["Windy day"]);
    }

    #[test]
    fn aerodynamics_is_the_margin_and_the_total_drag_with_the_cp_and_cg_as_an_overlay() {
        let b = built(Analysis::Aerodynamics, 1);
        let titles: Vec<&str> = b.group.panels.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(titles, ["Static margin", "Drag coefficient Cd"]);
        assert_eq!(b.group.panels[0].hlines.len(), 2);
        // The sources are the Drag breakdown's: here the total is one line.
        assert!(!b.group.panels[1].is_stacked());
        assert_eq!(b.group.panels[1].series.len(), 1);
        let with = plots_in(&example(1), Analysis::Aerodynamics, None, true);
        let titles: Vec<&str> = with.group.panels.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(titles, ["Static margin", "CP and CG", "Drag coefficient Cd"]);
    }

    #[test]
    fn altitude_is_a_family_of_curves_per_quantity_in_ramp_colours_of_the_active_configuration() {
        let b = built(Analysis::Altitude, 3);
        let titles: Vec<&str> = b.group.panels.iter().map(|p| p.title.as_str()).collect();
        assert_eq!(titles, ["Drag coefficient Cd", "Cd with the motor burning", "Normal force slope CNα", "Centre of pressure"]);
        for panel in &b.group.panels {
            let names: Vec<&str> = panel.series.iter().map(|s| s.name.as_str()).collect();
            assert_eq!(names, ["0 m", "3000 m", "6000 m", "9000 m", "12000 m"], "{}", panel.title);
            let colors: Vec<SeriesColor> = panel.series.iter().map(|s| s.color).collect();
            assert_eq!(colors, (0..5).map(|k| SeriesColor::Ramp(k, 5)).collect::<Vec<_>>());
            assert!(panel.unit.contains("Alpha"), "the active configuration is named: {}", panel.unit);
        }
    }

    #[test]
    fn several_configurations_get_a_line_each_in_the_margin_and_the_drag_and_no_legend_is_drawn() {
        for configs in [2, 3] {
            let b = built(Analysis::Aerodynamics, configs);
            for panel in &b.group.panels {
                assert_eq!(panel.series.len(), configs, "{}", panel.title);
                assert!(panel.legend.is_empty(), "the panel's rows are the legend");
            }
            let colors: Vec<SeriesColor> = b.group.panels[1].series.iter().map(|s| s.color).collect();
            assert_eq!(colors, (0..configs).map(config_color).collect::<Vec<_>>());
        }
    }

    #[test]
    fn the_plots_carry_no_numbers_and_no_names() {
        for analysis in [Analysis::Aerodynamics, Analysis::Drag, Analysis::Altitude, Analysis::Stability, Analysis::Flutter, Analysis::Dispersion] {
            for configs in [1, 3] {
                let b = built(analysis, configs);
                assert_eq!(b.group.right_margin, 0.0, "{analysis:?}");
                for panel in &b.group.panels {
                    assert_eq!(panel.tag, Tag::Off, "{analysis:?}: hover draws the guide line and dots only");
                    assert!(panel.legend.is_empty(), "{analysis:?}: the panel's rows are the legend");
                    assert!(panel.series.iter().all(|s| s.label.is_none()), "{analysis:?}: no end labels");
                    assert!(panel.hlines.iter().all(|l| l.label.is_empty()), "{analysis:?}: reference lines are described by the `?`");
                }
                assert!(b.group.beyond.as_ref().is_none_or(|(_, label)| label.is_empty()), "the shading is named once, above the plots");
            }
        }
    }

    #[test]
    fn the_stack_is_the_active_configurations_and_the_others_are_lines() {
        let mut rocket = example(3);
        let bravo = rocket.configurations()[1].id;
        rocket.select_configuration(bravo);
        let b = plots_of(&rocket, Analysis::Drag, None);
        let cd = cd_panel_of(&b);
        assert_stack(cd);
        assert!(cd.unit.contains("Bravo"), "{}", cd.unit);
        let others: Vec<&str> = lines_over(cd).iter().map(|s| s.name.as_str()).collect();
        assert_eq!(others, ["Alpha", "Charlie"]);
        // Each keeps the colour of its row in the panel (the configuration's place in the document, not in this panel).
        let colors: Vec<SeriesColor> = lines_over(cd).iter().map(|s| s.color).collect();
        assert_eq!(colors, [config_color(0), config_color(2)]);
    }

    #[test]
    fn the_drag_breakdown_stacks_the_active_configuration_whatever_the_count() {
        for configs in [1, 3] {
            let b = built(Analysis::Drag, configs);
            let titles: Vec<&str> = b.group.panels.iter().map(|p| p.title.as_str()).collect();
            assert_eq!(titles, ["Drag coefficient Cd", "Share of drag"], "{configs} configurations");
            assert_stack(&b.group.panels[0]);
            // The shares are the active configuration's four sources, never one line per configuration.
            let shares: Vec<&str> = b.group.panels[1].series.iter().map(|s| s.name.as_str()).collect();
            assert!(shares.len() >= 4 && shares[..4] == ["Skin friction", "Pressure", "Base", "Fins"], "{shares:?}");
        }
    }

    #[test]
    fn a_comparison_is_a_dashed_line_over_the_curves_never_instead_of_them() {
        let overlay = imported_overlay();
        for (configs, analysis) in [(1, Analysis::Aerodynamics), (1, Analysis::Drag), (3, Analysis::Aerodynamics), (3, Analysis::Drag)] {
            let b = plots_of(&example(configs), analysis, Some(&overlay));
            let cd = cd_panel_of(&b);
            if analysis == Analysis::Drag {
                assert_stack(cd);
            }
            let theirs =
                cd.series.iter().find(|s| s.name == "OpenRocket").unwrap_or_else(|| panic!("{configs} configurations, {analysis:?}: the comparison is drawn"));
            assert_eq!(theirs.style, LineStyle::Dashed);
            assert!(matches!(theirs.color, SeriesColor::Muted), "never a colour of the stack");
            assert_eq!(theirs.points.len(), 3);
            let ours = if analysis == Analysis::Drag { lines_over(cd).len() } else { cd.series.len() };
            assert_eq!(ours, if analysis == Analysis::Drag { configs } else { configs + 1 }, "{configs} configurations, {analysis:?}");
        }
    }

    #[test]
    fn an_imported_openrocket_design_has_the_stack_with_one_configuration_and_with_several() {
        let mut rocket = bowshock_model::ork::import(include_bytes!("../../../bowshock-model/tests/data/mini_two_stage.ork")).unwrap().rocket;
        // Both of the fixture's configurations fly catalogue motors; keep only the second for the one-configuration case.
        let flyable = rocket.configurations()[1].id;
        rocket.select_configuration(flyable);
        rocket.remove_configuration(rocket.configurations()[0].id).unwrap();
        let check = |rocket: &Rocket, flying: usize| {
            let b = plots_of(rocket, Analysis::Drag, None);
            let cd = cd_panel_of(&b);
            assert_stack(cd);
            assert_eq!(lines_over(cd).len(), flying - 1);
            assert_eq!(cd_panel_of(&plots_of(rocket, Analysis::Aerodynamics, None)).series.len(), flying);
        };
        check(&rocket, 1);
        // A design with several motor set-ups: copies of the flyable one.
        for _ in 0..2 {
            rocket.duplicate_configuration(flyable);
        }
        check(&rocket, 3);
    }

    #[test]
    fn cg_line_names_are_short_and_distinct() {
        let b = plots_in(&example(3), Analysis::Aerodynamics, None, true);
        let cg: Vec<&str> = b.group.panels[1].series.iter().filter(|s| s.name.starts_with("CG")).map(|s| s.name.as_str()).collect();
        assert_eq!(cg, ["CG · Alpha", "CG · Bravo", "CG · Charlie"]);
    }

    #[test]
    fn the_apogee_lines_of_every_configuration_share_one_set_of_bins() {
        let three = built(Analysis::Dispersion, 3);
        // Every line is on the same x grid: one bin width, one set of edges, whatever is drawn.
        let grid = |s: &Series| s.points.iter().map(|p| p.0).collect::<Vec<_>>();
        let series = &three.group.panels[0].series;
        assert!(series.iter().all(|s| grid(s) == grid(&series[0])));
        assert!(series.iter().all(|s| s.fill.is_none()), "one chart style for one configuration or several");
        assert!(three.ground.as_ref().is_some_and(|g| g.wind.is_none()), "the wind is a Conditions field");
    }

    #[test]
    fn other_analyses_build() {
        for a in [Analysis::Drag, Analysis::Stability, Analysis::Flutter, Analysis::Dispersion] {
            let b = built(a, 1);
            assert!(b.group.panels.iter().all(|p| !p.series.is_empty()), "{a:?}");
        }
        assert!(built(Analysis::Dispersion, 1).ground.is_some());
    }

    #[test]
    fn every_analysis_plot_names_its_x_axis_with_its_unit() {
        let titles: Vec<(Analysis, String)> = [Analysis::Aerodynamics, Analysis::Drag, Analysis::Stability, Analysis::Flutter, Analysis::Dispersion]
            .into_iter()
            .map(|a| (a, built(a, 1).group.x.title()))
            .collect();
        let t = |a: Analysis| titles.iter().find(|(x, _)| *x == a).unwrap().1.clone();
        assert_eq!(t(Analysis::Aerodynamics), "Mach number");
        assert_eq!(t(Analysis::Drag), "Mach number");
        assert_eq!(t(Analysis::Stability), "Angle of attack · °");
        assert_eq!(t(Analysis::Flutter), "Time · s");
        assert!(t(Analysis::Dispersion).starts_with("Apogee altitude · "), "{}", t(Analysis::Dispersion));
    }
}
