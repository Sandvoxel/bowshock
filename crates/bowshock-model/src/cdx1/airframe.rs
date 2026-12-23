//! Airframe walk: the rocket's stages as RASAero II components (inches), with warnings for what it cannot hold.

use super::{DIA_TOL, IN, TOL};
use crate::geometry::{FinSection, NoseShape, PartKind, RadialKind, RadialPart};
use crate::rocket::Rocket;
use crate::PartId;

/// One trapezoidal fin set in RASAero II's terms (inches).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fin {
    pub(super) count: u8,
    pub(super) chord: f64,
    pub(super) tip: f64,
    pub(super) span: f64,
    pub(super) sweep: f64,
    pub(super) thickness: f64,
    /// Leading-edge radius.
    pub(super) le_radius: f64,
    /// From the base of the tube to the fin's leading edge at the root.
    pub(super) location: f64,
    pub(super) section: &'static str,
    pub(super) fx1: f64,
    pub(super) fx3: f64,
}

/// Rail guide and launch lug of one component (inches); `(diameter, height or length)`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Guides {
    pub(super) rail: Option<(f64, f64)>,
    pub(super) lug: Option<(f64, f64)>,
}

/// One RASAero II component in the order of the file, lengths and diameters in inches.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Component {
    Nose { length: f64, diameter: f64, shape: &'static str, blunt: f64, power: Option<f64> },
    Tube { length: f64, diameter: f64, location: f64, guides: Guides, boattail: Option<(f64, f64)>, fin: Option<Fin> },
    Transition { length: f64, rear: f64, location: f64 },
    BoatTail { length: f64, front: f64, rear: f64, location: f64, fin: Option<Fin> },
    Booster { length: f64, diameter: f64, inside: f64, location: f64, shoulder: f64, guides: Guides, boattail: Option<(f64, f64)>, fin: Fin },
}

/// The sustainer: nose, tubes (each with its own fins), transitions, and a boattail when it is the last stage.
pub(super) fn sustainer(rocket: &Rocket, stations: &[f64], idxs: &[usize], last: bool, cur: &mut f64, comps: &mut Vec<Component>, warnings: &mut Vec<String>) {
    let parts = rocket.parts();
    // RASAero II models two rail guides (or lugs) per tube it is told of: the stage's go on the first tube that has any.
    let tube_ids: Vec<PartId> = idxs.iter().filter(|&&i| matches!(parts[i].kind, PartKind::BodyTube { .. })).map(|&i| parts[i].id).collect();
    let mut guides = guides_of(rocket, &tube_ids, warnings);
    let host = tube_ids
        .iter()
        .copied()
        .find(|id| rocket.radials().iter().any(|r| r.parent == *id && matches!(r.kind, RadialKind::RailButton { .. } | RadialKind::LaunchLug { .. })));
    for (n, &i) in idxs.iter().enumerate() {
        let part = &parts[i];
        let at = stations[i];
        match part.kind {
            PartKind::NoseCone { shape, length, diameter, tip_radius } => {
                let (name, power) = nose_shape(shape, warnings);
                comps.push(Component::Nose { length: length * IN, diameter: diameter * IN, shape: name, blunt: tip_radius * IN, power });
                *cur = diameter;
            }
            PartKind::BodyTube { length, diameter } => {
                warn_diameter_step(*cur, diameter, &part.display_name(), warnings);
                tube(
                    rocket,
                    part.id,
                    at,
                    length,
                    diameter,
                    if host == Some(part.id) { std::mem::take(&mut guides) } else { Guides::default() },
                    comps,
                    warnings,
                );
                *cur = diameter;
            }
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                warn_diameter_step(*cur, fore_diameter, &part.display_name(), warnings);
                let ends = n + 1 == idxs.len();
                if ends && aft_diameter < fore_diameter - DIA_TOL {
                    if last {
                        let fin = fins_of(rocket, part.id, at + length, warnings).into_iter().next();
                        if let Some(Component::Tube { boattail, .. }) = comps.last_mut() {
                            *boattail = Some((length * IN, aft_diameter * IN));
                        }
                        comps.push(Component::BoatTail { length: length * IN, front: fore_diameter * IN, rear: aft_diameter * IN, location: at * IN, fin });
                    } else {
                        warnings.push(format!(
                            "{}: a boattail at the end of an upper stage is nested in the next stage in RASAero II and is left out ({:.2} in long)",
                            part.display_name(),
                            length * IN
                        ));
                        continue;
                    }
                } else {
                    if !fins_of(rocket, part.id, at + length, warnings).is_empty() {
                        warnings
                            .push(format!("{}: RASAero II puts fins on body tubes and boattails, not on transitions; they are left out", part.display_name()));
                    }
                    comps.push(Component::Transition { length: length * IN, rear: aft_diameter * IN, location: at * IN });
                }
                *cur = aft_diameter;
            }
        }
    }
}

