#[test]
fn apogee_label_is_always_placed_and_labels_never_overlap() {
    // Rail exit, burnout and apogee within a few pixels of each other, the apogee (accent) in the middle.
    let wants = [
        LabelWant { px: 10.0, width: 80.0, accent: false },
        LabelWant { px: 18.0, width: 70.0, accent: false },
        LabelWant { px: 26.0, width: 70.0, accent: true },
        LabelWant { px: 400.0, width: 90.0, accent: false },
    ];
    let placed = place_event_labels(&wants, 0.0, 500.0);
    assert!(placed[2].is_some(), "the apogee label must always be drawn");
    let rects: Vec<(usize, f32, f32)> = placed.iter().zip(&wants).filter_map(|(p, w)| p.map(|(s, r)| (r, s, s + w.width))).collect();
    for (i, a) in rects.iter().enumerate() {
        assert!(a.1 >= 0.0 && a.2 <= 500.0, "{a:?} leaves the strip");
        for b in &rects[i + 1..] {
            assert!(a.0 != b.0 || a.2 <= b.1 || b.2 <= a.1, "{a:?} overlaps {b:?}");
        }
    }
}

use super::*;
use crate::widgets::plot::{Axis, EventMark, Series};

fn group() -> PlotGroup {
    let pts: Vec<_> = (0..=100).map(|i| (i as f64, i as f64)).collect();
    let mut g =
        PlotGroup::new(Axis::time()).panel(Panel::new("A", "m").with(Series::new("a", pts.clone()))).panel(Panel::new("B", "m").with(Series::new("b", pts)));
    g.events.push(EventMark::new(50.0, "Apogee"));
    g
}

#[test]
fn hover_tags_keep_clear_of_the_panel_title() {
    let plot = Rectangle::new(Point::new(54.0, 100.0), Size::new(600.0, 160.0));
    let panel = Panel::new("Static margin", "cal");
    let avoid = PanelHeader::new(&panel, plot, false, true).unwrap().occupied();
    let w = 120.0;
    // A point high in the panel near the left edge: above-right would sit on the title.
    for at in [Point::new(70.0, 125.0), Point::new(100.0, 118.0), Point::new(200.0, 110.0), Point::new(60.0, 101.0)] {
        let o = tag_position(plot, Some(avoid), at, w).unwrap();
        let tag = Rectangle::new(o, Size::new(w, TAG_H));
        assert!(!tag.intersects(&avoid), "tag {tag:?} over title {avoid:?} for {at:?}");
        assert!(o.y >= plot.y && o.y + TAG_H <= plot.y + plot.height && o.x >= plot.x && o.x + w <= plot.x + plot.width);
    }
    // Away from the title the tag is above-right of the point, as before.
    let o = tag_position(plot, Some(avoid), Point::new(300.0, 200.0), w).unwrap();
    assert_eq!((o.x, o.y), (310.0, 172.0));
}

