//! Axial parts, fins and lugs of the model as the sim's body segments, fin sets and protuberances.

use bowshock_model as model;
use bowshock_model::{RadialKind, Rocket};

use crate::vehicle::{BodyKind, BodySegment, FinCrossSection, FinPlanform, FinSet, Label, Labels, NoseShape, Protuberance};

/// Launch lug wall: a tenth of its diameter, at most a millimetre (the same wall the model's mass uses).
const LUG_WALL_MAX: f64 = 0.001;

/// Maps a model nose shape to the nearest of the sim's five (see the module docs). `length` is the length of the sharp profile.
fn nose_shape(shape: model::NoseShape, length: f64, diameter: f64) -> NoseShape {
    match shape {
        model::NoseShape::Conical => return NoseShape::Conical,
        model::NoseShape::TangentOgive => return NoseShape::TangentOgive,
        model::NoseShape::VonKarman => return NoseShape::VonKarman,
        model::NoseShape::Elliptical => return NoseShape::Elliptical,
        _ => {}
    }
    if length <= 0.0 || diameter <= 0.0 {
        return NoseShape::Conical;
    }
    const SAMPLES: usize = 32;
    let model_nose = model::PartKind::NoseCone { shape, length, diameter, tip_radius: 0.0 };
    let error = |candidate: NoseShape| -> f64 {
        let seg = BodySegment {
            station: 0.0,
            length,
            fore_radius: 0.0,
            aft_radius: diameter / 2.0,
            kind: BodyKind::Nose(candidate),
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        };
        (1..SAMPLES)
            .map(|i| {
                let x = length * i as f64 / SAMPLES as f64;
                (seg.radius_at(x) - model_nose.radius_at(x)).powi(2)
            })
            .sum::<f64>()
    };
    [NoseShape::Conical, NoseShape::TangentOgive, NoseShape::VonKarman, NoseShape::Elliptical, NoseShape::Parabolic]
        .into_iter()
        .min_by(|a, b| error(*a).total_cmp(&error(*b)))
        .unwrap_or(NoseShape::Conical)
}

pub(super) fn body_segment(part: &model::Part, station: f64) -> BodySegment {
    // A blunted nose is the sharp nose of its family with the tip sphere on it: the family is matched on the sharp profile (the
    // nose's length with the cut-off added back), and the segment keeps the length as built.
    let blunt = part.kind.nose_blunt();
    let kind = match part.kind {
        model::PartKind::NoseCone { shape, length, diameter, .. } => BodyKind::Nose(nose_shape(shape, blunt.map_or(length, |b| b.sharp_length), diameter)),
        model::PartKind::BodyTube { .. } => BodyKind::Tube,
        model::PartKind::Transition { .. } => BodyKind::Transition,
    };
    BodySegment {
        station,
        length: part.kind.length(),
        fore_radius: part.kind.fore_diameter() / 2.0,
        aft_radius: part.kind.aft_diameter() / 2.0,
        kind,
        tip_radius: blunt.map_or(0.0, |b| b.tip_radius),
        roughness: part.finish.roughness(),
        aft_bore_radius: part.aft_bore_radius().unwrap_or(0.0),
    }
}

fn cross_section(section: model::FinSection) -> FinCrossSection {
    match section {
        model::FinSection::Square => FinCrossSection::Square,
        model::FinSection::Rounded => FinCrossSection::Rounded,
        model::FinSection::Airfoil => FinCrossSection::Airfoil,
        model::FinSection::DoubleWedge => FinCrossSection::DoubleWedge,
        model::FinSection::Hexagonal(f) => FinCrossSection::Hexagonal(model::FinSection::clamp_wedge_fraction(f)),
        model::FinSection::Biconvex => FinCrossSection::Biconvex,
    }
}

/// The trapezoid with the area, span and chordwise centroid of a freeform fin: `(root LE offset, root chord, tip chord, span, sweep)`.
/// `None` for a degenerate polygon.
fn equivalent_trapezoid(kind: &RadialKind) -> Option<(f64, f64, f64, f64, f64)> {
    let RadialKind::FreeformFin { points, .. } = kind else {
        return None;
    };
    let (first, last) = (points.first()?, points.last()?);
    let (area, span, (centroid_z, _)) = (kind.fin_area()?, kind.fin_span()?, kind.fin_centroid()?);
    let root_le = first.0.min(last.0);
    let mut root = (last.0 - first.0).abs();
    if area <= 0.0 || span <= 0.0 || root <= 0.0 {
        return None;
    }
    let mut tip = 2.0 * area / span - root;
    if tip < 0.0 {
        tip = 0.0;
        root = 2.0 * area / span;
    }
    // Square-root trapezoid (sweep 0) centroid from a `tip` x `span` rectangle plus the signed root triangle; sweeping by `s` moves it by `s * centroid_h / span`.
    let z0 = (tip * span * tip / 2.0 + (root - tip) * span / 2.0 * (2.0 * tip + root) / 3.0) / area;
    let centroid_h = span * (root + 2.0 * tip) / (3.0 * (root + tip));
    let sweep = (centroid_z - root_le - z0) * span / centroid_h;
    Some((root_le, root, tip, span, sweep))
}

