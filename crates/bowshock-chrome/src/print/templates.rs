//! Full-size 1:1 templates in mm: fin outlines, rings, bulkheads, flat cone patterns and a fin-marking strip. [`emit`] tiles
//! them over pages under a ruler check square; a frustum unrolls to a cone sector (`θ = 2π·r2/ρ2`).

use std::f64::consts::{PI, TAU};

use bowshock_model::{
    hardware_wire, instance_letter, Face, FinTab, InternalKind, InternalPart, NoseShape, Part, PartId, PartKind, Piece, PieceKind, RadialKind, Rocket,
};

use super::pdf::{Page, PageSize, Pdf};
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

/// Longest stretch of tube a marking guide covers from the aft end, m; fins further forward get a guide that starts just aft of them.
const GUIDE_FROM_AFT: f64 = 0.4;
/// Margin of the guide around the radial parts along the tube, m.
const GUIDE_MARGIN: f64 = 0.01;

/// One copy of a radial part on a marking guide.
struct Mark {
    label: String,
    /// Distance round the tube from the 0° line (+Y side), mm.
    x: f64,
    angle: f64,
    /// The span along the tube as stations `(fore, aft)`, m: the slot of a tab, else the root (a fin) or the part.
    span: (f64, f64),
    /// The fin's root or the part along the tube, m.
    root: (f64, f64),
    /// What is drawn over the span: a slot to cut (TTW tab), the fin's root to glue on, or a short tick (buttons, lugs).
    kind: MarkKind,
    /// Width of the slot or root, mm.
    width: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum MarkKind {
    Slot,
    Root,
    Tick,
}

/// A body tube carrying radial parts, as its marking guide needs it.
struct Guide {
    name: String,
    diameter: f64,
    /// Station of the tube's aft end, m.
    aft: f64,
    /// Stations of the guide's fore and aft edges, m.
    edges: (f64, f64),
    marks: Vec<Mark>,
}

impl Guide {
    fn circumference(&self) -> f64 {
        PI * self.diameter * 1000.0
    }

