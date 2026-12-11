use super::*;

fn ramp() -> Series {
    Series::new("ramp", (0..=10).map(|i| (i as f64, 10.0 * i as f64)).collect())
}

#[test]
fn interpolates_between_samples() {
    let s = ramp();
    assert_eq!(s.value_at(0.0), Some(0.0));
    assert_eq!(s.value_at(10.0), Some(100.0));
    assert_eq!(s.value_at(2.5), Some(25.0));
    assert_eq!(s.value_at(9.99), Some(99.9));
}

#[test]
fn no_value_outside_the_data() {
    let s = ramp();
    assert_eq!(s.value_at(-0.1), None);
    assert_eq!(s.value_at(10.1), None);
    assert_eq!(s.value_at(f64::NAN), None);
    assert_eq!(Series::new("empty", vec![]).value_at(1.0), None);
}

#[test]
fn a_step_takes_the_later_value() {
    let s = Series::new("step", vec![(0.0, 0.0), (1.0, 1.0), (1.0, 5.0), (2.0, 5.0)]);
    assert_eq!(s.value_at(1.0), Some(5.0));
    assert_eq!(s.value_at(1.5), Some(5.0));
    assert_eq!(s.value_at(0.5), Some(0.5));
}

#[test]
fn group_value_at_addresses_panel_and_series() {
    let g = PlotGroup::new(Axis::time()).panel(Panel::new("A", "m").with(ramp())).panel(Panel::new("B", "m").with(ramp().color(SeriesColor::Cg)));
    assert_eq!(g.value_at(1, 0, 4.0), Some(40.0));
    assert_eq!(g.value_at(2, 0, 4.0), None);
    assert_eq!(g.value_at(0, 1, 4.0), None);
}

#[test]
fn window_points_clip_exactly_at_the_edges() {
    let s = ramp();
    let w = window_points(&s.points, 2.5, 4.5);
    assert_eq!(w, vec![(2.5, 25.0), (3.0, 30.0), (4.0, 40.0), (4.5, 45.0)]);
    // Edges on samples are not duplicated.
    assert_eq!(window_points(&s.points, 2.0, 4.0), vec![(2.0, 20.0), (3.0, 30.0), (4.0, 40.0)]);
    // A window beyond the data has nothing; one that only overlaps keeps the data's end.
    assert!(window_points(&s.points, 11.0, 12.0).is_empty());
    assert_eq!(window_points(&s.points, 9.5, 20.0), vec![(9.5, 95.0), (10.0, 100.0)]);
}

#[test]
fn y_refits_to_the_window_with_headroom() {
    let p = Panel::new("Alt", "m").with(ramp());
    // 0 – 100 plus 4 % headroom, pushed out to the next 20 above and below: -20 – 120.
    let (lo, hi) = p.y_range(0.0, 10.0);
    assert_eq!((lo, hi), (-20.0, 120.0));
    // Zoomed to 20 – 40 the range re-fits to it (15 – 45), still containing the data with room to spare.
    let (lo, hi) = p.y_range(2.0, 4.0);
    assert_eq!((lo, hi), (15.0, 45.0));
    // Zero-based panels have no headroom below zero.
    let (lo, hi) = Panel::new("Alt", "m").with(ramp()).zero_based().y_range(0.0, 10.0);
    assert_eq!((lo, hi), (0.0, 120.0));
}

