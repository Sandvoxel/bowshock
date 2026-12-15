use super::*;
use bowshock_model::{NoseShape, Rocket};

fn rocket_with_fin(root: f64, tip: f64, span: f64, sweep: f64) -> Rocket {
    let mut r = Rocket::default();
    r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.076, tip_radius: 0.0 }).unwrap();
    let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.076 }).unwrap();
    let _ = r.attach_radial(tube, 0.45, 0.0, 3, RadialKind::FinSet { root_chord: root, tip_chord: tip, span, sweep, thickness: 0.004 });
    r
}

#[test]
fn the_fin_template_is_one_to_one() {
    let rocket = rocket_with_fin(0.120, 0.050, 0.080, 0.060);
    let drawings = fin_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert_eq!(drawings.len(), 1);
    let (x0, y0, x1, y1) = drawings[0].path_bbox().unwrap();
    assert!((x1 - x0 - 120.0).abs() < 0.1, "width {}", x1 - x0);
    assert!((y1 - y0 - 80.0).abs() < 0.1, "height {}", y1 - y0);
    let texts: Vec<&str> = drawings[0].items.iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.as_str()) } else { None }).collect();
    assert!(texts.contains(&"Cut 3"), "{texts:?}");
}

#[test]
fn a_copy_with_its_own_planform_gets_its_own_template() {
    let mut rocket = rocket_with_fin(0.120, 0.050, 0.080, 0.060);
    let id = rocket.radials()[0].id;
    assert!(rocket.unlink_field(id, 1, bowshock_model::RadialField::Span));
    assert!(rocket.set_instance_dim(id, 1, bowshock_model::Dim::Span, 0.1).is_some());
    assert_eq!(fin_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL).len(), 2);
}

fn rocket_with_bay() -> (Rocket, bowshock_model::PartId) {
    let mut rocket = Rocket::default();
    rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.076, tip_radius: 0.0 }).unwrap();
    let tube = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.076 }).unwrap();
    let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None };
    let coupler = rocket.attach_internal(tube, 0.1, kind).unwrap();
    (rocket, coupler)
}

fn circles(d: &Drawing) -> Vec<(f64, (f64, f64))> {
    d.items.iter().filter_map(|i| if let Item::Circle { c, r, .. } = i { Some((*r, *c)) } else { None }).collect()
}

#[test]
fn a_stepped_bay_end_gives_a_plug_and_a_cap_template_with_the_rod_and_bolt_holes() {
    let (mut rocket, coupler) = rocket_with_bay();
    // A plain coupler is no template.
    assert!(ring_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL).is_empty());
    let res = rocket.resolved(coupler).unwrap();
    assert!(rocket.set_bay(coupler, bowshock_model::Bay::default_for(res.inner_diameter)));
    let drawings = ring_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    // Both ends stepped: a plug and a cap each, the caps (outer diameter) wider than the plugs (bore).
    assert_eq!(drawings.len(), 4);
    let outer = |d: &Drawing| circles(d)[0].0 * 2.0;
    let widths: Vec<f64> = drawings.iter().map(outer).collect();
    assert!(widths[..2].iter().all(|w| (w - res.outer_diameter * 1000.0).abs() < 1e-6), "{widths:?}");
    assert!(widths[2..].iter().all(|w| (w - res.inner_diameter * 1000.0).abs() < 1e-6), "{widths:?}");
    for d in &drawings {
        // The outer circle, two 1/4-20 rod holes at 0 and 180 degrees on 0.6 of the bore radius, two U-bolt holes above and below.
        let c = circles(d);
        assert_eq!(c.len(), 5, "{c:?}");
        let centre = c[0].1;
        let hole = |dx: f64, dy: f64, r: f64| {
            c[1..].iter().any(|&(cr, at)| (cr - r).abs() < 1e-6 && (at.0 - centre.0 - dx).abs() < 1e-6 && (at.1 - centre.1 - dy).abs() < 1e-6)
        };
        let off = 0.6 * res.inner_diameter / 2.0 * 1000.0;
        assert!(hole(off, 0.0, 3.175) && hole(-off, 0.0, 3.175), "rod holes");
        let wire = bowshock_model::hardware_wire(res.inner_diameter);
        let half = 2.5 * wire * 1000.0;
        assert!(hole(0.0, half, wire * 500.0) && hole(0.0, -half, wire * 500.0), "bolt holes");
    }
    let texts: Vec<&str> = drawings[0].items.iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.as_str()) } else { None }).collect();
    assert!(texts.iter().any(|t| t.contains("Fore cap")) && texts.iter().any(|t| t.contains("2 rod holes")), "{texts:?}");

    // An open end has no closure to cut: only the other end's plug and cap remain, still pierced by the rods.
    let mut bay = rocket.bay(coupler).unwrap().clone();
    bay.aft.closed = false;
    assert!(rocket.set_bay(coupler, bay));
    assert_eq!(ring_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL).len(), 2);
}