#[test]
fn panel_titles_reclaim_idle_space_and_only_visible_controls_accept_presses() {
    use crate::widgets::plot::{LegendItem, SeriesColor};
    let panel = Panel::new("Dynamic pressure during the first phase", "Pa").editable(PanelEditor {
        can_add_right: true,
        can_add: true,
        can_remove: true,
        legend: ["Dynamic pressure during the first phase", "A second pressure source"]
            .map(|name| LegendItem { text: name.into(), style: LineStyle::Solid, color: SeriesColor::Ink })
            .to_vec(),
        ..PanelEditor::default()
    });
    let g = PlotGroup::new(Axis::time()).panel(panel);
    let s = PlotState::new((0.0, 100.0));
    let v = PlotView::new(&g, &s);
    let panel = &g.panels[0];
    let layout = v.layout(Size::new(GUTTER + PAD_R + 359.0, 260.0));
    let plot = layout.plots[0];
    let idle = v.header(panel, plot, None, true).unwrap();
    let hovered = v.header(panel, plot, Some(plot.center()), true).unwrap();
    assert!(idle.chips().all(|c| c.action == PanelAction::Pick));
    assert!(idle.title.width > hovered.title.width, "idle controls must not shorten the title");
    let title = panel_title(panel);
    assert_eq!(idle.title_text(&title), title.as_str());
    assert!(hovered.title_text(&title).ends_with('…'));
    let chip = hovered.chips().find(|c| c.action == PanelAction::AddRight).unwrap();
    let at = chip.rect.center();
    let mut interaction = Interaction::default();
    let (message, _, status) = v.press(&mut interaction, &layout, at).unwrap().into_inner();
    assert!(matches!(message, Some(PlotMessage::Panel(0, PanelAction::AddRight, rect)) if rect == chip.rect));
    assert_eq!(status, iced::event::Status::Captured);
    assert!(interaction.drag.is_none(), "pressing a visible control must not start a band");

    let narrow = v.layout(Size::new(GUTTER + PAD_R + 195.0, 260.0));
    let plot = narrow.plots[0];
    let header = v.header(panel, plot, Some(plot.center()), true).unwrap();
    let band = Rectangle::new(Point::new(plot.x, plot.y - PANEL_TOP), Size::new(plot.width, plot.height + PANEL_TOP));
    assert!(header.chips().all(|c| c.action != PanelAction::AddRight && c.rect.is_within(&band)));
    // The old right-axis hit box extended into the gutter at this width.
    let gutter = Point::new(plot.x - 8.0, header.title.center().y);
    assert!(v.press(&mut interaction, &narrow, gutter).is_none());
    let free = Point::new(header.title.x + header.title.width + 1.0, header.title.center().y);
    assert!(v.press(&mut interaction, &narrow, free).is_some());
    assert!(matches!(interaction.drag, Some(Drag::Band { .. })), "blank header space must still start a band");
}

#[test]
fn compact_readouts_keep_clear_of_the_folded_legend_and_editor_controls() {
    use crate::widgets::plot::{LegendItem, SeriesColor};
    let panel = Panel::new("Speed", "m/s").editable(PanelEditor {
        legend: ["Very long primary source", "Very long secondary source"]
            .map(|name| LegendItem { text: name.into(), style: LineStyle::Solid, color: SeriesColor::Ink })
            .to_vec(),
        ..PanelEditor::default()
    });
    let plot = Rectangle::new(Point::new(54.0, 36.0), Size::new(200.0, 86.0));
    let header = PanelHeader::new(&panel, plot, true, true).unwrap();
    let badge = Point::new(header.title.x + header.title.width + 16.0, header.title.center().y);
    assert!(header.has_popup_at(badge), "the folded sources must remain discoverable next to the title");
    assert!(header.chips().all(|chip| !chip.rect.contains(badge)), "the legend must not overlap an editing control");
    let avoid = header.occupied();
    let at = Point::new(plot.x + 4.0, plot.y + 3.0);
    let tag_w = 180.0;
    let tag = Rectangle::new(tag_position(plot, Some(avoid), at, tag_w).unwrap(), Size::new(tag_w, TAG_H));
    assert!(tag.is_within(&plot) && !tag.intersects(&avoid));
    let size = Size::new(plot.width, 54.0);
    let readout = Rectangle::new(readout_position(plot, Some(avoid), at.x, size).unwrap(), size);
    assert!(readout.is_within(&plot) && !readout.intersects(&avoid));
    let short = Rectangle { height: TAG_H + 1.0, ..plot };
    let short_tag = Rectangle::new(tag_position(short, Some(avoid), at, tag_w).unwrap(), Size::new(tag_w, TAG_H));
    assert!(short_tag.is_within(&short) && !short_tag.intersects(&avoid));
}

