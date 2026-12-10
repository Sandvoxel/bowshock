//! The right panel's "values at cursor" as data: sections of rows built from an [`Output`], the cursor position and the
//! unit system, so the numbers can be tested without a UI. `view.rs` draws them.

use bowshock_model::{ConfigId, StabilityBands};
use bowshock_sim::flutter::FlutterWarning;
use bowshock_sim::MachPoint;

use super::overlay::{Field, Overlay};
use bowshock_app_core::aero::{alpha_at, altitude_label, mach_at, AltitudeCurve, Analysis, Data, Output, Run};
use bowshock_app_core::flutter::FlutterAnalysis;
use bowshock_ui::ui;
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::gauge::{Bands, Stability};
use bowshock_ui::widgets::glyph::Tone;
use bowshock_ui::widgets::plot::SeriesColor;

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
    fn none() -> Self {
        Readout { heading: "At cursor", cursor: String::new(), sections: Vec::new() }
    }
}

/// The colour of the `i`-th configuration (the four categorical slots, in order).
pub fn config_color(i: usize) -> SeriesColor {
    SeriesColor::Series(i.min(3) as u8 + 1)
}

/// The colour keys of a drag breakdown, in stacking order.
pub const DRAG_PARTS: [(&str, SeriesColor); 4] =
    [("Skin friction", SeriesColor::Series(1)), ("Pressure", SeriesColor::Series(2)), ("Base", SeriesColor::Series(3)), ("Fins", SeriesColor::Series(4))];

/// One plain sentence for a row label: what the quantity is and what moves it, shown as the row's tooltip (the drag sources'
/// sentences live here and nowhere else). `None` for labels that need no explanation (names of configurations, units).
pub fn help(label: &str) -> Option<&'static str> {
    #[cfg(feature = "cfd")]
    let label = label.strip_suffix(bowshock_app_core::cfd_wording::LIFT_LABEL).unwrap_or(label);
    Some(match label {
        "Skin friction" => "Air rubbing along every outer surface. Grows with wetted area and a rougher finish.",
        "Pressure" => "Drag from the nose and transitions pushing air aside; rises sharply near Mach 1 as shocks form. Includes lugs and rail buttons.",
        "Base" => "Low-pressure wake behind the blunt aft end. Smaller while the motor burns (the exhaust fills the wake).",
        "Fins" => "The fins' own skin friction plus leading- and trailing-edge pressure drag.",
        "Other" => "Launch lugs and rail buttons sticking out into the airflow.",
        #[cfg(feature = "cfd")]
        "Cd band" => "Where the true drag coefficient is expected, from the measured errors of the CFD solve against free flight and tunnel data (a smooth fully turbulent model reads high, the transonic fin drag rise reads low, a boattail or a friction-dominated body reads high subsonically; plus the stop rule, the grid and the wall temperature). It does not include lugs and rail buttons that are not meshed: one lug raised the apogee drag of a model-scale rocket by 16 % when it was measured.",
        #[cfg(feature = "cfd")]
        "Not meshed" => "Launch lugs and rail buttons are not meshed by the CFD solve; the table adds the build-up method's drag for them. One lug changed the apogee of a model-scale rocket by +16 % when it was measured, so a rocket with large buttons is outside the Cd band.",
        #[cfg(feature = "cfd")]
        "Margin lower bound" => "The static margin if the centre of pressure is as far forward as the CFD comparison with free flight and tunnels allows (0.3 caliber). The solve puts the subsonic centre of pressure aft and the normal-force slope up to 21 % high, so it can overstate stability: judge the rocket by this number.",
        #[cfg(feature = "cfd")]
        "CNα band" => "Where the true normal-force slope is expected: the grid (5 %) and the measured bias of the solve, which reads high subsonically (11-21 %) and by -1 to +13 % supersonically.",
        #[cfg(feature = "cfd")]
        "Boattail" => "A boattail makes the base-wake solve over-predict the pressure drag at subsonic Mach numbers (by up to 0.01-0.02 of the reference area at Mach 0.6, more toward 0.9): the drag may read high, and the band's lower side is wider.",
        "Total Cd" => "Total drag coefficient: drag force divided by dynamic pressure and reference area. Lower is better.",
        "Static margin" => {
            "Distance from the centre of gravity back to the centre of pressure, in body diameters (calibers). Above about 1 the rocket flies straight."
        }
        "CP" => "Centre of pressure: where the air's side force acts, measured from the nose tip. It must sit behind the CG.",
        "CG liftoff" => "Centre of gravity from the nose tip with the motors loaded.",
        "CG burnout" => "Centre of gravity from the nose tip once the motors have burned out.",
        "CNα" => "How much side force the rocket makes per radian of angle of attack; higher = stronger restoring push.",
        "Min margin" => "The least stable point of the range, and the Mach (or angle) where it happens. The summary of the section turns amber or red when it is marginal, unstable or over-stable.",
        "In flight" => "The Mach numbers this configuration's nominal flight reaches: the worst case is judged only there (the plots shade the rest).",
        "Sweep" => "The whole range of the sweep: the rocket's flight does not reach a Mach beyond it, so all of it counts.",
        "Nominal flight" => "Where the flight with every input at its stated value lands: the distance and bearing the map labels. The mean of the runs lies elsewhere because the spreads are not symmetric.",
        "Max margin" => "The most stable point of the sweep. Above about 3 calibers the rocket may weathercock into the wind.",
        "Peak Cd" => "The highest drag coefficient of the sweep, usually just above Mach 1 where the transonic drag rise peaks.",
        "Normal force CN" => "Side-force coefficient at this angle of attack (CNα times the angle, plus body lift).",
        "Peak CN" => "The largest side-force coefficient of the sweep, at the largest angle.",
        "Lowest margin" => {
            "Flutter speed divided by the rocket's speed, at the worst moment of the flight up to apogee. 1.0 is the estimated flutter onset; keep it above the minimum in Preferences > Checks."
        }
        "Margin here" => "Flutter speed divided by the rocket's speed at the cursor.",
        "Flutter speed V_f" => "The speed at which the estimate says the fin starts to flutter, in the air at that moment (it rises as the air thins).",
        "Rocket speed V" => "The rocket's speed through the air.",
        "Aspect ratio AR" => "Span squared over the area of one fin panel. Slender fins flutter at lower speeds.",
        "Taper ratio λ" => "Tip chord over root chord.",
        "Thickness t" => "The mean thickness of the fin section (a rounded or airfoil edge removes some of the plate's thickness).",
        "Thickness ratio t/c" => "Thickness over root chord: flutter speed grows with its 1.5 power, so thickness is the strongest lever.",
        "Centroid offset ε" => "How far the panel's centre of area lies behind the root quarter chord, as a fraction of the root chord. Swept fins have a larger one and flutter sooner.",
        "D_N" => "Martin's denominator constant 24 ε κ p₀ / π.",
        "Sound speed a" => "Speed of sound in the air at that altitude.",
        "Pressure p/p₀" => "Static pressure over sea-level standard pressure; thin air raises the flutter speed.",
        "Shear modulus G" => "Stiffness of the fin stock in shear. Flutter speed grows with its square root.",
        "G from" => "Where the shear modulus comes from: the material's tabulated value, or the value set on the fin.",
        "Stock" => "The fin material the shear modulus is taken from (an imported material takes the table entry of its family, e.g. plywood for 'Aircraft plywood').",
        "Governing fin set" => "The fin set that decides the margin: the one with the lowest flutter speed at the worst moment.",
        "at time" => "When in the flight (seconds after liftoff) the margin is lowest.",
        "Mach" => "The rocket's Mach number at that moment.",
        "+10 % thickness" => "Flutter speed grows with the 1.5 power of thickness: a fin 10 % thicker flutters at about 15 % higher speed.",
        "+10 % shear modulus" => "Flutter speed grows with the square root of the shear modulus: 10 % stiffer stock gives about 5 % more speed.",
        l if l.starts_with("Thickness for") => "The fin thickness that brings the lowest margin up to the minimum, everything else unchanged.",
        "Max velocity" => "The highest speed of the configuration's nominal flight.",
        "CEP 50 %" => "Radius of the circle around the mean landing point that holds half of the landings.",
        "Ellipse major" => "Long axis of the ellipse that holds 95 % of the landings.",
        "Ellipse minor" => "Short axis of the ellipse that holds 95 % of the landings.",
        _ => return None,
    })
}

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