#[test]
fn a_ring_template_has_its_hole_a_stepped_ring_a_cap_and_a_bolt_hole_stands_off_the_centre() {
    use bowshock_model::{Bulkhead, Face, Hardware, Hole, Stepped};
    let (mut rocket, coupler) = rocket_with_bay();
    let tube = rocket.parent_of(coupler).unwrap();
    rocket.move_internal(coupler, tube, 0.1).unwrap();
    let (fore, _) = rocket.part_span(coupler).unwrap();
    let at = fore - rocket.part_station(tube).unwrap();
    let disc = Bulkhead::new(0.006).with_hole(Hole::Custom(0.03)).with_hardware(Hardware::Eyebolt, Face::Fore);
    let id = rocket.attach_internal(tube, at, InternalKind::Bulkhead(disc)).unwrap();
    let size = rocket.resolved(coupler).unwrap();
    let drawings = ring_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    // The ring stepped against the coupler's fore end: the ring at the bore and its cap at the outer diameter, both with the hole.
    assert_eq!(drawings.len(), 2);
    assert!(rocket.bulkhead_step(id).is_some());
    let widths: Vec<f64> = drawings.iter().map(|d| circles(d)[0].0 * 2.0).collect();
    assert!((widths[0] - size.outer_diameter * 1000.0).abs() < 1e-6 && (widths[1] - size.inner_diameter * 1000.0).abs() < 1e-6, "{widths:?}");
    let lift = (size.inner_diameter + 0.03) / 4.0 * 1000.0;
    let wire = bowshock_model::hardware_wire(size.inner_diameter);
    for d in &drawings {
        let c = circles(d);
        // The outer circle, the hole, the eyebolt's one hole to the right of the centre in the middle of the ring's width.
        assert_eq!(c.len(), 3, "{c:?}");
        let centre = c[0].1;
        assert!(c.iter().any(|&(r, at)| (r - 15.0).abs() < 1e-6 && (at.0 - centre.0).abs() < 1e-6), "the ring's hole");
        assert!(
            c.iter().any(|&(r, at)| (r - wire * 500.0).abs() < 1e-6 && (at.0 - centre.0 - lift).abs() < 1e-6 && (at.1 - centre.1).abs() < 1e-6),
            "the bolt hole"
        );
    }
    let texts: Vec<&str> = drawings[0].items.iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.as_str()) } else { None }).collect();
    assert!(texts.iter().any(|t| t.contains("Centering ring \u{b7} Fore cap")) && texts.iter().any(|t| t.contains("OD") && t.contains("ID")), "{texts:?}");

    // Unstepped and solid, a bolt is on the axis and the disc is one bulkhead template with no cap.
    let plain = Bulkhead::new(0.006).with_hole(Hole::Solid).with_stepped(Stepped::Off).with_hardware(Hardware::Eyebolt, Face::Aft);
    assert!(rocket.set_internal_kind(id, InternalKind::Bulkhead(plain)));
    let drawings = ring_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert_eq!(drawings.len(), 1);
    let c = circles(&drawings[0]);
    assert_eq!(c.len(), 2);
    assert!((c[1].1 .0 - c[0].1 .0).abs() < 1e-6, "on the centre");
}