/// Adds radial group `r` as fin sets and protuberances; copies with equal effective values fly as one set, on every pod copy at `pod_angles`.
/// Labels share the group's drag override over its sets by fin count; `whole` is a pod's own override label ([`pod_whole_label`]).
pub(super) fn add_radial(
    rocket: &Rocket,
    r: &model::RadialPart,
    pod_angles: &[f64],
    whole: Option<&Label>,
    fins: &mut Vec<FinSet>,
    prots: &mut Vec<Protuberance>,
    labels: &mut Labels,
) {
    let (Some(station), Some(base)) = (rocket.radial_station(r), rocket.radial_base_radius(r)) else {
        return;
    };
    let (fins0, prots0) = (fins.len(), prots.len());
    let own = r.angles();
    for (params, copies) in copy_sets(r) {
        let (own, copies) = (&own, &copies);
        let angles: Vec<f64> = pod_angles.iter().flat_map(|&pod| copies.iter().map(move |&i| pod + own.get(i).copied().unwrap_or(0.0))).collect();
        let place = Placement { station, base, angles, parent: r.parent, bodies: pod_angles.len().max(1) as u32 };
        add_copies(r, &params, place, fins, prots);
    }
    let label = |share: f64| match whole {
        Some(w) => w.clone(),
        None => Label { name: r.display_name(), part: Some(r.id), cd_override: r.cd_override.map(|c| c * share) },
    };
    let total_fins: u32 = fins[fins0..].iter().map(|f| f.count).sum();
    for f in &fins[fins0..] {
        labels.fin_sets.push(label(f64::from(f.count) / f64::from(total_fins.max(1))));
    }
    let lugs = prots.len() - prots0;
    for _ in 0..lugs {
        labels.protuberances.push(label(1.0 / lugs as f64));
    }
}

/// The label every component of `pod` carries when the pod's own drag override replaces theirs: the pod's name and id with a
/// drag of 0 (the override itself goes on the pod's first component). `None` without a pod override.
pub(super) fn pod_whole_label(pod: &model::RadialPart) -> Option<Label> {
    pod.cd_override.map(|_| Label { name: pod.display_name(), part: Some(pod.id), cd_override: Some(0.0) })
}

/// The label of an axial part's body segment, with `share` of its drag override.
pub(super) fn part_label(p: &model::Part, share: f64) -> Label {
    Label { name: p.display_name(), part: Some(p.id), cd_override: p.cd_override.map(|c| c * share) }
}

/// Where a set of copies stands: `station` on a surface of radius `base` of body `parent`, one copy at each of `angles`
/// (rad), spread over `bodies` identical bodies (pod copies).
struct Placement {
    station: f64,
    base: f64,
    angles: Vec<f64>,
    parent: model::PartId,
    bodies: u32,
}

/// The copies of group `r` that fly as one set: those with the same effective values, in order of first appearance.
fn copy_sets(r: &model::RadialPart) -> Vec<(model::InstanceParams, Vec<usize>)> {
    let mut sets: Vec<(model::InstanceParams, Vec<usize>)> = Vec::new();
    for index in 0..usize::from(r.count.max(1)) {
        let params = r.effective(index);
        match sets.iter_mut().find(|(known, _)| *known == params) {
            Some((_, copies)) => copies.push(index),
            None => sets.push((params, vec![index])),
        }
    }
    sets
}

/// Which copies of which fin group each entry of [`vehicle`]'s `fin_sets` is, in order: `(group id, copy indices)`; core groups first, then pods.
pub fn fin_set_sources(rocket: &Rocket) -> Vec<(model::PartId, Vec<usize>)> {
    let mut out = Vec::new();
    let pod_radials = rocket.pods().filter_map(|p| p.kind.pod_body()).flat_map(|b| b.radials());
    for r in rocket.radials().iter().chain(pod_radials) {
        if rocket.radial_station(r).is_none() || rocket.radial_base_radius(r).is_none() {
            continue;
        }
        for (params, copies) in copy_sets(r) {
            let flies = match &params.kind {
                RadialKind::FinSet { .. } | RadialKind::EllipticalFin { .. } => true,
                RadialKind::FreeformFin { .. } => equivalent_trapezoid(&params.kind).is_some(),
                _ => false,
            };
            if flies {
                out.push((r.id, copies));
            }
        }
    }
    out
}

