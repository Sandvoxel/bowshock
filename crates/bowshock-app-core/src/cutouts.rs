//! Which parts have a printed cutout (File > Print, *Print cutouts…*).

use std::f64::consts::PI;

use bowshock_model::{InternalKind, PartId, PartKind, Rocket, TipToTipLayup};

/// Whether part `id` has a cutout: a fin set, a bulkhead or bay closure, a nose, a tapered transition or a tube carrying fins.
pub fn has_cutout(rocket: &Rocket, id: PartId) -> bool {
    if let Some(r) = rocket.radial(id) {
        return r.kind.is_fin();
    }
    if let Some(p) = rocket.internal(id) {
        return p.kind.bay().is_some() || matches!(p.kind, InternalKind::Bulkhead(_));
    }
    rocket.part(id).is_some_and(|p| match p.kind {
        PartKind::NoseCone { .. } => true,
        PartKind::Transition { fore_diameter, aft_diameter, .. } => (fore_diameter - aft_diameter).abs() >= 2e-6,
        PartKind::BodyTube { .. } => rocket.radials().iter().any(|r| r.parent == id && !r.kind.is_pod()),
    })
}

/// Whether any of `ids` has a cutout.
pub fn any_cutout(rocket: &Rocket, ids: &[PartId]) -> bool {
    ids.iter().any(|&id| has_cutout(rocket, id))
}

/// One 1:1 unwrapped tip-to-tip cloth butterfly template (left fin face + body-tube arc + mirrored right fin face), coordinates in mm.
#[derive(Clone, Debug, PartialEq)]
pub struct TipToTipTemplate {
    /// Display name of the fin group.
    pub name: String,
    /// 1-based ply number (`1..=total_plies`).
    pub ply: u8,
    /// Total plies per side.
    pub total_plies: u8,
    /// Span fraction covered by this ply (`0.5..=1.0`).
    pub span_fraction: f64,
    /// Clipped span height of this ply, m.
    pub ply_span_m: f64,
    /// Body-tube circumference arc between adjacent fins (`π D / count`), m.
    pub tube_arc_m: f64,
    /// Fin root chord along the tube, m.
    pub root_chord_m: f64,
    /// Number of butterflies to cut for this ply (one per fin bay).
    pub count: usize,
    /// The composite layup specification.
    pub layup: TipToTipLayup,
    /// Closed 1:1 butterfly outer polygon in millimetres from top-left `(0, 0)`.
    pub outline_mm: Vec<(f64, f64)>,
    /// Dashed fold lines along the left and right fin roots, mm.
    pub fold_lines_mm: [((f64, f64), (f64, f64)); 2],
    /// Printable ply label (`T2T Ply k/N · Fiberglass ±45°`).
    pub label: String,
}

/// Clips an open fin planform chain `(z, h)` from root LE to root TE against the half-plane `h <= max_h`.
fn clip_planform_to_span(outline: &[(f64, f64)], max_h: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(outline.len() + 2);
    let push = |out: &mut Vec<(f64, f64)>, pt: (f64, f64)| {
        if out.last().is_none_or(|&prev| (prev.0 - pt.0).abs() > 1e-9 || (prev.1 - pt.1).abs() > 1e-9) {
            out.push(pt);
        }
    };
    for w in outline.windows(2) {
        let (p, q) = (w[0], w[1]);
        let p_in = p.1 <= max_h + 1e-12;
        let q_in = q.1 <= max_h + 1e-12;
        if p_in {
            push(&mut out, (p.0, p.1.min(max_h)));
        }
        if p_in != q_in {
            let t = (max_h - p.1) / (q.1 - p.1);
            push(&mut out, (p.0 + t * (q.0 - p.0), max_h));
        }
    }
    if let Some(&last) = outline.last() {
        if last.1 <= max_h + 1e-12 {
            push(&mut out, (last.0, last.1.min(max_h)));
        }
    }
    out
}

