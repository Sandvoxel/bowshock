use super::body::{body_shapes, Shape};
use super::*;

fn example() -> Rocket {
    Rocket::from_bytes(include_bytes!("../../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).expect("the example loads")
}

/// The example's nose cone with a shoulder `len` long, `dia` across (mm) and `wall` thick, and its id.
fn nose_with_shoulder(len: f64, dia: f64, wall: f64) -> (Rocket, PartId) {
    use bowshock_model::Dim;
    let mut r = example();
    let id = r.parts()[0].id;
    assert!(r.set_dim(id, Dim::ShoulderLength, len / 1000.0).is_some());
    assert!(r.set_dim(id, Dim::ShoulderDiameter, dia / 1000.0).is_some());
    assert!(r.set_dim(id, Dim::ShoulderThickness, wall / 1000.0).is_some());
    (r, id)
}

fn extent(m: &Mesh) -> [f64; 3] {
    let (lo, hi) = m.bounds().expect("not empty");
    assert!(lo.iter().all(|v| v.abs() < 1e-9), "the piece starts at the origin: {lo:?}");
    hi
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} vs {b}");
}

fn all_sound(pieces: &[Piece]) {
    for p in pieces {
        assert!(p.mesh.is_watertight(), "{} is not watertight", p.label);
        assert!(p.mesh.volume() > 0.0, "{} is wound inside out", p.label);
    }
}

#[test]
fn a_one_piece_nose_cone_is_one_closed_shell_of_its_exact_size() {
    // A shoulder 1.1 mm inside the nose's bore at the base: the ring has to join it to the nose's wall.
    let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
    for joint in [Joint::Cone, Joint::Flat] {
        let pieces = body_pieces(&r, id, &PrintOptions { joint, ..PrintOptions::default() }).expect("prints");
        assert_eq!(pieces.len(), 1);
        let m = &pieces[0].mesh;
        all_sound(&pieces);
        assert_eq!(m.shells(), 1, "{joint:?}: the ring holds the shoulder to the nose");
        let [x, y, z] = extent(m);
        close(x, 76.2);
        close(y, 76.2);
        close(z, 228.6 + 50.0);
    }
    // Without the ring the shoulder would be a second shell: the ring is what holds it (the two-piece export is that split).
    let apart = body_pieces(&r, id, &PrintOptions { pieces: Pieces::Two, ..PrintOptions::default() }).expect("prints");
    assert_eq!(apart.len(), 2);
}

#[test]
fn the_ring_is_there_as_a_plate_or_a_funnel() {
    let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
    let volume = |o: PrintOptions| body_pieces(&r, id, &o).expect("prints").iter().map(|p| p.mesh.volume()).sum::<f64>();
    let flat = volume(PrintOptions { joint: Joint::Flat, ..PrintOptions::default() });
    let cone = volume(PrintOptions { joint: Joint::Cone, ..PrintOptions::default() });
    // The plate is 2 mm thick between the shoulder's bore (r 33) and the nose's bore (r about 36.1 at the base).
    let thicker = volume(PrintOptions { joint: Joint::Flat, ring: Some(0.004), ..PrintOptions::default() });
    assert!(thicker > flat && cone > flat, "{flat} {cone} {thicker}");
    let band = |t: f64| std::f64::consts::PI * (36.1f64.powi(2) - 33.0f64.powi(2)) * t;
    // A thicker plate adds a ring 2 mm thicker; the nose wall narrows a little over those 2 mm, hence the tolerance.
    assert!((thicker - flat - band(2.0)).abs() < 0.03 * band(2.0), "{} vs {}", thicker - flat, band(2.0));
}

#[test]
fn two_pieces_are_two_shells_and_the_lip_overlaps_the_nose_base_by_its_length() {
    let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
    let opts = PrintOptions { pieces: Pieces::Two, joint: Joint::Flat, ring: Some(0.003), ..PrintOptions::default() };
    let pieces = body_pieces(&r, id, &opts).expect("prints");
    assert_eq!(pieces.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["nose", "shoulder"]);
    all_sound(&pieces);
    assert!(pieces.iter().all(|p| p.mesh.shells() == 1));
    close(extent(&pieces[0].mesh)[2], 228.6);
    // The shoulder is its 50 mm and the 3 mm lip.
    close(extent(&pieces[1].mesh)[2], 53.0);
    // In the design frame the lip reaches 3 mm into the nose, which ends where the shoulder starts.
    let shapes = body_shapes(&r, id, &opts).expect("shapes");
    let z = |s: &Shape| s.poly.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, p| (m.0.min(p.1), m.1.max(p.1)));
    let (nose, shoulder) = (z(&shapes[0]), z(&shapes[1]));
    close(nose.1, 228.6);
    close(shoulder.0, 228.6 - 3.0);
    close(nose.1 - shoulder.0, 3.0);
    close(shoulder.1, 228.6 + 50.0);
    // The lip is the one-piece ring cut at the nose's bore: together they are the one piece.
    let one = body_pieces(&r, id, &PrintOptions { pieces: Pieces::One, ..opts }).expect("prints");
    close(one[0].mesh.volume(), pieces[0].mesh.volume() + pieces[1].mesh.volume());
    let cone = PrintOptions { joint: Joint::Cone, ..opts };
    let (one, two) = (body_pieces(&r, id, &PrintOptions { pieces: Pieces::One, ..cone }).unwrap(), body_pieces(&r, id, &cone).unwrap());
    close(one[0].mesh.volume(), two[0].mesh.volume() + two[1].mesh.volume());
    assert!(two[1].mesh.is_watertight() && two[1].mesh.shells() == 1);
}