#[test]
fn stacked_labels_never_overlap_and_stay_inside() {
    // Three lines ending at (nearly) one height, one of them near the bottom edge.
    let mut ys = vec![100.0, 101.0, 100.5, 199.0];
    let order = spread(&mut ys, 14.0, 10.0, 200.0);
    assert_eq!(order.len(), 4);
    for w in ys.windows(2) {
        assert!(w[1] - w[0] >= 14.0 - 1e-4, "{ys:?}");
    }
    assert!(ys[0] >= 10.0 && ys[3] <= 200.0, "{ys:?}");
    // Order of entry is kept for equal-ish heights (sorted by height).
    assert_eq!(order[0], 0);
    // A pile at the very bottom is pushed up, not out.
    let mut ys = vec![199.0; 5];
    spread(&mut ys, 14.0, 10.0, 200.0);
    assert!(ys[4] <= 200.0 && ys.windows(2).all(|w| w[1] - w[0] >= 14.0 - 1e-4), "{ys:?}");
}

#[test]
fn legend_folds_what_does_not_fit_into_a_count_and_headroom_clears_the_header() {
    let widths = [60.0, 60.0, 60.0];
    assert_eq!(legend_fit(widths.into_iter(), 500.0, 30.0), Some((3, 204.0)));
    // Two fit with room for `+N`; all three do not. At 20px not even the count fits.
    assert_eq!(legend_fit(widths.into_iter(), 180.0, 30.0), Some((2, 174.0)));
    assert_eq!(legend_fit(widths.into_iter(), 20.0, 30.0), None);
    // A tall plot is widened so its top data value falls below the header strip; a short one is left alone.
    let (lo, hi) = below_header((0.0, 100.0), 200.0, true);
    let head_frac = f64::from(CHIP_H + 4.0) / 200.0;
    assert_eq!(lo, 0.0);
    assert!((100.0 / hi - (1.0 - head_frac)).abs() < 1e-6, "{hi}");
    assert_eq!(below_header((0.0, 100.0), 60.0, true), (0.0, 100.0));
    assert_eq!(below_header((0.0, 100.0), 200.0, false), (0.0, 100.0));
}

#[test]
fn long_margin_labels_are_cut_with_an_ellipsis() {
    assert_eq!(ellipsize("M1939W", 100.0, 11.0), "M1939W");
    let cut = ellipsize("N1000W → O5500X-PS", 60.0, 11.0);
    assert!(cut.ends_with('…') && cut.chars().count() < 18, "{cut}");
}

#[test]
fn x_mapping_round_trips_and_follows_the_window() {
    let g = group();
    let mut s = PlotState::new((0.0, 100.0));
    let size = Size::new(800.0, 400.0);
    let l = Layout::new(size, &g, &s);
    assert!((l.px(0.0) - GUTTER).abs() < 1e-4);
    assert!((l.px(100.0) - (800.0 - PAD_R)).abs() < 1e-3);
    assert!((l.x_at(l.px(37.5)) - 37.5).abs() < 1e-4);
    s.update(PlotMessage::Band(Some((20.0, 30.0))));
    s.update(PlotMessage::ZoomIn);
    let l = Layout::new(size, &g, &s);
    assert!((l.px(20.0) - GUTTER).abs() < 1e-4);
    assert!((l.px(30.0) - (800.0 - PAD_R)).abs() < 1e-3);
    // The strip keeps mapping the full range.
    assert!((l.strip_px(0.0) - GUTTER).abs() < 1e-4);
    assert!((l.strip_x_at(l.strip_px(70.0)) - 70.0).abs() < 1e-4);
}

#[test]
fn panels_split_the_height_by_weight_and_stay_inside() {
    let mut g = group();
    g.panels[1].weight = 3.0;
    let l = Layout::new(Size::new(800.0, 400.0), &g, &PlotState::new((0.0, 100.0)));
    assert_eq!(l.plots.len(), 2);
    assert!(l.plots[1].height > 2.0 * l.plots[0].height);
    let last = l.plots[1];
    assert!(last.y + last.height + TICK_H <= 400.0);
    assert!(l.plots[0].y + l.plots[0].height < l.plots[1].y);
}