/// A booster: the stage below the one ahead of it, as a single tube.
pub(super) fn booster(rocket: &Rocket, stations: &[f64], idxs: &[usize], last: bool, cur: &mut f64, comps: &mut Vec<Component>, warnings: &mut Vec<String>) {
    let parts = rocket.parts();
    let Some(&first) = idxs.first() else {
        return;
    };
    let inside = *cur;
    let location = stations[first];
    let mut shoulder = 0.0;
    let mut diameter = inside;
    let mut tube_start = location;
    let mut tube_len = 0.0;
    let mut tube_ids: Vec<PartId> = Vec::new();
    let mut boattail: Option<(f64, f64)> = None;
    let mut first_name = String::new();
    for (n, &i) in idxs.iter().enumerate() {
        let part = &parts[i];
        let at = stations[i];
        match part.kind {
            PartKind::NoseCone { .. } => {}
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                if n == 0 {
                    warn_diameter_step(inside, fore_diameter, &part.display_name(), warnings);
                    shoulder = length;
                    diameter = aft_diameter;
                    tube_start = at + length;
                    if !fins_of(rocket, part.id, at + length, warnings).is_empty() {
                        warnings.push(format!("{}: RASAero II puts fins on tubes, not on a booster's transition; they are left out", part.display_name()));
                    }
                } else if n + 1 == idxs.len() && aft_diameter < fore_diameter - DIA_TOL && last {
                    boattail = Some((length * IN, aft_diameter * IN));
                } else if n + 1 == idxs.len() && aft_diameter < fore_diameter - DIA_TOL {
                    warnings.push(format!(
                        "{}: a boattail at the end of an upper stage is nested in the next stage in RASAero II and is left out",
                        part.display_name()
                    ));
                } else {
                    warnings.push(format!(
                        "{}: a booster is one tube in RASAero II; this transition and everything aft of it in the stage is left out",
                        part.display_name()
                    ));
                    break;
                }
            }
            PartKind::BodyTube { length, diameter: d } => {
                if tube_ids.is_empty() {
                    if n == 0 {
                        diameter = d;
                        warn_diameter_step(inside, d, &part.display_name(), warnings);
                    } else {
                        warn_diameter_step(diameter, d, &part.display_name(), warnings);
                        diameter = d;
                    }
                    first_name = part.display_name();
                } else if (d - diameter).abs() > DIA_TOL {
                    warnings.push(format!(
                        "{}: a booster is one tube in RASAero II; a tube of another diameter ({:.2} in) aft of {first_name} is left out",
                        part.display_name(),
                        d * IN
                    ));
                    break;
                }
                tube_ids.push(part.id);
                tube_len += length;
            }
        }
    }
    if tube_ids.is_empty() {
        warnings.push("a stage has no body tube, so RASAero II has no booster for it".to_string());
        return;
    }
    let tube_end = tube_start + tube_len;
    let mut all: Vec<Fin> = Vec::new();
    for &id in &tube_ids {
        all.extend(fins_of(rocket, id, tube_end, warnings));
    }
    let guides = guides_of(rocket, &tube_ids, warnings);
    let fin = match all.len() {
        0 => {
            warnings.push(format!(
                "{first_name}: RASAero II needs fins on every booster; a vanishingly small set (0.01 in) was written, which changes the aerodynamics by well under 0.1 %"
            ));
            Fin {
                count: 3,
                chord: 0.02,
                tip: 0.01,
                span: 0.01,
                sweep: 0.0,
                thickness: 0.001,
                le_radius: 0.0,
                location: 0.02,
                section: "Square",
                fx1: 0.0,
                fx3: 0.0,
            }
        }
        1 => all.remove(0),
        n => {
            warnings.push(format!("{first_name}: RASAero II holds one fin set per booster; {} further fin set(s) are left out", n - 1));
            all.remove(0)
        }
    };
    comps.push(Component::Booster {
        length: tube_len * IN,
        diameter: diameter * IN,
        inside: inside * IN,
        location: location * IN,
        shoulder: shoulder * IN,
        guides,
        boattail,
        fin,
    });
    *cur = diameter;
}

