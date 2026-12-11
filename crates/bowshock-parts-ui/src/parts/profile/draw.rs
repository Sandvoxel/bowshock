//! Drawing and interaction of the profile canvas.

use super::*;

fn text(frame: &mut Frame, content: impl Into<String>, at: Point, color: Color, size: f32, ax: alignment::Horizontal, ay: alignment::Vertical) {
    frame.fill_text(Text { content: content.into(), position: at, color, size: Pixels(size), font: MONO, align_x: ax.into(), align_y: ay, ..Text::default() });
}

fn mono_w(s: &str, size: f32) -> f32 {
    s.chars().count() as f32 * size * MONO_EM
}

fn lane_colors(t: &Tokens, system: System) -> (Color, Color) {
    match system {
        System::Structure => (t.lane_structure, t.part_body),
        System::Aero => (t.lane_aero, t.sys_aero),
        System::Propulsion => (t.lane_propulsion, t.sys_propulsion),
        System::Recovery => (t.lane_recovery, t.sys_recovery),
        System::Avionics => (t.lane_avionics, t.sys_avionics),
    }
}

fn level_color(t: &Tokens, level: Level) -> Color {
    match level {
        Level::Ok => t.ok,
        Level::Warn => t.warn,
        Level::Err => t.err,
    }
}

fn solid<'a>(color: Color, width: f32) -> Stroke<'a> {
    Stroke::default().with_color(color).with_width(width)
}

fn dashed<'a>(color: Color, width: f32, segments: &'a [f32]) -> Stroke<'a> {
    Stroke { line_dash: LineDash { segments, offset: 0 }, ..solid(color, width) }
}

fn poly_path(poly: &[Point]) -> Path {
    Path::new(|b| {
        if let Some((first, rest)) = poly.split_first() {
            b.move_to(*first);
            rest.iter().for_each(|p| b.line_to(*p));
            b.close();
        }
    })
}

/// `poly` pushed out by `by` px from its centre (a cheap outset for the hover outline).
fn outset(poly: &[Point], by: f32) -> Vec<Point> {
    let c = bounds_of(poly.iter().copied());
    let (cx, cy) = (c.center_x(), c.center_y());
    poly.iter()
        .map(|p| {
            let (dx, dy) = (p.x - cx, p.y - cy);
            Point::new(p.x + by * dx.signum() * f32::from(dx.abs() > 0.01), p.y + by * dy.signum() * f32::from(dy.abs() > 0.01))
        })
        .collect()
}