#[test]
fn a_ring_on_a_clustered_tube_has_a_hole_at_each_tube_centre() {
    use bowshock_model::{Bulkhead, ClusterLayout, Hole, MotorCluster};
    let (mut rocket, coupler) = rocket_with_bay();
    let tube = rocket.parent_of(coupler).unwrap();
    rocket.remove_internal(coupler);
    let mount = rocket
        .attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.0185, thickness: 0.001, length: 0.2, motor_mount: true, overhang: 0.0 })
        .unwrap();
    rocket.attach_internal(tube, 0.4, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Auto))).unwrap();
    let single = circles(&ring_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL)[0]);
    assert_eq!(single.len(), 2, "the outer circle and one hole");
    assert!(rocket.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 3))));
    let drawing = &ring_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL)[0];
    let c = circles(drawing);
    assert_eq!(c.len(), 4, "the outer circle and a hole per tube: {c:?}");
    let centre = c[0].1;
    let offsets = rocket.cluster(mount).unwrap().offsets(0.0185);
    for (x, y) in offsets {
        assert!(
            c[1..].iter().any(|&(r, at)| (r - 9.25).abs() < 1e-6 && (at.0 - centre.0 - x * 1000.0).abs() < 1e-6 && (at.1 - centre.1 + y * 1000.0).abs() < 1e-6),
            "a hole of 18.5 mm at ({x}, {y}) m: {c:?}"
        );
    }
    let texts: Vec<&str> = drawing.items.iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.as_str()) } else { None }).collect();
    assert!(texts.iter().any(|t| t.contains("3 tube holes")), "{texts:?}");
}

#[test]
fn a_cups_template_is_its_top_with_the_bolt_on_the_centre_and_a_note_of_its_sides() {
    use bowshock_model::{Bulkhead, Face, Hardware};
    let (mut rocket, coupler) = rocket_with_bay();
    let tube = rocket.parent_of(coupler).unwrap();
    rocket.remove_internal(coupler);
    rocket
        .attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 })
        .unwrap();
    let id = rocket.attach_internal(tube, 0.3 - 0.006, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hardware(Hardware::Eyebolt, Face::Aft))).unwrap();
    assert!(rocket.bulkhead_cup(id).is_some());
    let drawings = ring_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert_eq!(drawings.len(), 1, "one piece: its top is the template");
    let c = circles(&drawings[0]);
    assert_eq!(c.len(), 2, "the disc and the eyebolt's hole: {c:?}");
    assert!((c[1].1 .0 - c[0].1 .0).abs() < 1e-6 && (c[1].1 .1 - c[0].1 .1).abs() < 1e-6, "on the centre");
    let texts: Vec<&str> = drawings[0].items.iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.as_str()) } else { None }).collect();
    assert!(texts.iter().any(|t| t.contains("One piece with its sides") && t.contains("54")), "{texts:?}");
}

#[test]
fn the_frustum_development_closes_on_its_rims() {
    let (r1, r2, l) = (0.027, 0.038, 0.076);
    let (rho1, rho2, theta) = frustum(r1, r2, l);
    assert!((theta * rho1 - TAU * r1).abs() < 1e-12);
    assert!((theta * rho2 - TAU * r2).abs() < 1e-12);
    assert!((rho2 - rho1 - l.hypot(r2 - r1)).abs() < 1e-12);
}

#[test]
fn wraps_cover_noses_and_transitions() {
    let mut rocket = Rocket::default();
    rocket.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.076, tip_radius: 0.0 }).unwrap();
    rocket.insert(1, PartKind::Transition { length: 0.076, fore_diameter: 0.076, aft_diameter: 0.054 }).unwrap();
    rocket.insert(2, PartKind::BodyTube { length: 0.3, diameter: 0.054 }).unwrap();
    let (drawings, notes) = wrap_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    // The ogive (as gores) and the transition (as a frustum).
    assert_eq!(drawings.len(), 2);
    assert!(notes.is_empty(), "{notes:?}");
}