/// A body tube, split in several RASAero components when it carries several fin sets (each RASAero tube holds one).
fn tube(rocket: &Rocket, id: PartId, at: f64, length: f64, diameter: f64, guides: Guides, comps: &mut Vec<Component>, warnings: &mut Vec<String>) {
    let end = at + length;
    let mut sets: Vec<&RadialPart> = rocket.radials().iter().filter(|r| r.parent == id && r.kind.is_fin()).collect();
    sets.sort_by(|a, b| rocket.radial_station(a).unwrap_or(0.0).total_cmp(&rocket.radial_station(b).unwrap_or(0.0)));
    if sets.len() <= 1 {
        let fin = fins_of(rocket, id, end, warnings).into_iter().next();
        comps.push(Component::Tube { length: length * IN, diameter: diameter * IN, location: at * IN, guides, boattail: None, fin });
        return;
    }
    // Several sets: cut the tube behind each set's root (or at the next set's leading edge when they overlap).
    let mut start = at;
    for (k, set) in sets.iter().enumerate() {
        let le = rocket.radial_station(set).unwrap_or(at);
        let te = le + set.kind.extent();
        let seg_end = match sets.get(k + 1) {
            Some(next) => {
                let next_le = rocket.radial_station(next).unwrap_or(end);
                if te > next_le + TOL {
                    warnings.push(format!(
                        "{}: two fin sets overlap along the tube; RASAero II holds them as separate tubes, so the first one overhangs the cut",
                        set.name.clone().unwrap_or_else(|| "Fin set".to_string())
                    ));
                }
                te.min(next_le)
            }
            None => end,
        };
        let seg_end = seg_end.max(start).min(end);
        let fin = to_fin(set, le, seg_end, warnings);
        comps.push(Component::Tube {
            length: (seg_end - start) * IN,
            diameter: diameter * IN,
            location: start * IN,
            guides: if k == 0 { guides } else { Guides::default() },
            boattail: None,
            fin: Some(fin),
        });
        start = seg_end;
    }
}

/// The fin sets standing on `parent`, as RASAero fin sets measured back from `base` (a station, m).
fn fins_of(rocket: &Rocket, parent: PartId, base: f64, warnings: &mut Vec<String>) -> Vec<Fin> {
    rocket
        .radials()
        .iter()
        .filter(|r| r.parent == parent && r.kind.is_fin())
        .map(|r| to_fin(r, rocket.radial_station(r).unwrap_or(base), base, warnings))
        .collect()
}

fn to_fin(r: &RadialPart, le: f64, base: f64, warnings: &mut Vec<String>) -> Fin {
    let name = r.name.clone().unwrap_or_else(|| "Fin set".to_string());
    let (root, tip, span, sweep, thickness) = trapezoid(&r.kind, &name, warnings);
    let mean = (root + tip) / 2.0 * IN;
    let (section, fx1, fx3) = match r.cross_section {
        FinSection::Square => ("Square", 0.0, 0.0),
        FinSection::Rounded => ("Rounded", 0.0, 0.0),
        FinSection::Airfoil => ("Subsonic NACA", 0.0, 0.0),
        FinSection::DoubleWedge => ("Double Wedge", 0.5 * mean, 0.0),
        FinSection::Hexagonal(f) => {
            let f = FinSection::clamp_wedge_fraction(f);
            ("Hexagonal", f * mean, f * mean)
        }
        FinSection::Biconvex => ("Biconvex", 0.0, 0.0),
    };
    let mut location = (base - le) * IN;
    if location < 0.0 {
        warnings.push(format!(
            "{name}: the fins start behind the tube's base; RASAero II measures their position back from the base, so they were moved flush with it"
        ));
        location = 0.0;
    }
    Fin {
        count: r.count,
        chord: root * IN,
        tip: tip * IN,
        span: span * IN,
        sweep: sweep * IN,
        thickness: thickness * IN,
        le_radius: if matches!(r.cross_section, FinSection::Square | FinSection::Rounded) { 0.0 } else { r.le_radius(thickness) * IN },
        location,
        section,
        fx1,
        fx3,
    }
}

/// The trapezoid `(root chord, tip chord, span, sweep, thickness)` (m) a fin is flown as; elliptical and freeform fins become the trapezoid of the
/// same area, span, root chord and centroid, with a warning.
fn trapezoid(kind: &RadialKind, name: &str, warnings: &mut Vec<String>) -> (f64, f64, f64, f64, f64) {
    match *kind {
        RadialKind::FinSet { root_chord, tip_chord, span, sweep, thickness } => (root_chord, tip_chord, span, sweep, thickness),
        _ => {
            let thickness = kind.thickness().unwrap_or(0.0);
            let root = kind.extent();
            let span = kind.fin_span().unwrap_or(0.0);
            let area = kind.fin_area().unwrap_or(0.0);
            let cz = kind.fin_centroid().map_or(root / 2.0, |c| c.0);
            let tip = if span > 0.0 { (2.0 * area / span - root).clamp(0.0, root) } else { 0.0 };
            let sweep = if span > 0.0 && root + 2.0 * tip > 0.0 {
                ((6.0 * area * cz - span * (root * root + root * tip + tip * tip)) / (span * (root + 2.0 * tip))).max(0.0)
            } else {
                0.0
            };
            warnings.push(format!(
                "{name}: RASAero II has only trapezoidal fins; this {} fin is written as the trapezoid of the same area, span and root chord",
                kind.fin_planform().map_or("shaped", |p| p.name()).to_lowercase()
            ));
            (root, tip, span, sweep, thickness)
        }
    }
}

