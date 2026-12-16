//! Full-size 1:1 templates in mm: fin outlines, rings, bulkheads, flat cone patterns and a fin-marking strip. [`emit`] tiles
//! them over pages under a ruler check square; a frustum unrolls to a cone sector (`θ = 2π·r2/ρ2`).

use std::f64::consts::{PI, TAU};

use bowshock_model::{
    hardware_wire, instance_letter, Face, FinTab, InternalKind, InternalPart, NoseShape, Part, PartId, PartKind, Piece, PieceKind, RadialKind, Rocket,
};

use super::pdf::Page;
#[cfg(test)]
use super::pdf::{PageSize, Pdf};
use bowshock_ui::ui;
use bowshock_ui::units::{Quantity, UnitSystem};

/// Which parts get templates: every part, or only the listed ones (the selection).
#[derive(Clone, Copy, Debug)]
pub struct Only<'a>(pub Option<&'a [PartId]>);

impl Only<'_> {
    /// Every part.
    pub const ALL: Only<'static> = Only(None);

    fn has(self, id: PartId) -> bool {
        self.0.is_none_or(|ids| ids.contains(&id))
    }
}

/// Page margin, mm (half an inch).
pub const MARGIN: f64 = 12.7;
/// Height of the title line above the drawing area, mm.
const HEADER: f64 = 10.0;
/// Height of the calibration strip under the drawing area, mm.
const FOOTER: f64 = 31.0;
/// How far neighbouring tiles of a big drawing overlap, mm.
const OVERLAP: f64 = 10.0;
/// Gap between packed drawings, mm.
const GAP: f64 = 6.0;
/// How many gores make up a curved nose.
const GORES: usize = 6;
/// Width of the glue tab of a flat pattern, mm.
const GLUE_TAB: f64 = 10.0;
/// The largest side a pattern is drawn at, mm.
const MAX_SIDE: f64 = 1500.0;
/// Line spacing of the labels under a drawing, mm.
const LINE: f64 = 4.0;
/// Stroke width of outlines, mm.
const OUTLINE: f64 = 0.25;

/// One mark of a [`Drawing`].
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A polyline or polygon.
    Path { pts: Vec<(f64, f64)>, closed: bool, width: f64, dash: Option<f64> },
    /// A circle.
    Circle { c: (f64, f64), r: f64, width: f64 },
    /// Text, baseline start, size in pt.
    Text { at: (f64, f64), size: f64, bold: bool, s: String },
}

/// Something to print at full size, in millimetres from its top-left corner.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// Width, mm.
    pub w: f64,
    /// Height, mm.
    pub h: f64,
    /// The marks.
    pub items: Vec<Item>,
}

impl Drawing {
    fn new() -> Drawing {
        Drawing { w: 0.0, h: 0.0, items: Vec::new() }
    }

    fn path(&mut self, pts: Vec<(f64, f64)>, closed: bool, width: f64, dash: Option<f64>) {
        self.items.push(Item::Path { pts, closed, width, dash });
    }

    fn text(&mut self, at: (f64, f64), size: f64, bold: bool, s: impl Into<String>) {
        self.items.push(Item::Text { at, size, bold, s: s.into() });
    }

    /// Makes the drawing at least as wide as its widest text and as the shapes.
    fn fit_width(&mut self, shape_w: f64) {
        let text_w = self
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Text { at, size, bold, s } => Some(at.0 + Page::text_width(*size, *bold, s)),
                _ => None,
            })
            .fold(0.0, f64::max);
        self.w = shape_w.max(text_w);
    }

    /// Draws the part of the drawing from `shift` on at `origin` on `page` (the caller clips).
    fn draw(&self, page: &mut Page, origin: (f64, f64), shift: (f64, f64)) {
        let at = |p: (f64, f64)| (origin.0 + p.0 - shift.0, origin.1 + p.1 - shift.1);
        for item in &self.items {
            match item {
                Item::Path { pts, closed, width, dash } => {
                    let pts: Vec<(f64, f64)> = pts.iter().map(|&p| at(p)).collect();
                    page.path(&pts, *closed, *width, *dash);
                }
                Item::Circle { c, r, width } => page.circle(at(*c), *r, *width),
                Item::Text { at: p, size, bold, s } => page.text(at(*p), *size, *bold, s),
            }
        }
    }

    /// The bounding box `(min x, min y, max x, max y)` of every path.
    #[cfg(test)]
    pub fn path_bbox(&self) -> Option<(f64, f64, f64, f64)> {
        let mut b: Option<(f64, f64, f64, f64)> = None;
        for p in self.items.iter().filter_map(|i| match i {
            Item::Path { pts, .. } => Some(pts),
            _ => None,
        }) {
            for &(x, y) in p {
                b = Some(b.map_or((x, y, x, y), |(a, c, d, e)| (a.min(x), c.min(y), d.max(x), e.max(y))));
            }
        }
        b
    }
}

