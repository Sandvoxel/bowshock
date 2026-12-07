//! OBJ and binary STL export of the rocket's shaded model.
//!
//! The triangles are the viewport's own ([`Mesh::from_rocket`]): the airframe's skin, the fins, lugs and buttons and, if asked, the
//! internal solids. Faces that exist only to draw a cutaway (the hatched wall caps and the flat section fills) and the shock cord,
//! which the viewport draws as a hairline, are left out.
//!
//! Units are millimetres. The viewport puts the nose tip at `z = 0` with `+Z` running aft and `+Y` up; the export turns the model half
//! a turn about the Y axis, `(x, y, z) -> (-x, y, length - z)`, so the nose points along `+Z` (up) with the tail on the XY plane and
//! the rocket keeps its handedness (a plain flip of Z would mirror it, and a lug or a canted fin would end up on the wrong side).
//! Every triangle is wound counter-clockwise seen from outside, the side its normals point to (the bore of a hollow tube faces
//! the axis, as in the viewport).

use std::collections::HashMap;
use std::fmt::Write;

use bowshock_model::{PartId, Rocket};

use bowshock_app_core::render::mesh::{Marks, Mesh};
use bowshock_app_core::render::scene::SELECTED;
use bowshock_app_core::render::solids::{GpuVertex, LAYER_INTERNAL, LAYER_RADIAL, LAYER_SHELL, LAYER_SKIN};

/// Smallest triangle area kept, mm².
const MIN_AREA: f64 = 1e-12;
/// Quantum of the vertex and normal de-duplication in the OBJ, mm (normals: the same step on the unit vector).
const QUANTUM: f64 = 1e-4;

/// One exported triangle, in millimetres.
#[derive(Clone, Copy, Debug)]
struct Tri {
    p: [[f64; 3]; 3],
    n: [[f64; 3]; 3],
    /// The system slot (0 structure, 1 aero, 2 propulsion, 3 recovery, 4 avionics): the OBJ's group.
    system: u8,
}

/// The names of the system slots, as the OBJ groups them.
const SYSTEMS: [&str; 5] = ["structure", "aero", "propulsion", "recovery", "avionics"];

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = dot(a, a).sqrt();
    if l > 0.0 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// The model's triangles in the export frame, outward wound, degenerate ones dropped. With `only`, just those of that part (and the
/// internal parts are then included whatever `internals` says).
fn triangles(rocket: &Rocket, internals: bool, only: Option<PartId>) -> Vec<Tri> {
    let mesh = Mesh::from_rocket(rocket, Marks { selected: only, ..Marks::default() });
    let length_mm = rocket.length() * 1000.0;
    let mut out = Vec::new();
    // The cutaway's faces (`mesh.caps`) are not part of the model.
    for range in [mesh.inner.clone(), mesh.outer.clone()] {
        for tri in mesh.vertices[range.start as usize..range.end as usize].as_chunks::<3>().0 {
            if only.is_some() && tri[0].state != SELECTED {
                continue;
            }
            let layer = tri[0].layer;
            // A coupler is drawn as skin but is still an internal part.
            let keep = layer == LAYER_SHELL || layer == LAYER_RADIAL || ((internals || only.is_some()) && (layer == LAYER_INTERNAL || layer == LAYER_SKIN));
            if !keep {
                continue;
            }
            let place = |v: &GpuVertex| {
                let [x, y, z] = v.position.map(f64::from);
                let [nx, ny, nz] = v.normal.map(f64::from);
                ([-x * 1000.0, y * 1000.0, length_mm - z * 1000.0], [-nx, ny, -nz])
            };
            let (a, b, c) = (place(&tri[0]), place(&tri[1]), place(&tri[2]));
            let mut t = Tri { p: [a.0, b.0, c.0], n: [a.1, b.1, c.1], system: tri[0].system as u8 };
            if t.p.iter().flatten().chain(t.n.iter().flatten()).any(|v| !v.is_finite()) {
                continue;
            }
            let face = cross(sub(t.p[1], t.p[0]), sub(t.p[2], t.p[0]));
            if dot(face, face).sqrt() / 2.0 < MIN_AREA {
                continue;
            }
            let mean = [t.n[0][0] + t.n[1][0] + t.n[2][0], t.n[0][1] + t.n[1][1] + t.n[2][1], t.n[0][2] + t.n[1][2] + t.n[2][2]];
            if dot(face, mean) < 0.0 {
                t.p.swap(1, 2);
                t.n.swap(1, 2);
            }
            out.push(t);
        }
    }
    out
}

