//! DXF export of flat parts for laser and waterjet cutting services, and a check of a job against SendCutSend's limits.

use std::fmt::Write;

use crate::sheet::Placed;

/// The outline of one flat part, in its own frame, mm.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    /// Closed polygons (the polyline vertices; the closing edge is implied).
    pub outline: Vec<Vec<(f64, f64)>>,
    /// Round holes and discs: (centre, radius).
    pub circles: Vec<((f64, f64), f64)>,
}

impl Shape {
    /// The bounding box `(min x, min y, max x, max y)` of the outline and circles, or `None` for an empty shape.
    pub fn bounds(&self) -> Option<(f64, f64, f64, f64)> {
        let points = self.outline.iter().flatten().map(|&(x, y)| (x, y, x, y));
        let circles = self.circles.iter().map(|&((x, y), r)| (x - r, y - r, x + r, y + r));
        points.chain(circles).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
    }
}

/// The shapes of `layout` as they lie on the sheet: each placed shape (`Placed::index` into `shapes`) moved so its bounding box starts
/// at the placement (`x`, `y` in m, turned 90° counter-clockwise when `rotated`). In mm, y up.
pub fn placed(layout: &[Placed], shapes: &[Shape]) -> Vec<Shape> {
    let mut out = Vec::with_capacity(layout.len());
    for placed in layout {
        let Some(shape) = shapes.get(placed.index) else { continue };
        let Some((x0, y0, _, y1)) = shape.bounds() else { continue };
        let h = y1 - y0;
        let (ox, oy) = (placed.x * 1000.0, placed.y * 1000.0);
        let map = |(x, y): (f64, f64)| {
            let (u, v) = (x - x0, y - y0);
            if placed.rotated {
                (ox + h - v, oy + u)
            } else {
                (ox + u, oy + v)
            }
        };
        out.push(Shape { outline: shape.outline.iter().map(|ring| ring.iter().map(|&p| map(p)).collect()).collect(), circles: shape.circles.iter().map(|&(c, r)| (map(c), r)).collect() });
    }
    out
}

/// An ASCII DXF (R12 entities) of `layout`: each placed shape (`Placed::index` into `shapes`) moved so its bounding box starts
/// at the placement (`x`, `y` in m, turned 90° counter-clockwise when `rotated`). `sheet` (m) sets the drawing extents.
///
/// The `HEADER` states millimetres (`$INSUNITS` 4). Outlines are closed `POLYLINE`s, holes are `CIRCLE`s; there is no text.
pub fn write(layout: &[Placed], shapes: &[Shape], sheet: (f64, f64)) -> String {
    let mut out = String::new();
    group(&mut out, 0, "SECTION");
    group(&mut out, 2, "HEADER");
    group(&mut out, 9, "$ACADVER");
    group(&mut out, 1, "AC1009");
    group(&mut out, 9, "$INSUNITS");
    group(&mut out, 70, "4");
    group(&mut out, 9, "$EXTMIN");
    point(&mut out, 10, (0.0, 0.0));
    group(&mut out, 9, "$EXTMAX");
    point(&mut out, 10, (sheet.0 * 1000.0, sheet.1 * 1000.0));
    group(&mut out, 0, "ENDSEC");
    group(&mut out, 0, "SECTION");
    group(&mut out, 2, "ENTITIES");
    for shape in placed(layout, shapes) {
        for ring in shape.outline.iter().filter(|r| r.len() >= 2) {
            let ring = match ring.split_last() {
                Some((last, rest)) if rest.first() == Some(last) && rest.len() >= 2 => rest,
                _ => &ring[..],
            };
            group(&mut out, 0, "POLYLINE");
            group(&mut out, 8, "0");
            group(&mut out, 66, "1");
            point(&mut out, 10, (0.0, 0.0));
            group(&mut out, 70, "1");
            for &p in ring {
                group(&mut out, 0, "VERTEX");
                group(&mut out, 8, "0");
                point(&mut out, 10, p);
            }
            group(&mut out, 0, "SEQEND");
            group(&mut out, 8, "0");
        }
        for &(c, r) in &shape.circles {
            group(&mut out, 0, "CIRCLE");
            group(&mut out, 8, "0");
            point(&mut out, 10, c);
            group(&mut out, 40, &num(r));
        }
    }
    group(&mut out, 0, "ENDSEC");
    group(&mut out, 0, "EOF");
    out
}

fn group(out: &mut String, code: u32, value: &str) {
    let _ = writeln!(out, "{code:>3}\n{value}");
}

/// A point: group codes `code` (x), `code + 10` (y) and `code + 20` (z).
fn point(out: &mut String, code: u32, (x, y): (f64, f64)) {
    group(out, code, &num(x));
    group(out, code + 10, &num(y));
    group(out, code + 20, "0.0");
}

fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    if s == "-0.0000" {
        "0.0000".to_string()
    } else {
        s
    }
}

/// What SendCutSend cuts of one material (from its published limits), inches.
struct Limits {
    /// The material's `MaterialId` key.
    material: &'static str,
    name: &'static str,
    thicknesses: &'static [f64],
    /// Smallest part, (long side, short side).
    min_part: (f64, f64),
    /// Largest part, (long side, short side).
    max_part: (f64, f64),
}

const SENDCUTSEND: &[Limits] = &[
    Limits { material: "fiberglass", name: "G10/FR-4", thicknesses: &[0.063, 0.125, 0.187, 0.25, 0.375], min_part: (2.0, 1.0), max_part: (44.0, 30.0) },
    Limits {
        material: "carbon_fiber",
        name: "carbon fiber",
        thicknesses: &[0.039, 0.063, 0.079, 0.118, 0.157, 0.197],
        min_part: (2.0, 1.0),
        max_part: (47.0, 23.0),
    },
    Limits { material: "kraft_phenolic", name: "phenolic", thicknesses: &[0.125, 0.25, 0.375], min_part: (2.0, 1.0), max_part: (44.0, 44.0) },
    Limits { material: "birch_plywood", name: "Baltic birch", thicknesses: &[0.125, 0.25], min_part: (2.0, 1.0), max_part: (44.0, 44.0) },
    Limits {
        material: "aluminum",
        name: "aluminum",
        thicknesses: &[0.04, 0.063, 0.08, 0.09, 0.1, 0.125, 0.187, 0.25, 0.313, 0.375, 0.5, 0.625, 0.75],
        min_part: (0.375, 0.25),
        max_part: (56.0, 44.0),
    },
    Limits { material: "polycarbonate", name: "polycarbonate", thicknesses: &[0.118, 0.177, 0.22], min_part: (2.0, 1.0), max_part: (44.0, 44.0) },
];

/// How far a thickness may be from a stocked one and still count as it, inches (1/16" stock is 0.063").
const THICKNESS_TOL_IN: f64 = 0.003;

const MM_PER_IN: f64 = 25.4;

/// Where a job (parts of `material` `thickness_m` thick, each a [`Shape`] in mm) breaks SendCutSend's instant-quote limits:
/// one message per violation. Limits come from the cut-service reference (`cut_services.json`): the thicknesses it stocks
/// per material, the smallest and largest part, and holes (round `circles`) of at least half the thickness across.
pub fn check_sendcutsend(thickness_m: f64, material: &str, shapes: &[Shape]) -> Vec<String> {
    if material.is_empty() {
        return vec!["No material set: pick one when you upload".to_string()];
    }
    let Some(limits) = SENDCUTSEND.iter().find(|l| l.material == material) else {
        return vec![format!("SendCutSend does not list {material}")];
    };
    let mut out = Vec::new();
    let thickness_in = thickness_m * 1000.0 / MM_PER_IN;
    if !limits.thicknesses.iter().any(|t| (t - thickness_in).abs() <= THICKNESS_TOL_IN) {
        let stocked: Vec<String> = limits.thicknesses.iter().map(|t| format!("{t}")).collect();
        out.push(format!("{:.3} in is not a SendCutSend {} thickness (they cut {} in)", thickness_in, limits.name, stocked.join(", ")));
    }
    let min_hole = thickness_m * 1000.0 / 2.0;
    for (i, shape) in shapes.iter().enumerate() {
        let n = i + 1;
        if let Some((x0, y0, x1, y1)) = shape.bounds() {
            let (a, b) = ((x1 - x0).max(y1 - y0) / MM_PER_IN, (x1 - x0).min(y1 - y0) / MM_PER_IN);
            if a > limits.max_part.0 || b > limits.max_part.1 {
                out.push(format!("Part {n} is {a:.1} × {b:.1} in; SendCutSend cuts up to {} × {} in of {}", limits.max_part.0, limits.max_part.1, limits.name));
            }
            if a < limits.min_part.0 || b < limits.min_part.1 {
                out.push(format!(
                    "Part {n} is {a:.2} × {b:.2} in; SendCutSend needs at least {} × {} in of {}",
                    limits.min_part.0, limits.min_part.1, limits.name
                ));
            }
        }
        for (_, r) in &shape.circles {
            if 2.0 * r + 1e-9 < min_hole {
                out.push(format!("Part {n} has a {:.2} mm hole; SendCutSend needs holes of at least {min_hole:.2} mm (half the thickness)", 2.0 * r));
            }
        }
    }
    out
}