fn len(v: f64, units: UnitSystem) -> String {
    ui::with_unit(v, Quantity::Length, units)
}

/// A drawing of the label lines `lines` at 8 pt, the first bold.
fn label_lines(d: &mut Drawing, top: f64, lines: &[String]) -> f64 {
    for (i, line) in lines.iter().enumerate() {
        d.text((0.0, top + LINE * (i as f64 + 1.0) - 1.0), 7.5, i == 0, line.clone());
    }
    top + LINE * lines.len() as f64 + 1.0
}

/// The fin templates: one per fin group, and one more for every copy whose planform differs from the group's.
pub fn fin_drawings(rocket: &Rocket, units: UnitSystem, only: Only) -> Vec<Drawing> {
    let mut out = Vec::new();
    for radial in rocket.radials().iter().filter(|r| r.kind.is_fin() && only.has(r.id)) {
        // Copies sharing a planform share a template.
        let mut kinds: Vec<(RadialKind, Vec<usize>)> = Vec::new();
        for i in 0..usize::from(radial.count.max(1)) {
            let kind = radial.effective(i).kind;
            match kinds.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, copies)) => copies.push(i),
                None => kinds.push((kind, vec![i])),
            }
        }
        let several = kinds.len() > 1;
        for (kind, copies) in kinds {
            let name = if several {
                let letters: Vec<String> = copies.iter().map(|&i| instance_letter(radial.copy_index(i))).collect();
                format!("{} ({})", radial.display_name(), letters.join(", "))
            } else {
                radial.display_name()
            };
            if let Some(d) = fin_drawing(&name, &kind, copies.len(), radial.material.name(), radial.tab, units) {
                out.push(d);
            }
        }
        out.extend(tip_to_tip::for_fin(rocket, radial, units));
    }
    out
}

/// One fin's outline at 1:1 with the root along the bottom, the through-the-wall tab below it and the labels under that.
fn fin_drawing(name: &str, kind: &RadialKind, count: usize, material: &str, tab: Option<FinTab>, units: UnitSystem) -> Option<Drawing> {
    let outline = kind.planform()?;
    let span = outline.iter().map(|p| p.1).fold(0.0, f64::max) * 1000.0;
    let right = outline.iter().map(|p| p.0).fold(0.0, f64::max) * 1000.0;
    let root = kind.extent() * 1000.0;
    let mut d = Drawing::new();
    d.path(outline.iter().map(|&(z, h)| (z * 1000.0, span - h * 1000.0)).collect(), true, OUTLINE, None);
    let mut shape_w = right.max(root);
    let mut below = span;
    if let Some(t) = tab {
        let (x0, x1, depth) = (t.position * 1000.0, (t.position + t.length) * 1000.0, t.height * 1000.0);
        d.path(vec![(x0, span), (x1, span), (x1, span + depth), (x0, span + depth)], true, OUTLINE, None);
        shape_w = shape_w.max(x1);
        below = span + depth;
    }
    d.path(vec![(0.0, span), (root, span)], false, 0.2, Some(1.5));
    d.text((root + 1.5, span + 0.8), 6.0, false, "Body surface");
    let mut lines = vec![name.to_string()];
    let thickness = kind.thickness().map_or(String::new(), |t| format!("Thickness {}, ", len(t, units)));
    lines.push(format!("{thickness}{material}"));
    lines.push(match kind {
        RadialKind::FinSet { root_chord, tip_chord, span, sweep, .. } => {
            format!("Root {} · Tip {} · Span {} · Sweep {}", len(*root_chord, units), len(*tip_chord, units), len(*span, units), len(*sweep, units))
        }
        _ => format!("Root {} · Span {}", len(kind.extent(), units), len(kind.fin_span().unwrap_or(0.0), units)),
    });
    if tab.is_some() {
        lines.push("Through-the-wall tab below the root".to_string());
    }
    lines.push(format!("Cut {count}"));
    d.h = label_lines(&mut d, below + 3.0, &lines);
    d.fit_width(shape_w);
    Some(d)
}

