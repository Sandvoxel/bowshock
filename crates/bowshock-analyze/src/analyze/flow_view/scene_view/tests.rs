use super::super::pick3::HitKind;
use super::super::scene3::tests::anf;
use super::overlay::Overlay3;
use super::palette::Station;
use super::*;

/// A scene showing the committed finner in a 900 x 600 picture.
fn scene() -> SceneState {
    let mut s = SceneState::new();
    s.update(SceneMsg::Resized(Size::new(900.0, 600.0)));
    s.set_field(Some(&anf()));
    s
}

#[test]
fn the_free_stream_label_never_collides_with_the_colour_bars_at_any_size() {
    let label_w = 6.6 * "V∞ · M 10.00 · α 10.0°".chars().count() as f32 + 12.0;
    for width in (200..1800).step_by(7) {
        for height in [260.0f32, 400.0, 800.0] {
            let at = Overlay3::label_at(Size::new(width as f32, height), label_w);
            let (_, bars_x) = Overlay3::bars_at(width as f32);
            // two bars of 22 px at rows 24 px apart from the bottom edge: the top of the upper one
            let bars_top = height - 24.0 - 24.0;
            let apart_x = at.x + label_w <= bars_x;
            let apart_y = at.y + 18.0 <= bars_top;
            assert!(apart_x || apart_y, "{width} x {height}: label at {at:?}, bars from x {bars_x}");
            assert!(at.x >= 0.0 && at.y >= 0.0, "{width} x {height}: label at {at:?} is off the picture");
        }
    }
}

#[test]
fn a_new_field_shows_the_meridian_plane_through_the_pitch_plane_and_frames_the_rocket() {
    let s = scene();
    assert_eq!(s.meridian_layer(), 0);
    assert_eq!(s.draws.len(), 2, "the layer and the one across the axis");
    assert!(s.draw(true).is_some());
    // the camera frames the rocket: its corners project into the picture
    let (lo, hi) = s.picture().unwrap().bounds;
    assert!(s.camera.contains(glam::Vec3::from(lo), glam::Vec3::from(hi), s.size));
    // the cross-flow sheet starts near the fins (85 % of the way along) and is off
    let p = s.picture().unwrap();
    assert!(!s.cross && (p.stations[s.cross_station()] - 8.5).abs() < 0.4, "{}", p.stations[s.cross_station()]);
}

#[test]
fn the_meridian_plane_turns_round_the_axis_wraps_and_finds_the_fin() {
    let mut s = scene();
    let nk = s.picture().unwrap().field.nk;
    s.update(SceneMsg::MeridianStep(-1));
    assert_eq!(s.meridian_layer(), nk - 1, "turning back from layer 0 wraps to the last");
    s.update(SceneMsg::MeridianStep(1));
    assert_eq!(s.meridian_layer(), 0);
    s.update(SceneMsg::MeridianAt(true));
    let p = s.picture().unwrap().clone();
    let at = p.field.theta_of_layer(s.meridian_layer());
    assert!((at - p.field.fin_theta[0]).abs() < 0.3, "the fin plane: {at} vs {}", p.field.fin_theta[0]);
    s.update(SceneMsg::MeridianAt(false));
    assert_eq!(s.meridian_layer(), 0);
    // off and on again, and tiled: the layer in every copy, one mesh
    s.update(SceneMsg::Meridian);
    assert!(s.draws.is_empty());
    s.update(SceneMsg::Meridian);
    s.update(SceneMsg::TileSheets);
    assert_eq!(s.draws.len(), 1);
    assert_eq!(s.draws[0].tiles, super::super::scene3::TileSel::All);
}