#[test]
fn the_strip_shows_for_timelines_and_when_zoomed() {
    let mut g = group();
    let mut s = PlotState::new((0.0, 100.0));
    assert!(Layout::new(Size::new(800.0, 400.0), &g, &s).strip.is_none());
    s.update(PlotMessage::Window((10.0, 20.0)));
    let l = Layout::new(Size::new(800.0, 400.0), &g, &s);
    assert!(matches!(l.strip, Some((_, StripKind::Mini))));
    assert!(l.plots[0].y > STRIP_MINI_H);
    g.timeline = true;
    let l = Layout::new(Size::new(800.0, 400.0), &g, &PlotState::new((0.0, 100.0)));
    assert!(matches!(l.strip, Some((_, StripKind::Timeline))));
}

#[test]
fn thin_rows_sit_under_the_events_strip_and_push_the_plots_down() {
    let mut g = group();
    g.timeline = true;
    let s = PlotState::new((0.0, 100.0));
    let plain = Layout::new(Size::new(800.0, 400.0), &g, &s);
    assert!(plain.rows.is_none());
    g.rows.push(super::super::StripRow {
        name: "Booster".into(),
        from: 10.0,
        to: 60.0,
        color: super::super::SeriesColor::Muted,
        phases: Vec::new(),
        events: Vec::new(),
    });
    let l = Layout::new(Size::new(800.0, 400.0), &g, &s);
    let (strip, _) = l.strip.unwrap();
    let rows = l.rows.expect("a row under the strip");
    assert_eq!((rows.y, rows.height), (strip.y + strip.height, STRIP_ROW_H));
    assert!((l.plots[0].y - plain.plots[0].y - STRIP_ROW_H).abs() < 1e-3);
    // Without a timeline (a Mach axis, say) the rows are not drawn and take no room.
    g.timeline = false;
    assert!(Layout::new(Size::new(800.0, 400.0), &g, &s).rows.is_none());
}

#[test]
fn shift_snaps_to_events_within_six_pixels() {
    let g = group();
    let s = PlotState::new((0.0, 100.0));
    let v = PlotView::new(&g, &s);
    let l = Layout::new(Size::new(800.0, 400.0), &g, &s);
    let near = l.x_at(l.px(50.0) + 5.0);
    let far = l.x_at(l.px(50.0) + 9.0);
    assert_eq!(v.snap(&l, true, near), 50.0);
    assert_eq!(v.snap(&l, true, far), far);
    assert_eq!(v.snap(&l, false, near), near);
}

#[test]
fn decimation_keeps_peaks_and_passes_sparse_series() {
    let sparse: Vec<_> = (0..10).map(|i| (i as f64, 0.0)).collect();
    assert_eq!(decimate(sparse.clone(), 0.0, 9.0, 100), sparse);
    // 10 000 samples with one spike into 50 columns: far fewer points, the spike survives.
    let mut dense: Vec<_> = (0..10_000).map(|i| (i as f64, 0.0)).collect();
    dense[5_003].1 = 99.0;
    let d = decimate(dense, 0.0, 9_999.0, 50);
    assert!(d.len() <= 50 * 4);
    assert!(d.iter().any(|p| p.1 == 99.0));
    assert!(d.windows(2).all(|w| w[0].0 <= w[1].0));
}

#[test]
fn unit_suffix_skips_descriptions() {
    assert_eq!(unit_suffix(&Panel::new("A", "m/s")), " m/s");
    assert_eq!(unit_suffix(&Panel::new("A", "")), "");
    assert_eq!(unit_suffix(&Panel::new("A", "mm from tip")), "");
    assert_eq!(unit_suffix(&Panel::new("A", "mm from tip").value_unit("mm")), " mm");
}

fn tag_wants(pxs: &[f32]) -> Vec<TagWant> {
    pxs.iter().map(|&p| (p, 60.0, false)).collect()
}

#[test]
fn a_key_event_keeps_its_own_tag_and_the_others_fold_around_it() {
    // The apogee (key) is the last of three crowded lines: it still gets the top row; the two before it share a chip.
    let wants = [(2.0, 60.0, false), (14.0, 60.0, false), (40.0, 60.0, true)];
    let tags = layout_event_tags(&wants, 0.0, 800.0, 2);
    let key = tags.iter().find(|t| t.members == vec![2]).expect("the key event has a tag of its own");
    assert_eq!((key.row, key.x, key.w), (0, 40.0, 60.0));
    let chip = tags.iter().find(|t| t.members.len() > 1).expect("the other two fold");
    assert_eq!((chip.members.clone(), chip.w), (vec![0, 1], COUNT_CHIP_W));
    assert_eq!(tags.len(), 2);
}

