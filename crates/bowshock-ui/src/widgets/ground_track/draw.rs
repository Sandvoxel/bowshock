//! Canvas drawing passes for [`GroundTrackView`]: rings, dispersion, pad, tracks, markers and tooltip.

use super::*;

struct DrawCtx<'a> {
    t: &'a Tokens,
    size: Size,
    xf: Xf,
    cased: bool,
}

impl DrawCtx<'_> {
    fn halo(&self, a: f32) -> Option<Color> {
        self.cased.then_some(Color { a, ..self.t.bg_200 })
    }

    fn color(&self, c: SeriesColor) -> Color {
        c.resolve(self.t)
    }
}

impl GroundTrackView<'_> {
    pub(super) fn draw_canvas(&self, st: &View, renderer: &Renderer, theme: &Theme, bounds: Rectangle, cursor: mouse::Cursor) -> Vec<Geometry> {
        let cx = DrawCtx { t: theme::tokens(theme), size: bounds.size(), xf: Xf::new(self.data, bounds.size(), st), cased: self.imagery.is_some() };
        let mut f = Frame::new(renderer, cx.size);
        // Over imagery the layer under the canvas has drawn the ground already, and every mark carries a halo of the ground colour.
        if !cx.cased {
            f.fill_rectangle(Point::ORIGIN, cx.size, cx.t.bg_200);
        }
        let pad = cx.xf.pad();
        let ring_items = self.draw_rings_and_axes(&mut f, &cx, pad);
        let field = self.data.field_label().filter(|_| self.marks.field_note);
        let mut reserved = corner_rects(cx.size, self.data.wind.filter(|_| self.marks.wind_note), field.as_deref(), self.data.speed().symbol);
        if self.data.wind.is_some() && !self.marks.wind_note {
            reserved.push(Rectangle::new(Point::ORIGIN, Size::new(60.0, 50.0)));
        }
        reserved.extend(pad_rects(pad));
        let samples = self.collect_track_samples(&cx.xf);
        let label_bounds = Size::new((cx.size.width - 10.0).max(0.0), cx.size.height);
        if self.marks.ring_labels {
            self.draw_ring_labels(&mut f, &cx, label_bounds, pad, &ring_items, &samples, &mut reserved);
        }
        self.draw_scatter_and_ellipses(&mut f, &cx);
        draw_pad(&mut f, &cx, pad);
        self.draw_tracks_and_markers(&mut f, &cx, bounds, cursor, label_bounds, &samples, &reserved);
        corner_marks(&mut f, cx.t, cx.size, self.data.wind, field.as_deref(), cx.xf.scale, &self.data.dist(), &self.data.speed(), cx.cased, self.marks);
        self.draw_hover_tooltip(&mut f, &cx, st, bounds, cursor);
        vec![f.into_geometry()]
    }

    fn draw_rings_and_axes(&self, f: &mut Frame, cx: &DrawCtx, pad: Point) -> Vec<(f32, String)> {
        // Axes through the pad and range rings, labelled along the clearest cardinal spoke (south first).
        let guide = if cx.cased { Color { a: 0.6, ..cx.t.ink_muted } } else { cx.t.line_100 };
        let faint = |f: &mut Frame, a: Point, b: Point| stroke_haloed(f, &Path::line(a, b), Stroke::default().with_color(guide).with_width(1.0), cx.halo(0.5));
        faint(f, Point::new(0.0, pad.y.floor() + 0.5), Point::new(cx.size.width, pad.y.floor() + 0.5));
        faint(f, Point::new(pad.x.floor() + 0.5, 0.0), Point::new(pad.x.floor() + 0.5, cx.size.height));
        let dist = self.data.dist();
        let spacing = ring_spacing(cx.xf.scale * dist.to_si as f32, RING_MIN_PX);
        let farthest = [(0.0, 0.0), (cx.size.width, 0.0), (0.0, cx.size.height), (cx.size.width, cx.size.height)]
            .iter()
            .map(|c| pad.distance(Point::new(c.0, c.1)))
            .fold(0.0f32, f32::max);
        let rings = ((f64::from(farthest / cx.xf.scale) / (spacing * dist.to_si)).ceil() as usize).min(60);
        let mut ring_items: Vec<(f32, String)> = Vec::with_capacity(rings);
        for k in 1..=rings {
            let r = (spacing * dist.to_si * k as f64) as f32 * cx.xf.scale;
            stroke_haloed(f, &Path::circle(pad, r), Stroke::default().with_color(guide).with_width(1.0), cx.halo(0.5));
            ring_items.push((r, format!("{} {}", fmt_m(spacing * k as f64), dist.symbol)));
        }
        // Field radius: the dashed circle; its name is in the bottom-left corner (`corner_marks`), clear of everything else.
        if let Some(radius) = self.data.field_radius {
            let r = radius as f32 * cx.xf.scale;
            stroke_haloed(
                f,
                &Path::circle(pad, r),
                Stroke {
                    line_dash: LineDash { segments: &[6.0, 4.0], offset: 0 },
                    ..Stroke::default().with_color(cx.t.warn).with_width(if cx.cased { 1.5 } else { 1.0 })
                },
                cx.halo(0.85),
            );
        }
        ring_items
    }

    fn collect_track_samples(&self, xf: &Xf) -> Vec<Point> {
        let mut samples: Vec<Point> = Vec::new();
        for track in &self.data.tracks {
            let screen: Vec<Point> = track.points.iter().map(|p| xf.to_screen(p.east, p.north)).collect();
            for pair in screen.windows(2) {
                let n = (pair[0].distance(pair[1]) / 2.0).ceil().max(1.0) as usize;
                samples.extend((0..n).map(|k| {
                    let u = k as f32 / n as f32;
                    Point::new(pair[0].x + (pair[1].x - pair[0].x) * u, pair[0].y + (pair[1].y - pair[0].y) * u)
                }));
            }
            samples.extend(screen.last().copied());
        }
        samples
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_ring_labels(
        &self,
        f: &mut Frame,
        cx: &DrawCtx,
        label_bounds: Size,
        pad: Point,
        ring_items: &[(f32, String)],
        samples: &[Point],
        reserved: &mut Vec<Rectangle>,
    ) {
        let mut obstacles = samples.to_vec();
        for track in &self.data.tracks {
            if let Some(l) = track.landing() {
                obstacles.push(cx.xf.to_screen(l.east, l.north));
            }
            obstacles.extend(track.scatter.iter().map(|&(e, n)| cx.xf.to_screen(e, n)));
            if let Some(e) = &track.ellipse {
                obstacles.extend((0..32).map(|k| {
                    let p = e.at(k as f64 / 32.0 * std::f64::consts::TAU);
                    cx.xf.to_screen(p.0, p.1)
                }));
            }
        }
        let (_, ring_labels) = place_ring_labels(label_bounds, pad, ring_items, &obstacles, reserved);
        for (rect, label) in &ring_labels {
            f.fill_rectangle(rect.position(), rect.size(), Color { a: if cx.cased { 0.9 } else { 0.85 }, ..cx.t.bg_200 });
            put(
                f,
                label,
                Point::new(rect.x + 2.0, rect.y + 1.0),
                if cx.cased { cx.t.ink_muted } else { cx.t.ink_faint },
                10.0,
                Alignment::Left,
                alignment::Vertical::Top,
            );
            reserved.push(*rect);
        }
    }

    fn draw_scatter_and_ellipses(&self, f: &mut Frame, cx: &DrawCtx) {
        // Dispersion: dots and the 95 % ellipse. A dropped stage's are fainter (hollow dots, a dotted lighter ellipse), so the
        // whole flight's cloud reads first where they overlap near the pad.
        for track in &self.data.tracks {
            let c = cx.color(track.color);
            let dropped = track.dropped.is_some();
            for s in &track.scatter {
                let at = cx.xf.to_screen(s.0, s.1);
                if dropped {
                    if let Some(h) = cx.halo(0.85) {
                        f.stroke(&Path::circle(at, 1.5), Stroke::default().with_color(h).with_width(0.75 + HALO_PX));
                    }
                    f.stroke(
                        &Path::circle(at, 1.5),
                        Stroke::default().with_color(Color { a: if cx.cased { 0.9 } else { 0.5 }, ..c }).with_width(if cx.cased { 1.25 } else { 0.75 }),
                    );
                } else if let Some(h) = cx.halo(0.85) {
                    f.fill(&Path::circle(at, 2.2 + HALO_PX / 2.0), h);
                    f.fill(&Path::circle(at, 2.2), Color { a: 0.95, ..c });
                } else {
                    f.fill(&Path::circle(at, 1.8), Color { a: 0.45, ..c });
                }
            }
            if let Some(e) = &track.ellipse {
                let path = Path::new(|b| {
                    for k in 0..=64 {
                        let p = e.at(k as f64 / 64.0 * std::f64::consts::TAU);
                        let at = cx.xf.to_screen(p.0, p.1);
                        if k == 0 {
                            b.move_to(at);
                        } else {
                            b.line_to(at);
                        }
                    }
                });
                // Over imagery a whole flight's ellipse is also tinted, so the area it encloses reads as one shape.
                if cx.cased && !dropped {
                    f.fill(&path, Color { a: 0.14, ..c });
                }
                let width = if cx.cased { 2.0 } else { 1.0 };
                let stroke = if dropped {
                    Stroke {
                        line_dash: LineDash { segments: &[2.0, 3.0], offset: 0 },
                        ..Stroke::default().with_color(Color { a: if cx.cased { 0.95 } else { 0.7 }, ..c }).with_width(width)
                    }
                } else {
                    Stroke { line_dash: LineDash { segments: &[5.0, 3.0], offset: 0 }, ..Stroke::default().with_color(c).with_width(width) }
                };
                stroke_haloed(f, &path, stroke, cx.halo(0.85));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_tracks_and_markers(
        &self,
        f: &mut Frame,
        cx: &DrawCtx,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        label_bounds: Size,
        samples: &[Point],
        reserved: &[Rectangle],
    ) {
        // Tracks, thinned to about one vertex per 2 px; dropped stages first, so the whole flights' paths lie over them.
        for track in self.data.tracks.iter().filter(|t| t.dropped.is_some()).chain(self.data.tracks.iter().filter(|t| t.dropped.is_none())) {
            let c = cx.color(track.color);
            let mut last: Option<Point> = None;
            let path = Path::new(|b| {
                for (i, p) in track.points.iter().enumerate() {
                    let at = cx.xf.to_screen(p.east, p.north);
                    let end = i + 1 == track.points.len();
                    if last.is_some_and(|l| l.distance(at) < 2.0) && !end {
                        continue;
                    }
                    if last.is_none() {
                        b.move_to(at);
                    } else {
                        b.line_to(at);
                    }
                    last = Some(at);
                }
            });
            // A dropped stage: a long dash, thinner and lighter than a whole flight's solid 2 px line.
            let stroke = if track.dropped.is_some() {
                Stroke {
                    line_dash: LineDash { segments: &[8.0, 5.0], offset: 0 },
                    ..Stroke::default().with_color(Color { a: if cx.cased { 0.95 } else { 0.75 }, ..c }).with_width(if cx.cased { 1.75 } else { 1.25 })
                }
            } else {
                Stroke::default().with_color(c).with_width(2.0).with_line_cap(LineCap::Round)
            };
            stroke_haloed(f, &path, stroke, cx.halo(0.85));
        }
        self.draw_landing_labels(f, cx, bounds, cursor, label_bounds, samples, reserved);
        for track in &self.data.tracks {
            let c = cx.color(track.color);
            // Apogee: a hollow ring with a 2 px surface ring around it.
            if let Some(a) = track.apogee.and_then(|i| track.points.get(i)) {
                let at = cx.xf.to_screen(a.east, a.north);
                let ring = if track.color == SeriesColor::Ink { cx.t.accent } else { c };
                f.fill(&Path::circle(at, 6.0), cx.t.bg_200);
                f.fill(&Path::circle(at, 4.0), ring);
                f.fill(&Path::circle(at, 2.0), cx.t.bg_200);
            }
            // Landing: a filled square with a surface ring, and the label; a dropped stage's is hollow.
            if let Some(l) = track.landing() {
                let at = cx.xf.to_screen(l.east, l.north);
                f.fill_rectangle(Point::new(at.x - 5.5, at.y - 5.5), Size::new(11.0, 11.0), cx.t.bg_200);
                if track.dropped.is_some() {
                    f.stroke_rectangle(Point::new(at.x - 3.5, at.y - 3.5), Size::new(7.0, 7.0), Stroke::default().with_color(c).with_width(2.0));
                } else {
                    f.fill_rectangle(Point::new(at.x - 3.5, at.y - 3.5), Size::new(7.0, 7.0), c);
                }
            }
        }
        // The time plots' crosshair: a dot on each track at that moment.
        if let Some(time) = self.hover_time {
            for track in &self.data.tracks {
                if let Some(p) = track.at_time(time) {
                    let at = cx.xf.to_screen(p.east, p.north);
                    f.fill(&Path::circle(at, 5.5), cx.t.bg_200);
                    f.fill(&Path::circle(at, 3.5), cx.color(track.color));
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_landing_labels(
        &self,
        f: &mut Frame,
        cx: &DrawCtx,
        bounds: Rectangle,
        cursor: mouse::Cursor,
        label_bounds: Size,
        samples: &[Point],
        reserved: &[Rectangle],
    ) {
        let pointer = cursor.position_in(bounds);
        let mut landings: Vec<(Point, String, Color)> = self
            .data
            .tracks
            .iter()
            .filter_map(|track| {
                let l = track.landing()?;
                let label = landing_label(l.east, l.north, &self.data.dist());
                let label = match &track.dropped {
                    Some(d) => format!("{} {label}", d.name),
                    None => label,
                };
                Some((cx.xf.to_screen(l.east, l.north), label, cx.color(track.color)))
            })
            .collect();
        if self.marks.names_on_hover {
            landings.retain(|(at, ..)| pointer.is_some_and(|p| p.distance(*at) <= HIT_PX));
        }
        let items: Vec<(Point, f32)> = landings.iter().map(|(at, label, _)| (*at, text_w(label, TEXT_LABEL))).collect();
        // A margin at the right edge, where the results column's scrollbar overlays the map.
        let rects = place_landing_labels(label_bounds, &items, TEXT_LABEL + 2.0, samples, reserved);
        for ((at, label, c), rect) in landings.iter().zip(&rects) {
            let near = Point::new(at.x.clamp(rect.x, rect.x + rect.width), at.y.clamp(rect.y, rect.y + rect.height));
            if near.distance(*at) > 14.0 {
                stroke_haloed(f, &Path::line(*at, near), Stroke::default().with_color(Color { a: 0.7, ..*c }).with_width(1.0), cx.halo(0.7));
            }
            // On a backing, so a ring or the field circle never strikes through the text.
            f.fill_rectangle(rect.position(), rect.size(), Color { a: if cx.cased { 0.92 } else { 0.85 }, ..cx.t.bg_200 });
            put(
                f,
                label,
                Point::new(rect.x, rect.y + 1.0),
                if cx.cased { cx.t.ink } else { cx.t.ink_muted },
                TEXT_LABEL,
                Alignment::Left,
                alignment::Vertical::Top,
            );
        }
    }

    fn draw_hover_tooltip(&self, f: &mut Frame, cx: &DrawCtx, st: &View, bounds: Rectangle, cursor: mouse::Cursor) {
        let Some(p) = cursor.position_in(bounds).filter(|_| st.drag.is_none()) else { return };
        let Some((_, point)) = self.data.nearest(&cx.xf, p, HIT_PX) else { return };
        let (dist, decimals) = (self.data.dist(), self.data.dist().decimals);
        let text = format!(
            "{:.2} s · {:.*} {sym} up · {:.*} {sym} out",
            point.t,
            decimals,
            dist.from_si(point.alt),
            decimals,
            dist.from_si(point.range()),
            sym = dist.symbol
        );
        tooltip(f, cx.t, cx.size, cx.xf.to_screen(point.east, point.north), &text);
    }
}

fn draw_pad(f: &mut Frame, cx: &DrawCtx, pad: Point) {
    for (a, b) in [((-6.0, 0.0), (6.0, 0.0)), ((0.0, -6.0), (0.0, 6.0))] {
        stroke_haloed(
            f,
            &Path::line(Point::new(pad.x + a.0, pad.y + a.1), Point::new(pad.x + b.0, pad.y + b.1)),
            Stroke::default().with_color(cx.t.ink).with_width(1.5),
            cx.halo(0.85),
        );
    }
    if cx.cased {
        let r = pad_rects(pad)[0];
        f.fill_rectangle(r.position(), r.size(), Color { a: 0.85, ..cx.t.bg_200 });
    }
    put(f, "PAD", Point::new(pad.x - 3.0, pad.y - 7.0), cx.t.ink, 10.0, Alignment::Right, alignment::Vertical::Bottom);
}