impl Profile<'_> {
    fn draw_ruler(&self, frame: &mut Frame, t: &Tokens, layout: &Layout, length: f64, width: f32) {
        let unit = Quantity::Length.unit_for(self.units);
        let hi = unit.from_si(length);
        let ticks = nice_ticks(0.0, hi, ((width - 2.0 * MARGIN) / 72.0).max(2.0) as usize);
        let step = if ticks.len() >= 2 { ticks[1] - ticks[0] } else { hi };
        let to_x = |v: f64| layout.x(v / unit.from_si(1.0));
        let minor = solid(t.ink_faint, 1.0);
        for (i, &v) in ticks.iter().enumerate() {
            let x = to_x(v).floor() + 0.5;
            frame.stroke(&Path::line(Point::new(x, RULER_H - 8.0), Point::new(x, RULER_H)), minor);
            frame.stroke(&Path::line(Point::new(x, RULER_H), Point::new(x, layout.band_bottom)), solid(t.grid_major, 1.0));
            let decimals = if step < 1.0 { 1 } else { 0 };
            // The nose tip's tick carries the unit instead of a 0.
            let label = if v == 0.0 { unit.symbol.to_uppercase() } else { format!("{v:.decimals$}") };
            if i > 0 || v == 0.0 {
                text(frame, label, Point::new(x + 3.0, RULER_H - 9.0), t.ink_muted, SMALL, alignment::Horizontal::Left, alignment::Vertical::Center);
            }
            for k in 1..3 {
                let m = v + step * f64::from(k) / 3.0;
                if m <= hi {
                    let x = to_x(m).floor() + 0.5;
                    frame.stroke(&Path::line(Point::new(x, RULER_H - 3.0), Point::new(x, RULER_H)), minor);
                }
            }
        }
        // The centreline, a little past both ends.
        let (a, b) = (layout.at((-0.05 * length, 0.0)), layout.at((1.05 * length, 0.0)));
        frame.stroke(&Path::line(a, b), dashed(t.grid_major, 1.0, &[8.0, 4.0, 2.0, 4.0]));
    }

    fn draw_registration(&self, frame: &mut Frame, t: &Tokens, size: Size) {
        let (inset, leg) = (8.0, 20.0);
        let (x0, y0, x1, y1) = (inset, inset, size.width - inset, size.height - inset);
        let corners = Path::new(|p| {
            for (x, y, sx, sy) in [(x0, y0, 1.0, 1.0), (x1, y0, -1.0, 1.0), (x1, y1, -1.0, -1.0), (x0, y1, 1.0, -1.0)] {
                p.move_to(Point::new(x + sx * leg, y));
                p.line_to(Point::new(x, y));
                p.line_to(Point::new(x, y + sy * leg));
            }
        });
        frame.stroke(&corners, solid(t.line_200, 1.0));
    }

    fn draw_item(&self, frame: &mut Frame, t: &Tokens, item: &Item) {
        match item.look {
            Look::Airframe => {
                for poly in &item.polys {
                    let path = poly_path(poly);
                    frame.fill(&path, t.cut_interior);
                    frame.stroke(&path, solid(t.part_body, 1.5));
                }
            }
            Look::Fin => {
                for poly in &item.polys {
                    let path = poly_path(poly);
                    frame.fill(&path, t.lane_aero);
                    frame.stroke(&path, solid(t.sys_aero, 1.0));
                }
            }
            Look::Walls(system) | Look::Block(system) | Look::Rod(system) => {
                let (fill, edge) = lane_colors(t, system);
                for poly in &item.polys {
                    let path = poly_path(poly);
                    frame.fill(&path, fill);
                    frame.stroke(&path, if item.misfit.is_some() { solid(t.err, 1.5) } else { solid(edge, 1.0) });
                }
                if item.canopy && item.bounds.width >= 16.0 && item.bounds.height >= 10.0 {
                    let c = Point::new(item.bounds.center_x(), item.bounds.center_y() + 2.0);
                    let canopy = Path::new(|b| {
                        b.move_to(Point::new(c.x - 5.0, c.y));
                        b.arc(canvas::path::Arc { center: c, radius: 5.0, start_angle: iced::Radians(PI), end_angle: iced::Radians(2.0 * PI) });
                        b.close();
                    });
                    frame.stroke(&canopy, solid(edge, 1.0));
                    frame.stroke(&Path::line(Point::new(c.x - 5.0, c.y), Point::new(c.x, c.y + 5.0)), solid(edge, 1.0));
                    frame.stroke(&Path::line(Point::new(c.x + 5.0, c.y), Point::new(c.x, c.y + 5.0)), solid(edge, 1.0));
                }
            }
            Look::Cord => {
                for poly in &item.polys {
                    frame.stroke(&poly_path(poly), dashed(if item.misfit.is_some() { t.err } else { t.sys_recovery }, 1.0, &[3.0, 2.0]));
                }
            }
            Look::Inert => {
                for poly in &item.polys {
                    frame.stroke(&poly_path(poly), solid(t.line_200, 1.0));
                }
            }
        }
    }

    /// The status square at the top-right corner of a sourceable part.
    fn draw_dot(&self, frame: &mut Frame, t: &Tokens, item: &Item, dot: Dot) {
        let b = item.bounds;
        let at = Point::new(b.x + b.width - DOT, b.y - DOT - 2.0);
        match dot {
            Dot::Chosen => frame.fill_rectangle(at, Size::new(DOT, DOT), t.ok),
            Dot::Problem => frame.fill_rectangle(at, Size::new(DOT, DOT), t.warn),
            Dot::Open => frame.stroke_rectangle(Point::new(at.x + 0.5, at.y + 0.5), Size::new(DOT - 1.0, DOT - 1.0), solid(t.line_200, 1.0)),
        }
    }

    /// The selection: an accent outline, corner brackets and the name tag (the kit's selection, never a wash). A bay as a whole is
    /// every one of its components, with one pair of brackets and one tag round them all.
    fn draw_selected(&self, frame: &mut Frame, t: &Tokens, items: &[&Item], id: PartId, size: Size) {
        for poly in items.iter().flat_map(|i| &i.polys) {
            frame.stroke(&poly_path(poly), solid(t.accent, 1.5));
        }
        let fin = items.first().filter(|i| i.look == Look::Fin && items.len() == 1);
        let bounds = match fin {
            Some(item) => bounds_of(item.polys[..item.top].iter().flatten().copied()),
            None => bounds_of(
                items.iter().flat_map(|i| [Point::new(i.bounds.x, i.bounds.y), Point::new(i.bounds.x + i.bounds.width, i.bounds.y + i.bounds.height)]),
            ),
        };
        brackets(frame, bounds, t.accent, false);
        if let Some(item) = fin {
            let copies = bounds_of(item.polys[item.top..].iter().flatten().copied());
            brackets(frame, copies, t.accent, true);
        }
        let name = self.info.get(&id).map_or_else(|| items.first().map_or_else(String::new, |i| i.name.clone()), |i| i.name.clone()).to_uppercase();
        let (w, h) = (mono_w(&name, TEXT_LABEL) + 8.0, 15.0);
        let above = bounds.y - 4.0 - h - 2.0;
        let y = if above < RULER_H { bounds.y + bounds.height + 6.0 } else { above };
        let x = (bounds.x - 4.0).clamp(2.0, (size.width - w - 2.0).max(2.0));
        frame.fill_rectangle(Point::new(x, y), Size::new(w, h), t.bg_000);
        text(frame, name, Point::new(x + 4.0, y + h / 2.0), t.accent, TEXT_LABEL, alignment::Horizontal::Left, alignment::Vertical::Center);
    }

    fn draw_marks(&self, frame: &mut Frame, t: &Tokens, layout: &Layout) {
        let label = |frame: &mut Frame, s: String, x: f32, right: bool, color: Color| {
            let (x, ax) = if right { (x + GLYPH_R + 4.0, alignment::Horizontal::Left) } else { (x - GLYPH_R - 4.0, alignment::Horizontal::Right) };
            text(frame, s, Point::new(x, layout.foot), color, SMALL, ax, alignment::Vertical::Center);
        };
        let unit = Quantity::Length.unit_for(self.units);
        let num = |m: f64| format!("{:.1}", unit.from_si(m));
        let lines = |frame: &mut Frame, m: &Marks, alpha: f32| {
            for (x, color) in [(layout.x(m.cg), t.cg), (layout.x(m.cp), t.cp)] {
                let x = x.floor() + 0.5;
                frame.stroke(&Path::line(Point::new(x, RULER_H), Point::new(x, layout.foot - GLYPH_R)), dashed(color.scale_alpha(alpha), 1.0, &[1.0, 2.0]));
            }
        };
        if let Some(ghost) = self.design_marks.filter(|_| self.design.is_some()) {
            lines(frame, &ghost, 0.3);
            cg_glyph(frame, Point::new(layout.x(ghost.cg), layout.foot), t.cg.scale_alpha(0.3), t.bg_000.scale_alpha(0.3));
            cp_glyph(frame, Point::new(layout.x(ghost.cp), layout.foot), t.cp.scale_alpha(0.3), t.bg_000.scale_alpha(0.3));
        }
        let Some(m) = self.marks else { return };
        lines(frame, &m, 1.0);
        let (cg, cp) = (layout.x(m.cg), layout.x(m.cp));
        // The margin bar between the glyphs, in the colour of the user's bands.
        let (lo, hi) = (cg.min(cp) + GLYPH_R + 2.0, cg.max(cp) - GLYPH_R - 2.0);
        if hi > lo {
            frame.fill_rectangle(Point::new(lo, layout.foot - 1.5), Size::new(hi - lo, 3.0), level_color(t, m.level));
            let ghost = self.design_marks.filter(|_| self.design.is_some());
            let cal = match ghost {
                Some(g) => format!("{:.2} cal ({:+.2})", m.margin, m.margin - g.margin),
                None => format!("{:.2} cal", m.margin),
            };
            if hi - lo >= mono_w(&cal, SMALL) + 8.0 {
                text(
                    frame,
                    cal,
                    Point::new((lo + hi) / 2.0, layout.foot - 4.0),
                    t.ink_muted,
                    SMALL,
                    alignment::Horizontal::Center,
                    alignment::Vertical::Bottom,
                );
            }
        }
        cg_glyph(frame, Point::new(cg, layout.foot), t.cg, t.bg_000);
        cp_glyph(frame, Point::new(cp, layout.foot), t.cp, t.bg_000);
        let delta = |now: f64, was: Option<f64>| match was {
            Some(w) if (now - w).abs() * unit.from_si(1.0) >= 0.05 => format!(" ({:+.1})", unit.from_si(now - w)),
            _ => String::new(),
        };
        let ghost = self.design_marks.filter(|_| self.design.is_some());
        let (cg_text, cp_text) =
            (format!("CG {}{}", num(m.cg), delta(m.cg, ghost.map(|g| g.cg))), format!("CP {}{}", num(m.cp), delta(m.cp, ghost.map(|g| g.cp))));
        // The fore mark's label to its left, the aft mark's to its right: neither crosses the bar.
        label(frame, cg_text, cg, cg > cp, t.cg);
        label(frame, cp_text, cp, cp >= cg, t.cp);
    }
}

