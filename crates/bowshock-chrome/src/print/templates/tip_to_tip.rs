//! 1:1 unwrapped tip-to-tip butterfly cloth templates for PDF cutout sheets.

use bowshock_app_core::cutouts::{tip_to_tip_templates, TipToTipTemplate};
use bowshock_model::{RadialPart, Rocket, TipToTipWeave};
use bowshock_ui::units::UnitSystem;

use super::{label_lines, len, Drawing, Only, OUTLINE};

/// All tip-to-tip butterfly cloth templates for the selected fin sets.
pub fn tip_to_tip_drawings(rocket: &Rocket, units: UnitSystem, only: Only) -> Vec<Drawing> {
    let mut out = Vec::new();
    for radial in rocket.radials().iter().filter(|r| r.kind.is_fin() && only.has(r.id)) {
        out.extend(for_fin(rocket, radial, units));
    }
    out
}

/// One 1:1 butterfly drawing per ply of `radial`'s tip-to-tip layup (empty if plain).
pub(super) fn for_fin(rocket: &Rocket, radial: &RadialPart, units: UnitSystem) -> Vec<Drawing> {
    tip_to_tip_templates(rocket, radial.id).into_iter().map(|t| render(&t, units)).collect()
}

/// Renders one unwrapped butterfly ply: closed outer profile, dashed root fold lines, weave grain arrow and labels.
fn render(t: &TipToTipTemplate, units: UnitSystem) -> Drawing {
    let mut d = Drawing::new();
    let max_x = t.outline_mm.iter().map(|p| p.0).fold(0.0, f64::max);
    let max_y = t.outline_mm.iter().map(|p| p.1).fold(0.0, f64::max);

    d.path(t.outline_mm.clone(), true, OUTLINE, None);
    for (a, b) in t.fold_lines_mm {
        d.path(vec![a, b], false, 0.2, Some(1.5));
    }

    draw_grain_arrow(&mut d, t);

    let pct = (t.span_fraction * 100.0).round() as u32;
    let lines = vec![
        t.label.clone(),
        format!("{} \u{00B7} {pct}% span ({}) \u{00B7} Tube arc {}", t.name, len(t.ply_span_m, units), len(t.tube_arc_m, units)),
        format!("Cut {} \u{00B7} Dashed lines: fin-root folds", t.count),
    ];
    d.h = label_lines(&mut d, max_y + 3.0, &lines);
    d.fit_width(max_x);
    d
}

/// Draws crossed double-headed weave grain arrows (`0/90°` or `±45°`) centered in the body-tube wrap panel.
fn draw_grain_arrow(d: &mut Drawing, t: &TipToTipTemplate) {
    let (left, right) = (t.fold_lines_mm[0], t.fold_lines_mm[1]);
    let w = (right.0 .0 - left.0 .0).abs();
    let h = (left.1 .1 - left.0 .1).abs();
    if w < 6.0 || h < 6.0 {
        return;
    }
    let cx = 0.5 * (left.0 .0 + right.0 .0);
    let cy = 0.5 * (left.0 .1 + left.1 .1);
    let arm = (w.min(h) * 0.28).clamp(4.0, 14.0);
    let angles: [f64; 2] = match t.layup.weave {
        TipToTipWeave::ZeroNinety => [0.0, std::f64::consts::FRAC_PI_2],
        TipToTipWeave::PlusMinus45 => [std::f64::consts::FRAC_PI_4, -std::f64::consts::FRAC_PI_4],
    };
    let barb = (arm * 0.25).clamp(1.2, 2.5);
    for theta in angles {
        let (dx, dy) = (theta.cos(), theta.sin());
        let (nx, ny) = (-dy, dx);
        let p0 = (cx - arm * dx, cy - arm * dy);
        let p1 = (cx + arm * dx, cy + arm * dy);
        d.path(vec![p0, p1], false, 0.2, None);
        // Arrowheads at both ends of the grain axis.
        d.path(
            vec![
                (p1.0 - barb * dx + 0.5 * barb * nx, p1.1 - barb * dy + 0.5 * barb * ny),
                p1,
                (p1.0 - barb * dx - 0.5 * barb * nx, p1.1 - barb * dy - 0.5 * barb * ny),
            ],
            false,
            0.2,
            None,
        );
        d.path(
            vec![
                (p0.0 + barb * dx + 0.5 * barb * nx, p0.1 + barb * dy + 0.5 * barb * ny),
                p0,
                (p0.0 + barb * dx - 0.5 * barb * nx, p0.1 + barb * dy - 0.5 * barb * ny),
            ],
            false,
            0.2,
            None,
        );
    }
}