#[test]
fn event_tags_never_overlap_and_every_event_is_in_exactly_one() {
    // Rail exit, burnout and apogee a few pixels apart at the start of the row; three more far right, one at the very edge.
    let wants = tag_wants(&[2.0, 14.0, 40.0, 300.0, 700.0, 799.0]);
    let tags = layout_event_tags(&wants, 0.0, 800.0, 1);
    let mut seen: Vec<usize> = tags.iter().flat_map(|t| t.members.clone()).collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..wants.len()).collect::<Vec<_>>());
    for (i, a) in tags.iter().enumerate() {
        assert!(a.x >= 0.0 && a.x + a.w <= 800.0, "{a:?} leaves the row");
        for b in &tags[i + 1..] {
            assert!(a.x + a.w + TAG_GAP <= b.x || b.x + b.w + TAG_GAP <= a.x, "{a:?} overlaps {b:?}");
        }
    }
    // In one row the second event cannot sit beside the first: the two become a count chip at the first line, which is narrow
    // enough for the third to fit after it; at the edge the last folds into its neighbour.
    assert_eq!(tags[0].members, vec![0, 1]);
    assert_eq!((tags[0].x, tags[0].w), (2.0, COUNT_CHIP_W));
    assert_eq!(tags[1].members, vec![2]);
    assert_eq!(tags.last().map(|t| t.members.clone()), Some(vec![4, 5]));
    assert_eq!(tags.len(), 4);
}

#[test]
fn a_second_row_staggers_close_tags_before_any_collapse() {
    let wants = tag_wants(&[2.0, 14.0, 40.0, 300.0, 700.0, 799.0]);
    let tags = layout_event_tags(&wants, 0.0, 800.0, 2);
    let mut seen: Vec<usize> = tags.iter().flat_map(|t| t.members.clone()).collect();
    seen.sort_unstable();
    assert_eq!(seen, (0..wants.len()).collect::<Vec<_>>());
    for (i, a) in tags.iter().enumerate() {
        assert!(a.x >= 0.0 && a.x + a.w <= 800.0, "{a:?} leaves the row");
        for b in tags[i + 1..].iter().filter(|b| b.row == a.row) {
            assert!(a.x + a.w + TAG_GAP <= b.x || b.x + b.w + TAG_GAP <= a.x, "{a:?} overlaps {b:?}");
        }
    }
    // The second event drops to row 1; the third fits neither row and folds into it; the last one flips to row 1 at the edge.
    assert_eq!((tags[0].members.clone(), tags[0].row), (vec![0], 0));
    assert_eq!((tags[1].members.clone(), tags[1].row), (vec![1, 2], 1));
    assert_eq!(tags.len(), 5);
    assert_eq!((tags[4].members.clone(), tags[4].row, tags[4].x), (vec![5], 1, 739.0));
}

#[test]
fn spread_out_tags_stay_single_and_the_last_flips_left_at_the_edge() {
    let tags = layout_event_tags(&tag_wants(&[100.0, 400.0, 790.0]), 0.0, 800.0, 2);
    assert!(tags.iter().all(|t| t.members.len() == 1));
    assert_eq!(tags[0].x, 100.0);
    // 790 + 60 would leave the row: the tag sits left of its line.
    assert_eq!(tags[2].x, 730.0);
}

#[test]
fn nearest_line_picks_the_closest_within_reach() {
    let pxs = [100.0, 104.0, 300.0];
    assert_eq!(nearest_line(&pxs, 102.5, 4.0), Some(1));
    assert_eq!(nearest_line(&pxs, 99.0, 4.0), Some(0));
    assert_eq!(nearest_line(&pxs, 200.0, 4.0), None);
    assert_eq!(nearest_line(&[], 1.0, 4.0), None);
}

