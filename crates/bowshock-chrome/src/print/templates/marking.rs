//! Wrap-around fin-marking cutting guides and tape-measure marking tables.

use std::f64::consts::{PI, TAU};

use bowshock_model::{instance_letter, PartKind, Rocket};
use bowshock_ui::units::UnitSystem;

use super::super::pdf::Page;
use super::{label_lines, len, Drawing, Only, GLUE_TAB, LINE, OUTLINE};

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