fn quantise(v: [f64; 3]) -> (i64, i64, i64) {
    let q = |x: f64| (x / QUANTUM).round() as i64;
    (q(v[0]), q(v[1]), q(v[2]))
}

/// Wavefront OBJ text of the rocket, in millimetres, one group per system. `internals` adds the internal parts.
pub fn obj(rocket: &Rocket, internals: bool) -> String {
    let mut tris = triangles(rocket, internals, None);
    tris.sort_by_key(|t| t.system);
    let name = if rocket.name.trim().is_empty() { "rocket" } else { rocket.name.trim() };
    let mut out = String::new();
    let _ = writeln!(out, "# Bowshock {name} · units: mm");
    let _ = writeln!(out, "# nose along +Z, tail on the XY plane");
    let mut positions: HashMap<(i64, i64, i64), usize> = HashMap::new();
    let mut normals: HashMap<(i64, i64, i64), usize> = HashMap::new();
    let (mut v_lines, mut vn_lines, mut faces) = (String::new(), String::new(), String::new());
    let mut group = None;
    for t in &tris {
        if group != Some(t.system) {
            group = Some(t.system);
            let _ = writeln!(faces, "g {}", SYSTEMS[usize::from(t.system).min(SYSTEMS.len() - 1)]);
        }
        let mut idx = [(0usize, 0usize); 3];
        for i in 0..3 {
            let p = t.p[i];
            let next = positions.len() + 1;
            let vi = *positions.entry(quantise(p)).or_insert_with(|| {
                let _ = writeln!(v_lines, "v {:.4} {:.4} {:.4}", p[0], p[1], p[2]);
                next
            });
            let n = unit(t.n[i]);
            let next = normals.len() + 1;
            let ni = *normals.entry(quantise(n)).or_insert_with(|| {
                let _ = writeln!(vn_lines, "vn {:.4} {:.4} {:.4}", n[0], n[1], n[2]);
                next
            });
            idx[i] = (vi, ni);
        }
        let _ = writeln!(faces, "f {}//{} {}//{} {}//{}", idx[0].0, idx[0].1, idx[1].0, idx[1].1, idx[2].0, idx[2].1);
    }
    out.push_str(&v_lines);
    out.push_str(&vn_lines);
    out.push_str(&faces);
    out
}

/// Binary STL of the rocket, in millimetres. `internals` adds the internal parts.
pub fn stl(rocket: &Rocket, internals: bool) -> Vec<u8> {
    let name = if rocket.name.trim().is_empty() { "rocket" } else { rocket.name.trim() };
    stl_of(&triangles(rocket, internals, None), name)
}

