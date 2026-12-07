//! The outline of flat parts as SVG and as a printable PDF, both at 1:1 scale: what a user prints and cuts out by hand. Like the DXF
//! ([`crate::dxf`]) these carry the outline only (closed polygons and round holes), in millimetres, nothing else.
//!
//! The shapes passed in are already laid out (see [`crate::dxf::placed`]): mm, y up.

use std::fmt::Write;

use crate::dxf::Shape;

/// Stroke width of the drawn outline, mm.
const STROKE: f64 = 0.2;
/// Space kept clear around the drawing in the SVG, mm.
const SVG_MARGIN: f64 = 1.0;
/// Space kept clear around the drawing on a PDF page, mm (printers cannot print to the paper's edge).
const PAGE_MARGIN: f64 = 10.0;
/// The paper a PDF is printed on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paper {
    /// 210 × 297 mm.
    #[default]
    A4,
    /// US Letter, 8.5 × 11 in.
    Letter,
    /// 297 × 420 mm.
    A3,
}

impl Paper {
    /// Every paper, smallest first.
    pub const ALL: [Paper; 3] = [Paper::Letter, Paper::A4, Paper::A3];

    /// The upright page `(width, height)`, mm.
    pub fn size(self) -> (f64, f64) {
        match self {
            Paper::A4 => (210.0, 297.0),
            Paper::Letter => (215.9, 279.4),
            Paper::A3 => (297.0, 420.0),
        }
    }
}
/// Points in a millimetre (a PDF's unit is 1/72 inch).
const PT_PER_MM: f64 = 72.0 / 25.4;
/// Control-point distance of a quarter circle as a Bézier curve, in radii.
const KAPPA: f64 = 0.552_284_749_8;

/// The bounding box `(min x, min y, max x, max y)` of all `shapes`, or `None` when they have no geometry.
pub fn bounds(shapes: &[Shape]) -> Option<(f64, f64, f64, f64)> {
    shapes.iter().filter_map(Shape::bounds).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}