/// The centering rings and bulkheads with their caps, and the closures of avionics bays, largest first: the outer and inner circle, a
/// centre cross, the holes of the rods and bolts through them and the dimensions.
pub fn ring_drawings(rocket: &Rocket, units: UnitSystem, only: Only) -> Vec<Drawing> {
    let mut out = Vec::new();
    for part in rocket.internals().iter().filter(|p| only.has(p.id)) {
        if part.kind.bay().is_some() || matches!(part.kind, InternalKind::Bulkhead(_)) {
            out.extend(disc_drawings(rocket, part, units));
        }
    }
    out.sort_by(|a, b| b.w.total_cmp(&a.w));
    out
}

/// A hole through a disc template: where it is from the disc's centre (right, down) and how wide, mm.
struct Hole {
    at: (f64, f64),
    d: f64,
}

/// A disc template: the outer circle of diameter `od` mm, the inner one of `id` (none when 0), a centre cross, the `holes` and the
/// label `lines` centred under it.
fn disc_drawing(lines: &[String], od: f64, id: f64, holes: &[Hole]) -> Drawing {
    let mut d = Drawing::new();
    // The widest label decides the width; the circles are centred in it.
    let text_w = lines.iter().map(|l| Page::text_width(7.5, false, l)).fold(0.0, f64::max);
    let w = od.max(text_w);
    let c = (w / 2.0, od / 2.0);
    d.items.push(Item::Circle { c, r: od / 2.0, width: OUTLINE });
    if id > 0.0 {
        d.items.push(Item::Circle { c, r: id / 2.0, width: OUTLINE });
    }
    for hole in holes {
        d.items.push(Item::Circle { c: (c.0 + hole.at.0, c.1 + hole.at.1), r: hole.d / 2.0, width: OUTLINE });
    }
    let arm = (od / 4.0).min(4.0);
    d.path(vec![(c.0 - arm, c.1), (c.0 + arm, c.1)], false, 0.15, None);
    d.path(vec![(c.0, c.1 - arm), (c.0, c.1 + arm)], false, 0.15, None);
    let mut label = Drawing::new();
    d.h = label_lines(&mut label, od + 3.0, lines);
    // Centre the labels under the circles.
    for item in label.items {
        if let Item::Text { at, size, bold, s } = item {
            let x = (w - Page::text_width(size, bold, &s)) / 2.0;
            d.text((x.max(0.0) + at.0, at.1), size, bold, s);
        }
    }
    d.w = w;
    d
}

/// The length of a solid of a bay or a bulkhead along the axis, to the micrometre: its two faces are stations that differ by rounding noise, which
/// would show as a different last digit between the fore and aft end.
pub(super) fn piece_length(piece: &Piece) -> f64 {
    (piece.length() * 1e6).round() / 1e6
}

/// What a solid of a bay or a bulkhead is called: "Fore plug", "Aft cap", "Rod", "U-bolt", "Eyebolt", "Ring" (the disc of a bulkhead
/// with a hole), "Bulkhead" or "Cup sides".
pub(super) fn piece_name(piece: &Piece) -> String {
    let side = match piece.side {
        Some(Face::Fore) => "Fore ",
        Some(Face::Aft) => "Aft ",
        None => "",
    };
    let what = match piece.kind {
        PieceKind::Disc if piece.side.is_none() => {
            if piece.inner > 0.0 {
                "ring"
            } else {
                "bulkhead"
            }
        }
        PieceKind::Disc => "plug",
        PieceKind::Cap => "cap",
        PieceKind::Wall => "cup sides",
        PieceKind::Rod => "rod",
        PieceKind::UBolt => "U-bolt",
        PieceKind::Eyebolt => "eyebolt",
    };
    let name = format!("{side}{what}");
    let mut chars = name.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or(name)
}

