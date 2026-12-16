use super::*;

const SIZE: Size = Size { width: 400.0, height: 300.0 };

#[test]
fn a_marker_inside_the_viewport_stays_where_it_is() {
    let p = pin(SIZE, Point::new(200.0, 150.0));
    assert_eq!(p.shown, p.at);
    assert!(!p.pinned() && p.towards().is_none());
}

#[test]
fn a_marker_out_of_the_viewport_is_pinned_to_its_edge_with_an_arrow_towards_it() {
    // Far above (an unstable rocket's CP is metres up the page) and far to the right.
    let above = pin(SIZE, Point::new(200.0, -900.0));
    assert_eq!((above.shown.x, above.shown.y), (200.0, PIN_TOP));
    let dir = above.towards().expect("pinned");
    assert!(dir.y < -0.99 && dir.x.abs() < 0.01, "points up: {dir:?}");
    let corner = pin(SIZE, Point::new(5000.0, 5000.0));
    assert_eq!((corner.shown.x, corner.shown.y), (SIZE.width - PIN_EDGE, SIZE.height - PIN_EDGE));
    assert!(corner.towards().is_some_and(|d| d.x > 0.0 && d.y > 0.0));
}

#[test]
fn a_tiny_viewport_never_inverts_the_pin_area() {
    let p = pin(Size::new(10.0, 10.0), Point::new(-50.0, -50.0));
    assert!(p.shown.x.is_finite() && p.shown.y.is_finite());
}

#[test]
fn a_station_off_the_rocket_is_outside() {
    assert!(outside(-0.646, 1.142) && outside(1.2, 1.142));
    assert!(!outside(0.0, 1.142) && !outside(0.7, 1.142) && !outside(1.142, 1.142));
}

#[test]
fn the_cursor_picks_the_glyph_before_the_bracket() {
    let g = glyphs(&Camera::default(), SIZE, 0.0, 0.0, 40.0, f32::MIN);
    assert_eq!(hovered(&g, g.cg.shown), Some(Hovered::Cg));
    assert_eq!(hovered(&g, Point::new(g.bracket_x, g.cg.shown.y)), Some(Hovered::Margin));
    assert_eq!(hovered(&g, Point::new(0.0, 0.0)), None);
}
