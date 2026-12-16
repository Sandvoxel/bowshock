//! Page framing, shelf packing and multi-sheet tiling with overlap seams and crop marks.

use super::super::pdf::{Page, PageSize, Pdf};
use super::{Drawing, FOOTER, GAP, HEADER, MARGIN, OVERLAP};

/// The printable area of a page, upright or turned on its side: `(x, y, width, height)` mm.
pub(super) fn area(size: PageSize, landscape: bool) -> (f64, f64, f64, f64) {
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
pub(super) fn join_marks(d: &Drawing, grid: (usize, usize), step: (f64, f64), tile: (usize, usize)) -> Drawing {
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
pub(super) fn tiles(d: &Drawing, aw: f64, ah: f64) -> (usize, usize) {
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
