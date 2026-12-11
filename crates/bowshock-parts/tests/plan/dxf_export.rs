//! DXF export.

use super::*;

fn disc(radius: f64, hole: f64) -> Shape {
    let n = 24;
    let outline = (0..n)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / f64::from(n);
            (radius * a.cos(), radius * a.sin())
        })
        .collect();
    Shape { outline: vec![outline], circles: vec![((0.0, 0.0), hole)] }
}

fn rectangle(w: f64, h: f64, closed: bool) -> Shape {
    let mut pts = vec![(10.0, 20.0), (10.0 + w, 20.0), (10.0 + w, 20.0 + h), (10.0, 20.0 + h)];
    if closed {
        pts.push(pts[0]);
    }
    Shape { outline: vec![pts], circles: Vec::new() }
}

/// The (group code, value) pairs of a DXF.
fn pairs(dxf: &str) -> Vec<(u32, String)> {
    let lines: Vec<&str> = dxf.lines().collect();
    assert_eq!(lines.len() % 2, 0);
    lines.chunks(2).map(|c| (c[0].trim().parse().unwrap(), c[1].to_string())).collect()
}

#[test]
fn dxf_has_units_circles_and_closed_polylines() {
    let shapes = vec![disc(38.1, 15.4), disc(38.1, 15.4), rectangle(100.0, 80.0, false)];
    let layout = vec![
        Placed { index: 0, x: 0.0, y: 0.0, rotated: false },
        Placed { index: 1, x: 0.1, y: 0.0, rotated: false },
        Placed { index: 2, x: 0.0, y: 0.1, rotated: false },
    ];
    let out = dxf::write(&layout, &shapes, (0.305, 0.305));
    let p = pairs(&out);
    let at = p.iter().position(|(c, v)| *c == 9 && v == "$INSUNITS").unwrap();
    assert_eq!(p[at + 1], (70, "4".to_string()));
    assert_eq!(p.iter().filter(|(c, v)| *c == 0 && v == "CIRCLE").count(), 2);
    assert_eq!(p.iter().filter(|(c, v)| *c == 0 && v == "POLYLINE").count(), 3);
    assert_eq!(p.iter().filter(|(c, v)| *c == 0 && v == "SEQEND").count(), 3);
    assert_eq!(p.last().unwrap(), &(0, "EOF".to_string()));
    // Every polyline is closed (flag 70 = 1) and has its vertices.
    for (i, (c, v)) in p.iter().enumerate() {
        if *c == 0 && v == "POLYLINE" {
            let flag = p[i..].iter().find(|(c, _)| *c == 70).unwrap();
            assert_eq!(flag.1, "1");
        }
    }
    assert_eq!(p.iter().filter(|(c, v)| *c == 0 && v == "VERTEX").count(), 24 + 24 + 4);
    // The second disc sits 100 mm along: its hole is centred there (radius 38.1 from the corner).
    let hole = p.iter().enumerate().filter(|(_, (c, v))| *c == 0 && v == "CIRCLE").map(|(i, _)| p[i + 2].1.parse::<f64>().unwrap()).collect::<Vec<_>>();
    assert!((hole[0] - 38.1).abs() < 1e-3 && (hole[1] - 138.1).abs() < 1e-3, "{hole:?}");
}

#[test]
fn dxf_drops_a_repeated_closing_point_and_places_the_box() {
    let open = dxf::write(&[Placed { index: 0, x: 0.005, y: 0.0, rotated: false }], &[rectangle(100.0, 80.0, false)], (0.3, 0.3));
    let closed = dxf::write(&[Placed { index: 0, x: 0.005, y: 0.0, rotated: false }], &[rectangle(100.0, 80.0, true)], (0.3, 0.3));
    assert_eq!(open, closed);
    let p = pairs(&open);
    let xs: Vec<f64> = p.iter().enumerate().filter(|(_, (c, v))| *c == 0 && v == "VERTEX").map(|(i, _)| p[i + 2].1.parse().unwrap()).collect();
    assert_eq!(xs.len(), 4);
    assert!((xs.iter().copied().fold(f64::MAX, f64::min) - 5.0).abs() < 1e-3);
    assert!((xs.iter().copied().fold(f64::MIN, f64::max) - 105.0).abs() < 1e-3);
}

#[test]
fn dxf_rotates_a_part() {
    let out = dxf::write(&[Placed { index: 0, x: 0.0, y: 0.0, rotated: true }], &[rectangle(100.0, 40.0, false)], (0.3, 0.3));
    let p = pairs(&out);
    let verts: Vec<(f64, f64)> =
        p.iter().enumerate().filter(|(_, (c, v))| *c == 0 && v == "VERTEX").map(|(i, _)| (p[i + 2].1.parse().unwrap(), p[i + 3].1.parse().unwrap())).collect();
    assert_eq!(verts.len(), 4);
    let (max_x, max_y) = verts.iter().fold((0.0f64, 0.0f64), |m, v| (m.0.max(v.0), m.1.max(v.1)));
    let (min_x, min_y) = verts.iter().fold((f64::MAX, f64::MAX), |m, v| (m.0.min(v.0), m.1.min(v.1)));
    assert!(min_x.abs() < 1e-3 && min_y.abs() < 1e-3);
    assert!((max_x - 40.0).abs() < 1e-3 && (max_y - 100.0).abs() < 1e-3, "{verts:?}");
}
