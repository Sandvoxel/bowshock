//! Part exports: DXF, SVG, PDF, STL and 3MF.

use super::*;

/// The width and height of each closed polygon in a DXF's `POLYLINE`s, mm (sorted, short side first).
fn dxf_polygons(text: &str) -> Vec<[f64; 2]> {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut polygons: Vec<Vec<(f64, f64)>> = Vec::new();
    let mut i = 0;
    while i + 1 < lines.len() {
        match (lines[i], lines[i + 1]) {
            ("0", "POLYLINE") => polygons.push(Vec::new()),
            ("0", "VERTEX") => {
                // Group codes 10 (x) and 20 (y) follow.
                let at = |code: &str| lines[i + 2..].windows(2).find(|w| w[0] == code).map(|w| w[1].parse::<f64>().unwrap()).unwrap();
                polygons.last_mut().unwrap().push((at("10"), at("20")));
            }
            _ => {}
        }
        i += 2;
    }
    polygons.iter().map(|p| extent(p)).collect()
}

fn extent(points: &[(f64, f64)]) -> [f64; 2] {
    let span = |f: fn(&(f64, f64)) -> f64| points.iter().map(f).fold(f64::MIN, f64::max) - points.iter().map(f).fold(f64::MAX, f64::min);
    let mut d = [span(|p| p.0), span(|p| p.1)];
    d.sort_by(f64::total_cmp);
    d
}

fn same(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
}

