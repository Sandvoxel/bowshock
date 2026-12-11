use super::super::prepared::tests::{sized, small};
use super::*;
use std::time::{Duration, Instant};

#[test]
fn the_hover_finds_the_cell_for_a_pointer_above_or_below_the_axis_and_the_state_follows_its_messages() {
    let mut s = State::new();
    s.set_field(Some(&Arc::new(small(2.0))));
    s.update(Msg::Resized(Size::new(400.0, 300.0)));
    let xf = ScreenTransform { camera: s.camera, size: s.size };
    // the flow cell (0, 1) in the grid of `small`: x in [-1, 0], r in [1, 2]
    for r in [1.5, -1.5] {
        s.update(Msg::Hover(Some(xf.to_screen(-0.5, r))));
        let h = s.hover().expect("hover");
        assert_eq!(h.cell, Some(4), "r = {r}");
        assert!((h.r - 1.5).abs() < 1e-3 && (h.x + 0.5).abs() < 1e-3);
    }
    // the body has no cell
    s.update(Msg::Hover(Some(xf.to_screen(1.0, 0.5))));
    assert_eq!(s.hover().unwrap().cell, None);
    // below the picture is the wall plot: the x but no cell
    s.update(Msg::Hover(Some(Point::new(100.0, 310.0))));
    assert!(!s.hover().unwrap().in_field && s.hover().unwrap().cell.is_none());
    s.update(Msg::Hover(None));
    assert!(s.hover().is_none());

    // zooming leaves the fit; Fit returns to it
    let fit = s.camera;
    s.update(Msg::Zoom { factor: 2.0, at: Point::new(100.0, 100.0) });
    assert!(s.camera.scale > fit.scale && !s.fitted);
    s.update(Msg::Fit);
    assert_eq!(s.camera, fit);
    // the stepper walks the table's Mach numbers and stops at the ends
    s.machs = vec![0.5, 1.0, 2.0];
    s.selected = Some(1.0);
    s.update(Msg::Step(1));
    assert_eq!(s.selected, Some(2.0));
    s.update(Msg::Step(1));
    assert_eq!(s.selected, Some(2.0));
    s.update(Msg::Step(-5));
    assert_eq!(s.selected, Some(0.5));
    s.update(Msg::Pick(1.0));
    assert_eq!(s.selected, Some(1.0));
}

#[test]
fn preparing_a_coarse_sized_field_takes_milliseconds() {
    let (ni, nj) = (220usize, 124usize);
    let n = ni * nj;
    let f = sized(ni, nj);
    let t = Instant::now();
    let p = Prepared::new(Arc::new(f));
    let took = t.elapsed();
    eprintln!("Prepared::new on {n} cells (debug build): {took:?}");
    assert!(p.triangles.len() > 6 * n / 2, "the cells of the flow are drawn");
    assert!(took < Duration::from_secs(2), "{took:?}");
    let t = Instant::now();
    let _ = p.cell_at(0.7, 0.2);
    eprintln!("cell_at on {n} cells (debug build): {:?}", t.elapsed());
}

#[test]
fn a_field_with_cells_round_the_axis_opens_as_the_scene_and_a_wedge_only_side_on() {
    let mut s = State::new();
    s.update(Msg::Resized(Size::new(800.0, 500.0)));
    s.set_field(Some(&scene3::tests::anf()));
    assert_eq!(s.mode(), Mode::Scene);
    assert!(s.scene.picture().is_some() && s.picture.is_none() && s.lower.is_none());
    // the user's choice: side-on builds the two halves and lets the scene go
    s.update(Msg::Mode(Mode::Side));
    assert_eq!(s.mode(), Mode::Side);
    assert!(s.picture.is_some() && s.lower.is_some() && s.scene.picture().is_none());
    s.update(Msg::Mode(Mode::Scene));
    assert!(s.picture.is_none() && s.lower.is_none() && s.scene.picture().is_some());
    // one cell round the axis: nothing to turn, side-on whatever was chosen
    s.update(Msg::Mode(Mode::Scene));
    s.set_field(Some(&Arc::new(small(2.0))));
    assert_eq!(s.mode(), Mode::Side);
    assert!(s.picture.is_some() && s.lower.is_none(), "a wedge is its own mirror");
    s.set_field(None);
    assert!(!s.has_picture() && s.picture.is_none());
}

#[test]
fn at_an_angle_of_attack_the_side_view_draws_the_lee_layer_above_and_the_windward_below() {
    let mut s = State::new();
    s.update(Msg::Resized(Size::new(900.0, 400.0)));
    s.set_field(Some(&scene3::tests::anf()));
    s.update(Msg::Mode(Mode::Side));
    let (up, down) = (s.picture.clone().unwrap(), s.lower.clone().unwrap());
    assert!(up.mer.rho != down.mer.rho && up.mach != down.mach, "different flow above and below");
    assert_eq!(up.ranges, down.ranges, "one colour scale for both");
    // a pointer below the axis reads the lower half
    let xf = ScreenTransform { camera: s.camera, size: s.size };
    let (x, r) = (5.0, 1.0);
    s.update(Msg::Hover(Some(xf.to_screen(x, -r))));
    assert!(s.hover().unwrap().lower);
    s.update(Msg::Hover(Some(xf.to_screen(x, r))));
    assert!(!s.hover().unwrap().lower);
}

#[test]
fn the_side_views_colour_range_fits_to_the_screen_and_goes_back() {
    let mut s = State::new();
    s.update(Msg::Resized(Size::new(900.0, 400.0)));
    s.set_field(Some(&scene3::tests::anf()));
    s.update(Msg::Mode(Mode::Side));
    let whole = s.range();
    s.update(Msg::FitRange);
    let fitted = s.range();
    assert!(fitted != whole && fitted.0 >= whole.0 && fitted.1 <= whole.1 + 1e-3, "{fitted:?} in {whole:?}");
    s.update(Msg::Scalar(Scalar::Cp));
    assert_eq!(s.range(), s.picture.as_ref().unwrap().ranges[Scalar::Cp.index()], "the fit was for the Mach number");
    s.update(Msg::Scalar(Scalar::Mach));
    s.update(Msg::FitRange);
    s.update(Msg::ResetRange);
    assert_eq!(s.range(), whole);
}

#[test]
fn the_angle_stepper_walks_the_angles_and_the_caption_names_the_flow() {
    let mut s = State::new();
    s.alphas = vec![0.0, 2.0, 4.0];
    s.selected_alpha = Some(2.0);
    s.update(Msg::AlphaStep(1));
    assert_eq!(s.selected_alpha, Some(4.0));
    s.update(Msg::AlphaStep(1));
    assert_eq!(s.selected_alpha, Some(4.0));
    s.update(Msg::AlphaStep(-9));
    assert_eq!(s.selected_alpha, Some(0.0));
    assert_eq!(s.caption(), "");
    let f = scene3::tests::anf();
    s.set_field(Some(&f));
    let c = s.caption();
    assert!(c.contains("α 4.0°") && c.contains(&format!("{} × {} × {} cells", f.ni, f.nj, f.nk)), "{c}");
    s.set_field(Some(&Arc::new(small(2.0))));
    assert!(!s.caption().contains('α') && s.caption().contains("cells"), "{}", s.caption());
}