/// The templates of one avionics bay or bulkhead: a bay's plug and stepped-end cap, or a bulkhead's disc (with a ring's hole, a
/// cup's note) and cap, each with the holes rods and hardware make. Rod holes stand at their circle and angle (0° at the right, counter-clockwise).
fn disc_drawings(rocket: &Rocket, part: &InternalPart, units: UnitSystem) -> Vec<Drawing> {
    let bay = part.kind.bay().is_some();
    let pieces = if bay { rocket.bay_pieces(part.id) } else { rocket.bulkhead_pieces(part.id) };
    let Some(wire) = pieces.iter().find(|p| p.kind == PieceKind::Disc).map(|p| hardware_wire(p.diameter)) else { return Vec::new() };
    let name = rocket.internal_label(part.id).unwrap_or_default();
    let mut out = Vec::new();
    for disc in pieces.iter().filter(|p| matches!(p.kind, PieceKind::Disc | PieceKind::Cap)) {
        let mut holes = Vec::new();
        let mut notes = Vec::new();
        let rods: Vec<&Piece> = pieces.iter().filter(|p| p.kind == PieceKind::Rod).collect();
        for rod in &rods {
            holes.push(Hole { at: (rod.axis_offset * rod.angle.cos() * 1000.0, -rod.axis_offset * rod.angle.sin() * 1000.0), d: rod.diameter * 1000.0 });
        }
        if let Some(rod) = rods.first() {
            notes.push(format!(
                "{} rod hole{} Ø {} on a Ø {} circle",
                rods.len(),
                if rods.len() == 1 { "" } else { "s" },
                len(rod.diameter, units),
                len(2.0 * rod.axis_offset, units)
            ));
        }
        // A bay's disc takes the bolt of its end; a bulkhead's disc every bolt through it, its cap the bolt on its face.
        let through = |p: &&Piece| matches!(p.kind, PieceKind::UBolt | PieceKind::Eyebolt) && (disc.side.is_none() || p.side == disc.side);
        for bolt in pieces.iter().filter(through) {
            let half = if bolt.kind == PieceKind::UBolt { (bolt.diameter - wire) / 2.0 } else { 0.0 };
            let offsets: &[f64] = if bolt.kind == PieceKind::UBolt { &[-1.0, 1.0] } else { &[0.0] };
            holes.extend(offsets.iter().map(|s| Hole { at: (bolt.axis_offset * 1000.0, s * half * 1000.0), d: wire * 1000.0 }));
            notes.push(if bolt.kind == PieceKind::UBolt {
                format!("U-bolt: 2 holes Ø {} {} apart", len(wire, units), len(2.0 * half, units))
            } else {
                format!("Eyebolt: hole Ø {}", len(wire, units))
            });
            if bolt.axis_offset > 0.0 {
                notes.push(format!("Bolt {} off the centre, in the middle of the ring", len(bolt.axis_offset, units)));
            }
        }
        if let Some(wall) = pieces.iter().find(|p| p.kind == PieceKind::Wall).filter(|_| disc.kind == PieceKind::Disc) {
            notes.push(format!(
                "One piece with its sides: Ø {} / Ø {} × {} deep",
                len(wall.diameter, units),
                len(wall.inner, units),
                len(piece_length(wall), units)
            ));
        }
        // Where a clustered tube passes through, one hole per tube at the cluster's centres (top of the page is +Y of the rocket's axes).
        let tubes = if bay || disc.holes < 2 { Vec::new() } else { rocket.ring_holes(part.id) };
        if !tubes.is_empty() {
            holes.extend(tubes.iter().map(|&(x, y)| Hole { at: (x * 1000.0, -y * 1000.0), d: disc.inner * 1000.0 }));
            let pitch = rocket.ring_cluster(part.id).map_or(String::new(), |(c, _)| format!(" ({})", c.label()));
            notes.insert(0, format!("{} tube holes Ø {}{}", tubes.len(), len(disc.inner, units), pitch));
        }
        let title = if disc.kind == PieceKind::Disc && !bay { name.clone() } else { format!("{name} · {}", piece_name(disc)) };
        let size = if !tubes.is_empty() {
            format!("OD {} · Thickness {}", len(disc.diameter, units), len(piece_length(disc), units))
        } else if disc.inner > 0.0 {
            format!("OD {} · ID {} · Thickness {}", len(disc.diameter, units), len(disc.inner, units), len(piece_length(disc), units))
        } else {
            format!("Ø {} · Thickness {}", len(disc.diameter, units), len(piece_length(disc), units))
        };
        let mut lines = vec![title, size, disc.material.name().to_string()];
        lines.extend(notes);
        out.push(disc_drawing(&lines, disc.diameter * 1000.0, if tubes.is_empty() { disc.inner * 1000.0 } else { 0.0 }, &holes));
    }
    out
}