#[test]
fn the_y_range_always_contains_the_data_and_ends_on_a_nice_tick() {
    // Awkward maxima: the peak of a 619 m flight, a Mach-sized 0.871, a 1236 m flight, a top just under a tick, and one on it.
    for max in [619.0, 0.871, 1236.0, 599.0, 600.0, 7.3e-4, 98_765.0] {
        let line = Series::new("s", (0..=20).map(|i| (f64::from(i), max * (1.0 - ((f64::from(i) - 10.0) / 10.0).powi(2)))).collect());
        for zero_based in [true, false] {
            let mut p = Panel::new("P", "u").with(line.clone());
            p.zero_base = zero_based;
            let (lo, hi) = p.y_range(0.0, 20.0);
            let (dmin, dmax) = p.y_extent(0.0, 20.0).unwrap();
            assert!(lo <= dmin && hi >= dmax * 1.04 - 1e-12, "{max}: [{lo}, {hi}] vs data [{dmin}, {dmax}]");
            if zero_based {
                assert_eq!(lo, 0.0, "{max}");
            }
            // The top has at most two significant digits (a 1-2-5 step multiple), and is not far above the data.
            let digits = hi / 10f64.powf(hi.log10().floor() - 1.0);
            assert!((digits - digits.round()).abs() < 1e-6, "{max}: {hi} is not a round number");
            assert!(hi - dmax * 1.04 < 0.3 * (hi - lo), "{max}: {hi} leaves too much room above {dmax}");
            // The evenly spaced ticks of the Analyze plots span the data too (first at the bottom, last at the top).
            let (even, _) = ticks::even_ticks(lo, hi, 5);
            assert!(even.first().is_some_and(|v| *v <= dmin) && even.last().is_some_and(|v| *v >= dmax), "{max}: {even:?}");
            // So do the 1-2-5 ticks: one at or above the maximum would need the range to reach a tick, and the range does.
            assert!(ticks::nice_ticks(lo, hi, 5).last().is_some_and(|v| *v >= dmax * 0.7), "{max}");
        }
    }
    // The 619 m case of the Simulate altitude plot: 0 – 700, the peak well inside.
    let alt = Series::new("alt", vec![(0.0, 0.0), (10.0, 619.0), (20.0, 0.0)]);
    assert_eq!(Panel::new("Altitude", "m").with(alt).zero_based().y_range(0.0, 20.0), (0.0, 700.0));
}

#[test]
fn reference_lines_widen_the_fit() {
    let p = Panel::new("Margin", "cal")
        .with(Series::new("m", vec![(0.0, 1.4), (1.0, 2.5)]))
        .hline(HLine::dashed(1.0, "min 1.0", SeriesColor::Ok))
        .hline(HLine::dashed(3.0, "over-stable 3.0", SeriesColor::Warn));
    let (lo, hi) = p.y_range(0.0, 1.0);
    assert!(lo < 1.0 && hi > 3.0);
}

#[test]
fn a_flat_series_still_has_a_range() {
    let p = Panel::new("Flat", "").with(Series::new("c", vec![(0.0, 5.0), (1.0, 5.0)]));
    let (lo, hi) = p.y_range(0.0, 1.0);
    assert!(lo < 5.0 && hi > 5.0);
    let (lo, hi) = Panel::new("Empty", "").y_range(0.0, 1.0);
    assert_eq!((lo, hi), (0.0, 1.0));
}

#[test]
fn a_right_axis_fits_its_own_range_and_leaves_the_left_alone() {
    let speed = Series::new("speed", (0..=10).map(|i| (f64::from(i), 50.0 * f64::from(i))).collect());
    let axis = RightAxis::new("Speed", "m/s").with(speed);
    let (lo, hi) = axis.y_range(0.0, 10.0);
    assert!(lo <= 0.0 && hi >= 500.0, "{lo}..{hi}");
    let left = Panel::new("Alt", "m").with(ramp());
    assert_eq!(left.clone().right(axis).y_range(0.0, 10.0), left.y_range(0.0, 10.0));
}

fn stacked() -> Panel {
    let xs = [0.0, 1.0, 2.0];
    Panel::new("Cd", "")
        .with(Series::new("skin", xs.iter().map(|&x| (x, 0.2)).collect()).color(SeriesColor::Series(1)).filled())
        .with(Series::new("base", xs.iter().map(|&x| (x, 0.1 + 0.1 * x)).collect()).color(SeriesColor::Series(3)).filled())
}