#[cfg(feature = "cfd")]
/// The solver grid of a table as the resolution the uncertainty table is keyed by.
fn resolution_of(grid: bowshock_model::CfdGrid) -> bowshock_core::Resolution {
    match grid {
        bowshock_model::CfdGrid::Draft => bowshock_core::Resolution::Draft,
        bowshock_model::CfdGrid::Coarse => bowshock_core::Resolution::Coarse,
        bowshock_model::CfdGrid::Medium => bowshock_core::Resolution::Medium,
    }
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

/// Whether the drag breakdown shows protuberances (launch lugs, rail buttons) as their own `Other` layer: only when they are
/// more than 5 % of the drag summed over the sweep. Below that they are folded into Pressure, as the kit's four-part
/// breakdown has it.
pub fn other_visible(points: &[MachPoint]) -> bool {
    let (other, total) = points.iter().fold((0.0, 0.0), |(o, t), p| (o + p.drag.protuberances, t + p.drag.total));
    other > 0.05 * total
}

/// Skin friction, pressure, base and fins of `d`, with the protuberances added to pressure unless `show_other`.
pub fn drag_parts(d: &bowshock_sim::DragBreakdown, show_other: bool) -> [f64; 4] {
    [d.friction, if show_other { d.pressure } else { d.pressure + d.protuberances }, d.base, d.fins]
}

/// Builds the right panel for `out` at `x_si` (Mach, radians of angle of attack, or seconds of flight by analysis; `None` =
/// the default cursor), for configuration `active`, in `units`. `overlays` is whether the CP and CG curves are on the plots (the rows
/// then carry their colour).
pub fn readout(out: &Output, x_si: Option<f64>, active: ConfigId, units: UnitSystem, overlays: bool, flutter_min: Option<f64>) -> Readout {
    let Some(run) = active_run(out, active) else { return Readout::none() };
    let x = x_si.unwrap_or_else(|| default_cursor(out, active));
    match &run.data {
        Data::Mach(points) => mach(out, run, points, x, units, overlays),
        Data::Altitude(curves) => altitude(out, run, curves, x, units),
        Data::Alpha(_) => alpha(out, run, x, units, overlays),
        Data::Flutter(f) => flutter(out, run, f.as_ref(), x, units, flutter_min),
        Data::Dispersion(_) => dispersion(out, units),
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

#[cfg(feature = "cfd")]
/// The 3D engine's lower bound of the static margin at `mach` (calibers), when the stability solve is the 3D engine's.
fn margin_bound(out: &Output, margin: f64) -> Option<f64> {
    out.cfd.as_ref()?.lift.as_ref().filter(|l| l.bands)?;
    Some(margin - bowshock_core::uncertainty::x_cp_band_cal().low)
}

#[cfg(feature = "cfd")]
/// The 3D engine's band of the normal-force slope at `mach` (per radian), when the stability solve is the 3D engine's.
fn cn_alpha_bounds(out: &Output, cn_alpha: f64, mach: f64) -> Option<(f64, f64)> {
    out.cfd.as_ref()?.lift.as_ref().filter(|l| l.bands)?;
    let band = bowshock_core::uncertainty::cn_alpha_band(mach);
    Some((cn_alpha * (1.0 - band.low), cn_alpha * (1.0 + band.high)))
}

fn stability_rows(run: &Run, p: &MachPointLike, #[cfg(feature = "cfd")] mach: f64, units: UnitSystem, out: &Output, overlays: bool) -> Vec<Row> {
    let (cp, u) = length(p.cp, units);
    let burnout = out.conditions.burnout;
    #[cfg(feature = "cfd")]
    let lift = if out.lift_3d() { bowshock_app_core::cfd_wording::LIFT_LABEL } else { "" };
    #[cfg(not(feature = "cfd"))]
    let lift = "";
    let (cg, _) = length(run.cg(burnout), units);
    // With several configurations each has its margin in a row of its own (swatched); a headline would print the active one's twice.
    let mut rows = Vec::new();
    if out.runs.len() > 1 {
        for (i, r) in out.runs.iter().enumerate() {
            if let Some(v) = per_run_margin(r, p.x) {
                rows.push(Row::new(r.name.clone(), cal(v), "cal").swatch(config_color(i)));
            }
        }
    } else {
        rows.push(Row::new(format!("Static margin{lift}"), cal(p.margin), "cal").big());
    }
    #[cfg(feature = "cfd")]
    if let Some(bound) = margin_bound(out, p.margin) {
        rows.push(Row::new("Margin lower bound", cal(bound), "cal").muted());
    }
    let mut cp_row = Row::new(format!("CP{lift}"), cp, u.clone());
    // The kit shows one CG: the one the margin uses (the Conditions' "CG for margin").
    let mut cg_row = Row::new(if burnout { "CG burnout" } else { "CG liftoff" }, cg, u);
    if overlays {
        cp_row = cp_row.swatch(SeriesColor::Cp);
        cg_row = cg_row.swatch(SeriesColor::Cg);
    }
    rows.push(cp_row);
    rows.push(cg_row);
    rows.push(Row::new(format!("CNα{lift}"), format!("{:.2}", p.cn_alpha), "/rad"));
    #[cfg(feature = "cfd")]
    if let Some((lo, hi)) = cn_alpha_bounds(out, p.cn_alpha, mach) {
        rows.push(Row::new("CNα band", format!("{lo:.2} – {hi:.2}"), "/rad").muted());
    }
    rows
}

struct MachPointLike {
    x: f64,
    margin: f64,
    cp: f64,
    cn_alpha: f64,
}

fn per_run_margin(run: &Run, x: f64) -> Option<f64> {
    match &run.data {
        Data::Mach(p) => Some(mach_at(p, x)?.margin_cal),
        Data::Alpha(p) => Some(alpha_at(p, x)?.margin_cal),
        _ => None,
    }
}

/// The drag section's title: under the CFD table it says so.
fn drag_title(out: &Output) -> &'static str {
    #[cfg(feature = "cfd")]
    if out.cfd.is_some() {
        return "Drag · CFD";
    }
    let _ = out;
    "Drag"
}

/// The stability section's title: under the CFD table it says where the numbers come from (Extended, the drag solver being
/// not solved, or the 3D solve when a fresh one feeds them).
fn stability_title(out: &Output) -> String {
    #[cfg(feature = "cfd")]
    if out.lift_3d() {
        return format!("Stability · {}", bowshock_app_core::cfd_wording::PANEL_FROM_3D);
    } else if out.cfd.is_some() {
        return "Stability · Extended".into();
    }
    let _ = out;
    "Stability".into()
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

fn mach(out: &Output, run: &Run, points: &[MachPoint], x: f64, units: UnitSystem, overlays: bool) -> Readout {
    let Some(at) = mach_at(points, x) else { return Readout::none() };
    let like = MachPointLike { x, margin: at.margin_cal, cp: at.cp, cn_alpha: at.cn_alpha };
    let stability = Section::new(
        "stability",
        named(stability_title(out), out, run),
        format!("{} cal", cal(at.margin_cal)),
        stability_rows(
            run,
            &like,
            #[cfg(feature = "cfd")]
            x,
            units,
            out,
            overlays,
        ),
    )
    .tone(tone_of(severity(out.bands, at.margin_cal)));

    let by_margin = |a: &&MachPoint, b: &&MachPoint| a.margin_cal.total_cmp(&b.margin_cal);
    let (m0, m1) = (points.first().map_or(0.0, |p| p.mach), points.last().map_or(0.0, |p| p.mach));
    // The worst case is judged where the rocket actually flies: up to the nominal flight's maximum Mach, when it has one inside
    // the sweep. Beyond it nothing is reported (the plots shade it).
    let envelope = run.max_mach.filter(|m| *m > m0 && *m < m1);
    let flown: Vec<&MachPoint> = points.iter().filter(|p| envelope.is_none_or(|m| p.mach <= m + 1e-9)).collect();
    let (lo, hi) = (flown.iter().copied().min_by(by_margin), flown.iter().copied().max_by(by_margin));
    let peak = flown.iter().copied().max_by(|a, b| a.drag.total.total_cmp(&b.drag.total));
    let peak_row = peak.map(|p| Row::new("Peak Cd", cd(p.drag.total), "").tag(Tag::Plain(format!("M {:.2}", p.mach))));

    // The Drag breakdown analysis is where the sources live; the other analyses show the total.
    let d = at.drag;
    let by_source = out.analysis == Analysis::Drag;
    let show_other = other_visible(points);
    let mut drag = vec![Row::new("Total Cd", cd(d.total), "").big()];
    if by_source {
        for ((name, color), v) in DRAG_PARTS.iter().zip(drag_parts(&d, show_other)) {
            drag.push(Row::new(*name, cd(v), "").swatch(*color).share(v / d.total.max(1e-12)));
        }
        if show_other {
            drag.push(Row::new("Other", cd(d.protuberances), "").swatch(SeriesColor::Muted).share(d.protuberances / d.total.max(1e-12)));
        }
        drag.extend(peak_row.clone());
    }
    #[cfg(feature = "cfd")]
    if let Some(info) = out.cfd.as_ref().filter(|c| c.bands) {
        let features = bowshock_core::uncertainty::BodyFeatures { boattail: info.boattail, friction_share: d.friction / d.total.max(1e-12) };
        let band = bowshock_core::uncertainty::cd_band(d.total, x, resolution_of(info.grid), features);
        drag.insert(1, Row::new("Cd band", format!("{} – {}", cd(d.total - band.low), cd(d.total + band.high)), "").muted());
        drag.push(Row::new("Not meshed", "lugs, buttons", "").muted());
        if info.boattail && x < bowshock_core::uncertainty::terms::SUBSONIC_BELOW {
            drag.push(Row::new("Boattail", "subsonic drag may read high", "").muted());
        }
    }
    let drag = Section::new("drag", named(drag_title(out), out, run), format!("Cd {}", cd(d.total)), drag);
    if by_source {
        return Readout { heading: "At cursor", cursor: format!("M {x:.2}"), sections: vec![drag] };
    }

    let (first, last) = match envelope {
        Some(m) => (flown.first().map_or(m0, |p| p.mach), m),
        None => (m0, m1),
    };
    let mut worst = vec![Row::new(if envelope.is_some() { "In flight" } else { "Sweep" }, format!("M {first:.1} – {last:.2}"), "").muted()];
    for (label, p) in [("Min margin", lo), ("Max margin", hi)] {
        if let Some(p) = p {
            worst.push(Row::new(label, cal(p.margin_cal), "cal").tag(Tag::Plain(format!("M {:.2}", p.mach))));
        }
    }
    worst.extend(peak_row);
    let mut worst = Section::new("worst", "Worst case", lo.map_or_else(String::new, |p| format!("min {} cal", cal(p.margin_cal))), worst);
    if let Some(p) = lo {
        worst = worst.tone(tone_of(severity(out.bands, p.margin_cal)));
    }
    Readout { heading: "At cursor", cursor: format!("M {x:.2}"), sections: vec![stability, drag, worst] }
}

/// The right panel of the Altitude analysis: a section per quantity, a row per altitude (coloured like its curve), the values at Mach `x`.
fn altitude(out: &Output, run: &Run, curves: &[AltitudeCurve], x: f64, units: UnitSystem) -> Readout {
    let n = curves.len() as u8;
    let at: Vec<Option<MachPoint>> = curves.iter().map(|c| mach_at(&c.points, x)).collect();
    if at.iter().all(Option::is_none) {
        return Readout::none();
    }
    // One section: a row per altitude from `value`, the closed summary the lowest altitude's value to the highest's.
    let section = |id: &'static str, title: &str, value: &dyn Fn(usize, &AltitudeCurve, &MachPoint) -> Option<(String, String)>| {
        let rows: Vec<Row> = curves
            .iter()
            .zip(&at)
            .enumerate()
            .filter_map(|(k, (c, p))| {
                let (v, u) = value(k, c, p.as_ref()?)?;
                Some(Row::new(altitude_label(c, units), v, u).swatch(SeriesColor::Ramp(k as u8, n)))
            })
            .collect();
        let summary = match (rows.first(), rows.last()) {
            (Some(a), Some(b)) if rows.len() > 1 => format!("{} → {}", a.value, b.value),
            (Some(a), _) => a.value.clone(),
            _ => String::new(),
        };
        Section::new(id, named(title, out, run), summary, rows)
    };
    let mut sections = vec![section("cd", "Cd power-off", &|_, _, p| Some((format!("{:.4}", p.drag.total), String::new())))];
    if curves.iter().any(|c| c.cd_power_on.is_some()) {
        let power_on = |c: &AltitudeCurve| {
            c.cd_power_on.as_ref().and_then(|v| {
                let i = c.points.partition_point(|p| p.mach <= x).clamp(1, c.points.len().saturating_sub(1).max(1)) - 1;
                let next = c.points.get(i + 1)?;
                let t = ((x - c.points[i].mach) / (next.mach - c.points[i].mach)).clamp(0.0, 1.0);
                Some(v[i] + (v[i + 1] - v[i]) * t)
            })
        };
        sections.push(section("cd_on", "Cd power-on", &|_, c, _| Some((format!("{:.4}", power_on(c)?), String::new()))));
    }
    sections.push(section("cna", "CNα", &|_, _, p| Some((format!("{:.2}", p.cn_alpha), "/rad".to_string()))));
    sections.push(section("xcp", "CP", &|_, _, p| Some(length(p.cp, units))));
    Readout { heading: "At cursor", cursor: format!("M {x:.2}"), sections }
}

fn alpha(out: &Output, run: &Run, alpha_rad: f64, units: UnitSystem, overlays: bool) -> Readout {
    let Data::Alpha(points) = &run.data else { unreachable!("called for an angle sweep") };
    let Some(at) = alpha_at(points, alpha_rad) else { return Readout::none() };
    let like = MachPointLike { x: alpha_rad, margin: at.margin_cal, cp: at.cp, cn_alpha: at.cn_alpha };
    let stability = Section::new(
        "stability",
        named(stability_title(out), out, run),
        format!("{} cal", cal(at.margin_cal)),
        stability_rows(
            run,
            &like,
            #[cfg(feature = "cfd")]
            out.conditions.mach_fixed,
            units,
            out,
            overlays,
        ),
    )
    .tone(tone_of(severity(out.bands, at.margin_cal)));
    let force = Section::new(
        "force",
        "Force",
        format!("CN {:.3}", at.cn),
        vec![Row::new("Normal force CN", format!("{:.3}", at.cn), "").big(), Row::new("Total Cd", cd(at.drag.total), "")],
    );
    let by_margin = |a: &&bowshock_sim::AlphaPoint, b: &&bowshock_sim::AlphaPoint| a.margin_cal.total_cmp(&b.margin_cal);
    let top = points.last().map_or(0.0, |p| p.alpha.to_degrees());
    let mut worst = vec![Row::new("Sweep", format!("0 – {top:.0}"), "°").muted()];
    let (lo, hi) = (points.iter().min_by(by_margin), points.iter().max_by(by_margin));
    for (label, p) in [("Min margin", lo), ("Max margin", hi)] {
        if let Some(p) = p {
            worst.push(Row::new(label, cal(p.margin_cal), "cal").tag(Tag::Plain(format!("{:.1}°", p.alpha.to_degrees()))));
        }
    }
    if let Some(p) = points.iter().max_by(|a, b| a.cn.total_cmp(&b.cn)) {
        worst.push(Row::new("Peak CN", format!("{:.3}", p.cn), "").tag(Tag::Plain(format!("{:.1}°", p.alpha.to_degrees()))));
    }
    let mut worst = Section::new("worst", "Worst case", lo.map_or_else(String::new, |p| format!("min {} cal", cal(p.margin_cal))), worst);
    if let Some(p) = lo {
        worst = worst.tone(tone_of(severity(out.bands, p.margin_cal)));
    }
    Readout { heading: "At cursor", cursor: format!("α {:.1}°", alpha_rad.to_degrees()), sections: vec![stability, force, worst] }
}

fn flutter(out: &Output, run: &Run, analysis: Option<&FlutterAnalysis>, t: f64, units: UnitSystem, flutter_min: Option<f64>) -> Readout {
    let Some(f) = analysis else {
        let rows = vec![Row::new("No fins or no motor", "—", "")];
        return Readout { heading: "At cursor", cursor: String::new(), sections: vec![Section::new("margin", "Flutter margin", "", rows)] };
    };
    let vel = |v: f64| ui::readout(v, Quantity::Velocity, units);
    let worst = f.trace.worst();
    let margin = worst.margin();
    // With the check off the margin stays but carries no verdict.
    let verdict = flutter_min.map(|min| {
        if margin >= min {
            Severity::Ok
        } else if margin >= 1.0 {
            Severity::Warn
        } else {
            Severity::Err
        }
    });
    let vu = vel(0.0).1;
    let (alt, au) = ui::readout(worst.altitude, Quantity::Altitude, units);
    let length_unit = Quantity::Length.unit_for(units).symbol;
    let single = out.runs.len() == 1;
    // The lowest margin is printed here and nowhere else; the cursor's speeds follow (the cursor starts at the lowest margin).
    let mut lowest = Row::new("Lowest margin", format!("{margin:.2}"), "×").big();
    if let (Some(v), Some(min)) = (verdict, flutter_min) {
        lowest = lowest.tag(Tag::Chip(v, format!("min {min:.2}")));
    }
    let mut rows = vec![lowest];
    if !single {
        for (i, r) in out.runs.iter().enumerate() {
            if let Data::Flutter(Some(g)) = &r.data {
                rows.push(Row::new(r.name.clone(), format!("{:.2}", g.trace.worst().margin()), "×").swatch(config_color(i)));
            }
        }
    }
    rows.push(Row::new("at time", format!("{:.1}", worst.t), "s"));
    rows.push(Row::new("at altitude", alt, au));
    rows.push(Row::new("Mach", format!("{:.2}", worst.mach), ""));
    let mut margin_section = Section::new("margin", named("Lowest margin", out, run), format!("{margin:.2}× lowest"), rows);
    if let Some(v) = verdict {
        margin_section = margin_section.tone(tone_of(v));
    }
    let mut sections = vec![margin_section];
    // The cursor's own values are a section of their own, so the lowest margin's time and Mach are not read as the cursor's.
    if let Some((vf, v)) = f.at_time(t) {
        let local = if v > 1.0 { format!("{:.2}", vf / v) } else { "—".into() };
        let (speed, flutter_speed) = (Row::new("Rocket speed V", vel(v).0, vu), Row::new("Flutter speed V_f", vel(vf).0, vu));
        let mut rows = Vec::new();
        if single {
            rows.push(speed.swatch(SeriesColor::Ink));
            rows.push(flutter_speed.swatch(SeriesColor::Ok));
        } else {
            rows.push(speed);
            rows.push(flutter_speed);
        }
        rows.push(Row::new("Margin here", local.clone(), "×"));
        sections.push(Section::new("cursor", format!("At cursor · {t:.1} s"), format!("{local}× here"), rows));
    }
    if let Some(i) = f.inputs() {
        let gov = f.governing();
        let (dn, dn_unit) = ui::readout(i.denominator_constant, Quantity::Pressure, units);
        let mut rows = vec![
            Row::new("Aspect ratio AR", format!("{:.2}", i.aspect_ratio), ""),
            Row::new("Taper ratio λ", format!("{:.2}", i.taper_ratio), ""),
            Row::new("Thickness t", ui::bare(i.thickness, Quantity::Length, units), length_unit),
            Row::new("Thickness ratio t/c", format!("{:.4}", i.thickness_ratio), ""),
            Row::new("Centroid offset ε", format!("{:.3}", i.epsilon), ""),
            Row::new("D_N", dn, dn_unit),
            Row::new("Sound speed a", vel(i.speed_of_sound).0, vu),
            Row::new("Pressure p/p₀", format!("{:.3}", i.pressure_ratio), ""),
            Row::new("Shear modulus G", format!("{:.2}", i.shear_modulus / 1e9), if gov.tip_to_tip { "GPa · tip-to-tip ×2" } else { "GPa" }),
            Row::new("Stock", gov.g_source.split_once(" · ").map_or("set on the fin".to_string(), |(stock, _)| stock.to_string()), "").muted(),
            Row::new("G from", gov.g_source.split_once(" · ").map_or(gov.g_source.clone(), |(_, source)| source.to_string()), "").muted(),
        ];
        // With one fin set its name is "Fin set": there is nothing to say; with several, which one decides.
        if f.stocks.len() > 1 {
            rows.insert(0, Row::new("Governing fin set", gov.name.clone(), ""));
        }
        sections.push(Section::new("inputs", "Inputs · lowest margin", format!("AR {:.2}", i.aspect_ratio), rows));
        // What would move the margin: V_f ∝ t^1.5 and ∝ √G, so the thickness that reaches the target is closed-form.
        let mut hints = vec![
            Row::new("+10 % thickness", format!("{:+.0}", (1.1f64.powf(1.5) - 1.0) * 100.0), "% V_f"),
            Row::new("+10 % shear modulus", format!("{:+.1}", (1.1f64.sqrt() - 1.0) * 100.0), "% V_f"),
        ];
        if let (true, Some(min)) = (margin.is_finite() && margin > 0.0, flutter_min) {
            let needed = i.thickness * (min / margin).powf(2.0 / 3.0);
            let tag = if margin >= min { Tag::Plain("met".into()) } else { Tag::Chip(Severity::Warn, "thicker".into()) };
            hints.push(Row::new(format!("Thickness for {min:.2}×"), ui::bare(needed, Quantity::Length, units), length_unit).tag(tag));
        }
        sections.push(Section::new("moves", "What moves it", "", hints));
    }
    let warnings = f.warnings();
    if !warnings.is_empty() {
        let rows: Vec<Row> = warnings
            .iter()
            .map(|w| {
                let (label, value) = match w {
                    FlutterWarning::BeyondMach(m) => ("Beyond Mach 1.5", format!("reaches M {m:.2}")),
                    FlutterWarning::AspectRatio(ar) => ("Aspect ratio", format!("{ar:.2}")),
                    FlutterWarning::ThicknessRatio(tc) => ("Thickness ratio", format!("{tc:.3}")),
                    FlutterWarning::CentroidForward(e) => ("Centroid ahead of ¼ chord", format!("ε {e:.2}")),
                    FlutterWarning::CentroidAft(e) => ("Centroid behind the root", format!("ε {e:.2}")),
                    FlutterWarning::Degenerate => ("Fin panel", "unusable".to_string()),
                    FlutterWarning::NoShearModulus => ("Shear modulus G", "not set".to_string()),
                };
                let chip = match w {
                    FlutterWarning::Degenerate | FlutterWarning::NoShearModulus => Tag::Chip(Severity::Err, "no estimate".into()),
                    _ => Tag::Chip(Severity::Warn, "limit".into()),
                };
                let mut row = Row::new(label, value, "").tag(chip);
                row.help = Some(match w {
                    FlutterWarning::BeyondMach(_) => "Martin's flutter data do not reach past Mach 1.5; above it the estimate is an extrapolation.",
                    FlutterWarning::AspectRatio(_) => "The aspect ratio is outside the range the thin-panel estimate was fitted to; treat the result as rough.",
                    FlutterWarning::ThicknessRatio(_) => {
                        "The thickness ratio is outside the range the thin-panel estimate was fitted to; treat the result as rough."
                    }
                    FlutterWarning::CentroidForward(_) => {
                        "With the area centroid at or ahead of the root quarter chord the formula has no finite answer; ε is held at a small value."
                    }
                    FlutterWarning::CentroidAft(_) => {
                        "The area centroid lies behind the root's trailing edge: the panel is swept far more than the trapezoids the formula is meant for, so its D_N is an extrapolation."
                    }
                    FlutterWarning::Degenerate => "The fin has a zero or non-finite chord, span, area or thickness, so there is no panel to estimate; the speed shown is 0.",
                    FlutterWarning::NoShearModulus => "The fin stock has no shear modulus (zero or not a number); set the fin's own value in the inspector.",
                });
                row
            })
            .collect();
        let summary = format!("{} limit{}", rows.len(), if rows.len() == 1 { "" } else { "s" });
        sections.push(Section::new("limits", "Limits of the estimate", summary, rows).tone(Tone::Warn));
    }
    Readout { heading: "At cursor", cursor: format!("t {t:.1} s"), sections }
}

/// The accordion names of the Monte Carlo's sections: one landing and one apogee per configuration, then one per other piece.
const LANDING_IDS: [&str; 4] = ["landing", "landing_2", "landing_3", "landing_4"];
const APOGEE_IDS: [&str; 4] = ["apogee", "apogee_2", "apogee_3", "apogee_4"];
const PIECE_IDS: [&str; 6] = ["piece", "piece_2", "piece_3", "piece_4", "piece_5", "piece_6"];

fn dispersion(out: &Output, units: UnitSystem) -> Readout {
    let len = |m: f64| {
        let (v, u) = ui::readout(m, Quantity::Altitude, units);
        (v, u.to_string())
    };
    let multi = out.runs.len() > 1;
    let mut sections = Vec::new();
    let mut pieces = 0;
    for (i, run) in out.runs.iter().enumerate() {
        let Data::Dispersion(Some(d)) = &run.data else { continue };
        let name = |what: &str| if multi { format!("{what} · {}", run.name) } else { what.to_string() };
        let swatch = multi.then(|| config_color(i));
        // The main flight's landing, then each other piece's.
        sections.push(landing(LANDING_IDS[i.min(3)], name("Landing"), &(&d.stats).into(), Some(d.nominal_landing), swatch, units));
        for b in &d.bodies {
            sections.push(landing(PIECE_IDS[pieces.min(PIECE_IDS.len() - 1)], name(&format!("Landing · {}", b.name)), &b.spread, None, swatch, units));
            pieces += 1;
        }
        let (am, au) = len(d.stats.apogee_mean);
        let (asd, _) = len(d.stats.apogee_std);
        let (amin, _) = len(d.stats.apogee_min);
        let (amax, _) = len(d.stats.apogee_max);
        let mut mean = Row::new("Mean", am.clone(), au.clone()).big();
        if let Some(c) = swatch {
            mean = mean.swatch(c);
        }
        sections.push(Section::new(
            APOGEE_IDS[i.min(3)],
            name("Apogee"),
            format!("{am} {au}"),
            vec![mean, Row::new("σ", asd, au.clone()), Row::new("Min", amin, au.clone()), Row::new("Max", amax, au)],
        ));
    }
    if sections.is_empty() {
        sections.push(Section::new("landing", "Dispersion", "", vec![Row::new("No motor", "—", "")]));
    }
    Readout { heading: "Summary", cursor: String::new(), sections }
}

/// The section `title` of a landing spread: mean distance and bearing from the pad, the nominal flight's landing (the one the map
/// labels), CEP, the 1-sigma ellipse and the east / north deviations, in `units`.
fn landing(
    id: &'static str,
    title: String,
    s: &bowshock_app_core::aero::Spread,
    nominal: Option<[f64; 2]>,
    swatch: Option<SeriesColor>,
    units: UnitSystem,
) -> Section {
    let len = |m: f64| {
        let (v, u) = ui::readout(m, Quantity::Altitude, units);
        (v, u.to_string())
    };
    let bearing = |[e, n]: [f64; 2]| (90.0 - n.atan2(e).to_degrees()).rem_euclid(360.0);
    let (dv, du) = len(s.mean[0].hypot(s.mean[1]));
    let (cep, cu) = len(s.cep50);
    let (major, mu) = len(s.ellipse_major);
    let (minor, _) = len(s.ellipse_minor);
    let (sde, _) = len(s.std[0]);
    let (sdn, _) = len(s.std[1]);
    let mut mean = Row::new("Mean distance", dv.clone(), du.clone()).big();
    if let Some(c) = swatch {
        mean = mean.swatch(c);
    }
    let mut rows = vec![mean, Row::new("Bearing", format!("{:.0}", bearing(s.mean)), "°")];
    if let Some(n) = nominal {
        let (nv, nu) = len(n[0].hypot(n[1]));
        rows.push(Row::new("Nominal flight", nv, nu).tag(Tag::Plain(format!("{:.0}°", bearing(n)))));
    }
    rows.extend([
        Row::new("CEP 50 %", cep, cu),
        Row::new("Ellipse major", major, mu.clone()),
        Row::new("Ellipse minor", minor, mu),
        Row::new("σ east / north", format!("{sde} / {sdn}"), ""),
    ]);
    Section::new(id, title, format!("{dv} {du} mean"), rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_app_core::aero::{compute, jobs, Conditions, Method, Request};
    use bowshock_model::Rocket;
    use bowshock_motors::MotorDb;
    use bowshock_sim::from_model::Phase;

    fn out(analysis: Analysis) -> (Output, ConfigId) {
        let rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        let (jobs, _) = jobs(&rocket, &MotorDb::bundled(), Phase::Full).unwrap();
        (
            compute(&Request {
                analysis,
                method: Method::Extended,
                conditions: Conditions { runs: 10, ..Conditions::default() },
                jobs,
                bands: rocket.stability_bands(),
                #[cfg(feature = "cfd")]
                cfd: None,
                #[cfg(feature = "cfd")]
                drag_tables: Vec::new(),
            }),
            rocket.active_config_id(),
        )
    }

    #[test]
    fn aerodynamics_readout_has_the_kit_sections() {
        let (o, id) = out(Analysis::Aerodynamics);
        let r = readout(&o, Some(1.1), id, UnitSystem::MM_G_S, false, Some(1.25));
        assert_eq!(r.cursor, "M 1.10");
        let titles: Vec<&str> = r.sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Stability", "Drag", "Worst case"]);
        let margin: f64 = r.sections[0].rows[0].value.parse().unwrap();
        let at = mach_at(
            match &active_run(&o, id).unwrap().data {
                Data::Mach(p) => p,
                _ => unreachable!(),
            },
            1.1,
        )
        .unwrap();
        assert_eq!(margin, (at.margin_cal * 100.0).round() / 100.0);
        // The drag section of the Mach analyses is the total (the sources are the Drag breakdown's).
        assert_eq!(r.sections[1].rows.len(), 1);
        assert_eq!(r.sections[1].rows[0].label, "Total Cd");
        // The worst case is judged within the flight envelope only: the range, then the extremes, all in one tag style.
        let worst = &r.sections[2];
        let flight_mach = active_run(&o, id).unwrap().max_mach.expect("the example flies");
        assert_eq!(worst.rows[0].label, "In flight");
        assert_eq!(worst.rows[0].value, format!("M 0.1 – {flight_mach:.2}"));
        let labels: Vec<&str> = worst.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["In flight", "Min margin", "Max margin", "Peak Cd"]);
        assert!(worst.rows[1..].iter().all(|row| matches!(&row.tag, Some(Tag::Plain(t)) if t.starts_with("M "))));
        let (lo, hi): (f64, f64) = (worst.rows[1].value.parse().unwrap(), worst.rows[2].value.parse().unwrap());
        assert!(lo <= hi, "{lo} vs {hi}");
    }

    #[test]
    fn the_altitude_panel_has_a_row_per_altitude_in_each_quantity() {
        let (o, id) = out(Analysis::Altitude);
        let r = readout(&o, Some(0.5), id, UnitSystem::M_KG_S, false, None);
        assert_eq!(r.cursor, "M 0.50");
        let titles: Vec<&str> = r.sections.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Cd power-off", "Cd power-on", "CNα", "CP"]);
        for section in &r.sections {
            let labels: Vec<&str> = section.rows.iter().map(|r| r.label.as_str()).collect();
            assert_eq!(labels, ["0 m", "3000 m", "6000 m", "9000 m", "12000 m"], "{}", section.title);
            assert!(section.rows.iter().all(|r| r.swatch.is_some()));
        }
        assert!(r.sections[0].summary.contains('→'));
        // At the end of the sweep the power-on value is still there (the last segment, not a gap).
        let end = readout(&o, Some(3.0), id, UnitSystem::M_KG_S, false, None);
        assert_eq!(end.sections[1].rows.len(), 5);
    }

    #[test]
    fn the_cursor_starts_at_the_flights_maximum_mach() {
        let (o, id) = out(Analysis::Aerodynamics);
        let run = active_run(&o, id).unwrap();
        let flight_mach = run.max_mach.expect("the example flies");
        assert!(flight_mach > 0.2 && flight_mach < 1.0, "{flight_mach}");
        let x = default_cursor(&o, id);
        assert_eq!(x, flight_mach);
        assert_eq!(readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25)).cursor, format!("M {x:.2}"));
    }

    #[test]
    fn protuberances_fold_into_pressure_unless_they_are_a_twentieth_of_the_drag() {
        let p = |prot: f64| bowshock_sim::MachPoint {
            mach: 1.0,
            margin_cal: 1.0,
            cp: 0.5,
            cn_alpha: 10.0,
            drag: bowshock_sim::DragBreakdown { friction: 0.2, pressure: 0.2, base: 0.1, fins: 0.1, protuberances: prot, total: 0.6 + prot },
        };
        assert!(!other_visible(&[p(0.02)]) && other_visible(&[p(0.06)]));
        let d = p(0.02).drag;
        assert_eq!(drag_parts(&d, false), [0.2, 0.22, 0.1, 0.1]);
        assert_eq!(drag_parts(&d, true), [0.2, 0.2, 0.1, 0.1]);
    }

    #[test]
    fn every_readout_row_explains_itself() {
        for analysis in [Analysis::Aerodynamics, Analysis::Drag, Analysis::Stability, Analysis::Flutter, Analysis::Dispersion] {
            let (o, id) = out(analysis);
            for section in readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25)).sections {
                for row in section.rows {
                    // Rows that are plain measurements (altitude, apogee, spreads, means) need no sentence; the rest do.
                    let plain = ["Apogee", "at altitude", "Mean distance", "Bearing", "σ east / north", "Mean", "σ", "Min", "Max"];
                    assert!(row.help.is_some() || plain.contains(&row.label.as_str()), "{analysis:?}: `{}` has no explanation", row.label);
                }
            }
        }
    }

    #[test]
    fn drag_rows_carry_their_share_and_the_four_sources_have_the_kit_sentences() {
        let (o, id) = out(Analysis::Drag);
        let r = readout(&o, Some(1.1), id, UnitSystem::MM_G_S, false, Some(1.25));
        assert_eq!(r.sections.len(), 1, "the Drag breakdown shows drag only");
        let drag = &r.sections[0];
        let sources: Vec<_> = drag.rows.iter().filter(|row| row.share.is_some()).collect();
        assert!(sources.len() >= 4);
        let shares: f64 = sources.iter().map(|row| row.share.as_ref().unwrap().trim_end_matches('%').parse::<f64>().unwrap()).sum();
        assert!((shares - 100.0).abs() <= 2.0, "shares of the four sources sum to the total: {shares}");
        for (name, _) in DRAG_PARTS {
            assert!(help(name).unwrap().len() > 30, "{name}");
        }
        assert!(help("Pressure").unwrap().contains("Mach 1") && help("Base").unwrap().contains("exhaust"));
    }

    #[test]
    fn comparing_a_result_with_itself_has_zero_differences() {
        let (o, id) = out(Analysis::Aerodynamics);
        let overlay = Overlay::from_output(&o, id, "Same").unwrap();
        let s = compare_section(&o, &overlay, Some(1.1), id, UnitSystem::MM_G_S).unwrap();
        assert_eq!(s.title, "Compare · Same");
        let labels: Vec<&str> = s.rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Margin", "CP", "Cd"]);
        assert!(s.rows.iter().all(|r| matches!(&r.tag, Some(Tag::Plain(t)) if t.starts_with("Δ +0") || t.starts_with("Δ −0"))));
        // Outside the comparison's data there is nothing to compare.
        assert!(compare_section(&o, &overlay, Some(9.0), id, UnitSystem::MM_G_S).is_none());
    }

    #[test]
    fn other_analyses_have_readouts() {
        for a in [Analysis::Stability, Analysis::Flutter, Analysis::Dispersion] {
            let (o, id) = out(a);
            let r = readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25));
            assert!(!r.sections.is_empty() && r.sections.iter().all(|s| !s.rows.is_empty()), "{a:?}");
        }
    }

    #[test]
    fn the_flutter_verdict_follows_the_check_threshold_and_off_hides_it() {
        let (o, id) = out(Analysis::Flutter);
        let chip = |min: Option<f64>| {
            let r = readout(&o, None, id, UnitSystem::MM_G_S, false, min);
            let hint = r.sections.iter().find(|s| s.id == "moves").map(|s| s.rows.iter().any(|row| row.label.starts_with("Thickness for"))).unwrap_or(false);
            (r.sections[0].rows[0].tag.clone(), hint)
        };
        let (Some(Tag::Chip(_, label)), true) = chip(Some(1.5)) else { panic!("a verdict chip with its threshold") };
        assert_eq!(label, "min 1.50");
        let (Some(Tag::Chip(_, label)), _) = chip(Some(3.0)) else { panic!("chip") };
        assert_eq!(label, "min 3.00");
        let (tag, hint) = chip(None);
        assert!(tag.is_none() && !hint, "off: no verdict chip and no thickness hint");
    }

    #[test]
    fn the_flutter_panel_leads_with_the_margin_and_has_no_method_section_or_repeated_name() {
        let (o, id) = out(Analysis::Flutter);
        let r = readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25));
        let ids: Vec<&str> = r.sections.iter().map(|s| s.id).collect();
        assert_eq!(ids[..4], ["margin", "cursor", "inputs", "moves"]);
        assert!(!r.sections.iter().any(|s| s.title == "Method"), "the method is said once, behind the `i`");
        // The lowest margin is printed once, and the speeds are the cursor's (the cursor starts at the lowest margin).
        let rows: Vec<&str> = r.sections[0].rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(rows, ["Lowest margin", "at time", "at altitude", "Mach"]);
        let cursor: Vec<&str> = r.sections[1].rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(cursor, ["Rocket speed V", "Flutter speed V_f", "Margin here"]);
        // One fin set: its name is "Fin set" and is not printed as a row whose label is its value.
        assert!(r.sections[2].rows.iter().all(|row| row.label != "Fin set" && row.label != "Governing fin set"));
    }

    #[test]
    fn the_monte_carlo_panel_is_a_summary_that_names_the_nominal_landing() {
        let (o, id) = out(Analysis::Dispersion);
        let r = readout(&o, None, id, UnitSystem::MM_G_S, false, Some(1.25));
        assert_eq!((r.heading, r.cursor.as_str()), ("Summary", ""), "there is no cursor in a Monte Carlo");
        let landing = &r.sections[0];
        assert_eq!(landing.title, "Landing");
        assert!(landing.rows.iter().any(|row| row.label == "Nominal flight" && matches!(row.tag, Some(Tag::Plain(_)))));
        assert!(landing.rows.iter().any(|row| row.label == "Mean distance"));
    }

    #[test]
    fn the_cp_and_cg_rows_carry_their_colour_only_while_their_curves_are_drawn() {
        let (o, id) = out(Analysis::Aerodynamics);
        let swatched = |overlays| {
            let r = readout(&o, Some(1.1), id, UnitSystem::MM_G_S, overlays, Some(1.25));
            r.sections[0].rows.iter().filter(|row| row.swatch.is_some()).count()
        };
        assert_eq!((swatched(false), swatched(true)), (0, 2));
    }
}
