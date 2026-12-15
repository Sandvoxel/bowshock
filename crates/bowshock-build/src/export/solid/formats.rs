//! Mesh file formats: binary STL and 3MF.

use std::io::{Cursor, Write as _};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::*;

/// A binary STL of `meshes` (one shell each), millimetres.
pub fn stl(meshes: &[&Mesh], name: &str) -> Vec<u8> {
    let count = meshes.iter().map(|m| m.triangles.len()).sum();
    stl_bytes(name, count, meshes.iter().flat_map(|m| m.triangles.iter().map(|t| t.map(|i| m.vertices[i as usize]))))
}

/// A binary STL of `count` triangles (the iterator must yield exactly that many), millimetres.
pub fn stl_bytes(name: &str, count: usize, tris: impl Iterator<Item = [[f64; 3]; 3]>) -> Vec<u8> {
    let mut header = format!("Bowshock {name} (mm)").into_bytes();
    header.truncate(80);
    header.resize(80, b' ');
    let mut out = Vec::with_capacity(84 + 50 * count);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(count as u32).to_le_bytes());
    for v in tris {
        let c = cross3(sub(v[1], v[0]), sub(v[2], v[0]));
        let l = dot3(c, c).sqrt();
        let n = if l > 0.0 { [c[0] / l, c[1] / l, c[2] / l] } else { [0.0, 0.0, 1.0] };
        for x in n.iter().chain(v.iter().flatten()) {
            out.extend_from_slice(&(*x as f32).to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

/// A 3MF package of `meshes`, millimetres: one object per mesh, every one on the build plate.
pub fn threemf(meshes: &[&Mesh], name: &str) -> Vec<u8> {
    let title = name.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let mut objects = String::new();
    let mut items = String::new();
    for (n, m) in meshes.iter().enumerate() {
        let id = n + 1;
        let _ = writeln!(objects, r#"  <object id="{id}" name="{title}" type="model">"#);
        let _ = writeln!(objects, "   <mesh>\n    <vertices>");
        for v in &m.vertices {
            let _ = writeln!(objects, r#"     <vertex x="{:.4}" y="{:.4}" z="{:.4}"/>"#, v[0], v[1], v[2]);
        }
        let _ = writeln!(objects, "    </vertices>\n    <triangles>");
        for t in &m.triangles {
            let _ = writeln!(objects, r#"     <triangle v1="{}" v2="{}" v3="{}"/>"#, t[0], t[1], t[2]);
        }
        let _ = writeln!(objects, "    </triangles>\n   </mesh>\n  </object>");
        let _ = writeln!(items, r#"  <item objectid="{id}"/>"#);
    }
    let model = format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n",
            " <metadata name=\"Title\">{title}</metadata>\n",
            " <metadata name=\"Application\">Bowshock</metadata>\n",
            " <resources>\n{objects} </resources>\n",
            " <build>\n{items} </build>\n",
            "</model>\n"
        ),
        title = title,
        objects = objects,
        items = items
    );
    const TYPES: &str = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
        "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>",
        "<Default Extension=\"model\" ContentType=\"application/vnd.ms-package.3dmanufacturing-3dmodel+xml\"/>",
        "</Types>"
    );
    const RELS: &str = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        "<Relationship Target=\"/3D/3dmodel.model\" Id=\"rel0\" Type=\"http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel\"/>",
        "</Relationships>"
    );
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    // Writing to memory cannot fail.
    for (name, data) in [("[Content_Types].xml", TYPES.as_bytes()), ("_rels/.rels", RELS.as_bytes()), ("3D/3dmodel.model", model.as_bytes())] {
        let _ = zip.start_file(name, opts).and_then(|()| zip.write_all(data).map_err(Into::into));
    }
    zip.finish().map(Cursor::into_inner).unwrap_or_default()
}
