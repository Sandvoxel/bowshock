//! The Mach, altitude and angle-of-attack panels.

use std::collections::HashSet;

use bowshock_app_core::aero::{alpha_at, altitude_label, mach_at, AltitudeCurve, Analysis, Data, Output, Run};
use bowshock_model::ConfigId;
use bowshock_sim::MachPoint;
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::plot::SeriesColor;

use super::{cal, cd, config_color, drag_parts, length, named, other_visible, severity, tone_of, Readout, Row, Section, Tag, DRAG_PARTS};

#[cfg(feature = "cfd")]
/// The solver grid of a table as the resolution the uncertainty table is keyed by.
fn resolution_of(grid: bowshock_model::CfdGrid) -> bowshock_cfd::Resolution {
    match grid {
        bowshock_model::CfdGrid::Draft => bowshock_cfd::Resolution::Draft,
        bowshock_model::CfdGrid::Coarse => bowshock_cfd::Resolution::Coarse,
        bowshock_model::CfdGrid::Medium => bowshock_cfd::Resolution::Medium,
    }
}

#[cfg(feature = "cfd")]
/// The 3D engine's lower bound of the static margin at `mach` (calibers), when the stability solve is the 3D engine's.
fn margin_bound(out: &Output, margin: f64) -> Option<f64> {
    out.cfd.as_ref()?.lift.as_ref().filter(|l| l.bands)?;
    Some(margin - bowshock_cfd::uncertainty::x_cp_band_cal().low)
}

#[cfg(feature = "cfd")]
/// The 3D engine's band of the normal-force slope at `mach` (per radian), when the stability solve is the 3D engine's.
fn cn_alpha_bounds(out: &Output, cn_alpha: f64, mach: f64) -> Option<(f64, f64)> {
    out.cfd.as_ref()?.lift.as_ref().filter(|l| l.bands)?;
    let band = bowshock_cfd::uncertainty::cn_alpha_band(mach);
    Some((cn_alpha * (1.0 - band.low), cn_alpha * (1.0 + band.high)))
}

fn lift_suffix(out: &Output) -> &'static str {
    #[cfg(feature = "cfd")]
    if out.lift_3d() {
        return bowshock_app_core::cfd_wording::LIFT_LABEL;
    }
    let _ = out;
    ""
}

