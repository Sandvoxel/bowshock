//! The flutter panel.

use std::collections::HashSet;

use bowshock_app_core::aero::{Data, Output, Run};
use bowshock_app_core::flutter::FlutterAnalysis;
use bowshock_model::ConfigId;
use bowshock_sim::flutter::FlutterWarning;
use bowshock_ui::ui;
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::chip::Severity;
use bowshock_ui::widgets::glyph::Tone;
use bowshock_ui::widgets::plot::SeriesColor;

use super::{config_color, named, tone_of, Readout, Row, Section, Tag};

pub(super) fn flutter(
    out: &Output,
    run: &Run,
    analysis: Option<&FlutterAnalysis>,
    t: f64,
    units: UnitSystem,
    flutter_min: Option<f64>,
    hidden: &HashSet<ConfigId>,
) -> Readout {
    let Some(f) = analysis else {
        let rows = vec![Row::new("Flutter trace", "No usable flight samples. Check that this configuration can fly and has fins.", "")];
        return Readout::at_cursor(String::new(), vec![Section::new("margin", named("Flutter margin", out, run), "No data", rows)]);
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
    let visible: Vec<(usize, &Run)> = out.runs.iter().enumerate().filter(|(_, r)| !hidden.contains(&r.id)).collect();
    if !single && visible.len() > 1 {
        for (i, r) in visible {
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
            Row::new(
                "Shear modulus G",
                format!("{:.2}", i.shear_modulus / 1e9),
                match gov.layup {
                    Some(l) => format!("GPa · {} {}× {}", l.cloth.label(), l.plies, l.weave.label()),
                    None => "GPa".to_string(),
                },
            ),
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
    Readout::at_cursor(format!("t {t:.1} s"), sections)
}