#[test]
fn solid_open_tip_wall_and_bed_options() {
    let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
    let print = |o: PrintOptions| body_pieces(&r, id, &o).expect("prints");
    let hollow = print(PrintOptions::default());
    let solid = print(PrintOptions { solid: true, ..PrintOptions::default() });
    all_sound(&solid);
    assert!(solid[0].mesh.volume() > 2.0 * hollow[0].mesh.volume());
    // A solid ogive of base radius R and length L is a solid of revolution; its volume is within a few percent of the cone's
    // pi R^2 L / 3 .. pi R^2 L / 2 (the ogive is fuller than a cone), plus the plug.
    let plug = std::f64::consts::PI * 35.0f64.powi(2) * 50.0;
    let cone = std::f64::consts::PI * 38.1f64.powi(2) * 228.6 / 3.0;
    let v = solid[0].mesh.volume() - plug;
    assert!(v > cone && v < 1.7 * cone, "{v} vs {cone}");
    // Open tip: a hole through the tip; the mesh is still one closed shell.
    let open = print(PrintOptions { open_tip: true, ..PrintOptions::default() });
    all_sound(&open);
    assert_eq!(open[0].mesh.shells(), 1);
    let (open_z, closed_z) = (extent(&open[0].mesh)[2], extent(&hollow[0].mesh)[2]);
    assert!(open_z < closed_z && open_z > closed_z - 15.0, "{open_z} vs {closed_z}");
    // A thicker wall is more material.
    let thick = print(PrintOptions { wall: Some(0.004), ..PrintOptions::default() });
    all_sound(&thick);
    assert!(thick[0].mesh.volume() > 1.5 * hollow[0].mesh.volume());
    // An eye-bolt hole in the shoulder's base: a plate with a hole; the mesh stays closed and gets heavier by the plate.
    let eye = print(PrintOptions { eyebolt: Some(0.008), ..PrintOptions::default() });
    all_sound(&eye);
    assert_eq!(eye[0].mesh.shells(), 1);
    assert!(eye[0].mesh.volume() > hollow[0].mesh.volume());
    assert!(body_pieces(&r, id, &PrintOptions { eyebolt: Some(0.2), ..PrintOptions::default() }).is_err());
    // The bed: a 278.6 mm part on a 100 mm bed is three pieces of 92.9 mm, with the same volume in all.
    let split = print(PrintOptions { bed: Some(0.1), ..PrintOptions::default() });
    assert_eq!(split.len(), 3);
    all_sound(&split);
    for p in &split {
        assert!(extent(&p.mesh)[2] <= 100.0 + 1e-6, "{}", extent(&p.mesh)[2]);
        assert_eq!(p.mesh.shells(), 1);
    }
    close(split.iter().map(|p| p.mesh.volume()).sum::<f64>(), hollow[0].mesh.volume());
    assert_eq!(split.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["1", "2", "3"]);
}

#[test]
fn a_transition_gets_a_ring_or_lip_at_each_end_that_has_a_shoulder() {
    use bowshock_model::Dim;
    let mut r = Rocket::default();
    let body = r.insert(0, PartKind::BodyTube { length: 0.3, diameter: 0.076 }).unwrap();
    let id = r.insert(1, PartKind::Transition { length: 0.1, fore_diameter: 0.076, aft_diameter: 0.054 }).unwrap();
    let _ = body;
    assert!(r.set_dim(id, Dim::ForeShoulderLength, 0.03).is_some());
    assert!(r.set_dim(id, Dim::ShoulderLength, 0.025).is_some());
    // Both shoulders narrower than the transition's bore at their end, so each needs its ring.
    assert!(r.set_dim(id, Dim::ShoulderDiameter, 0.050).is_some());
    assert!(r.set_dim(id, Dim::ForeShoulderDiameter, 0.070).is_some());
    let one = body_pieces(&r, id, &PrintOptions::default()).expect("prints");
    assert_eq!(one.len(), 1);
    all_sound(&one);
    assert_eq!(one[0].mesh.shells(), 1);
    let two = body_pieces(&r, id, &PrintOptions { pieces: Pieces::Two, ..PrintOptions::default() }).expect("prints");
    assert_eq!(two.iter().map(|p| p.label.as_str()).collect::<Vec<_>>(), ["body", "shoulder-aft", "shoulder-fore"]);
    all_sound(&two);
    assert!(two.iter().all(|p| p.mesh.shells() == 1));
    close(one[0].mesh.volume(), two.iter().map(|p| p.mesh.volume()).sum::<f64>());
}

