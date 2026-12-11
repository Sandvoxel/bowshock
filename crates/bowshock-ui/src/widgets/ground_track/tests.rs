use super::*;

#[test]
fn landing_labels_never_intersect_each_other_or_the_corner_marks() {
    let size = Size::new(340.0, 300.0);
    let wind = Some(Wind { speed: 2.2, from_deg: 250.0 });
    let reserved = corner_rects(size, wind, Some("FIELD 300 m"), "m/s");
    // Landing points almost on top of each other, one near the north arrow, one near the wind block.
    let items = [
        (Point::new(200.0, 140.0), 90.0),
        (Point::new(204.0, 142.0), 90.0),
        (Point::new(206.0, 138.0), 90.0),
        (Point::new(330.0, 30.0), 90.0),
        (Point::new(20.0, 30.0), 90.0),
    ];
    let rects = place_landing_labels(size, &items, 13.0, &[], &reserved);
    assert_eq!(rects.len(), items.len());
    for (i, a) in rects.iter().enumerate() {
        assert!(a.x >= 0.0 && a.y >= 0.0 && a.x + a.width <= size.width && a.y + a.height <= size.height, "{a:?} leaves the plot");
        for r in &reserved {
            assert!(!a.intersects(r), "label {a:?} on a corner mark {r:?}");
        }
        for b in &rects[i + 1..] {
            assert!(!a.intersects(b), "labels {a:?} and {b:?} intersect");
        }
    }
}

#[test]
fn two_near_identical_landings_at_the_right_edge_get_separate_labels_clear_of_the_north_arrow() {
    // Nominal (190 m) and Windy (195 m) land almost on the same spot, close to the right edge and below the north arrow.
    let size = Size::new(340.0, 232.0);
    let reserved = corner_rects(size, Some(Wind { speed: 2.2, from_deg: 250.0 }), Some("FIELD 300 m"), "m/s");
    let markers = [Point::new(300.0, 100.0), Point::new(303.0, 98.0)];
    let items: Vec<(Point, f32)> = markers.iter().map(|m| (*m, 90.0)).collect();
    let rects = place_landing_labels(Size::new(size.width - 10.0, size.height), &items, 13.0, &[], &reserved);
    assert!(!rects[0].intersects(&rects[1]));
    for r in &rects {
        assert!(reserved.iter().all(|c| !r.intersects(c)), "{r:?} on a corner mark");
        assert!(markers.iter().all(|m| !r.contains(*m)), "{r:?} covers a marker");
    }
}

#[test]
fn a_booster_and_a_flight_landing_beside_the_pad_get_labels_clear_of_the_pad_and_each_other() {
    // The booster lands 8 px from the pad, the sustainer's landing a few px further: three labels' worth of text in one spot.
    let size = Size::new(600.0, 400.0);
    let pad = Point::new(200.0, 250.0);
    let mut reserved = corner_rects(size, Some(Wind { speed: 2.2, from_deg: 250.0 }), Some("FIELD 300 m"), "m/s");
    reserved.extend(pad_rects(pad));
    let markers = [Point::new(192.0, 254.0), Point::new(206.0, 246.0)];
    let items = [(markers[0], text_w("Booster 52 m · 250°", TEXT_LABEL)), (markers[1], text_w("27 m · 070°", TEXT_LABEL))];
    let rects = place_landing_labels(size, &items, TEXT_LABEL + 2.0, &[], &reserved);
    assert!(!rects[0].intersects(&rects[1]), "labels overlap: {rects:?}");
    for r in &rects {
        assert!(pad_rects(pad).iter().all(|p| !r.intersects(p)), "{r:?} on the pad or its label");
        assert!(markers.iter().all(|m| !r.contains(*m)), "{r:?} covers a marker");
    }
}

fn pt(t: f64, e: f64, n: f64, alt: f64) -> TrackPoint {
    TrackPoint { t, east: e, north: n, alt }
}

fn track() -> Track {
    Track::new(SeriesColor::Series(1), vec![pt(0.0, 0.0, 0.0, 0.0), pt(10.0, -20.0, -8.0, 600.0), pt(20.0, 40.0, 16.0, 300.0), pt(30.0, 96.0, 38.0, 0.0)])
}