#[test]
fn stacked_layers_accumulate_bottom_first() {
    let p = stacked();
    let xs = p.stack_xs(0.0, 2.0);
    let layers = p.stack_layers(&xs);
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].1[1], (1.0, 0.0, 0.2));
    let (_, lo, hi) = layers[1].1[2];
    assert!((lo - 0.2).abs() < 1e-12 && (hi - 0.5).abs() < 1e-12);
    assert!((p.stack_total_at(1.5).unwrap() - 0.45).abs() < 1e-12);
    // Stacked panels are zero-based with headroom only above the total.
    let (lo, hi) = p.y_range(0.0, 2.0);
    assert_eq!(lo, 0.0);
    assert!((0.5 * 1.04..=0.6 + 1e-9).contains(&hi), "{hi}");
}

#[test]
fn zoom_stack_push_pop_reset() {
    let mut s = PlotState::new((0.0, 96.0));
    assert_eq!(s.window(), (0.0, 96.0));
    assert_eq!(s.depth(), 1);
    // Enter with no band does nothing.
    s.update(PlotMessage::ZoomIn);
    assert_eq!(s.depth(), 1);

    s.update(PlotMessage::Band(Some((30.0, 0.0))));
    assert_eq!(s.band(), Some((0.0, 30.0)));
    s.update(PlotMessage::ZoomIn);
    assert_eq!(s.window(), (0.0, 30.0));
    assert_eq!(s.band(), None, "the band clears so another can be dragged straight away");

    s.update(PlotMessage::Band(Some((2.1, 4.8))));
    s.update(PlotMessage::ZoomIn);
    assert_eq!(s.levels(), &[(0.0, 96.0), (0.0, 30.0), (2.1, 4.8)]);

    // Esc steps back one level at a time.
    s.update(PlotMessage::Back);
    assert_eq!(s.window(), (0.0, 30.0));
    s.update(PlotMessage::Back);
    assert_eq!(s.window(), (0.0, 96.0));
    s.update(PlotMessage::Back);
    assert_eq!(s.depth(), 1);

    // Reset (Shift+Esc / double-click) goes straight to the top.
    s.update(PlotMessage::Band(Some((1.0, 5.0))));
    s.update(PlotMessage::ZoomIn);
    s.update(PlotMessage::Band(Some((2.0, 3.0))));
    s.update(PlotMessage::ZoomIn);
    s.update(PlotMessage::Reset);
    assert_eq!((s.depth(), s.band()), (1, None));
}

#[test]
fn zoom_to_pushes_a_clamped_level_that_esc_pops() {
    let mut s = PlotState::new((0.0, 96.0));
    s.update(PlotMessage::ZoomTo((-1.0, 5.0)));
    assert_eq!(s.levels(), &[(0.0, 96.0), (0.0, 6.0)]);
    s.update(PlotMessage::Back);
    assert_eq!(s.depth(), 1);
    // A range as wide as the full one adds no level.
    s.update(PlotMessage::ZoomTo((-10.0, 200.0)));
    assert_eq!(s.depth(), 1);
}

#[test]
fn esc_clears_the_band_before_popping() {
    let mut s = PlotState::new((0.0, 24.0));
    s.update(PlotMessage::Band(Some((2.0, 10.0))));
    s.update(PlotMessage::ZoomIn);
    s.update(PlotMessage::Band(Some((3.0, 4.0))));
    s.update(PlotMessage::Back);
    assert_eq!((s.depth(), s.band()), (2, None));
    s.update(PlotMessage::Back);
    assert_eq!(s.depth(), 1);
}

#[test]
fn bands_stay_inside_the_window_and_tiny_ones_vanish() {
    let mut s = PlotState::new((0.0, 10.0));
    s.update(PlotMessage::Band(Some((-5.0, 4.0))));
    assert_eq!(s.band(), Some((0.0, 4.0)));
    s.update(PlotMessage::Band(Some((20.0, 30.0))));
    assert_eq!(s.band(), None);
    s.update(PlotMessage::Band(Some((5.0, 5.0))));
    assert_eq!(s.band(), None);
}