/// The development of a frustum: `(ρ1, ρ2, θ)` of the apex distances of the small and large rims and the sector angle (rad).
pub fn frustum(r1: f64, r2: f64, length: f64) -> (f64, f64, f64) {
    let slant = length.hypot(r2 - r1);
    let rho1 = r1 * slant / (r2 - r1);
    let rho2 = rho1 + slant;
    (rho1, rho2, TAU * r2 / rho2)
}

/// The flat pattern of a frustum of small radius `r1`, large radius `r2` and axial `length` (metres), with a glue tab.
fn wrap_drawing(name: &str, r1: f64, r2: f64, length: f64, material: &str, thickness: f64, units: UnitSystem) -> Result<Drawing, String> {
    let (rho1, rho2, theta) = frustum(r1, r2, length);
    let (rho1, rho2) = (rho1 * 1000.0, rho2 * 1000.0);
    if rho2 * 2.0 > MAX_SIDE * 4.0 {
        return Err(format!("{name}: the pattern is larger than {MAX_SIDE} mm"));
    }
    // The sector opens downwards from the apex, symmetric about the vertical.
    let (a0, a1) = (PI / 2.0 - theta / 2.0, PI / 2.0 + theta / 2.0);
    let at = |rho: f64, a: f64| (rho * a.cos(), rho * a.sin());
    let steps = ((theta.to_degrees() / 2.0).ceil() as usize).max(4);
    let arc = |rho: f64, from: f64, to: f64| (0..=steps).map(|i| at(rho, from + (to - from) * i as f64 / steps as f64)).collect::<Vec<_>>();
    let mut sector = arc(rho2, a0, a1);
    if rho1 > 1e-9 {
        sector.extend(arc(rho1, a1, a0));
    } else {
        sector.push((0.0, 0.0));
    }
    // The glue tab on the edge at `a1`, tapered a little at its far end.
    let (a, b) = (at(rho1, a1), at(rho2, a1));
    let tangent = (-a1.sin(), a1.cos());
    let along = (b.0 - a.0, b.1 - a.1);
    let taper = 0.06;
    let c = (b.0 + tangent.0 * GLUE_TAB - along.0 * taper, b.1 + tangent.1 * GLUE_TAB - along.1 * taper);
    let e = (a.0 + tangent.0 * GLUE_TAB + along.0 * taper, a.1 + tangent.1 * GLUE_TAB + along.1 * taper);
    let tab = vec![a, b, c, e];
    let all: Vec<(f64, f64)> = sector.iter().chain(&tab).copied().collect();
    let (min_x, min_y) = all.iter().fold((f64::MAX, f64::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)));
    let (max_x, max_y) = all.iter().fold((f64::MIN, f64::MIN), |m, p| (m.0.max(p.0), m.1.max(p.1)));
    if max_x - min_x > MAX_SIDE || max_y - min_y > MAX_SIDE {
        return Err(format!("{name}: the pattern is larger than {MAX_SIDE} mm"));
    }
    let shift = |p: &(f64, f64)| (p.0 - min_x, p.1 - min_y);
    let mut d = Drawing::new();
    d.path(sector.iter().map(shift).collect(), true, OUTLINE, None);
    d.path(tab.iter().map(shift).collect(), true, OUTLINE, None);
    d.path(vec![shift(&a), shift(&b)], false, 0.2, Some(1.5));
    let lines = vec![
        name.to_string(),
        format!("Ø {} → Ø {} · Length {} · Slant {}", len(r1 * 2.0, units), len(r2 * 2.0, units), len(length, units), len(length.hypot(r2 - r1), units)),
        format!("Arc radii {} and {} · Sector {:.1}°", len(rho1 / 1000.0, units), len(rho2 / 1000.0, units), theta.to_degrees()),
        format!("Glue tab {} (dashed edge is the seam) · {material}, {}", len(GLUE_TAB / 1000.0, units), len(thickness, units)),
    ];
    d.h = label_lines(&mut d, max_y - min_y + 3.0, &lines);
    d.fit_width(max_x - min_x);
    Ok(d)
}