#[test]
fn bearings_are_compass_bearings() {
    assert_eq!(bearing_deg(0.0, 100.0), 0.0);
    assert_eq!(bearing_deg(100.0, 0.0), 90.0);
    assert_eq!(bearing_deg(0.0, -100.0), 180.0);
    assert_eq!(bearing_deg(-100.0, 0.0), 270.0);
    // 104 m at 068° (SimulateScreen): east = 104 sin 68°, north = 104 cos 68°.
    let (e, n) = (104.0 * 68f64.to_radians().sin(), 104.0 * 68f64.to_radians().cos());
    assert_eq!(landing_label(e, n, &Quantity::Altitude.units()[0]), "104 m · 068°");
    // In feet (the unit set's distance unit) the same landing reads 341 ft.
    assert_eq!(landing_label(e, n, &Quantity::Altitude.units()[1]), "341 ft · 068°");
}

#[test]
fn landing_label_wraps_to_three_digits() {
    assert_eq!(landing_label(0.0, 50.0, &Quantity::Altitude.units()[0]), "50 m · 000°");
    assert_eq!(landing_label(-0.001, 50.0, &Quantity::Altitude.units()[0]), "50 m · 000°");
}

#[test]
fn wind_blows_toward_the_opposite_of_where_it_comes_from() {
    let w = Wind { speed: 2.2, from_deg: 250.0 };
    let (e, n) = w.toward();
    assert!((bearing_deg(e, n) - 70.0).abs() < 1e-9);
    let (e, n) = Wind { speed: 1.0, from_deg: 0.0 }.toward();
    assert!(e.abs() < 1e-9 && (n + 1.0).abs() < 1e-9, "a north wind blows south");
}

#[test]
fn rings_switch_spacing_with_the_scale() {
    // 0.6 px/m: 100 m is 60 px. Zoomed in to 1.2 px/m: 50 m is 60 px. Zoomed out to 0.12: 500 m.
    assert_eq!(ring_spacing(0.6, 60.0), 100.0);
    assert_eq!(ring_spacing(1.2, 60.0), 50.0);
    assert_eq!(ring_spacing(0.12, 60.0), 500.0);
    assert_eq!(ring_spacing(0.0, 60.0), 100.0);
}

#[test]
fn interpolates_the_position_at_a_time() {
    let t = track();
    let p = t.at_time(15.0).unwrap();
    assert_eq!((p.east, p.north, p.alt), (10.0, 4.0, 450.0));
    assert_eq!(t.at_time(0.0).unwrap().east, 0.0);
    assert_eq!(t.at_time(30.0).unwrap().east, 96.0);
    assert!(t.at_time(-1.0).is_none() && t.at_time(31.0).is_none());
}

#[test]
fn apogee_is_the_highest_sample() {
    assert_eq!(track().apogee, Some(1));
    assert_eq!(track().landing().unwrap().east, 96.0);
}

#[test]
fn the_95_percent_ellipse_of_axis_aligned_scatter() {
    // A symmetric cross of samples: variance 2 along x, 0.5 along y (n - 1 = 5).
    let pts = [(2.0, 0.0), (-2.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.0, 0.0), (0.0, 0.0)];
    let e = confidence_ellipse(&pts).unwrap();
    let (vx, vy) = (8.0 / 5.0, 2.0 / 5.0);
    assert!((e.semi_major - (CHI2_95_2DOF * vx).sqrt()).abs() < 1e-9, "{e:?}");
    assert!((e.semi_minor - (CHI2_95_2DOF * vy).sqrt()).abs() < 1e-9);
    assert!(e.angle.abs() < 1e-9);
    assert!(e.centre.0.abs() < 1e-12 && e.centre.1.abs() < 1e-12);
}

#[test]
fn the_ellipse_follows_a_rotated_scatter() {
    // Points on y = x: the major axis is at 45°.
    let pts: Vec<_> = (-5..=5).map(|i| (f64::from(i), f64::from(i))).collect();
    let e = confidence_ellipse(&pts).unwrap();
    assert!((e.angle - std::f64::consts::FRAC_PI_4).abs() < 1e-9);
    assert!(e.semi_minor < 1e-6);
    // Its parametric points lie on the line.
    let p = e.at(0.0);
    assert!((p.0 - p.1).abs() < 1e-9);
    assert!(confidence_ellipse(&pts[..2]).is_none());
}