#[test]
fn jump_goes_to_a_breadcrumb_level() {
    let mut s = PlotState::new((0.0, 24.0));
    for band in [(2.0, 20.0), (4.0, 10.0), (5.0, 6.0)] {
        s.update(PlotMessage::Band(Some(band)));
        s.update(PlotMessage::ZoomIn);
    }
    assert_eq!(s.depth(), 4);
    s.update(PlotMessage::Jump(1));
    assert_eq!(s.levels(), &[(0.0, 24.0), (2.0, 20.0)]);
    s.update(PlotMessage::Jump(9));
    assert_eq!(s.depth(), 2, "a stale crumb index is ignored");
    s.update(PlotMessage::Jump(0));
    assert_eq!(s.depth(), 1);
}

#[test]
fn wheel_and_pan_modify_the_current_level() {
    let mut s = PlotState::new((0.0, 100.0));
    // From the full range a wheel zoom pushes a level, so Esc returns to full.
    s.update(PlotMessage::Window((10.0, 60.0)));
    assert_eq!(s.levels(), &[(0.0, 100.0), (10.0, 60.0)]);
    // Further wheel/pan edits that level without growing the stack.
    s.update(PlotMessage::Window((20.0, 70.0)));
    assert_eq!(s.levels(), &[(0.0, 100.0), (20.0, 70.0)]);
    // Panning past the end slides the window back inside, keeping its width.
    s.update(PlotMessage::Window((80.0, 130.0)));
    assert_eq!(s.window(), (50.0, 100.0));
    // Zooming all the way out returns to level 0.
    s.update(PlotMessage::Window((-10.0, 120.0)));
    assert_eq!(s.depth(), 1);
}

#[test]
fn pinch_pushes_one_level_on_release() {
    let mut s = PlotState::new((0.0, 100.0));
    s.update(PlotMessage::Window((10.0, 60.0)));
    // A pinch (Cmd/Ctrl + scroll) edits a fresh level on top of the current one, however many events it takes ...
    s.update(PlotMessage::Pinch((20.0, 50.0)));
    s.update(PlotMessage::Pinch((25.0, 45.0)));
    assert_eq!(s.levels(), &[(0.0, 100.0), (10.0, 60.0), (25.0, 45.0)]);
    s.update(PlotMessage::PinchEnd);
    // ... and Esc pops exactly that one.
    s.update(PlotMessage::Back);
    assert_eq!(s.levels(), &[(0.0, 100.0), (10.0, 60.0)]);
    // A pinch that ends where it started adds nothing; one that zooms out to the full range returns to level 0.
    s.update(PlotMessage::Pinch((10.0, 60.0)));
    s.update(PlotMessage::PinchEnd);
    assert_eq!(s.depth(), 2);
    s.update(PlotMessage::Pinch((0.0, 100.0)));
    s.update(PlotMessage::PinchEnd);
    assert_eq!(s.depth(), 1);
}

#[test]
fn reset_returns_to_the_full_range_from_any_depth() {
    let mut s = PlotState::new((0.0, 100.0));
    s.update(PlotMessage::Band(Some((10.0, 60.0))));
    s.update(PlotMessage::ZoomIn);
    s.update(PlotMessage::Band(Some((20.0, 30.0))));
    s.update(PlotMessage::ZoomIn);
    s.update(PlotMessage::Band(Some((22.0, 24.0))));
    s.update(PlotMessage::Reset);
    assert_eq!((s.depth(), s.band(), s.window()), (1, None, (0.0, 100.0)));
}

#[test]
fn set_full_resets_only_when_the_range_changes() {
    let mut s = PlotState::new((0.0, 10.0));
    s.update(PlotMessage::Band(Some((1.0, 2.0))));
    s.update(PlotMessage::ZoomIn);
    s.set_hover(Some(1.5));
    s.set_full((0.0, 10.0));
    assert_eq!(s.depth(), 2);
    s.set_full((0.0, 20.0));
    assert_eq!((s.depth(), s.window(), s.hover_x()), (1, (0.0, 20.0), Some(1.5)));
}

