//! Files the screen writes: the order as CSV, the flat parts sent out as DXF (one file per material and thickness), and one
//! manufactured part alone: its 3D model for printing (STL or 3MF) or its outline for cutting (DXF, SVG or a 1:1 PDF).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bowshock_model::{PartId, Rocket};
use bowshock_build::export::mesh_export;
use bowshock_parts::dxf::{self, Shape};
use bowshock_parts::outline;
use bowshock_parts::plan::{self, FlatGroup, Order};
use bowshock_parts::sheet;

use super::flat;

/// The blank a DXF file lays its parts out on, m: larger than a cutting service's stock, so a part never splits over sheets
/// because of it.
pub const DXF_SHEET: (f64, f64) = (0.6, 0.6);

/// Writes `order` as CSV to `path`; how many lines it has.
pub fn write_csv(order: &Order, path: &Path) -> Result<usize, String> {
    std::fs::write(path, plan::csv(order)).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(order.lines.len())
}

/// What a DXF export wrote and what the cutting service would object to.
#[derive(Debug, Default, PartialEq)]
pub struct DxfExport {
    /// The files written.
    pub files: Vec<PathBuf>,
    /// One line per limit of the cutting service a job breaks.
    pub violations: Vec<String>,
}

/// The outline of each piece of `group`, in the order of its boxes.
pub fn group_shapes(rocket: &Rocket, group: &FlatGroup) -> Vec<Shape> {
    let mut by_part: BTreeMap<PartId, std::vec::IntoIter<Shape>> = BTreeMap::new();
    let mut out = Vec::with_capacity(group.owners.len());
    for owner in &group.owners {
        let shapes = by_part.entry(*owner).or_insert_with(|| flat::shapes(rocket, *owner).into_iter());
        out.push(shapes.next().unwrap_or_default());
    }
    out
}

/// The file stem of a group: `<base>-fiberglass-3.18mm`.
fn stem(base: &Path, group: &FlatGroup) -> String {
    let name = base.file_stem().map_or_else(|| "parts".to_string(), |s| s.to_string_lossy().into_owned());
    let material = group.material.as_deref().unwrap_or("sheet");
    format!("{name}-{material}-{:.2}mm", group.thickness * 1000.0)
}

/// Writes every send-out group of `order` as DXF next to `base` (`<base stem>-<material>-<thickness>mm.dxf`, with `-2`, `-3` for a
/// layout that needs more than one blank) and checks each against SendCutSend's limits. A violation does not stop the export.
pub fn write_dxf(rocket: &Rocket, order: &Order, base: &Path) -> Result<DxfExport, String> {
    let dir = base.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut out = DxfExport::default();
    for group in &order.send_out {
        let shapes = group_shapes(rocket, group);
        if shapes.is_empty() {
            continue;
        }
        let stem = stem(base, group);
        let material = group.material.as_deref().unwrap_or("fiberglass");
        out.violations.extend(dxf::check_sendcutsend(group.thickness, material, &shapes).into_iter().map(|v| format!("{stem}: {v}")));
        for (n, layout) in sheet::pack(&group.boxes, DXF_SHEET, sheet::GAP).iter().enumerate() {
            let name = if n == 0 { format!("{stem}.dxf") } else { format!("{stem}-{}.dxf", n + 1) };
            let path = dir.join(name);
            std::fs::write(&path, dxf::write(layout, &shapes, DXF_SHEET)).map_err(|e| format!("{}: {e}", path.display()))?;
            out.files.push(path);
        }
    }
    Ok(out)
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

/// Writes part `part` alone as a 3D model to `path`, in millimetres.
pub fn write_print(rocket: &Rocket, part: PartId, name: &str, format: PrintFormat, path: &Path) -> Result<(), String> {
    let bytes = match format {
        PrintFormat::Stl => mesh_export::part_stl(rocket, part, name)?,
        PrintFormat::ThreeMf => mesh_export::part_3mf(rocket, part, name)?,
    };
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Writes the outline of every piece of part `part` (a fin set: each fin) to `path`, at 1:1 scale, laid out side by side. Outline
/// only: no toolpaths, kerf or feeds.
pub fn write_cut(rocket: &Rocket, part: PartId, format: CutFormat, path: &Path) -> Result<(), String> {
    let shapes = flat::shapes(rocket, part);
    let boxes = flat::flats(rocket).remove(&part).unwrap_or_default();
    let mut layouts = sheet::pack(&boxes, DXF_SHEET, sheet::GAP);
    if layouts.len() != 1 || shapes.is_empty() {
        return Err(if shapes.is_empty() { "this part has no outline".to_string() } else { "the pieces do not fit on one sheet".to_string() });
    }
    let layout = layouts.remove(0);
    let bytes = match format {
        CutFormat::Dxf => dxf::write(&layout, &shapes, DXF_SHEET).into_bytes(),
        CutFormat::Svg => outline::svg(&dxf::placed(&layout, &shapes)).ok_or("this part has no outline")?.into_bytes(),
        CutFormat::Pdf => outline::pdf(&dxf::placed(&layout, &shapes)).ok_or("this part has no outline")?,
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

    #[test]
    fn nothing_is_written_without_parts_to_send_out() {
        let base = std::env::temp_dir().join("bowshock-parts-ui-none.dxf");
        let done = write_dxf(&Rocket::default(), &Order::default(), &base).expect("nothing to do");
        assert_eq!(done, DxfExport::default());
    }
}