#[test]
fn the_95_percent_chi_square_quantile_covers_95_percent_of_a_ring_of_normals() {
    // For N(0, I) in 2-D, P(r² ≤ q) = 1 − exp(−q/2); at q = 5.991 that is 0.95.
    assert!((1.0 - (-CHI2_95_2DOF / 2.0).exp() - 0.95).abs() < 1e-4);
}

#[test]
fn extent_covers_pad_and_tracks_and_has_a_default() {
    let g = GroundTrack { tracks: vec![track()], wind: None, field_radius: None, units: UnitSystem::default() };
    assert_eq!(g.extent(), (-20.0, -8.0, 96.0, 38.0));
    let empty = GroundTrack { field_radius: Some(300.0), ..GroundTrack::default() };
    assert_eq!(empty.extent(), (-300.0, -300.0, 300.0, 300.0));
    // The field ring is part of what is shown: a short flight inside it is fitted to the ring, never the ring to the flight.
    let ringed = GroundTrack { tracks: vec![track()], field_radius: Some(300.0), ..GroundTrack::default() };
    assert_eq!(ringed.extent(), (-300.0, -300.0, 300.0, 300.0));
}

#[test]
fn north_is_up_and_scale_is_equal() {
    let g = GroundTrack { tracks: vec![track()], wind: None, field_radius: None, units: UnitSystem::default() };
    let xf = Xf::new(&g, Size::new(400.0, 300.0), &View::default());
    let (a, b) = (xf.to_screen(0.0, 0.0), xf.to_screen(0.0, 100.0));
    assert!(b.y < a.y && (b.x - a.x).abs() < 1e-4, "north is up the screen");
    let c = xf.to_screen(100.0, 0.0);
    assert!(((c.x - a.x) - (a.y - b.y)).abs() < 1e-4, "equal scale in both axes");
}

#[test]
fn nearest_finds_the_track_under_the_cursor_with_its_time() {
    let g = GroundTrack { tracks: vec![track()], wind: None, field_radius: None, units: UnitSystem::default() };
    let xf = Xf::new(&g, Size::new(400.0, 300.0), &View::default());
    let at = xf.to_screen(10.0, 4.0);
    let (i, p) = g.nearest(&xf, Point::new(at.x + 2.0, at.y + 1.0), HIT_PX).unwrap();
    assert_eq!(i, 0);
    assert!((p.t - 15.0).abs() < 0.5, "{p:?}");
    assert!(g.nearest(&xf, Point::new(at.x, at.y - 80.0), HIT_PX).is_none());
}

#[test]
fn ring_labels_default_to_south_and_switch_spokes_when_drift_runs_south() {
    let size = Size::new(680.0, 240.0);
    let pad = Point::new(340.0, 80.0);
    let rings = vec![(60.0, "200 m".to_string()), (120.0, "400 m".to_string()), (180.0, "600 m".to_string())];
    let reserved = corner_rects(size, Some(Wind { speed: 3.0, from_deg: 0.0 }), Some("FIELD 300 m"), "m/s");

    // With an east-northeast track, south is clear and sits to the right of the vertical axis line.
    let ene: Vec<Point> = (1..=30).map(|k| Point::new(pad.x + k as f32 * 4.0, pad.y - k as f32 * 1.5)).collect();
    let (spoke, placed) = place_ring_labels(size, pad, &rings, &ene, &reserved);
    assert_eq!(spoke, Spoke::South);
    assert!(!placed.is_empty());
    assert!(placed.iter().all(|(r, _)| r.x > pad.x), "south labels stay clear of the vertical axis hairline");

    // A north wind (from 0°) blows due south along x = pad.x: ring labels move off the 180° drift vector onto the east spoke.
    let due_south: Vec<Point> = (1..=70).map(|k| Point::new(pad.x, pad.y + k as f32 * 2.0)).collect();
    let (spoke, placed) = place_ring_labels(size, pad, &rings, &due_south, &reserved);
    assert_eq!(spoke, Spoke::East);
    assert_eq!(placed.len(), 3);
    for (rect, _) in &placed {
        assert!(due_south.iter().all(|p| !rect.contains(*p)), "{rect:?} overlaps south drift");
    }
}