#[test]
fn hover_is_reported_and_cleared() {
    let mut s = PlotState::new((0.0, 10.0));
    s.update(PlotMessage::Hover(Some(4.2)));
    assert_eq!(s.hover_x(), Some(4.2));
    s.update(PlotMessage::Hover(Some(f64::NAN)));
    assert_eq!(s.hover_x(), None);
}

#[test]
fn axis_formats_match_the_design() {
    let t = Axis::time();
    assert_eq!(t.format(4.2), "4.20 s");
    assert_eq!(t.format_range(0.0, 96.0), "0 – 96 s");
    assert_eq!(t.format_range(2.1, 4.8), "2.10 – 4.80 s");
    assert_eq!(t.format_range(3.0, 3.4), "3.00 – 3.40 s");
    assert_eq!(t.format_range(0.0, 60.7), "0.0 – 60.7 s");
    assert_eq!(t.format_width(2.7), "2.70 s");
    let m = Axis::mach();
    assert_eq!(m.format(1.1), "M 1.10");
    assert_eq!(m.format_range(0.1, 3.0), "Mach 0.10 – 3.00");
}

#[test]
fn extent_comes_from_the_data_unless_overridden() {
    let mut g = PlotGroup::new(Axis::time())
        .panel(Panel::new("A", "m").with(ramp()))
        .panel(Panel::new("B", "m").with(Series::new("b", vec![(-1.0, 0.0), (12.0, 1.0)])));
    assert_eq!(g.x_extent(), (-1.0, 12.0));
    g.x_range = Some((0.0, 96.0));
    assert_eq!(g.x_extent(), (0.0, 96.0));
    assert_eq!(PlotGroup::new(Axis::time()).x_extent(), (0.0, 1.0));
}

#[test]
fn series_colours_clamp_into_the_four_slots() {
    let t = &tokens::DARK;
    assert_eq!(SeriesColor::Series(1).resolve(t), t.series_1);
    assert_eq!(SeriesColor::Series(4).resolve(t), t.series_4);
    assert_eq!(SeriesColor::Series(9).resolve(t), t.series_4);
    assert_eq!(SeriesColor::Series(0).resolve(t), t.series_1);
}

#[test]
fn the_ramp_runs_through_the_four_slots_in_order() {
    let t = &tokens::DARK;
    assert_eq!(SeriesColor::Ramp(0, 6).resolve(t), t.series_1);
    assert_eq!(SeriesColor::Ramp(5, 6).resolve(t), t.series_4);
    assert_eq!(SeriesColor::Ramp(1, 4).resolve(t), t.series_2);
    assert_eq!(SeriesColor::Ramp(0, 1).resolve(t), t.series_1);
    assert_eq!(SeriesColor::Ramp(9, 6).resolve(t), t.series_4, "past the end clamps");
    let (a, b) = (SeriesColor::Ramp(1, 6).resolve(t), SeriesColor::Ramp(2, 6).resolve(t));
    assert_ne!(a, b);
}

#[test]
fn series_colours_keep_clear_of_the_accent_and_status_colours() {
    let apart = |a: iced::Color, b: iced::Color| {
        let d = |x: f32, y: f32| ((x - y) * 255.0).powi(2);
        (d(a.r, b.r) + d(a.g, b.g) + d(a.b, b.b)).sqrt() >= 70.0
    };
    for t in [&tokens::DARK, &tokens::LIGHT] {
        for series in [t.series_1, t.series_2, t.series_3, t.series_4] {
            for reserved in [t.accent, t.ok, t.warn, t.err, t.cp] {
                assert!(apart(reserved, series), "series {series:?} too close to {reserved:?}");
            }
        }
    }
}