impl canvas::Program<Message> for Shared<'_> {
    type State = Interaction;

    fn update(&self, state: &mut Interaction, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        let p = &*self.0;
        let layout = p.layout(bounds.size())?;
        match event {
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.cursor = None;
                let was = state.over.take();
                was.map(|_| Action::publish(Message::HoverPart(None)))
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let Some(at) = cursor.position_in(bounds) else {
                    state.cursor = None;
                    let was = state.over.take();
                    return was.map(|_| Action::publish(Message::HoverPart(None)));
                };
                state.cursor = Some(at);
                let items = items(p.rocket, &layout, p.units);
                let over = p.over(&items, &layout, at);
                let part = |o: Option<Over>| match o {
                    Some(Over::Part(id)) => Some(p.click_target(id)),
                    _ => None,
                };
                let changed = part(over) != part(state.over);
                // A tip follows the cursor: a cursor on something redraws at every step.
                let redraw = over != state.over || over.is_some();
                state.over = over;
                if changed {
                    Some(Action::publish(Message::HoverPart(part(over))))
                } else {
                    redraw.then(Action::request_redraw)
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let at = cursor.position_in(bounds)?;
                let items = items(p.rocket, &layout, p.units);
                match p.over(&items, &layout, at) {
                    Some(Over::Part(id)) => Some(Action::publish(Message::Select(Some(p.click_target(id)))).and_capture()),
                    // Inert parts and the marks only explain themselves: a near miss must not drop the selection.
                    Some(_) => Some(Action::capture()),
                    None => Some(Action::publish(Message::Select(None)).and_capture()),
                }
            }
            _ => None,
        }
    }

    fn draw(&self, state: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let p = &*self.0;
        let t = tokens(theme);
        let size = bounds.size();
        let mut frame = Frame::new(renderer, size);
        p.draw_registration(&mut frame, t, size);
        let Some(layout) = p.layout(size) else { return vec![frame.into_geometry()] };
        let length = extents(p.rocket).0.max(p.design.map_or(0.0, |d| extents(d).0));
        p.draw_ruler(&mut frame, t, &layout, length, size.width);

        let items = items(p.rocket, &layout, p.units);
        for item in &items {
            p.draw_item(&mut frame, t, item);
        }
        for item in &items {
            if let Some(info) = p.info.get(&item.id) {
                p.draw_dot(&mut frame, t, item, info.dot);
            }
        }

        // While previewing, the selected part's design shape, dashed, where it differs from the candidate's.
        if let (Some(design), Some(id)) = (p.design, p.selected) {
            let was = items_of(design, &layout, p.units, id);
            let now = items.iter().find(|i| i.id == id);
            if let Some(was) = was.filter(|w| now.is_none_or(|n| differs(&n.bounds, &w.bounds))) {
                for poly in &was.polys {
                    frame.stroke(&poly_path(poly), dashed(t.ink_muted, 1.0, &[3.0, 2.0]));
                }
            }
        }

        // Hover: the canvas's own part, or the part hovered in the tree or the order.
        let hovered = match state.over {
            Some(Over::Part(id)) => Some(p.click_target(id)),
            Some(Over::Inert(id)) => Some(id),
            _ => p.hover,
        };
        if let Some(id) = hovered.filter(|h| Some(*h) != p.selected) {
            for poly in p.members(&items, id).into_iter().flat_map(|i| &i.polys) {
                frame.stroke(&poly_path(&outset(poly, 1.0)), solid(t.ink, 1.5));
            }
        }
        if let Some(id) = p.selected {
            let selected = p.members(&items, id);
            if !selected.is_empty() {
                p.draw_selected(&mut frame, t, &selected, id, size);
            }
        }
        if let Some((id, level)) = p.flash {
            if let Some(item) = items.iter().find(|i| i.id == id) {
                for poly in &item.polys {
                    let path = poly_path(poly);
                    frame.fill(&path, t.accent_soft.scale_alpha(level));
                    frame.stroke(&path, solid(t.accent.scale_alpha(level), 2.0));
                }
            }
        }
        p.draw_marks(&mut frame, t, &layout);

        // The tip, last, following the cursor (none for the selected part: its tag names it).
        if let (Some(over), Some(cursor)) = (state.over, state.cursor) {
            let skip = matches!(over, Over::Part(id) if Some(id) == p.selected);
            if let Some(tip) = p.tip(&items, over).filter(|_| !skip) {
                tip.draw(&mut frame, t, Point::new(cursor.x + 12.0, cursor.y + 14.0), Rectangle::with_size(size));
            }
        }
        vec![frame.into_geometry()]
    }

    fn mouse_interaction(&self, state: &Interaction, _bounds: Rectangle, _cursor: mouse::Cursor) -> mouse::Interaction {
        match state.over {
            Some(Over::Part(_)) => mouse::Interaction::Pointer,
            _ => mouse::Interaction::default(),
        }
    }
}

/// Part `id` of `rocket` as drawn in `layout`.
fn items_of(rocket: &Rocket, layout: &Layout, units: UnitSystem, id: PartId) -> Option<Item> {
    items(rocket, layout, units).into_iter().find(|i| i.id == id)
}

/// Whether two drawn boxes differ by more than half a pixel.
fn differs(a: &Rectangle, b: &Rectangle) -> bool {
    (a.x - b.x).abs() > 0.5 || (a.y - b.y).abs() > 0.5 || (a.width - b.width).abs() > 0.5 || (a.height - b.height).abs() > 0.5
}