#[test]
fn a_big_drawing_is_tiled_with_overlap() {
    let mut d = Drawing::new();
    d.w = 400.0;
    d.h = 400.0;
    d.path(vec![(0.0, 0.0), (400.0, 400.0)], false, 0.3, None);
    let mut pdf = Pdf::new("t");
    let pages = emit(&mut pdf, PageSize::Letter, "Tiles", &[d]);
    // 190.5 mm printable width and 213 mm height, 10 mm overlap: 3 columns by 2 rows; sideways it is 2 by 3, no better.
    assert_eq!(pages, 6);
    let bytes = pdf.to_bytes();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("Tile 1/6 \\(row 1 of 2, column 1 of 3\\)") && text.contains("Print at 100 % \\(no scaling\\)"));
}

#[test]
fn small_drawings_share_pages_and_the_marking_guide_lists_every_copy() {
    let rocket = rocket_with_fin(0.120, 0.050, 0.080, 0.060);
    let strips = marking_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert_eq!(strips.len(), 1);
    let labels = strips[0].items.iter().filter(|i| matches!(i, Item::Text { s, .. } if s.starts_with("Fin set "))).count();
    assert_eq!(labels, 3);
    let mut pdf = Pdf::new("t");
    let fins = fin_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert_eq!(emit(&mut pdf, PageSize::A4, "Fins", &[fins[0].clone(), fins[0].clone()]), 1);
}

fn pages_in(pdf: &Pdf, size: PageSize, landscape: bool) -> usize {
    let (w, h) = size.points();
    let (w, h) = if landscape { (h, w) } else { (w, h) };
    let bytes = pdf.to_bytes();
    String::from_utf8_lossy(&bytes).matches(&format!("/MediaBox [0 0 {w:.2} {h:.2}]")).count()
}

/// Whether a drawing of `d` fits the printable area of an upright or a sideways page.
fn fits_a_page(d: &Drawing, size: PageSize) -> bool {
    [false, true].into_iter().any(|landscape| {
        let (_, _, aw, ah) = area(size, landscape);
        d.w <= aw && d.h <= ah
    })
}

#[test]
fn a_curved_nose_gets_gores_that_close_round_it() {
    let rocket = rocket_with_fin(0.120, 0.050, 0.080, 0.060);
    let (drawings, notes) = wrap_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(drawings.len(), 1, "the ogive has a pattern");
    let (x0, y0, x1, y1) = drawings[0].path_bbox().unwrap();
    // 76 mm diameter: the gore is 2π·38/6 ≈ 39.8 mm across at the base and as long as the outline (a little over 200 mm).
    assert!((y1 - y0 - TAU * 38.0 / GORES as f64).abs() < 0.5, "width {}", y1 - y0);
    assert!(x1 - x0 > 200.0 && x1 - x0 < 215.0, "length {}", x1 - x0);
    let texts: Vec<&str> = drawings[0].items.iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.as_str()) } else { None }).collect();
    assert!(texts.iter().any(|t| t.starts_with("Cut 6 gores")), "{texts:?}");
    let mut pdf = Pdf::new("t");
    assert_eq!(emit(&mut pdf, PageSize::Letter, "Wraps", &drawings), 1);
}

#[test]
fn a_conical_nose_is_a_sector_and_a_rocket_without_cones_has_no_wraps() {
    let mut rocket = Rocket::default();
    rocket.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.15, diameter: 0.054, tip_radius: 0.0 }).unwrap();
    rocket.insert(1, PartKind::BodyTube { length: 0.3, diameter: 0.054 }).unwrap();
    let (drawings, _) = wrap_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert_eq!(drawings.len(), 1);
    let (x0, _, x1, _) = drawings[0].path_bbox().unwrap();
    assert!(x1 - x0 > 54.0 / 2.0, "a sector ~ the cone's slant wide");
    let mut tubes = Rocket::default();
    tubes.insert(0, PartKind::BodyTube { length: 0.3, diameter: 0.054 }).unwrap();
    let (drawings, notes) = wrap_drawings(&tubes, UnitSystem::MM_G_S, Only::ALL);
    assert!(drawings.is_empty() && notes.is_empty());
    assert_eq!(emit(&mut Pdf::new("t"), PageSize::A4, "Wraps", &drawings), 0);
}