/// The gore of the nose cone `part`: one of `GORES` identical petals. A curved nose has no exact flat pattern: the gore is
/// `2π·r(s)/GORES` wide at `s` metres along the outline, as a globe's gores are cut. The tip is at the left.
fn gore_drawing(name: &str, part: &Part, units: UnitSystem) -> Result<Drawing, String> {
    let PartKind::NoseCone { shape, length, diameter, .. } = part.kind else { return Err(format!("{name}: not a nose cone")) };
    let (material, thickness) = (part.material.name(), part.thickness);
    // The outline in 96 steps, finer than the model's 32, so that the cut edge is smooth.
    let profile: Vec<(f64, f64)> = (0..=96).map(|i| length * f64::from(i) / 96.0).map(|z| (z, part.kind.radius_at(z))).collect();
    let mut s_mm = 0.0;
    let mut rows: Vec<(f64, f64)> = Vec::with_capacity(profile.len());
    let mut last = profile.first().copied().unwrap_or((0.0, 0.0));
    for &(z, r) in &profile {
        s_mm += (z - last.0).hypot(r - last.1) * 1000.0;
        last = (z, r);
        rows.push((s_mm, r * 1000.0 * PI / GORES as f64));
    }
    let half = rows.iter().map(|r| r.1).fold(0.0, f64::max);
    if s_mm > MAX_SIDE || half * 2.0 > MAX_SIDE {
        return Err(format!("{name}: the pattern is larger than {MAX_SIDE} mm"));
    }
    // Lying down, tip to the left: the gore is longer than it is wide, and a long drawing fits a sideways page.
    let mut outline: Vec<(f64, f64)> = rows.iter().map(|&(s, w)| (s, half - w)).collect();
    outline.extend(rows.iter().rev().map(|&(s, w)| (s, half + w)));
    let mut d = Drawing::new();
    d.path(outline, true, OUTLINE, None);
    d.path(vec![(0.0, half), (s_mm, half)], false, 0.2, Some(1.5));
    let lines = [
        name.to_string(),
        format!("{} nose · Ø {} · Length {} · Along the surface {}", shape.name(), len(diameter, units), len(length, units), len(s_mm / 1000.0, units)),
        format!("Cut {GORES} gores, each {} wide at the base (dashed line is the centre), and join them edge to edge", len(half * 2.0 / 1000.0, units)),
        format!("{material}, {} · An approximate pattern: a curved nose cannot be flattened exactly", len(thickness, units)),
    ];
    d.h = label_lines(&mut d, half * 2.0 + 3.0, &lines);
    d.fit_width(s_mm);
    Ok(d)
}

/// The flat patterns of the transitions and conical noses, the gores of the other noses, and a note for each part whose
/// pattern is too large.
pub fn wrap_drawings(rocket: &Rocket, units: UnitSystem, only: Only) -> (Vec<Drawing>, Vec<String>) {
    let mut drawings = Vec::new();
    let mut notes = Vec::new();
    for part in rocket.parts().iter().filter(|p| only.has(p.id)) {
        let name = part.display_name();
        let pattern = match part.kind {
            PartKind::Transition { length, fore_diameter, aft_diameter } => {
                let (r1, r2) = (fore_diameter.min(aft_diameter) / 2.0, fore_diameter.max(aft_diameter) / 2.0);
                if r2 - r1 < 1e-6 {
                    continue;
                }
                wrap_drawing(&name, r1, r2, length, part.material.name(), part.thickness, units)
            }
            // a blunted cone is no longer a cone's pattern: it is cut as gores
            PartKind::NoseCone { shape, length, diameter, tip_radius } => {
                if shape == NoseShape::Conical && tip_radius == 0.0 {
                    wrap_drawing(&name, 0.0, diameter / 2.0, length, part.material.name(), part.thickness, units)
                } else {
                    gore_drawing(&name, part, units)
                }
            }
            PartKind::BodyTube { .. } => continue,
        };
        match pattern {
            Ok(d) => drawings.push(d),
            Err(e) => notes.push(e),
        }
    }
    drawings.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    (drawings, notes)
}

/// A list of notes as a drawing of text lines, `None` if there are none.
pub fn notes_drawing(notes: &[String]) -> Option<Drawing> {
    if notes.is_empty() {
        return None;
    }
    let mut d = Drawing::new();
    for (i, n) in notes.iter().enumerate() {
        d.text((0.0, LINE * (i as f64 + 1.0) - 1.0), 8.0, false, n.clone());
    }
    d.h = LINE * notes.len() as f64 + 1.0;
    d.fit_width(0.0);
    Some(d)
}

mod layout;
mod marking;
mod tip_to_tip;

pub use layout::emit;
#[cfg(test)]
use layout::{area, join_marks, tiles};
pub use marking::{marking_drawings, marking_table_drawings};

#[cfg(test)]
mod tests;