#[test]
fn a_plate_with_holes_is_a_closed_shell_of_its_thickness() {
    let disc: Vec<(f64, f64)> = (0..96).map(|i| (38.0 + 38.0 * (TAU * i as f64 / 96.0).cos(), 38.0 + 38.0 * (TAU * i as f64 / 96.0).sin())).collect();
    let plate = Plate { outline: vec![disc], holes: vec![((38.0, 38.0), 15.0), ((38.0, 60.0), 3.0), ((20.0, 20.0), 2.0), ((58.0, 20.0), 2.0)] };
    let piece = plates(&[plate.clone(), plate], 3.18).expect("fills");
    assert!(piece.mesh.is_watertight());
    assert_eq!(piece.mesh.shells(), 2);
    let [x, y, z] = extent(&piece.mesh);
    close(z, 3.18);
    close(y, 76.0);
    close(x, 76.0 * 2.0 + BED_GAP);
    // Area of the disc less its holes (a 64-gon hole is a hair under a circle), times the thickness.
    let area = |r: f64| std::f64::consts::PI * r * r;
    let expect = (area(38.0) - area(15.0) - area(3.0) - 2.0 * area(2.0)) * 3.18 * 2.0;
    assert!((piece.mesh.volume() - expect).abs() < 0.01 * expect, "{} vs {expect}", piece.mesh.volume());
    // A fin: an outline with a notch, not convex.
    let fin = Plate { outline: vec![vec![(0.0, 0.0), (120.0, 0.0), (80.0, 50.0), (60.0, 20.0), (50.0, 76.0)]], holes: vec![] };
    let piece = plates(&[fin], 3.2).expect("fills");
    assert!(piece.mesh.is_watertight());
    close(extent(&piece.mesh)[2], 3.2);
}

#[test]
fn pieces_sit_on_the_bed_in_rows_or_in_one_row() {
    let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
    let pieces = body_pieces(&r, id, &PrintOptions { pieces: Pieces::Two, ..PrintOptions::default() }).unwrap();
    // Without a bed: one row, 10 mm apart, centred on each other.
    let row = layout(&pieces, None);
    let (nose, shoulder) = (extent(&pieces[0].mesh), extent(&pieces[1].mesh));
    assert_eq!(row.corners[0], (0.0, 0.0));
    close(row.corners[1].0, nose[0] + PIECE_GAP);
    close(row.corners[1].1, (nose[1] - shoulder[1]) / 2.0);
    close(row.extent.0, nose[0] + PIECE_GAP + shoulder[0]);
    // A bed too narrow for both in a row puts the second one under the first.
    let rows = layout(&pieces, Some(100.0));
    assert_eq!(rows.corners[1].0, 0.0);
    close(rows.corners[1].1, nose[1] + PIECE_GAP);
    // The bed is wide enough: they share a row.
    assert_eq!(layout(&pieces, Some(400.0)).corners[1].1, 0.0);
}

#[test]
fn a_section_is_filled_by_triangles_of_its_own_area() {
    let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
    let piece = &body_pieces(&r, id, &PrintOptions::default()).unwrap()[0];
    let section = piece.section.as_ref().expect("a body has a section");
    close(section.radius, 38.1);
    let tris = section_triangles(&section.profile).expect("fills");
    let area: f64 = tris.iter().map(|t| ((t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[2].0 - t[0].0) * (t[1].1 - t[0].1)) / 2.0).sum();
    assert!(tris.iter().all(|t| ((t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[2].0 - t[0].0) * (t[1].1 - t[0].1)) >= -1e-9));
    // Pappus: the volume is the area times the way its centroid goes round. Check the area against the profile's own.
    let loop_area = area2(&section.profile).abs() / 2.0;
    assert!((area - loop_area).abs() < 1e-6 * loop_area, "{area} vs {loop_area}");
    // The section stands at the piece's height: it starts on the bed and ends at the piece's top.
    let top = section.profile.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    close(top, extent(&piece.mesh)[2]);
}

#[test]
fn the_3mf_and_the_stl_carry_every_shell() {
    let (r, id) = nose_with_shoulder(50.0, 70.0, 2.0);
    let pieces = body_pieces(&r, id, &PrintOptions::default()).expect("prints");
    let meshes: Vec<&Mesh> = pieces.iter().map(|p| &p.mesh).collect();
    let bytes = stl(&meshes, "Nose");
    assert_eq!(bytes.len(), 84 + 50 * pieces[0].mesh.triangles.len());
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(threemf(&meshes, "Nose & co"))).expect("a valid zip");
    assert_eq!(zip.file_names().map(|n| n.unwrap().into_owned()).collect::<Vec<_>>(), ["[Content_Types].xml", "_rels/.rels", "3D/3dmodel.model"]);
    let mut model = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("3D/3dmodel.model").unwrap(), &mut model).expect("XML");
    assert!(model.contains(r#"unit="millimeter""#) && model.contains("Nose &amp; co"));
    assert_eq!(model.matches("<triangle ").count(), pieces[0].mesh.triangles.len());
    assert_eq!(model.matches("<vertex ").count(), pieces[0].mesh.vertices.len());
}