#[test]
fn hovering_a_line_a_tag_or_a_strip_tick_finds_the_event() {
    let mut g = group();
    g.events.push(EventMark::new(20.0, "Burnout").role(crate::widgets::plot::EventRole::Burnout));
    g.phases.push(crate::widgets::plot::Phase { from: 0.0, to: 20.0, color: crate::widgets::plot::SeriesColor::Propulsion });
    g.timeline = true;
    let s = PlotState::new((0.0, 100.0));
    let v = PlotView::new(&g, &s);
    let l = Layout::new(Size::new(800.0, 500.0), &g, &s);
    let (first, last) = l.plots_span().unwrap();
    // On a line in the lowest panel (the apogee, index 0), and 3 px off it; 9 px off finds nothing.
    let x = crisp(l.px(50.0));
    let y = last - 10.0;
    assert_eq!(v.hot_events(&l, Point::new(x, y)), vec![0]);
    assert_eq!(v.hot_events(&l, Point::new(x + 3.0, y)), vec![0]);
    assert!(v.hot_events(&l, Point::new(x + 9.0, y)).is_empty());
    // On the tag over the first panel, a few px right of the line.
    let tag = v.tag_boxes(&l).into_iter().find(|(e, _)| e == &vec![0]).unwrap().1;
    assert!(tag.y + tag.height <= first && tag.y >= l.top);
    assert_eq!(v.hot_events(&l, Point::new(tag.x + tag.width - 2.0, tag.y + 3.0)), vec![0]);
    // On the strip's tick for the burnout, and over its label.
    let (strip, _) = l.strip.unwrap();
    let tick = Point::new(crisp(l.strip_px(20.0)), strip.y + 20.0);
    assert_eq!(v.hot_events(&l, tick), vec![1]);
    let label = v.strip_labels(&l, strip).into_iter().find(|s| s.event == 1).unwrap();
    let (start, row) = label.at.unwrap();
    let over = Point::new(start + 2.0, if row == 0 { strip.y + 5.0 } else { strip.y + 34.0 });
    assert_eq!(v.hot_events(&l, over), vec![1]);
    // Elsewhere on the strip, nothing.
    assert!(v.hot_events(&l, Point::new(l.x0 + 600.0, strip.y + 20.0)).is_empty());
}

#[test]
fn the_tag_row_exists_only_with_events_and_the_tooltip_names_the_event() {
    let mut g = group();
    let s = PlotState::new((0.0, 100.0));
    let with = Layout::new(Size::new(800.0, 400.0), &g, &s);
    assert_eq!(with.tag_row().map(|r| r.height), Some(2.0 + TAG_ROW_PITCH));
    g.events[0] = EventMark::new(50.0, "Apogee").role(crate::widgets::plot::EventRole::Apogee).detail("629 m");
    assert_eq!(event_tip(&g, 0), "Apogee · 50.00 s · 629 m");
    g.events.clear();
    let without = Layout::new(Size::new(800.0, 400.0), &g, &s);
    assert!(without.tag_row().is_none());
    assert_eq!(without.plots[0].y, PANEL_TOP);
    assert_eq!(tag_text("Drogue parachute"), "Drogue pa…");
    assert_eq!(tag_text("Apogee"), "Apogee");
}

#[test]
fn without_event_tags_the_plots_start_at_the_top_and_a_shared_axis_gives_its_room_to_the_plots() {
    let g = group();
    let s = PlotState::new((0.0, 100.0));
    let size = Size::new(800.0, 400.0);
    assert!(Layout::with(size, &g, &s, Opts { tags: false, ..Opts::default() }).tag_row().is_none());
    assert_eq!(Layout::with(size, &g, &s, Opts { tags: false, ..Opts::default() }).plots[0].y, PANEL_TOP);
    // Tick labels only under the last of several panels: the upper panels are taller by the room the labels would take.
    let (plain, shared) = (Layout::with(size, &g, &s, Opts::default()), Layout::with(size, &g, &s, Opts { shared_x: true, ..Opts::default() }));
    assert!(shared.plots[0].height > plain.plots[0].height);
    assert_eq!(shared.plots[1].height, plain.plots[1].height);
}