#[test]
fn the_cross_flow_sheet_goes_to_the_station_asked_for_and_the_extent_widens_the_sheets() {
    let mut s = scene();
    let ni = s.picture().unwrap().field.ni;
    s.update(SceneMsg::Station(10));
    assert!(s.cross && s.cross_station() == 10);
    assert_eq!(s.draws.len(), 3, "the plane's two halves and the disc");
    s.update(SceneMsg::StationStep(-100));
    assert_eq!(s.cross_station(), 0, "clamped at the nose end");
    s.update(SceneMsg::Station(ni + 50));
    assert_eq!(s.cross_station(), ni - 1);
    let triangles = |s: &SceneState| s.draws.iter().map(|d| d.mesh.triangles.len()).sum::<usize>();
    let near = triangles(&s);
    s.update(SceneMsg::Extent(Extent::Wide));
    let wide = triangles(&s);
    s.update(SceneMsg::Extent(Extent::Far));
    let far = triangles(&s);
    assert!(near < wide && wide < far, "{near} < {wide} < {far}");
}

#[test]
fn the_colour_ranges_are_the_pictures_until_the_user_fits_them_to_the_screen() {
    let mut s = scene();
    let default = s.sheet_range();
    assert_eq!(default, s.picture().unwrap().ranges[Scalar3::Mach.index()]);
    assert!(!s.is_fitted());
    s.update(SceneMsg::FitRange);
    assert!(s.is_fitted());
    let fitted = s.sheet_range();
    assert!(fitted != default && fitted.0 < fitted.1, "{fitted:?} vs {default:?}");
    assert!(fitted.0 >= default.0 && fitted.1 <= default.1 + 1e-3, "inside the whole picture's range: {fitted:?} in {default:?}");
    // the wall range is the symmetric Cp range of what is on screen
    let wall = s.wall_range();
    assert_eq!(wall.0, -wall.1);
    // another scalar has no fitted range; back to this one it is gone too (the fit was for Mach), and Default clears it
    s.update(SceneMsg::Scalar(Scalar3::Cp));
    assert_eq!(s.sheet_range(), s.picture().unwrap().ranges[Scalar3::Cp.index()]);
    s.update(SceneMsg::Scalar(Scalar3::Mach));
    assert_eq!(s.sheet_range(), default);
    s.update(SceneMsg::ResetRange);
    assert_eq!(s.wall_range(), s.picture().unwrap().wall_ranges[WallScalar::Cp.index()]);
}

#[test]
fn a_snapshot_of_the_same_mesh_keeps_the_choices_and_refits_the_fitted_ranges() {
    let mut s = scene();
    s.update(SceneMsg::Station(20));
    s.update(SceneMsg::MeridianStep(2));
    s.update(SceneMsg::FitRange);
    let first = s.sheet_range();
    // the snapshot: the same grid, a flow that moved (the Mach number of every cell scaled)
    let mut next = (*anf()).clone();
    next.iteration += 500;
    next.prim.iter_mut().for_each(|q| (q[1], q[2], q[3]) = (q[1] * 0.8, q[2] * 0.8, q[3] * 0.8));
    s.set_field(Some(&Arc::new(next)));
    assert_eq!((s.cross_station(), s.meridian_layer()), (20, 2), "the same mesh: nothing moves");
    assert!(s.is_fitted());
    assert!(s.sheet_range().1 < first.1, "the fit follows the new flow: {:?} vs {first:?}", s.sheet_range());
    // a different mesh starts again at the defaults
    let mut other = (*anf()).clone();
    other.mesh_id ^= 1;
    s.set_field(Some(&Arc::new(other)));
    assert_eq!((s.meridian_layer(), s.is_fitted()), (0, false));
}

#[test]
fn the_pointer_reads_the_sheet_and_the_wall_under_it() {
    let mut s = scene();
    // aim at the middle of the picture, where the camera (framing the rocket) looks
    let centre = Point::new(450.0, 300.0);
    s.update(SceneMsg::Hover(Some(centre)));
    let h = s.hover.expect("the picture is hit at its middle");
    let unit = bowshock_ui::units::Quantity::Length.unit_for(bowshock_ui::units::UnitSystem::default());
    let lines = s.readout(unit);
    match h.hit.kind {
        HitKind::Sheet { .. } => assert!(lines[0].starts_with("M ") && lines[1].contains("cell"), "{lines:?}"),
        HitKind::Wall { .. } => assert!(lines[0].contains("wall"), "{lines:?}"),
    }
    s.update(SceneMsg::Hover(None));
    assert!(s.hover.is_none() && s.readout(unit)[0].starts_with("hover for values"));
    // with the sheets and walls off there is nothing to hit
    s.update(SceneMsg::Meridian);
    s.update(SceneMsg::Walls);
    s.update(SceneMsg::Hover(Some(centre)));
    assert!(s.hover.is_none());
}