fn stability_rows(
    run: &Run,
    p: &StabilityPoint,
    #[cfg(feature = "cfd")] mach: f64,
    units: UnitSystem,
    out: &Output,
    overlays: bool,
    hidden: &HashSet<ConfigId>,
    include_cn_alpha: bool,
) -> Vec<Row> {
    let (cp, u) = length(p.cp, units);
    let burnout = out.conditions.burnout;
    let lift = lift_suffix(out);
    let (cg, _) = length(run.cg(burnout), units);
    // With several configurations each has its margin in a row of its own (swatched); a headline would print the active one's twice.
    let mut rows = Vec::new();
    let visible: Vec<(usize, &Run)> = out.runs.iter().enumerate().filter(|(_, r)| !hidden.contains(&r.id)).collect();
    if visible.len() > 1 {
        for (i, r) in visible {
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
    if include_cn_alpha {
        rows.push(Row::new(format!("CNα{lift}"), format!("{:.2}", p.cn_alpha), "/rad"));
        #[cfg(feature = "cfd")]
        if let Some((lo, hi)) = cn_alpha_bounds(out, p.cn_alpha, mach) {
            rows.push(Row::new("CNα band", format!("{lo:.2} – {hi:.2}"), "/rad").muted());
        }
    }
    rows
}

struct StabilityPoint {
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

pub(super) fn mach(out: &Output, run: &Run, points: &[MachPoint], x: f64, units: UnitSystem, overlays: bool, hidden: &HashSet<ConfigId>) -> Readout {
    let Some(at) = mach_at(points, x) else { return Readout::none() };
    let (m0, m1) = (points.first().map_or(0.0, |p| p.mach), points.last().map_or(0.0, |p| p.mach));
    // The worst case is judged where the rocket actually flies: up to the nominal flight's maximum Mach, when it has one inside
    // the sweep. Beyond it nothing is reported (the plots shade it).
    let envelope = run.max_mach.filter(|m| *m > m0 && *m < m1);
    let flown: Vec<&MachPoint> = points.iter().filter(|p| envelope.is_none_or(|m| p.mach <= m + 1e-9)).collect();

    if out.analysis == Analysis::Drag {
        let d = at.drag;
        let show_other = other_visible(points);
        let mut drag = vec![Row::new("Total Cd", cd(d.total), "").big()];
        for ((name, color), v) in DRAG_PARTS.iter().zip(drag_parts(&d, show_other)) {
            drag.push(Row::new(*name, cd(v), "").swatch(*color).share(v / d.total.max(1e-12)));
        }
        if show_other {
            drag.push(Row::new("Other", cd(d.protuberances), "").swatch(SeriesColor::Muted).share(d.protuberances / d.total.max(1e-12)));
        }
        if let Some(p) = flown.iter().copied().max_by(|a, b| a.drag.total.total_cmp(&b.drag.total)) {
            drag.push(Row::new("Peak Cd", cd(p.drag.total), "").tag(Tag::Plain(format!("M {:.2}", p.mach))));
        }
        #[cfg(feature = "cfd")]
        if let Some(info) = out.cfd.as_ref().filter(|c| c.bands) {
            let features = bowshock_cfd::uncertainty::BodyFeatures { boattail: info.boattail, friction_share: d.friction / d.total.max(1e-12) };
            let band = bowshock_cfd::uncertainty::cd_band(d.total, x, resolution_of(info.grid), features);
            drag.insert(1, Row::new("Cd band", format!("{} – {}", cd(d.total - band.low), cd(d.total + band.high)), "").muted());
            drag.push(Row::new("Not meshed", "lugs, buttons", "").muted());
            if info.boattail && x < bowshock_cfd::uncertainty::terms::SUBSONIC_BELOW {
                drag.push(Row::new("Boattail", "subsonic drag may read high", "").muted());
            }
        }
        let drag = Section::new("drag", named(drag_title(out), out, run), format!("Cd {}", cd(d.total)), drag);
        return Readout::at_cursor(format!("M {x:.2}"), vec![drag]);
    }

    let like = StabilityPoint { x, margin: at.margin_cal, cp: at.cp, cn_alpha: at.cn_alpha };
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
            hidden,
            false,
        ),
    )
    .tone(tone_of(severity(out.bands, at.margin_cal)));

    let lift = lift_suffix(out);
    let mut dyn_rows = vec![Row::new(format!("CNα{lift}"), format!("{:.2}", at.cn_alpha), "/rad").big()];
    #[cfg(feature = "cfd")]
    if let Some((lo, hi)) = cn_alpha_bounds(out, at.cn_alpha, x) {
        dyn_rows.push(Row::new("CNα band", format!("{lo:.2} – {hi:.2}"), "/rad").muted());
    }
    dyn_rows.push(Row::new("Cmq", format!("{:.1}", at.cmq), "/rad"));
    let dynamics = Section::new("dynamics", named("Dynamics", out, run), format!("CNα {:.2} /rad", at.cn_alpha), dyn_rows);

    let by_margin = |a: &&MachPoint, b: &&MachPoint| a.margin_cal.total_cmp(&b.margin_cal);
    let (lo, hi) = (flown.iter().copied().min_by(by_margin), flown.iter().copied().max_by(by_margin));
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
    if let Some(p) = flown.iter().copied().max_by(|a, b| a.cn_alpha.total_cmp(&b.cn_alpha)) {
        worst.push(Row::new("Peak CNα", format!("{:.2}", p.cn_alpha), "/rad").tag(Tag::Plain(format!("M {:.2}", p.mach))));
    }
    let mut worst = Section::new("worst", "Worst case", lo.map_or_else(String::new, |p| format!("min {} cal", cal(p.margin_cal))), worst);
    if let Some(p) = lo {
        worst = worst.tone(tone_of(severity(out.bands, p.margin_cal)));
    }
    Readout::at_cursor(format!("M {x:.2}"), vec![stability, dynamics, worst])
}

/// The right panel of the Altitude analysis: a section per quantity, a row per altitude (coloured like its curve), the values at Mach `x`.
pub(super) fn altitude(out: &Output, run: &Run, curves: &[AltitudeCurve], x: f64, units: UnitSystem) -> Readout {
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
    Readout::at_cursor(format!("M {x:.2}"), sections)
}

pub(super) fn alpha(out: &Output, run: &Run, alpha_rad: f64, units: UnitSystem, overlays: bool, hidden: &HashSet<ConfigId>) -> Readout {
    let Data::Alpha(points) = &run.data else { unreachable!("called for an angle sweep") };
    let Some(at) = alpha_at(points, alpha_rad) else { return Readout::none() };
    let like = StabilityPoint { x: alpha_rad, margin: at.margin_cal, cp: at.cp, cn_alpha: at.cn_alpha };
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
            hidden,
            true,
        ),
    )
    .tone(tone_of(severity(out.bands, at.margin_cal)));
    let cm = -at.cn * at.margin_cal;
    let dynamics = Section::new(
        "dynamics",
        named("Dynamics", out, run),
        format!("CN {:.3}", at.cn),
        vec![Row::new("Normal force CN", format!("{:.3}", at.cn), "").big(), Row::new("Pitching moment Cm", format!("{cm:.3}"), "")],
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
    Readout { heading: "At cursor", cursor: format!("α {:.1}°", alpha_rad.to_degrees()), sections: vec![stability, dynamics, worst] }
}