/// The closed paths of `d` that are `w` mm wide, as `(x0, y0, x1, y1)`.
fn rects_of_width(d: &Drawing, w: f64) -> Vec<(f64, f64, f64, f64)> {
    d.items
        .iter()
        .filter_map(|i| match i {
            Item::Path { pts, closed: true, dash: None, .. } if pts.len() == 4 => {
                let xs = pts.iter().map(|p| p.0);
                let ys = pts.iter().map(|p| p.1);
                let b = (xs.clone().fold(f64::MAX, f64::min), ys.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max));
                ((b.2 - b.0 - w).abs() < 1e-6).then_some(b)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_marking_guide_is_a_cutting_guide_with_a_slot_per_tabbed_fin() {
    // A 76 mm tube 600 mm long; three 4 mm fins whose 120 mm roots end 30 mm from the aft end, each with a 100 mm tab 10 mm aft
    // of the leading edge.
    let mut rocket = rocket_with_fin(0.120, 0.050, 0.080, 0.060);
    let fins = rocket.radials()[0].id;
    assert!(rocket.set_fin_tab(fins, Some(bowshock_model::FinTab { height: 0.01, length: 0.1, position: 0.01 })));
    let d = &marking_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL)[0];
    let c = PI * 76.0;
    // Slots: one per fin, 4 mm wide and 100 mm long (the one at 0° is split across the seam into two halves).
    let slots = rects_of_width(d, 4.0);
    assert_eq!(slots.len(), 2, "{slots:?}");
    assert!(slots.iter().all(|s| (s.3 - s.1 - 100.0).abs() < 1e-6));
    let halves = rects_of_width(d, 2.0);
    assert_eq!(halves.len(), 2, "the 0° slot at both ends of the band");
    // The band runs from 10 mm ahead of the root to the aft end: 10 + 120 + 30 mm. Each slot ends 40 mm above its aft edge.
    let band = rects_of_width(d, c)[0];
    assert!((band.3 - band.1 - 160.0).abs() < 1e-6, "{band:?}");
    assert!(slots.iter().all(|s| (band.3 - s.3 - 40.0).abs() < 1e-6));
    let text: Vec<&str> = d.items.iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.as_str()) } else { None }).collect();
    assert!(text.iter().any(|s| s.contains("bottom edge on the aft end")) && text.iter().any(|s| s.contains("Cut out the solid slots")), "{text:?}");
    // Without a tab the fins' roots are dashed, not cut.
    assert!(rocket.set_fin_tab(fins, None));
    let d = &marking_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL)[0];
    assert!(rects_of_width(d, 4.0).is_empty());
}

#[test]
fn the_marking_table_gives_each_copy_round_the_tube() {
    let rocket = rocket_with_fin(0.120, 0.050, 0.080, 0.060);
    let tables = marking_table_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert_eq!(tables.len(), 1);
    let text: Vec<String> = tables[0].items.iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.clone()) } else { None }).collect();
    // Three fins 120° apart on a 238.8 mm circumference: 0, 79.6 and 159.2 mm round, 79.6 mm to the next.
    for s in ["0.0°", "120.0°", "240.0°", "79.6 mm", "159.2 mm", "root 4.0 mm", "30.0 mm to 150.0 mm"] {
        assert!(text.iter().any(|t| t == s), "{s} in {text:?}");
    }
    assert_eq!(text.iter().filter(|t| *t == "79.6 mm").count(), 4, "three gaps of 79.6 mm and the second fin's position");

    // Fins turned 30° off the +Y side: fin A is still 0, and the rest are measured from it.
    let mut r = Rocket::default();
    let tube = r.insert(0, PartKind::BodyTube { length: 0.6, diameter: 0.076 }).unwrap();
    let _ =
        r.attach_radial(tube, 0.45, 30f64.to_radians(), 3, RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.08, sweep: 0.06, thickness: 0.004 });
    let table = &marking_table_drawings(&r, UnitSystem::MM_G_S, Only::ALL)[0];
    let cells: Vec<String> = table.items.iter().filter_map(|i| if let Item::Text { s, .. } = i { Some(s.clone()) } else { None }).collect();
    let row = |label: &str| cells.iter().position(|s| s == label).map(|i| cells[i + 1..i + 3].to_vec()).unwrap();
    assert_eq!(row("Fin set A"), ["0.0°", "0.0 mm"]);
    assert_eq!(row("Fin set B"), ["120.0°", "79.6 mm"]);
    assert_eq!(row("Fin set C"), ["240.0°", "159.2 mm"]);
    assert!(cells.iter().any(|s| s == "Round from Fin set A"));
}