fn stl_of(tris: &[Tri], name: &str) -> Vec<u8> {
    let mut header = format!("Bowshock {name} (mm)").into_bytes();
    header.truncate(80);
    header.resize(80, b' ');
    let mut out = Vec::with_capacity(84 + 50 * tris.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for t in tris {
        let n = unit(cross(sub(t.p[1], t.p[0]), sub(t.p[2], t.p[0])));
        for v in n.iter().chain(t.p.iter().flatten()) {
            out.extend_from_slice(&(*v as f32).to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

/// The triangles of one part alone (the viewport's own, so a part that sits in a bore is a hair, 0.2 mm a surface, smaller than it), moved so the part's bounding box starts at the origin (it lies on the build plate), in mm.
/// Nothing for an id that is no part with a model of its own (the discs of a bay are drawn with the bay).
fn part_triangles(rocket: &Rocket, part: PartId) -> Result<Vec<Tri>, String> {
    let mut tris = triangles(rocket, true, Some(part));
    if tris.is_empty() {
        return Err("this piece has no 3D model of its own".to_string());
    }
    let min = tris.iter().flat_map(|t| t.p).fold([f64::INFINITY; 3], |m, p| [m[0].min(p[0]), m[1].min(p[1]), m[2].min(p[2])]);
    for p in tris.iter_mut().flat_map(|t| t.p.iter_mut()) {
        *p = sub(*p, min);
    }
    Ok(tris)
}

/// Binary STL of part `part` alone (see [`part_triangles`]), in millimetres.
pub fn part_stl(rocket: &Rocket, part: PartId, name: &str) -> Result<Vec<u8>, String> {
    Ok(stl_of(&part_triangles(rocket, part)?, name))
}

/// A 3MF package of part `part` alone (see [`part_triangles`]), in millimetres: one mesh object with shared vertices.
pub fn part_3mf(rocket: &Rocket, part: PartId, name: &str) -> Result<Vec<u8>, String> {
    let tris = part_triangles(rocket, part)?;
    let mut index: HashMap<(i64, i64, i64), usize> = HashMap::new();
    let (mut vertices, mut triangles) = (String::new(), String::new());
    for t in &tris {
        let mut ids = [0usize; 3];
        for (slot, p) in ids.iter_mut().zip(t.p) {
            let next = index.len();
            *slot = *index.entry(quantise(p)).or_insert_with(|| {
                let _ = writeln!(vertices, r#"     <vertex x="{:.4}" y="{:.4}" z="{:.4}"/>"#, p[0], p[1], p[2]);
                next
            });
        }
        if ids[0] != ids[1] && ids[1] != ids[2] && ids[0] != ids[2] {
            let _ = writeln!(triangles, r#"     <triangle v1="{}" v2="{}" v3="{}"/>"#, ids[0], ids[1], ids[2]);
        }
    }
    let title = name.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
    let model = format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<model unit=\"millimeter\" xml:lang=\"en-US\" xmlns=\"http://schemas.microsoft.com/3dmanufacturing/core/2015/02\">\n",
            " <metadata name=\"Title\">{title}</metadata>\n",
            " <metadata name=\"Application\">Bowshock</metadata>\n",
            " <resources>\n",
            "  <object id=\"1\" name=\"{title}\" type=\"model\">\n",
            "   <mesh>\n    <vertices>\n{vertices}    </vertices>\n    <triangles>\n{triangles}    </triangles>\n   </mesh>\n",
            "  </object>\n",
            " </resources>\n",
            " <build>\n  <item objectid=\"1\"/>\n </build>\n",
            "</model>\n"
        ),
        title = title,
        vertices = vertices,
        triangles = triangles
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
    Ok(super::zip::store(&[("[Content_Types].xml", TYPES.as_bytes()), ("_rels/.rels", RELS.as_bytes()), ("3D/3dmodel.model", model.as_bytes())]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::PartId;

    fn example() -> Rocket {
        Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).expect("the example loads")
    }

    fn max_z(obj: &str) -> f64 {
        obj.lines().filter_map(|l| l.strip_prefix("v ")).map(|l| l.split(' ').nth(2).unwrap().parse::<f64>().unwrap()).fold(f64::MIN, f64::max)
    }

    #[test]
    fn obj_of_the_example_is_a_millimetre_model_with_the_nose_up() {
        let rocket = example();
        let text = obj(&rocket, false);
        let vertices = text.lines().filter(|l| l.starts_with("v ")).count();
        assert!(vertices > 1000, "{vertices} vertices");
        let length_mm = rocket.length() * 1000.0;
        assert!((max_z(&text) - length_mm).abs() < 0.5, "max Z {} vs length {length_mm}", max_z(&text));
        assert!(text.contains("g structure") && text.contains("g aero"));
        assert!(text.lines().any(|l| l.starts_with("f ") && l.contains("//")));
        // Every index the faces use exists.
        let vn = text.lines().filter(|l| l.starts_with("vn ")).count();
        for face in text.lines().filter_map(|l| l.strip_prefix("f ")) {
            for corner in face.split(' ') {
                let (v, n) = corner.split_once("//").unwrap();
                assert!((1..=vertices).contains(&v.parse::<usize>().unwrap()) && (1..=vn).contains(&n.parse::<usize>().unwrap()));
            }
        }
    }

    #[test]
    fn internals_add_triangles() {
        let rocket = example();
        let (without, with) = (triangles(&rocket, false, None).len(), triangles(&rocket, true, None).len());
        assert!(with > without, "{with} vs {without}");
    }

    #[test]
    fn stl_length_is_header_count_and_fifty_bytes_a_triangle() {
        let rocket = example();
        let bytes = stl(&rocket, false);
        let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        assert!(count > 1000);
        assert_eq!(bytes.len(), 84 + 50 * count);
        assert!(bytes.starts_with(b"Bowshock "));
        assert_eq!(count, triangles(&rocket, false, None).len());
    }

    #[test]
    fn triangles_are_wound_outward() {
        for t in triangles(&example(), true, None) {
            let face = cross(sub(t.p[1], t.p[0]), sub(t.p[2], t.p[0]));
            let mean = [t.n[0][0] + t.n[1][0] + t.n[2][0], t.n[0][1] + t.n[1][1] + t.n[2][1], t.n[0][2] + t.n[1][2] + t.n[2][2]];
            assert!(dot(face, mean) >= 0.0);
        }
    }

    /// A centering ring of the example: its id, outer diameter and thickness (mm).
    fn ring(rocket: &Rocket) -> (PartId, f64, f64) {
        let part = rocket
            .internals()
            .iter()
            .filter(|p| matches!(p.kind, bowshock_model::InternalKind::Bulkhead(_)))
            .find(|p| rocket.resolved(p.id).is_some_and(|r| r.inner_diameter > 0.0))
            .expect("the example has a centering ring");
        let r = rocket.resolved(part.id).unwrap();
        (part.id, r.outer_diameter * 1000.0, r.length * 1000.0)
    }

    fn stl_triangles(bytes: &[u8]) -> Vec<[[f32; 3]; 3]> {
        let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        assert_eq!(bytes.len(), 84 + 50 * count);
        let f = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        (0..count)
            .map(|i| {
                let base = 84 + 50 * i + 12;
                std::array::from_fn(|v| std::array::from_fn(|c| f(base + 12 * v + 4 * c)))
            })
            .collect()
    }

    fn extent(tris: &[[[f32; 3]; 3]]) -> [f64; 3] {
        let pts = tris.iter().flatten();
        std::array::from_fn(|c| {
            let hi = pts.clone().map(|p| f64::from(p[c])).fold(f64::MIN, f64::max);
            let lo = pts.clone().map(|p| f64::from(p[c])).fold(f64::MAX, f64::min);
            assert!(lo.abs() < 1e-3, "the part starts at the origin, axis {c}: {lo}");
            hi
        })
    }

    /// Every directed edge of the mesh has its reverse exactly once: a closed, consistently wound surface.
    fn assert_closed(tris: &[[[f32; 3]; 3]]) {
        let key = |p: [f32; 3]| p.map(|v| (f64::from(v) * 1000.0).round() as i64);
        let mut edges: HashMap<([i64; 3], [i64; 3]), i32> = HashMap::new();
        for t in tris {
            for i in 0..3 {
                *edges.entry((key(t[i]), key(t[(i + 1) % 3]))).or_default() += 1;
            }
        }
        for (&(a, b), &n) in &edges {
            assert_eq!(n, 1, "edge {a:?}->{b:?} used {n} times");
            assert_eq!(edges.get(&(b, a)), Some(&1), "edge {a:?}->{b:?} has no partner");
        }
    }

    #[test]
    fn a_centering_rings_stl_is_a_closed_mesh_of_its_size() {
        let rocket = example();
        let (id, od, thickness) = ring(&rocket);
        let tris = stl_triangles(&part_stl(&rocket, id, "ring").expect("a ring has a model"));
        assert!(tris.len() > 100);
        assert_closed(&tris);
        let [x, y, z] = extent(&tris);
        // The viewport holds a part a hair (0.2 mm a surface) inside what it sits in, and the export keeps that.
        assert!((x - od).abs() < 1.0 && (y - od).abs() < 1.0, "{x} × {y} vs {od}");
        assert!((z - thickness).abs() < 0.5, "{z} vs {thickness}");
        assert!(z < od, "a ring is flat");
    }

    #[test]
    fn a_centering_rings_3mf_is_a_zip_with_the_model() {
        let rocket = example();
        let (id, od, _) = ring(&rocket);
        let files = super::super::zip::read_stored(&part_3mf(&rocket, id, "Ring & co").expect("a ring has a model")).expect("a valid zip");
        let names: Vec<&str> = files.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(names, ["[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"]);
        let model = String::from_utf8(files[2].1.clone()).expect("XML text");
        assert!(model.contains(r#"unit="millimeter""#) && model.contains("Ring &amp; co"));
        let vertices: Vec<[f64; 3]> = model
            .lines()
            .filter(|l| l.contains("<vertex "))
            .map(|l| {
                let at = |k: &str| l.split(&format!("{k}=\"")).nth(1).unwrap().split('"').next().unwrap().parse::<f64>().unwrap();
                [at("x"), at("y"), at("z")]
            })
            .collect();
        let triangles = model.lines().filter(|l| l.contains("<triangle ")).count();
        assert!(vertices.len() > 50 && triangles > 100);
        assert!(model.lines().filter(|l| l.contains("<triangle ")).all(|l| l.matches("=\"").count() == 3));
        let width = vertices.iter().map(|v| v[0]).fold(f64::MIN, f64::max);
        assert!((width - od).abs() < 1.0, "{width} vs {od}");
    }

    #[test]
    fn a_part_without_a_model_of_its_own_is_refused() {
        assert!(part_stl(&example(), u64::MAX, "x").is_err());
    }
}