    /// Whether the guide's aft edge is the tube's aft end.
    fn aft_aligned(&self) -> bool {
        (self.edges.1 - self.aft).abs() < 1e-9
    }
}

/// The marking guide of every body tube that carries radial parts (a selection: of a selected tube, or of one carrying a selected part).
fn guides(rocket: &Rocket, only: Only) -> Vec<Guide> {
    let mut out = Vec::new();
    for part in rocket.parts() {
        let PartKind::BodyTube { diameter, length } = part.kind else { continue };
        let carried: Vec<_> = rocket.radials().iter().filter(|r| r.parent == part.id && !r.kind.is_pod()).collect();
        if carried.is_empty() || !(only.has(part.id) || carried.iter().any(|r| only.has(r.id))) {
            continue;
        }
        let Some(fore) = rocket.part_station(part.id) else { continue };
        let circumference = PI * diameter * 1000.0;
        let mut marks = Vec::new();
        for r in &carried {
            let Some(root) = rocket.part_span(r.id) else { continue };
            for (i, angle) in r.angles().into_iter().enumerate() {
                let kind = r.effective(i).kind;
                let (mark, span) = match (kind.is_fin(), r.tab) {
                    (true, Some(tab)) => (MarkKind::Slot, tab.span(root.0)),
                    (true, None) => (MarkKind::Root, root),
                    _ => (MarkKind::Tick, root),
                };
                marks.push(Mark {
                    label: format!("{} {}", r.display_name(), instance_letter(r.copy_index(i))),
                    x: angle / TAU * circumference,
                    angle: angle.to_degrees(),
                    span,
                    root,
                    kind: mark,
                    width: kind.thickness().unwrap_or(0.0) * 1000.0,
                });
            }
        }
        marks.sort_by(|a, b| a.x.total_cmp(&b.x));
        let aft = fore + length;
        // The guide covers the fins; buttons and lugs are marked where they fall on it.
        let fins: Vec<&Mark> = marks.iter().filter(|m| m.kind != MarkKind::Tick).collect();
        let spans: Vec<(f64, f64)> = if fins.is_empty() { marks.iter().map(|m| m.root).collect() } else { fins.iter().map(|m| m.root).collect() };
        let first = spans.iter().map(|s| s.0).fold(f64::INFINITY, f64::min).max(fore);
        let last = spans.iter().map(|s| s.1).fold(f64::NEG_INFINITY, f64::max).min(aft);
        let bottom = if aft - first <= GUIDE_FROM_AFT { aft } else { (last + GUIDE_MARGIN).min(aft) };
        let edges = ((first - GUIDE_MARGIN).max(fore), bottom);
        out.push(Guide { name: part.display_name(), diameter, aft, edges, marks });
    }
    out
}

/// A cutting guide for each body tube that carries radial parts: a band to wrap round the tube with its left edge on the +Y side
/// (0°), a line at each copy's angle, the slot of each through-the-wall tab drawn to size to cut out, the root of each surface-mounted
/// fin, and a taped overlap past the seam. Its aft edge lines up with the tube's aft end (or a stated distance from it).
pub fn marking_drawings(rocket: &Rocket, units: UnitSystem, only: Only) -> Vec<Drawing> {
    const LABEL_ROWS: usize = 3;
    const ROW: f64 = 3.6;
    let mut out = Vec::new();
    for g in guides(rocket, only) {
        let c = g.circumference();
        let top = LABEL_ROWS as f64 * ROW + 2.0;
        let h = (g.edges.1 - g.edges.0) * 1000.0;
        let y = |station: f64| top + (station - g.edges.0) * 1000.0;
        let mut d = Drawing::new();
        d.path(vec![(0.0, top), (c, top), (c, top + h), (0.0, top + h)], true, OUTLINE, None);
        // The overlap past the seam, taped under the band's start.
        d.path(vec![(c, top), (c + GLUE_TAB, top), (c + GLUE_TAB, top + h), (c, top + h)], false, 0.2, Some(1.5));
        d.text((c + 1.0, top + 4.0), 5.5, false, "tape");
        for deg in (0..360).step_by(30) {
            let x = f64::from(deg) / 360.0 * c;
            d.path(vec![(x, top + h), (x, top + h - 2.0)], false, 0.15, None);
            if deg % 90 == 0 {
                d.text((x + 0.6, top + h - 3.0), 5.5, false, format!("{deg}°"));
            }
        }
        let on_strip = g.marks.iter().filter(|m| m.kind != MarkKind::Tick || (m.span.0 < g.edges.1 && m.span.1 > g.edges.0));
        for (k, m) in on_strip.enumerate() {
            let row = (k % LABEL_ROWS) as f64 * ROW;
            d.path(vec![(m.x, row + 0.5), (m.x, top + h)], false, 0.3, None);
            d.text((m.x + 0.8, row + ROW - 0.8), 6.0, false, format!("{} {:.0}°", m.label, m.angle));
            let (y0, y1) = (y(m.span.0.max(g.edges.0)), y(m.span.1.min(g.edges.1)));
            match m.kind {
                MarkKind::Slot | MarkKind::Root => {
                    let dash = (m.kind == MarkKind::Root).then_some(1.2);
                    let half = m.width / 2.0;
                    // A slot on the seam is drawn at both ends of the band.
                    for (a, b) in [(m.x - half, m.x + half), (m.x - half + c, m.x + half + c), (m.x - half - c, m.x + half - c)] {
                        let (a, b) = (a.max(0.0), b.min(c));
                        if b - a > 1e-6 {
                            d.path(vec![(a, y0), (b, y0), (b, y1), (a, y1)], true, OUTLINE, dash);
                        }
                    }
                }
                MarkKind::Tick => d.path(vec![((m.x - 3.0).max(0.0), (y0 + y1) / 2.0), ((m.x + 3.0).min(c), (y0 + y1) / 2.0)], false, 0.3, None),
            }
        }
        let bottom =
            if g.aft_aligned() { "bottom edge on the aft end".to_string() } else { format!("bottom edge {} from the aft end", len(g.aft - g.edges.1, units)) };
        let mut lines = vec![
            format!("Fin marking guide · {} (Ø {}, round {})", g.name, len(g.diameter, units), len(c / 1000.0, units)),
            format!("Wrap with the left edge on the +Y side and the {bottom}."),
            "Tape the overlap under the start.".to_string(),
        ];
        if g.marks.iter().any(|m| m.kind == MarkKind::Slot) {
            lines.push("Cut out the solid slots to mark or cut the tube; dashed outlines are glued roots.".to_string());
        }
        d.h = label_lines(&mut d, top + h + 2.0, &lines);
        d.fit_width(c + GLUE_TAB);
        out.push(d);
    }
    out
}

/// A table for each marking guide, for a flexible tape measure: every mark measured round the tube from the first fin (its copy A,
/// at 0), the distance to the next mark, and where its slot or root lies from the tube's aft end.
pub fn marking_table_drawings(rocket: &Rocket, units: UnitSystem, only: Only) -> Vec<Drawing> {
    let mut out = Vec::new();
    for g in guides(rocket, only) {
        let c = g.circumference();
        let zero = g.marks.iter().find(|m| m.kind != MarkKind::Tick && m.label.ends_with(" A")).or(g.marks.first()).map_or(0.0, |m| m.x);
        let round = |m: &Mark| (m.x - zero).rem_euclid(c);
        let mut marks: Vec<&Mark> = g.marks.iter().collect();
        // The first fin first; a button on its line after it.
        marks.sort_by(|a, b| round(a).total_cmp(&round(b)).then((a.kind == MarkKind::Tick).cmp(&(b.kind == MarkKind::Tick))));
        let first = marks.first().map_or(String::new(), |m| m.label.clone());
        let cols =
            ["Mark".to_string(), "Angle".to_string(), format!("Round from {first}"), "To next".to_string(), "From aft end".to_string(), "Width".to_string()];
        let mut rows: Vec<[String; 6]> = vec![cols];
        for (i, m) in marks.iter().enumerate() {
            let next = marks.get(i + 1).map_or(c, |n| round(n));
            let along = match m.kind {
                MarkKind::Tick => len(g.aft - m.span.0, units),
                _ => format!("{} to {}", len(g.aft - m.span.1, units), len(g.aft - m.span.0, units)),
            };
            let width = match m.kind {
                MarkKind::Slot => format!("slot {}", len(m.width / 1000.0, units)),
                MarkKind::Root => format!("root {}", len(m.width / 1000.0, units)),
                MarkKind::Tick => String::new(),
            };
            let angle = round(m) / c * 360.0;
            rows.push([m.label.clone(), format!("{angle:.1}°"), len(round(m) / 1000.0, units), len((next - round(m)) / 1000.0, units), along, width]);
        }
        let mut d = Drawing::new();
        let lines = [
            format!("Fin marking table · {}", g.name),
            format!("Measured round the outside of the tube (circumference {}) from {first}, which is 0.", len(c / 1000.0, units)),
        ];
        let top = label_lines(&mut d, 0.0, &lines) + 2.0;
        let widths: Vec<f64> =
            (0..6).map(|k| rows.iter().enumerate().map(|(r, row)| Page::text_width(7.5, r == 0, &row[k])).fold(0.0, f64::max) + 4.0).collect();
        for (r, row) in rows.iter().enumerate() {
            let mut x = 0.0;
            for (k, cell) in row.iter().enumerate() {
                d.text((x, top + LINE * (r + 1) as f64 - 1.0), 7.5, r == 0, cell.clone());
                x += widths[k];
            }
        }
        d.path(vec![(0.0, top + LINE), (widths.iter().sum::<f64>(), top + LINE)], false, 0.2, None);
        d.h = top + LINE * rows.len() as f64 + 1.0;
        d.fit_width(widths.iter().sum());
        out.push(d);
    }
    out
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

/// The printable area of a page, upright or turned on its side: `(x, y, width, height)` mm.
fn area(size: PageSize, landscape: bool) -> (f64, f64, f64, f64) {
    let (w, h) = if landscape { (size.mm().1, size.mm().0) } else { size.mm() };
    (MARGIN, MARGIN + HEADER, w - 2.0 * MARGIN, h - 2.0 * MARGIN - HEADER - FOOTER)
}

/// The title, the calibration squares and the note on `page`.
fn frame(page: &mut Page, title: &str, note: Option<&str>) {
    let h = page.size_mm().1;
    page.text((MARGIN, MARGIN + 3.5), 10.0, true, title);
    let top = h - MARGIN - 26.0;
    page.path(&[(MARGIN, top), (MARGIN + 25.0, top), (MARGIN + 25.0, top + 25.0), (MARGIN, top + 25.0)], true, 0.2, None);
    page.text((MARGIN + 2.0, top + 13.5), 7.0, false, "25 mm");
    let x = MARGIN + 31.0;
    page.path(&[(x, top), (x + 25.4, top), (x + 25.4, top + 25.4), (x, top + 25.4)], true, 0.2, None);
    page.text((x + 2.0, top + 13.5), 7.0, false, "1 in");
    let tx = x + 25.4 + 6.0;
    page.text((tx, top + 6.0), 9.0, true, "Print at 100 % (no scaling)");
    if let Some(note) = note {
        page.text((tx, top + 12.0), 8.0, false, note);
    }
}

/// Short corner marks around the rectangle `origin`, `size`.
fn crop_marks(page: &mut Page, origin: (f64, f64), size: (f64, f64)) {
    let (x0, y0, x1, y1) = (origin.0, origin.1, origin.0 + size.0, origin.1 + size.1);
    for (x, sx) in [(x0, -1.0), (x1, 1.0)] {
        for (y, sy) in [(y0, -1.0), (y1, 1.0)] {
            page.line((x + sx * 1.5, y), (x + sx * 4.5, y), 0.15);
            page.line((x, y + sy * 1.5), (x, y + sy * 4.5), 0.15);
        }
    }
}

/// A seam between two tiles of a drawing: the line in the middle of their overlap, in drawing millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seam {
    /// Between columns, at this x.
    Column(f64),
    /// Between rows, at this y.
    Row(f64),
}

/// The marks tile `(row, col)` of `d` (`grid` columns and rows, `step` apart) carries at its seams. A sheet is laid over the one to its
/// right and below: on its right and bottom seams it has a solid line to cut along; on its left and top seams the next sheet's cut
/// edge is laid on a dashed line. Numbered ticks cross each seam on both sheets, so the cut edge's ticks meet the ones below.
fn join_marks(d: &Drawing, grid: (usize, usize), step: (f64, f64), tile: (usize, usize)) -> Drawing {
    const EVERY: f64 = 40.0;
    let (row, col) = tile;
    let mut m = Drawing::new();
    let ticks = |extent: f64| {
        let k = ((extent / EVERY).ceil() as usize).max(2);
        (0..k).map(move |j| (j + 1, extent * (j as f64 + 0.5) / k as f64))
    };
    let seam = |m: &mut Drawing, s: Seam, cut: bool| {
        let (from, to, pos) = match s {
            Seam::Column(x) => (0.0, d.h, x),
            Seam::Row(y) => (0.0, d.w, y),
        };
        let at = |along: f64, across: f64| match s {
            Seam::Column(_) => (pos + across, along),
            Seam::Row(_) => (along, pos + across),
        };
        m.path(vec![at(from, 0.0), at(to, 0.0)], false, if cut { 0.35 } else { 0.25 }, (!cut).then_some(2.0));
        let label = if cut { "cut along this line" } else { "lay the cut edge here" };
        // Text goes where it stays in sight: before the seam on the sheet that is cut, after it on the one beneath.
        let column = matches!(s, Seam::Column(_));
        let put = |m: &mut Drawing, t: f64, size: f64, bold: bool, text: String| {
            let p = match (column, cut) {
                (true, true) => (pos - 1.0 - Page::text_width(size, bold, &text), t),
                (true, false) => (pos + 1.0, t),
                (false, true) => (t, pos - 1.5),
                (false, false) => (t, pos + 3.5),
            };
            m.text(p, size, bold, text);
        };
        for (n, t) in ticks(to - from) {
            m.path(vec![at(t, -4.0), at(t, 4.0)], false, 0.3, None);
            put(m, t - 1.0, 6.0, true, n.to_string());
            if n == 1 {
                put(m, t + 5.0, 5.5, false, label.to_string());
            }
        }
    };
    if col + 1 < grid.0 {
        seam(&mut m, Seam::Column((col + 1) as f64 * step.0 + OVERLAP / 2.0), true);
    }
    if col > 0 {
        seam(&mut m, Seam::Column(col as f64 * step.0 + OVERLAP / 2.0), false);
    }
    if row + 1 < grid.1 {
        seam(&mut m, Seam::Row((row + 1) as f64 * step.1 + OVERLAP / 2.0), true);
    }
    if row > 0 {
        seam(&mut m, Seam::Row(row as f64 * step.1 + OVERLAP / 2.0), false);
    }
    m
}

/// How many tiles `(columns, rows)` the drawing `d` takes on a printable area `aw` × `ah`, tiles overlapping by [`OVERLAP`].
fn tiles(d: &Drawing, aw: f64, ah: f64) -> (usize, usize) {
    if d.w <= aw && d.h <= ah {
        return (1, 1);
    }
    let cols = (((d.w - OVERLAP) / (aw - OVERLAP)).ceil() as usize).max(1);
    let rows = (((d.h - OVERLAP) / (ah - OVERLAP)).ceil() as usize).max(1);
    (cols, rows)
}

/// Pages for `drawings`, each titled `title`; returns how many pages were added. Drawings that fit share upright pages; larger
/// ones get their own page, turned on its side if that helps, else tiled at 1:1 with overlap, crop marks and tile numbers.
pub fn emit(pdf: &mut Pdf, size: PageSize, title: &str, drawings: &[Drawing]) -> usize {
    let before = pdf.page_count();
    let (x0, y0, aw, ah) = area(size, false);
    let (small, big): (Vec<&Drawing>, Vec<&Drawing>) = drawings.iter().partition(|d| d.w <= aw && d.h <= ah);
    // Shelf packing, tallest first.
    let mut small = small;
    small.sort_by(|a, b| b.h.total_cmp(&a.h));
    let mut placed: Vec<Vec<(&Drawing, (f64, f64))>> = Vec::new();
    let (mut x, mut y, mut shelf) = (0.0, 0.0, 0.0);
    for d in small {
        if placed.is_empty() {
            placed.push(Vec::new());
        }
        if x > 0.0 && x + d.w > aw {
            x = 0.0;
            y += shelf + GAP;
            shelf = 0.0;
        }
        if y + d.h > ah {
            placed.push(Vec::new());
            (x, y, shelf) = (0.0, 0.0, 0.0);
        }
        placed.last_mut().expect("a page exists").push((d, (x, y)));
        x += d.w + GAP;
        shelf = f64::max(shelf, d.h);
    }
    for sheet in &placed {
        let page = pdf.page(size);
        frame(page, title, None);
        for (d, (px, py)) in sheet {
            d.draw(page, (x0 + px, y0 + py), (0.0, 0.0));
        }
    }
    for d in big {
        let upright = tiles(d, aw, ah);
        let (lx0, ly0, law, lah) = area(size, true);
        let sideways = tiles(d, law, lah);
        let landscape = sideways.0 * sideways.1 < upright.0 * upright.1;
        let ((x0, y0, aw, ah), (cols, rows)) = if landscape { ((lx0, ly0, law, lah), sideways) } else { ((x0, y0, aw, ah), upright) };
        let step = (aw - OVERLAP, ah - OVERLAP);
        for r in 0..rows {
            for c in 0..cols {
                let marks = join_marks(d, (cols, rows), step, (r, c));
                let shift = (c as f64 * step.0, r as f64 * step.1);
                let clip = ((d.w - shift.0).min(aw), (d.h - shift.1).min(ah));
                let page = if landscape { pdf.landscape_page(size) } else { pdf.page(size) };
                let note = match (rows * cols, landscape) {
                    (1, true) => Some("Landscape page".to_string()),
                    (1, false) => None,
                    (n, _) => Some(format!(
                        "Tile {}/{n} (row {} of {rows}, column {} of {cols}): cut along the solid seam, lay the edge on the next sheet's dashed seam, ticks matching{}",
                        r * cols + c + 1,
                        r + 1,
                        c + 1,
                        if landscape { ", landscape" } else { "" }
                    )),
                };
                frame(page, title, note.as_deref());
                crop_marks(page, (x0, y0), clip);
                page.clip_rect((x0, y0), clip);
                d.draw(page, (x0, y0), shift);
                marks.draw(page, (x0, y0), shift);
                page.restore();
            }
        }
    }
    pdf.page_count() - before
}

mod tip_to_tip;
pub use tip_to_tip::tip_to_tip_drawings;

#[cfg(test)]
mod tests;