/// The paths of `d`: `(points, dashed)`.
fn paths(d: &Drawing) -> Vec<(Vec<(f64, f64)>, bool)> {
    d.items.iter().filter_map(|i| if let Item::Path { pts, dash, .. } = i { Some((pts.clone(), dash.is_some())) } else { None }).collect()
}

#[test]
fn neighbouring_sheets_share_a_cut_line_and_ticks_in_their_overlap() {
    let mut rocket = Rocket::default();
    let tube = rocket.insert(0, PartKind::BodyTube { length: 0.9, diameter: 0.2 }).unwrap();
    let _ = rocket.attach_radial(tube, 0.7, 0.0, 4, RadialKind::FinSet { root_chord: 0.2, tip_chord: 0.1, span: 0.15, sweep: 0.1, thickness: 0.004 });
    let d = &marking_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL)[0];
    let (_, _, aw, ah) = area(PageSize::A4, true);
    let (cols, rows) = tiles(d, aw, ah);
    assert!(cols >= 2);
    let step = (aw - OVERLAP, ah - OVERLAP);
    let (left, right) = (join_marks(d, (cols, rows), step, (0, 0)), join_marks(d, (cols, rows), step, (0, 1)));
    let seam = step.0 + OVERLAP / 2.0;
    // In the overlap both sheets print: the right edge of the first sheet's area and the left of the second's.
    assert!(seam > step.0 && seam < aw);
    let on_seam = |d: &Drawing, dashed: bool| paths(d).into_iter().filter(|(p, dash)| *dash == dashed && p.iter().all(|q| (q.0 - seam).abs() < 1e-9)).count();
    assert_eq!(on_seam(&left, false), 1, "the sheet on top has a solid line to cut along");
    assert_eq!(on_seam(&right, true), 1, "the sheet beneath has a dashed line to lay the edge on");
    // The ticks across the seam are at the same heights on both sheets.
    let ticks = |d: &Drawing| -> Vec<f64> {
        paths(d)
            .into_iter()
            .filter(|(p, _)| p.len() == 2 && (p[0].0 - seam + 4.0).abs() < 1e-9 && (p[1].0 - seam - 4.0).abs() < 1e-9)
            .map(|(p, _)| p[0].1)
            .collect()
    };
    assert!(ticks(&left).len() >= 2);
    assert_eq!(ticks(&left), ticks(&right));
}

#[test]
fn a_wide_tube_tiles_the_guide_with_overlap_and_covers_all_of_it() {
    // 200 mm tube: 628 mm round.
    let mut rocket = Rocket::default();
    rocket.insert(0, PartKind::NoseCone { shape: NoseShape::Conical, length: 0.3, diameter: 0.2, tip_radius: 0.0 }).unwrap();
    let tube = rocket.insert(1, PartKind::BodyTube { length: 0.9, diameter: 0.2 }).unwrap();
    let _ = rocket.attach_radial(tube, 0.7, 0.0, 4, RadialKind::FinSet { root_chord: 0.3, tip_chord: 0.1, span: 0.15, sweep: 0.1, thickness: 0.004 });
    let strips = marking_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert_eq!(strips.len(), 1);
    let d = &strips[0];
    assert!(!fits_a_page(d, PageSize::A4));
    let (_, _, aw, ah) = area(PageSize::A4, true);
    let (cols, rows) = tiles(d, aw, ah);
    assert!(cols as f64 * (aw - OVERLAP) + OVERLAP >= d.w, "{cols} tiles of {aw} mm cover {} mm", d.w);
    assert!((cols - 1) as f64 * (aw - OVERLAP) + OVERLAP < d.w, "no tile is empty");
    assert!(rows as f64 * (ah - OVERLAP) + OVERLAP >= d.h && (rows - 1) as f64 * (ah - OVERLAP) + OVERLAP < d.h);
    let mut pdf = Pdf::new("t");
    assert_eq!(emit(&mut pdf, PageSize::A4, "Guide", &strips), cols * rows);
    assert_eq!(pages_in(&pdf, PageSize::A4, true), cols * rows, "tiled on sideways pages, which need fewer");
}