fn num(v: f64) -> String {
    let s = format!("{v:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// `shapes` as an SVG whose user unit is the millimetre and whose `width` and `height` are in mm: printed or imported at 100 % it is
/// life size. The drawing sits [`SVG_MARGIN`] from the top left corner. `None` when there is nothing to draw.
pub fn svg(shapes: &[Shape]) -> Option<String> {
    let (x0, y0, x1, y1) = bounds(shapes)?;
    let (w, h) = (x1 - x0 + 2.0 * SVG_MARGIN, y1 - y0 + 2.0 * SVG_MARGIN);
    // SVG's y runs down: flip, so the part is the way up it is in the DXF.
    let at = |(x, y): (f64, f64)| (x - x0 + SVG_MARGIN, y1 - y + SVG_MARGIN);
    let mut out = String::new();
    let _ = writeln!(out, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(out, r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}mm" height="{}mm" viewBox="0 0 {} {}">"#, num(w), num(h), num(w), num(h));
    let _ = writeln!(out, r#"<g fill="none" stroke="black" stroke-width="{}" stroke-linejoin="round">"#, num(STROKE));
    for shape in shapes {
        for ring in shape.outline.iter().filter(|r| r.len() >= 2) {
            let points: Vec<String> = ring.iter().map(|&p| at(p)).map(|(x, y)| format!("{},{}", num(x), num(y))).collect();
            let _ = writeln!(out, r#"<polygon points="{}"/>"#, points.join(" "));
        }
        for &(c, r) in &shape.circles {
            let (cx, cy) = at(c);
            let _ = writeln!(out, r#"<circle cx="{}" cy="{}" r="{}"/>"#, num(cx), num(cy), num(r));
        }
    }
    out.push_str("</g>\n</svg>\n");
    Some(out)
}

/// The page `(width, height)` in mm a drawing of `w` × `h` mm is printed on: `paper`, upright or on its side, if the drawing fits
/// it with its margin; else the smallest other paper (either way up) that holds it; else a page of the drawing's own size.
fn page_for(w: f64, h: f64, paper: Paper) -> (f64, f64) {
    let (need_w, need_h) = (w + 2.0 * PAGE_MARGIN, h + 2.0 * PAGE_MARGIN);
    let both = |p: Paper| {
        let (pw, ph) = p.size();
        [(pw, ph), (ph, pw)]
    };
    let others = Paper::ALL.into_iter().filter(|p| *p != paper).flat_map(both);
    both(paper).into_iter().chain(others).find(|&(pw, ph)| need_w <= pw && need_h <= ph).unwrap_or((need_w, need_h))
}

/// The page a PDF of `shapes` is printed on and where they stand on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Page {
    /// Width and height, mm.
    pub size: (f64, f64),
    /// What is added to a point of a shape to put it on the page (lower left origin, y up), mm: the drawing is centred.
    pub offset: (f64, f64),
}

/// The page of [`pdf`] for `shapes` on `paper`; `None` when there is nothing to draw.
pub fn pdf_page(shapes: &[Shape], paper: Paper) -> Option<Page> {
    let (x0, y0, x1, y1) = bounds(shapes)?;
    let size = page_for(x1 - x0, y1 - y0, paper);
    Some(Page { size, offset: ((size.0 - (x1 - x0)) / 2.0 - x0, (size.1 - (y1 - y0)) / 2.0 - y0) })
}

/// `shapes` as a one page PDF at 1:1: the page is `paper` (either way up) if it holds the drawing with a [`PAGE_MARGIN`] around it,
/// else the smallest other paper that does (a drawing larger than any gets a page of its size), the drawing centred on it. Print it at 100 %
/// ("actual size", not "fit to page"). The page content is plain text, outlines as paths in millimetres under one scale of
/// 72/25.4. `None` when there is nothing to draw.
pub fn pdf(shapes: &[Shape], paper: Paper) -> Option<Vec<u8>> {
    let Page { size: (page_w, page_h), offset: (ox, oy) } = pdf_page(shapes, paper)?;
    let at = |(x, y): (f64, f64)| (num(x + ox), num(y + oy));

    let mut content = String::new();
    let _ = writeln!(content, "{} 0 0 {} 0 0 cm", num(PT_PER_MM), num(PT_PER_MM));
    let _ = writeln!(content, "{} w 1 j", num(STROKE));
    for shape in shapes {
        for ring in shape.outline.iter().filter(|r| r.len() >= 2) {
            for (i, &p) in ring.iter().enumerate() {
                let (x, y) = at(p);
                let _ = writeln!(content, "{x} {y} {}", if i == 0 { "m" } else { "l" });
            }
            content.push_str("h S\n");
        }
        for &((cx, cy), r) in &shape.circles {
            let (cx, cy, k) = (cx + ox, cy + oy, r * KAPPA);
            let _ = writeln!(content, "{} {} m", num(cx + r), num(cy));
            // Right, top, left, bottom: each quarter a cubic from one axis point to the next.
            for (c1, c2, to) in [
                ((cx + r, cy + k), (cx + k, cy + r), (cx, cy + r)),
                ((cx - k, cy + r), (cx - r, cy + k), (cx - r, cy)),
                ((cx - r, cy - k), (cx - k, cy - r), (cx, cy - r)),
                ((cx + k, cy - r), (cx + r, cy - k), (cx + r, cy)),
            ] {
                let _ = writeln!(content, "{} {} {} {} {} {} c", num(c1.0), num(c1.1), num(c2.0), num(c2.1), num(to.0), num(to.1));
            }
            content.push_str("h S\n");
        }
    }

    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 4 0 R /Resources << >> >>", num(page_w * PT_PER_MM), num(page_h * PT_PER_MM)),
        format!("<< /Length {} >>\nstream\n{content}endstream", content.len()),
    ];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for offset in offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Shape {
        Shape { outline: vec![vec![(0.0, 0.0), (40.0, 0.0), (40.0, 25.0), (0.0, 25.0)]], circles: vec![((20.0, 12.5), 5.0)] }
    }

    #[test]
    fn the_svg_is_in_millimetres_at_life_size() {
        let svg = svg(&[square()]).expect("something to draw");
        assert!(svg.contains(r#"width="42mm" height="27mm" viewBox="0 0 42 27""#), "{svg}");
        // y is flipped: the part's bottom edge is at the bottom of the picture.
        assert!(svg.contains(r#"<polygon points="1,26 41,26 41,1 1,1"/>"#), "{svg}");
        assert!(svg.contains(r#"<circle cx="21" cy="13.5" r="5"/>"#), "{svg}");
    }

    #[test]
    fn the_pdf_scales_millimetres_to_points_on_an_a4_page() {
        let bytes = pdf(&[square()], Paper::A4).expect("something to draw");
        let text = String::from_utf8(bytes).expect("ASCII");
        assert!(text.starts_with("%PDF-1.4\n") && text.ends_with("%%EOF\n"));
        // 210 × 297 mm in points.
        assert!(text.contains("/MediaBox [0 0 595.2756 841.8898]"), "{text}");
        assert!(text.contains("2.8346 0 0 2.8346 0 0 cm"), "{text}");
        // The 40 × 25 mm part, centred: x from 85 to 125, y from 136 to 161 (mm).
        assert!(text.contains("85 136 m\n125 136 l\n125 161 l\n85 161 l\nh S"), "{text}");
        // The xref points at the objects.
        let at = text.find("xref\n").expect("xref");
        let start: usize = text[text.find("startxref\n").expect("startxref") + 10..].lines().next().unwrap().parse().unwrap();
        assert_eq!(start, at);
        let first: usize = text[at..].lines().nth(3).unwrap()[..10].parse().unwrap();
        assert!(text[first..].starts_with("1 0 obj"));
    }

    #[test]
    fn the_chosen_paper_is_used_and_a_big_drawing_moves_to_a_bigger_one() {
        assert_eq!(page_for(100.0, 100.0, Paper::A4), (210.0, 297.0));
        assert_eq!(page_for(100.0, 100.0, Paper::Letter), (215.9, 279.4));
        assert_eq!(page_for(100.0, 100.0, Paper::A3), (297.0, 420.0));
        // On its side when that is the way it fits.
        assert_eq!(page_for(250.0, 100.0, Paper::A4), (297.0, 210.0));
        assert_eq!(page_for(240.0, 100.0, Paper::Letter), (279.4, 215.9));
        // Too big for the chosen paper: the smallest that holds it (Letter before A4 before A3).
        assert_eq!(page_for(250.0, 350.0, Paper::A4), (297.0, 420.0));
        assert_eq!(page_for(190.0, 260.0, Paper::A4), (210.0, 297.0));
        assert_eq!(page_for(100.0, 270.0, Paper::Letter), (210.0, 297.0));
        assert_eq!(page_for(500.0, 100.0, Paper::Letter), (520.0, 120.0));
        // Letter really is a different page in the file.
        let pdf = String::from_utf8(pdf(&[square()], Paper::Letter).unwrap()).unwrap();
        assert!(pdf.contains("/MediaBox [0 0 612 792]"), "{pdf}");
    }

    #[test]
    fn nothing_to_draw_gives_nothing() {
        assert!(svg(&[]).is_none() && pdf(&[Shape::default()], Paper::A4).is_none());
    }
}
