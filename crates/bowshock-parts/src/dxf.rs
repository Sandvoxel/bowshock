//! DXF export of the outline of flat parts, millimetres.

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
        out.push(Shape {
            outline: shape.outline.iter().map(|ring| ring.iter().map(|&p| map(p)).collect()).collect(),
            circles: shape.circles.iter().map(|&(c, r)| (map(c), r)).collect(),
        });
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