/// The copies of the radial part `r` with the values `params`, standing where `place` says.
fn add_copies(r: &model::RadialPart, params: &model::InstanceParams, place: Placement, fins: &mut Vec<FinSet>, prots: &mut Vec<Protuberance>) {
    let Placement { station, base, angles, parent, bodies } = place;
    let count = angles.len() as u32;
    let fin = |station: f64, root_chord: f64, tip_chord: f64, span: f64, sweep: f64, thickness: f64, planform: FinPlanform| FinSet {
        count,
        station,
        body_radius: base,
        root_chord,
        tip_chord,
        span,
        sweep,
        thickness,
        cross_section: cross_section(r.cross_section),
        cant: params.cant,
        roughness: r.finish.roughness(),
        planform,
        mid_chord_cos: None,
        root_extent: None,
        angles: angles.clone(),
        parent,
        bodies,
        le_radius: r.le_radius(thickness),
    };
    match &params.kind {
        RadialKind::FinSet { root_chord, tip_chord, span, sweep, thickness } => {
            fins.push(fin(station, *root_chord, *tip_chord, *span, *sweep, *thickness, FinPlanform::Trapezoidal));
        }
        RadialKind::EllipticalFin { root_chord, span, thickness } => {
            fins.push(fin(station, *root_chord, 0.0, *span, 0.0, *thickness, FinPlanform::Elliptical));
        }
        RadialKind::FreeformFin { thickness, points } => {
            if let Some((le, root, tip, span, sweep)) = equivalent_trapezoid(&params.kind) {
                let mut f = fin(station + le, root, tip, span, sweep, *thickness, FinPlanform::Trapezoidal);
                f.mid_chord_cos = mean_mid_chord_cos(points);
                if let (Some(a), Some(b)) = (points.first(), points.last()) {
                    f.root_extent = Some((station + a.0.min(b.0), station + a.0.max(b.0)));
                }
                fins.push(f);
            }
        }
        RadialKind::LaunchLug { length, diameter } => {
            let wall = (diameter / 10.0).min(LUG_WALL_MAX);
            let lug = Protuberance::LaunchLug { station, length: *length, outer_diameter: *diameter, inner_diameter: (diameter - 2.0 * wall).max(0.0) };
            prots.extend(std::iter::repeat_n(lug, count as usize));
        }
        RadialKind::RailButton { height, diameter } => {
            let button = Protuberance::RailButton { station: station + diameter / 2.0, height: *height, diameter: *diameter };
            prots.extend(std::iter::repeat_n(button, count as usize));
        }
        // A pod is flown through its parts, not as a radial part (see `vehicle`).
        RadialKind::Pod { .. } => {}
    }
}

/// Span-averaged cosine of the mid-chord sweep of a freeform fin outline, from spanwise strips (Niskanen 2009, §3.2.2); `None` without span or root.
fn mean_mid_chord_cos(points: &[(f64, f64)]) -> Option<f64> {
    const STRIPS: usize = 100;
    let span = points.iter().map(|p| p.1).fold(0.0, f64::max);
    let top = points.iter().position(|p| p.1 >= span)?;
    if span <= 0.0 || points.len() < 3 || top == 0 || top == points.len() - 1 {
        return None;
    }
    let top_last = points.iter().rposition(|p| p.1 >= span)?;
    let leading: Vec<(f64, f64)> = points[..=top].to_vec();
    let trailing: Vec<(f64, f64)> = points[top_last..].iter().rev().copied().collect();
    // Axial position where a chain (rising in span) first reaches span `y`.
    let at = |chain: &[(f64, f64)], y: f64| -> f64 {
        for w in chain.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            if y <= y1.max(y0) && y >= y0.min(y1) {
                return if (y1 - y0).abs() < 1e-15 { x1 } else { x0 + (x1 - x0) * (y - y0) / (y1 - y0) };
            }
        }
        chain.last().map_or(0.0, |p| p.0)
    };
    let mid = |y: f64| 0.5 * (at(&leading, y) + at(&trailing, y));
    let dy = span / STRIPS as f64;
    let sum: f64 = (0..STRIPS).map(|i| dy / (mid((i + 1) as f64 * dy) - mid(i as f64 * dy)).hypot(dy)).sum();
    Some(sum / STRIPS as f64)
}