/// Rail guide and launch lug of the tubes `ids` as the equal-area pair RASAero II models (it charges drag for one of two): lug diameter
/// `sqrt(Σ n d² / 2)`, rail guide diameter and height both scaled by `sqrt(Σ n d h / (2 d₁ h₁))` of the first guide.
fn guides_of(rocket: &Rocket, ids: &[PartId], warnings: &mut Vec<String>) -> Guides {
    let mut g = Guides::default();
    let (mut rails, mut lugs) = (0u32, 0u32);
    let (mut rail_area, mut lug_area) = (0.0, 0.0);
    for r in rocket.radials().iter().filter(|r| ids.contains(&r.parent)) {
        let count = f64::from(r.count);
        match r.kind {
            RadialKind::RailButton { height, diameter } => {
                rails += u32::from(r.count);
                rail_area += count * diameter * height * IN * IN;
                g.rail.get_or_insert((diameter * IN, height * IN));
            }
            RadialKind::LaunchLug { length, diameter } => {
                lugs += u32::from(r.count);
                lug_area += count * diameter * diameter * IN * IN;
                g.lug.get_or_insert((diameter * IN, length * IN));
            }
            _ => {}
        }
    }
    if let Some((d, h)) = g.rail.as_mut() {
        let s = if *d * *h > 0.0 { (rail_area / (2.0 * *d * *h)).sqrt() } else { 1.0 };
        *d *= s;
        *h *= s;
    }
    if let Some((d, _)) = g.lug.as_mut() {
        *d = (lug_area / 2.0).sqrt();
    }
    if rails != 0 && rails != 2 {
        warnings.push(format!(
            "this tube has {rails} rail guide(s); RASAero II always models two, so the dimensions written are those of a pair with the same total frontal area"
        ));
    }
    if lugs != 0 && lugs != 2 {
        warnings.push(format!(
            "this tube has {lugs} launch lug(s); RASAero II always models two, so the diameter written is that of a pair with the same total frontal area"
        ));
    }
    if g.rail.is_some() && g.lug.is_some() {
        warnings.push("RASAero II takes one kind of launch guide per tube; the launch lug is left out in favour of the rail guide".to_string());
        g.lug = None;
    }
    g
}

fn warn_diameter_step(cur: f64, diameter: f64, name: &str, warnings: &mut Vec<String>) {
    if cur > 0.0 && (cur - diameter).abs() > DIA_TOL {
        warnings.push(format!(
            "{name}: its diameter ({:.3} in) differs from the one ahead ({:.3} in) by a step; RASAero II has no steps, so the file holds the diameters as they are",
            diameter * IN,
            cur * IN
        ));
    }
}

/// RASAero II's name for a nose shape (and its power law exponent).
fn nose_shape(shape: NoseShape, warnings: &mut Vec<String>) -> (&'static str, Option<f64>) {
    match shape {
        NoseShape::Conical => ("Conical", None),
        NoseShape::TangentOgive => ("Tangent Ogive", None),
        NoseShape::VonKarman => ("Von Karman Ogive", None),
        NoseShape::Elliptical => ("Elliptical", None),
        NoseShape::Parabolic => ("Parabolic", None),
        NoseShape::PowerSeries(n) => ("Power Law", Some(n.clamp(0.01, 1.0))),
        NoseShape::Haack(c) => {
            if (c - 1.0 / 3.0).abs() < 1e-6 {
                ("LV-Haack", None)
            } else if c.abs() < 1e-6 {
                ("Von Karman Ogive", None)
            } else {
                let name = if c < 1.0 / 6.0 {
                    "Von Karman Ogive"
                } else if c < 0.5 {
                    "LV-Haack"
                } else {
                    "Tangent Ogive"
                };
                warnings.push(format!(
                    "a Haack nose with C = {c:.3} is written as RASAero II's nearest shape, {name} (it has Von Karman, C = 0, and LV-Haack, C = 1/3)"
                ));
                (name, None)
            }
        }
    }
}