#[test]
fn a_fin_sets_outline_exports_as_dxf_svg_and_pdf_at_one_to_one() {
    let (ctx, _) = example();
    let rocket = ctx.doc.rocket();
    let fins = needs(rocket).into_iter().find(|n| matches!(n.kind, NeedKind::Fins { .. })).expect("the example has fins");
    let NeedKind::Fins { count, .. } = fins.kind else { unreachable!() };
    let shapes = flat::shapes(rocket, fins.part);
    assert_eq!(shapes.len(), count as usize);
    let (x0, y0, x1, y1) = shapes[0].bounds().expect("an outline");
    let expected = {
        let mut d = [x1 - x0, y1 - y0];
        d.sort_by(f64::total_cmp);
        d
    };
    assert!(expected[0] > 20.0, "a fin is tens of millimetres: {expected:?}");
    let dir = std::env::temp_dir().join(format!("bowshock-cut-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();

    let path = dir.join("fins.dxf");
    export::write_cut(rocket, fins.part, export::CutFormat::Dxf, bowshock_parts::outline::Paper::A4, &path).expect("dxf");
    let dxf = std::fs::read_to_string(&path).unwrap();
    assert!(dxf.contains("$INSUNITS") && dxf.contains("POLYLINE"));
    let polygons = dxf_polygons(&dxf);
    assert_eq!(polygons.len(), count as usize);
    assert!(polygons.iter().all(|p| same(*p, expected)), "{polygons:?} vs {expected:?}");

    let path = dir.join("fins.svg");
    export::write_cut(rocket, fins.part, export::CutFormat::Svg, bowshock_parts::outline::Paper::A4, &path).expect("svg");
    let svg = std::fs::read_to_string(&path).unwrap();
    assert!(svg.contains("mm\" height=\""), "{svg}");
    let polygons: Vec<[f64; 2]> = svg
        .lines()
        .filter_map(|l| l.strip_prefix("<polygon points=\"")?.split('"').next())
        .map(|pts| extent(&pts.split(' ').map(|p| p.split_once(',').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap())).unwrap()).collect::<Vec<_>>()))
        .collect();
    assert_eq!(polygons.len(), count as usize);
    assert!(polygons.iter().all(|p| same(*p, expected)), "{polygons:?} vs {expected:?}");

    let path = dir.join("fins.pdf");
    export::write_cut(rocket, fins.part, export::CutFormat::Pdf, bowshock_parts::outline::Paper::A4, &path).expect("pdf");
    let pdf = String::from_utf8(std::fs::read(&path).unwrap()).expect("the content is plain text");
    assert!(pdf.starts_with("%PDF-1.4"));
    // One scale in points per millimetre, then paths in millimetres.
    assert!(pdf.contains("2.8346 0 0 2.8346 0 0 cm"), "{pdf}");
    let mut polygons: Vec<Vec<(f64, f64)>> = Vec::new();
    for line in pdf.lines() {
        let n: Vec<&str> = line.split(' ').collect();
        match n.as_slice() {
            [x, y, "m"] => polygons.push(vec![(x.parse().unwrap(), y.parse().unwrap())]),
            [x, y, "l"] => polygons.last_mut().unwrap().push((x.parse().unwrap(), y.parse().unwrap())),
            _ => {}
        }
    }
    let polygons: Vec<[f64; 2]> = polygons.iter().map(|p| extent(p)).collect();
    assert_eq!(polygons.len(), count as usize);
    assert!(polygons.iter().all(|p| same(*p, expected)), "{polygons:?} vs {expected:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manufacturing_a_part_says_so_in_the_list_and_orders_nothing_for_a_print() {
    let (mut ctx, mut state) = example();
    let all = needs(ctx.doc.rocket());
    let ring = all.iter().find(|n| matches!(n.kind, NeedKind::Ring { .. })).expect("the example has a ring").part;
    let _ = state.update(Message::Select(Some(ring)), &mut ctx);
    let _ = state.update(Message::SetMethod(ring, MethodPick::Print), &mut ctx);
    assert_eq!(choice(&ctx, ring).map(|c| c.method), Some(Method::Print));
    let d = derived(&state, &ctx);
    let row = d.rows.iter().find(|r| r.part == ring).expect("a row");
    assert_eq!((row.status.clone(), row.sub.as_str()), (derive::Status::Printed, "Manufacture \u{b7} 3D print"));
    assert_eq!(d.detail.as_ref().map(|x| x.mode), Some(ListMode::Print));
    assert!(d.order.lines.iter().all(|l| !l.for_parts.contains(&ring)) && !d.order.missing.contains(&ring));
    assert!(d.order.sheet_layouts.iter().all(|l| !l.group.owners.contains(&ring)) && d.order.own_stock.iter().all(|g| !g.owners.contains(&ring)));

    // Cut keeps listing its sheet or stock, and says Manufacture · Cut.
    let _ = state.update(Message::SetMethod(ring, MethodPick::Cut), &mut ctx);
    let d = derived(&state, &ctx);
    assert_eq!(d.rows.iter().find(|r| r.part == ring).map(|r| r.sub.as_str()), Some("Manufacture \u{b7} Cut"));
    assert!(d.order.sheet_layouts.iter().any(|l| l.group.owners.contains(&ring)) || d.order.own_stock.iter().any(|g| g.owners.contains(&ring)));
}

#[test]
fn a_nose_cone_can_be_printed_but_not_cut_and_a_tube_cannot_be_manufactured() {
    let (mut ctx, mut state) = example();
    let all = needs(ctx.doc.rocket());
    let nose = all.iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let tube = all.iter().find(|n| matches!(n.kind, NeedKind::Tube { .. })).expect("a tube").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let d = derived(&state, &ctx);
    let detail = d.detail.as_ref().expect("detail");
    assert_eq!((detail.manufacture.0, detail.method), (&[Method::Print][..], Some(Method::Buy)));
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    assert_eq!(derived(&state, &ctx).rows.iter().find(|r| r.part == nose).map(|r| r.status.clone()), Some(derive::Status::Printed));
    let _ = state.update(Message::Select(Some(tube)), &mut ctx);
    let d = derived(&state, &ctx);
    let detail = d.detail.as_ref().expect("detail");
    assert!(detail.manufacture.0.is_empty() && detail.method.is_none());
}

#[test]
fn the_export_file_is_named_after_the_part() {
    assert_eq!(export_name("Fin set", "svg"), "fin-set.svg");
    assert_eq!(export_name("  ", "stl"), "part.stl");
}

/// How many separate shells (triangles sharing a corner are one).
fn stl_shells(tris: &[[[f32; 3]; 3]]) -> usize {
    let key = |p: [f32; 3]| p.map(|v| (f64::from(v) * 1000.0).round() as i64);
    let mut ids: std::collections::HashMap<[i64; 3], usize> = std::collections::HashMap::new();
    let mut parent: Vec<usize> = Vec::new();
    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    for t in tris {
        let idx: Vec<usize> = t
            .iter()
            .map(|&p| {
                *ids.entry(key(p)).or_insert_with(|| {
                    parent.push(parent.len());
                    parent.len() - 1
                })
            })
            .collect();
        for w in [(idx[0], idx[1]), (idx[1], idx[2])] {
            let (a, b) = (find(&mut parent, w.0), find(&mut parent, w.1));
            parent[b] = a;
        }
    }
    (0..parent.len()).filter(|&i| find(&mut parent, i) == i).count()
}

#[test]
fn a_rings_3d_export_is_its_exact_size_as_an_stl_and_a_3mf() {
    let (ctx, _) = example();
    let ring = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Ring { .. })).expect("the example has a ring");
    let NeedKind::Ring { od, thickness, .. } = ring.kind else { unreachable!() };
    let dir = temp_dir("ring");
    let stl = dir.join("ring.stl");
    export::write_print(ctx.doc.rocket(), ring.part, "Ring", &Default::default(), export::PrintFormat::Stl, &stl).expect("stl");
    let tris = stl_triangles(&std::fs::read(&stl).unwrap());
    assert_closed(&tris);
    assert_eq!(stl_shells(&tris), 1);
    let [x, y, z] = stl_extent(&tris);
    assert!((x - od * 1000.0).abs() < 0.01 && (y - od * 1000.0).abs() < 0.01 && (z - thickness * 1000.0).abs() < 0.01, "{x} × {y} × {z}");
    let mf = dir.join("ring.3mf");
    export::write_print(ctx.doc.rocket(), ring.part, "Ring", &Default::default(), export::PrintFormat::ThreeMf, &mf).expect("3mf");
    assert!(std::fs::read(&mf).unwrap().starts_with(b"PK\x03\x04"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_fin_is_printed_flat_and_spaced_on_the_bed() {
    let (ctx, _) = example();
    let fins = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Fins { .. })).expect("the example has fins");
    let NeedKind::Fins { count, thickness, .. } = fins.kind else { unreachable!() };
    let dir = temp_dir("fins");
    let path = dir.join("fins.stl");
    export::write_print(ctx.doc.rocket(), fins.part, "Fins", &Default::default(), export::PrintFormat::Stl, &path).expect("stl");
    let tris = stl_triangles(&std::fs::read(&path).unwrap());
    assert_closed(&tris);
    assert_eq!(stl_shells(&tris), count as usize, "one shell per fin");
    let [x, y, z] = stl_extent(&tris);
    // Each fin lies flat: it is as thick as the fin set along Z, whatever its chord and span.
    assert!((z - thickness * 1000.0).abs() < 0.01, "{z} vs {}", thickness * 1000.0);
    let outline = &flat::shapes(ctx.doc.rocket(), fins.part)[0];
    let (x0, y0, x1, y1) = outline.bounds().unwrap();
    let (w, h) = (x1 - x0, y1 - y0);
    assert!((y - h).abs() < 0.01, "{y} vs {h}");
    // Laid in a row, 5 mm apart.
    assert!((x - (w * f64::from(count) + 5.0 * f64::from(count - 1))).abs() < 0.01, "{x}");
    // Every fin on its own: z range of each shell is 0..thickness.
    let mut shells: std::collections::BTreeMap<i64, (f64, f64)> = std::collections::BTreeMap::new();
    for t in &tris {
        let cx = t.iter().map(|p| f64::from(p[0])).sum::<f64>() / 3.0;
        let fin = (cx / (w + 5.0)).floor() as i64;
        let e = shells.entry(fin).or_insert((f64::MAX, f64::MIN));
        for p in t {
            e.0 = e.0.min(f64::from(p[2]));
            e.1 = e.1.max(f64::from(p[2]));
        }
    }
    assert_eq!(shells.len(), count as usize);
    assert!(shells.values().all(|&(lo, hi)| lo.abs() < 1e-3 && (hi - thickness * 1000.0).abs() < 0.01));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_nose_cone_is_printed_as_the_options_say() {
    let (mut ctx, mut state) = example();
    let nose = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Nose { .. })).expect("a nose cone").part;
    let _ = state.update(Message::Select(Some(nose)), &mut ctx);
    let _ = state.update(Message::SetMethod(nose, MethodPick::Print), &mut ctx);
    // The defaults: one piece, 45° cone, hollow with the part's wall, closed tip, no eye-bolt hole, no split.
    let c = choice(&ctx, nose).expect("a choice");
    assert_eq!(c.print, bowshock_model::PrintOptions::default());
    assert_eq!((c.print.pieces, c.print.joint, c.print.solid, c.print.open_tip), (bowshock_model::Pieces::One, bowshock_model::Joint::Cone, false, false));
    assert!(c.print.wall.is_none() && c.print.ring.is_none() && c.print.eyebolt.is_none() && c.print.bed.is_none());
    // Edits are kept in the choice, one undo step each.
    let before = ctx.doc.undo_label().map(str::to_string);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::Two)), &mut ctx);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Set(PrintField::Bed, Some(0.2))), &mut ctx);
    let c = choice(&ctx, nose).unwrap();
    assert_eq!((c.print.pieces, c.print.bed), (bowshock_model::Pieces::Two, Some(0.2)));
    assert_ne!(ctx.doc.undo_label().map(str::to_string), before);
    let reloaded = Rocket::from_bytes(&ctx.doc.rocket().to_bytes()).unwrap();
    assert_eq!(reloaded.sourcing().get(&nose).map(|c| c.print), Some(c.print), "saved with the document");
    let d = derived(&state, &ctx);
    assert_eq!(d.detail.as_ref().map(|x| x.print), Some(c.print));
    assert!(d.detail.as_ref().and_then(|x| x.body).is_some());

    // The example's nose has no shoulder: one closed shell, exactly its length and diameter, at the part's own wall.
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Pieces(bowshock_model::Pieces::One)), &mut ctx);
    let _ = state.update(Message::PrintOption(nose, PrintEdit::Set(PrintField::Bed, None)), &mut ctx);
    let dir = temp_dir("nose");
    let path = dir.join("nose.stl");
    let r = ctx.doc.rocket();
    let files = export::write_print(r, nose, "Nose", &choice(&ctx, nose).unwrap().print, export::PrintFormat::Stl, &path).expect("prints");
    assert_eq!(files, vec![path.clone()]);
    let tris = stl_triangles(&std::fs::read(&path).unwrap());
    assert_closed(&tris);
    assert_eq!(stl_shells(&tris), 1);
    let NeedKind::Nose { od, length, .. } = needs(r).into_iter().find(|n| n.part == nose).unwrap().kind else { unreachable!() };
    let [x, y, z] = stl_extent(&tris);
    assert!((x - od * 1000.0).abs() < 0.01 && (y - od * 1000.0).abs() < 0.01 && (z - length * 1000.0).abs() < 0.01, "{x} × {y} × {z}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tube_has_nothing_to_print() {
    let (ctx, _) = example();
    let tube = needs(ctx.doc.rocket()).into_iter().find(|n| matches!(n.kind, NeedKind::Tube { .. })).expect("a tube").part;
    let path = std::env::temp_dir().join("bowshock-never-written.stl");
    assert!(export::write_print(ctx.doc.rocket(), tube, "Tube", &Default::default(), export::PrintFormat::Stl, &path).is_err());
    assert!(!path.exists());
}