#[test]
fn a_long_fin_goes_sideways_when_that_saves_pages() {
    // 230 mm root: wider than the upright page's 190 mm, within the sideways page's 254 mm.
    let rocket = rocket_with_fin(0.230, 0.100, 0.060, 0.120);
    let fins = fin_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert!(fits_a_page(&fins[0], PageSize::Letter) && fins[0].w > area(PageSize::Letter, false).2);
    let mut pdf = Pdf::new("t");
    assert_eq!(emit(&mut pdf, PageSize::Letter, "Fins", &fins), 1);
    assert_eq!(pages_in(&pdf, PageSize::Letter, true), 1);
}

#[test]
fn the_guide_and_fin_drawings_stay_inside_their_own_bounds() {
    // Everything a drawing draws lies inside its `w` × `h`, so a page that holds the drawing holds all of it.
    for rocket in [rocket_with_fin(0.120, 0.050, 0.080, 0.060), rocket_with_fin(0.400, 0.200, 0.050, 0.300)] {
        for d in marking_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL).iter().chain(fin_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL).iter()) {
            let (x0, y0, x1, y1) = d.path_bbox().unwrap();
            assert!(x0 >= -1e-9 && y0 >= -1e-9 && x1 <= d.w + 1e-9 && y1 <= d.h + 1e-9, "{x0} {y0} {x1} {y1} in {} x {}", d.w, d.h);
            for item in &d.items {
                if let Item::Text { at, size, bold, s } = item {
                    assert!(at.0 + Page::text_width(*size, *bold, s) <= d.w + 1e-9, "{s}");
                }
            }
        }
    }
}

#[test]
fn tip_to_tip_fin_appends_n_butterfly_cutout_templates_in_pdf() {
    use bowshock_model::{TipToTipCloth, TipToTipLayup, TipToTipWeave};
    let mut rocket = rocket_with_fin(0.120, 0.050, 0.080, 0.060);
    let id = rocket.radials()[0].id;
    let layup = TipToTipLayup::new(TipToTipCloth::Carbon, 3, TipToTipWeave::PlusMinus45);
    assert!(rocket.set_fin_tip_to_tip(id, Some(layup)));

    let t2t = tip_to_tip::for_fin(&rocket, &rocket.radials()[0], UnitSystem::MM_G_S);
    assert_eq!(t2t.len(), 3);
    let fins = fin_drawings(&rocket, UnitSystem::MM_G_S, Only::ALL);
    assert_eq!(fins.len(), 4, "1 fin outline + 3 tip-to-tip ply templates");

    let arc_mm = PI * 76.0 / 3.0;
    for (i, (d, frac)) in t2t.iter().zip([1.0, 0.75, 0.5]).enumerate() {
        let (x0, y0, x1, y1) = d.path_bbox().unwrap();
        let expected_w = 2.0 * (80.0 * frac) + arc_mm;
        assert!((x1 - x0 - expected_w).abs() < 0.1, "ply {} width {} vs {expected_w}", i + 1, x1 - x0);
        assert!((y1 - y0 - 120.0).abs() < 0.1, "ply {} height {}", i + 1, y1 - y0);
        assert!(x0 >= -1e-9 && y0 >= -1e-9 && x1 <= d.w + 1e-9 && y1 <= d.h + 1e-9);
        let texts: Vec<&str> = d.items.iter().filter_map(|it| if let Item::Text { s, .. } = it { Some(s.as_str()) } else { None }).collect();
        let expected_label = format!("T2T Ply {}/3 \u{00B7} Carbon \u{00B1}45\u{00B0}", i + 1);
        assert!(texts.iter().any(|&s| s == expected_label), "{texts:?}");
    }

    let mut pdf = Pdf::new("t2t");
    assert!(emit(&mut pdf, PageSize::Letter, "Fin templates", &fins) >= 1);
    let text = String::from_utf8_lossy(&pdf.to_bytes()).into_owned();
    assert!(text.contains("T2T Ply 1/3") && text.contains("T2T Ply 3/3"));
}