#[test]
fn navigation_moves_the_camera_and_fit_brings_it_back() {
    let mut s = scene();
    let home = s.camera;
    s.update(SceneMsg::Orbit(Vector::new(40.0, -20.0)));
    s.update(SceneMsg::Zoom { factor: 1.5, offset: Vector::new(30.0, 10.0) });
    s.update(SceneMsg::Pan(Vector::new(15.0, 5.0)));
    assert!(s.camera != home && s.camera.scale > home.scale * 1.4);
    // a resize while the view was moved does not reframe it; a fit does
    let moved = s.camera;
    s.update(SceneMsg::Resized(Size::new(700.0, 500.0)));
    assert_eq!(s.camera, moved);
    s.update(SceneMsg::Fit);
    let (lo, hi) = s.picture().unwrap().bounds;
    assert!(s.camera.contains(glam::Vec3::from(lo), glam::Vec3::from(hi), s.size));
    s.update(SceneMsg::View(Preset::Top));
    assert!(s.camera.pitch > 1.5);
    s.update(SceneMsg::View(Preset::Side));
    assert_eq!(s.camera.pitch, 0.0);
}

#[test]
fn a_click_on_the_station_strip_picks_the_nearest_station() {
    let stations: Vec<f32> = (0..100).map(|i| i as f32 * 0.1).collect();
    let strip = Station { stations: &stations, window: (0.0, 10.0), at: 0, on: true };
    let size = Size::new(112.0, 28.0);
    assert_eq!(strip.nearest(size, strip.x_of(size, 5.0)), 50);
    assert_eq!(strip.nearest(size, -20.0), 0);
    assert_eq!(strip.nearest(size, 500.0), 99);
}

/// What a live snapshot costs the UI thread: [`SceneState::set_field`] with the next snapshot of the same mesh at solver sizes; prints `SNAPSHOT` lines.
/// `cargo nextest run --release -p bowshock snapshot_cost --run-ignored only --no-capture`.
#[test]
#[ignore = "measures a live snapshot at 0.35, 0.5 and 2 million cells"]
fn snapshot_cost_at_solver_sizes() {
    use super::super::scene3::tests::synthetic;
    let mut cases: Vec<(String, Arc<bowshock_cfd::Field3>)> = Vec::new();
    if let Ok(bytes) = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../out/field3/anf-level0.field3")) {
        cases.push(("anf-level0".into(), Arc::new(super::super::scene3::decode_fixture(&bytes).unwrap())));
    }
    cases.push(("synthetic-0.5M".into(), Arc::new(synthetic(160, 60, 52))));
    cases.push(("synthetic-2M".into(), Arc::new(synthetic(200, 100, 100))));
    for (name, first) in cases {
        let mut s = SceneState::new();
        s.update(SceneMsg::Resized(Size::new(1280.0, 720.0)));
        s.set_field(Some(&first));
        s.update(SceneMsg::Station(first.ni / 2));
        s.update(SceneMsg::FitRange);
        let mut next = (*first).clone();
        next.iteration += 500;
        let t0 = std::time::Instant::now();
        let clone_ms = {
            let c = (*first).clone();
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            drop(c);
            ms
        };
        let next = Arc::new(next);
        let t = std::time::Instant::now();
        s.set_field(Some(&next));
        let set_ms = t.elapsed().as_secs_f64() * 1e3;
        let t = std::time::Instant::now();
        let _ = s.draw(true);
        let draw_ms = t.elapsed().as_secs_f64() * 1e3;
        println!(
            "SNAPSHOT {{\"case\":\"{name}\",\"cells\":{},\"field_clone_ms\":{clone_ms:.1},\"set_field_ms\":{set_ms:.1},\"draw_ms\":{draw_ms:.2}}}",
            first.cells()
        );
    }
}
