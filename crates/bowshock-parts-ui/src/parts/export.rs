//! Files the screen writes: the order as CSV, and one manufactured part alone: its 3D model for printing (STL or 3MF; a nose cone
//! or transition as the options of its choice say, a fin set, ring or bulkhead flat) or its outline for cutting (DXF, SVG or a 1:1
//! PDF).

use std::path::{Path, PathBuf};

use bowshock_build::export::solid::{self, Piece, Plate};
use bowshock_model::{PartId, PrintOptions, Rocket};
use bowshock_parts::dxf;
use bowshock_parts::outline::{self, Paper};
use bowshock_parts::plan::{self, Order};
use bowshock_parts::require::{self, NeedKind};
use bowshock_parts::sheet;

use super::flat;

/// The blank an outline is laid out on, m: larger than any sheet, so a part never splits over sheets because of it.
pub const DXF_SHEET: (f64, f64) = (0.6, 0.6);

/// Writes `order` as CSV to `path`; how many lines it has.
pub fn write_csv(order: &Order, path: &Path) -> Result<usize, String> {
    std::fs::write(path, plan::csv(order)).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(order.lines.len())
}

/// The file formats of a 3D printed part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintFormat {
    /// Binary STL.
    Stl,
    /// 3MF package.
    ThreeMf,
}

impl PrintFormat {
    /// The file extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            PrintFormat::Stl => "stl",
            PrintFormat::ThreeMf => "3mf",
        }
    }
}

/// The file formats of the outline of a part cut from sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CutFormat {
    /// ASCII DXF, millimetres.
    Dxf,
    /// SVG, millimetres.
    Svg,
    /// One page PDF to print at actual size.
    Pdf,
}

impl CutFormat {
    /// The file extension, without the dot.
    pub fn extension(self) -> &'static str {
        match self {
            CutFormat::Dxf => "dxf",
            CutFormat::Svg => "svg",
            CutFormat::Pdf => "pdf",
        }
    }
}

/// The pieces part `part` is printed as, each in the print frame (see [`solid`]): a nose cone or transition as `options` say; the
/// plates of a fin set, ring, bulkhead or bay disc as one piece laid flat.
pub fn print_pieces(rocket: &Rocket, part: PartId, options: &PrintOptions) -> Result<Vec<Piece>, String> {
    let need = require::needs(rocket).into_iter().find(|n| n.part == part).ok_or("this is not a part of the design")?;
    match need.kind {
        NeedKind::Nose { .. } | NeedKind::Transition { .. } => solid::body_pieces(rocket, part, options),
        NeedKind::Fins { thickness, .. } | NeedKind::Ring { thickness, .. } | NeedKind::Bulkhead { thickness, .. } => {
            let plates: Vec<Plate> = flat::shapes(rocket, part).into_iter().map(|s| Plate { outline: s.outline, holes: s.circles }).collect();
            if plates.is_empty() {
                return Err("this piece has no 3D model of its own".to_string());
            }
            Ok(vec![solid::plates(&plates, thickness * 1000.0)?])
        }
        _ => Err("this part is not manufactured".to_string()),
    }
}

/// Writes part `part` alone as a 3D model, in millimetres: a nose cone or transition as `options` say (one file, or one for the
/// body and one for each shoulder, or one for each stretch of a bed's height); fins, rings, bulkheads and a bay's discs flat, a
/// fin set with each fin its own piece on one bed. A single file is written to `path`; several go next to it, named
/// `<stem>-<piece>.<extension>`. The files written.
pub fn write_print(rocket: &Rocket, part: PartId, name: &str, options: &PrintOptions, format: PrintFormat, path: &Path) -> Result<Vec<PathBuf>, String> {
    let pieces = print_pieces(rocket, part, options)?;
    let stem = path.file_stem().map_or_else(|| "part".to_string(), |s| s.to_string_lossy().into_owned());
    let mut written = Vec::with_capacity(pieces.len());
    for piece in &pieces {
        let target = if pieces.len() == 1 && piece.label.is_empty() {
            path.to_path_buf()
        } else {
            path.with_file_name(format!("{stem}-{}.{}", piece.label, format.extension()))
        };
        let bytes = match format {
            PrintFormat::Stl => solid::stl(&[&piece.mesh], name),
            PrintFormat::ThreeMf => solid::threemf(&[&piece.mesh], name),
        };
        std::fs::write(&target, bytes).map_err(|e| format!("{}: {e}", target.display()))?;
        written.push(target);
    }
    Ok(written)
}

/// The outline of every piece of part `part` as it is laid out on the sheet: the placement and the shapes it places.
pub fn cut_layout(rocket: &Rocket, part: PartId) -> Result<(Vec<sheet::Placed>, Vec<dxf::Shape>), String> {
    let shapes = flat::shapes(rocket, part);
    let boxes = flat::flats(rocket).remove(&part).unwrap_or_default();
    let mut layouts = sheet::pack(&boxes, DXF_SHEET, sheet::GAP);
    if layouts.len() != 1 || shapes.is_empty() {
        return Err(if shapes.is_empty() { "this part has no outline".to_string() } else { "the pieces do not fit on one sheet".to_string() });
    }
    Ok((layouts.remove(0), shapes))
}

/// Writes the outline of every piece of part `part` (a fin set: each fin) to `path`, at 1:1 scale, laid out side by side. Outline
/// only: no toolpaths, kerf or feeds. A PDF is on `paper` unless the drawing does not fit it.
pub fn write_cut(rocket: &Rocket, part: PartId, format: CutFormat, paper: Paper, path: &Path) -> Result<(), String> {
    let (layout, shapes) = cut_layout(rocket, part)?;
    let bytes = match format {
        CutFormat::Dxf => dxf::write(&layout, &shapes, DXF_SHEET).into_bytes(),
        CutFormat::Svg => outline::svg(&dxf::placed(&layout, &shapes)).ok_or("this part has no outline")?.into_bytes(),
        CutFormat::Pdf => outline::pdf(&dxf::placed(&layout, &shapes), paper).ok_or("this part has no outline")?,
    };
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_parts::plan::OrderLine;

    #[test]
    fn the_csv_has_a_row_per_order_line() {
        let order = Order {
            lines: vec![
                OrderLine {
                    vendor: "a".into(),
                    title: "Tube, 3\"".into(),
                    variant: None,
                    sku: None,
                    qty: 2,
                    unit_price: Some(10.0),
                    url: "u".into(),
                    product: Some("a:1".into()),
                    for_parts: vec![],
                },
                OrderLine {
                    vendor: "b".into(),
                    title: "Ring".into(),
                    variant: Some("v".into()),
                    sku: Some("s".into()),
                    qty: 1,
                    unit_price: None,
                    url: String::new(),
                    product: None,
                    for_parts: vec![],
                },
            ],
            ..Order::default()
        };
        let path = std::env::temp_dir().join(format!("bowshock-parts-ui-order-{}.csv", std::process::id()));
        assert_eq!(write_csv(&order, &path), Ok(2));
        let text = std::fs::read_to_string(&path).expect("written");
        let _ = std::fs::remove_file(&path);
        assert_eq!(text.lines().count(), 3);
        assert!(text.starts_with("vendor,title,variant,sku,qty,unit_price,url,for_parts"));
        assert!(text.contains("\"Tube, 3\"\"\""));
    }
}