/// Generates one 1:1 unwrapped butterfly cloth template per ply for fin set `id` when it has a tip-to-tip layup.
pub fn tip_to_tip_templates(rocket: &Rocket, id: PartId) -> Vec<TipToTipTemplate> {
    let Some(radial) = rocket.radial(id).filter(|r| r.kind.is_fin()) else {
        return Vec::new();
    };
    let Some(layup) = radial.tip_to_tip else {
        return Vec::new();
    };
    let Some(outline) = radial.kind.planform() else {
        return Vec::new();
    };
    let full_span = radial.kind.fin_span().unwrap_or(0.0);
    if outline.len() < 3 || full_span <= 0.0 {
        return Vec::new();
    }
    let root_chord_m = radial.kind.extent();
    let diameter = rocket
        .surface_radius(radial.parent, radial.offset + root_chord_m / 2.0)
        .or_else(|| rocket.surface_radius(radial.parent, radial.offset))
        .map_or(0.0, |r| 2.0 * r);
    let count = usize::from(radial.count.max(1));
    let tube_arc_m = PI * diameter / count as f64;
    let arc_mm = tube_arc_m * 1000.0;
    let total_plies = layup.clamped_plies();
    let name = radial.display_name();

    (1..=total_plies)
        .filter_map(|ply| {
            let span_fraction = layup.ply_span_fraction(ply);
            let ply_span_m = full_span * span_fraction;
            let clipped = clip_planform_to_span(&outline, ply_span_m);
            if clipped.len() < 2 {
                return None;
            }
            let s = ply_span_m * 1000.0;
            let z_min = clipped.iter().map(|p| p.0).fold(f64::INFINITY, f64::min).min(0.0);
            let y = |z: f64| (z - z_min) * 1000.0;
            let y_le = y(clipped[0].0);
            let y_te = y(clipped[clipped.len() - 1].0);

            let mut outline_mm: Vec<(f64, f64)> = Vec::with_capacity(clipped.len() * 2);
            let push_mm = |pts: &mut Vec<(f64, f64)>, pt: (f64, f64)| {
                if pts.last().is_none_or(|&prev| (prev.0 - pt.0).abs() > 1e-9 || (prev.1 - pt.1).abs() > 1e-9) {
                    pts.push(pt);
                }
            };
            for &(z, h) in &clipped {
                push_mm(&mut outline_mm, (s - h * 1000.0, y(z)));
            }
            for &(z, h) in clipped.iter().rev() {
                push_mm(&mut outline_mm, (s + arc_mm + h * 1000.0, y(z)));
            }

            let fold_lines_mm = [((s, y_le), (s, y_te)), ((s + arc_mm, y_le), (s + arc_mm, y_te))];
            let label = format!("T2T Ply {ply}/{total_plies} \u{00B7} {} {}", layup.cloth.short_name(), layup.weave.label());
            Some(TipToTipTemplate {
                name: name.clone(),
                ply,
                total_plies,
                span_fraction,
                ply_span_m,
                tube_arc_m,
                root_chord_m,
                count,
                layup,
                outline_mm,
                fold_lines_mm,
                label,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{NoseShape, RadialKind, TipToTipCloth, TipToTipWeave};

    #[test]
    fn tip_to_tip_templates_generate_n_stepped_butterfly_patterns() {
        let mut r = Rocket::default();
        let d = 0.076;
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: d, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: d }).unwrap();
        let fins = r
            .attach_radial(tube, 0.45, 0.0, 3, RadialKind::FinSet { root_chord: 0.120, tip_chord: 0.050, span: 0.080, sweep: 0.060, thickness: 0.004 })
            .unwrap();

        assert!(tip_to_tip_templates(&r, fins).is_empty());

        let layup = TipToTipLayup::new(TipToTipCloth::Fiberglass, 3, TipToTipWeave::PlusMinus45);
        assert!(r.set_fin_tip_to_tip(fins, Some(layup)));
        let templates = tip_to_tip_templates(&r, fins);
        assert_eq!(templates.len(), 3);

        let arc_mm = PI * d * 1000.0 / 3.0;
        let expected_fracs = [1.0, 0.75, 0.5];
        for (i, (t, &frac)) in templates.iter().zip(&expected_fracs).enumerate() {
            assert_eq!(t.ply, (i + 1) as u8);
            assert_eq!(t.total_plies, 3);
            assert!((t.span_fraction - frac).abs() < 1e-12);
            assert_eq!(t.label, format!("T2T Ply {}/3 \u{00B7} Fiberglass \u{00B1}45\u{00B0}", i + 1));
            let min_x = t.outline_mm.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
            let max_x = t.outline_mm.iter().map(|p| p.0).fold(0.0, f64::max);
            let expected_w = 2.0 * (80.0 * frac) + arc_mm;
            assert!((min_x).abs() < 1e-9);
            assert!((max_x - expected_w).abs() < 1e-6, "width {max_x} vs {expected_w}");
            assert!((t.fold_lines_mm[0].0 .0 - 80.0 * frac).abs() < 1e-6);
            assert!((t.fold_lines_mm[1].0 .0 - (80.0 * frac + arc_mm)).abs() < 1e-6);
        }
    }
}