#[test]
fn a_count_chip_lists_its_events_and_a_click_zooms_to_all_of_them_one_esc_back() {
    use crate::widgets::plot::EventRole;
    // Staging events crowded into the first seconds of a long flight, the apogee far from them.
    let mut g = group();
    g.events[0] = EventMark::new(50.0, "Apogee").role(EventRole::Apogee);
    for (x, name) in [(0.1, "Rail exit"), (1.0, "Burnout 1"), (1.05, "Separation 1"), (1.1, "Ignition 2"), (3.2, "Burnout 2"), (3.6, "Drogue")] {
        g.events.push(EventMark::new(x, name).role(EventRole::Other));
    }
    let s = PlotState::new((0.0, 100.0));
    let v = PlotView::new(&g, &s);
    let l = Layout::new(Size::new(800.0, 500.0), &g, &s);
    let tags = v.tag_boxes(&l);
    let (members, chip) = tags.iter().find(|(e, _)| e.len() > 1).cloned().expect("the crowded events fold into a count chip");
    let centre = Point::new(chip.x + chip.width / 2.0, chip.y + chip.height / 2.0);
    // Its hover lights (and the tooltip lists, with their times) every event it holds, in time order.
    assert_eq!(v.hot_events(&l, centre), members);
    assert!(members.windows(2).all(|w| g.events[w[0]].x <= g.events[w[1]].x));
    assert!(event_tip(&g, members[0]).contains(" s"));
    // A click zooms to a range holding every one of them; Esc steps back to the full range.
    let w = v.cluster_zoom(&l, centre).expect("a count chip zooms");
    let mut zoom = s.clone();
    zoom.update(PlotMessage::ZoomTo(w));
    let (w0, w1) = zoom.window();
    assert!(members.iter().all(|&i| g.events[i].x > w0 && g.events[i].x < w1), "{:?} not all in {:?}", members, zoom.window());
    assert!(w1 - w0 < 50.0, "the zoom is narrow: {:?}", zoom.window());
    zoom.update(PlotMessage::Back);
    assert_eq!(zoom.window(), (0.0, 100.0));
    // A single event's tag (the apogee) does not zoom.
    let (_, apogee) = tags.iter().find(|(e, _)| e == &vec![0]).cloned().expect("the apogee keeps its own tag");
    assert!(v.cluster_zoom(&l, Point::new(apogee.x + 3.0, apogee.y + 3.0)).is_none());
    // Nor does a chip of events at one instant (a burnout, separation and ignition in one step): no zoom would part them.
    let mut same = group();
    same.events[0] = EventMark::new(50.0, "Apogee").role(EventRole::Apogee);
    for name in ["Burnout 1", "Separation 1", "Ignition 2"] {
        same.events.push(EventMark::new(2.16, name));
    }
    let v = PlotView::new(&same, &s);
    let l = Layout::new(Size::new(800.0, 500.0), &same, &s);
    let (members, chip) = v.tag_boxes(&l).into_iter().find(|(e, _)| e.len() > 1).expect("the three fold");
    let centre = Point::new(chip.x + chip.width / 2.0, chip.y + chip.height / 2.0);
    assert_eq!(v.hot_events(&l, centre), members);
    assert!(v.cluster_zoom(&l, centre).is_none());
}

#[test]
fn a_cluster_window_keeps_a_margin_and_has_a_width_for_one_instant() {
    let (a, b) = cluster_window([2.0, 4.0, 3.0].into_iter(), (0.0, 100.0));
    assert!((a - 1.6).abs() < 1e-9 && (b - 4.4).abs() < 1e-9, "{a} {b}");
    let (a, b) = cluster_window([5.0, 5.0].into_iter(), (0.0, 100.0));
    assert!(a < 5.0 && b > 5.0 && (b - a - 2.8).abs() < 1e-9);
}
