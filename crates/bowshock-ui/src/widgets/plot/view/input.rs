use super::*;

/// An event of the strip: its tick, text and where the text was placed (`None` when no free spot).
pub(super) struct StripLabel {
    pub(super) event: usize,
    pub(super) px: f32,
    pub(super) text: String,
    pub(super) width: f32,
    pub(super) at: Option<(f32, usize)>,
}

impl PlotView<'_> {
    /// The strip's events in x order, each with its label spot (see [`place_event_labels`]).
    pub(super) fn strip_labels(&self, layout: &Layout, rect: Rectangle) -> Vec<StripLabel> {
        let mut order: Vec<usize> = (0..self.group.events.len()).collect();
        order.sort_by(|&a, &b| self.group.events[a].x.total_cmp(&self.group.events[b].x));
        let texts: Vec<String> =
            order.iter().map(|&i| format!("{} {}", self.group.events[i].label.to_uppercase(), fmt_fixed(self.group.events[i].x, 1))).collect();
        let wants: Vec<LabelWant> = order
            .iter()
            .zip(&texts)
            .map(|(&i, text)| LabelWant {
                px: crisp(layout.strip_px(self.group.events[i].x)),
                width: mono_width(text.chars().count(), FONT_SMALL),
                accent: self.group.events[i].is_key(),
            })
            .collect();
        let placed = place_event_labels(&wants, rect.x, rect.x + rect.width);
        order
            .into_iter()
            .zip(texts)
            .zip(wants.iter().zip(placed))
            .map(|((event, text), (want, at))| StripLabel { event, px: want.px, text, width: want.width, at })
            .collect()
    }

    /// The events inside the window, in x order.
    pub(super) fn visible_events(&self, layout: &Layout) -> Vec<usize> {
        let mut v: Vec<usize> =
            (0..self.group.events.len()).filter(|&i| self.group.events[i].x >= layout.window.0 && self.group.events[i].x <= layout.window.1).collect();
        v.sort_by(|&a, &b| self.group.events[a].x.total_cmp(&self.group.events[b].x));
        v
    }

    /// The tags over the first panel: the events each stands for and its rectangle. Empty without events or panels.
    pub(super) fn tag_boxes(&self, layout: &Layout) -> Vec<(Vec<usize>, Rectangle)> {
        let Some(row) = layout.tag_row() else { return Vec::new() };
        let visible = self.visible_events(layout);
        let wants: Vec<TagWant> = visible
            .iter()
            .map(|&i| {
                let e = &self.group.events[i];
                (crisp(layout.px(e.x)), mono_width(tag_text(&e.label).chars().count(), FONT_SMALL) + 8.0, e.is_key())
            })
            .collect();
        layout_event_tags(&wants, row.x, row.x + row.width, layout.tag_rows)
            .into_iter()
            .map(|tag| {
                let origin = Point::new(tag.x, row.y + 1.0 + TAG_ROW_PITCH * tag.row as f32);
                (tag.members.iter().map(|&k| visible[k]).collect(), Rectangle::new(origin, Size::new(tag.w, EVENT_TAG_H)))
            })
            .collect()
    }

    /// The events under `p`: a tag's (all of a count chip's), a line's within [`EVENT_REACH`] in any panel, or a strip label's
    /// or tick's. Empty over panel controls or when a header popup is shown instead.
    pub(super) fn hot_events(&self, layout: &Layout, p: Point) -> Vec<usize> {
        if self.group.events.is_empty() || self.header_at(layout, p).is_some_and(|(_, header)| header.blocks_event_hover(p)) {
            return Vec::new();
        }
        if let Some((rect, StripKind::Timeline)) = layout.strip {
            if !rect.contains(p) {
                return self.plots_hot(layout, p);
            }
            let labels = self.strip_labels(layout, rect);
            let on_label = |l: &&StripLabel| {
                l.at.is_some_and(|(start, row)| {
                    Rectangle::new(Point::new(start, if row == 0 { rect.y } else { rect.y + 28.0 }), Size::new(l.width, 12.0)).contains(p)
                })
            };
            if let Some(l) = labels.iter().find(on_label) {
                return vec![l.event];
            }
            let on_tick = |l: &&StripLabel| (l.px - p.x).abs() <= EVENT_REACH && p.y >= rect.y + 10.0 && p.y <= rect.y + 30.0;
            return labels.iter().filter(on_tick).min_by(|a, b| (a.px - p.x).abs().total_cmp(&(b.px - p.x).abs())).map(|l| vec![l.event]).unwrap_or_default();
        }
        self.plots_hot(layout, p)
    }

    /// [`PlotView::hot_events`] over the plots and the tag row above them.
    pub(super) fn plots_hot(&self, layout: &Layout, p: Point) -> Vec<usize> {
        let Some((first, last)) = layout.plots_span() else { return Vec::new() };
        if p.x < layout.x0 || p.x > layout.x1 || p.y < first - layout.tags_h - PANEL_TOP || p.y > last {
            return Vec::new();
        }
        if let Some((events, _)) = self.tag_boxes(layout).into_iter().find(|(_, r)| r.contains(p)) {
            return events;
        }
        let visible = self.visible_events(layout);
        let pxs: Vec<f32> = visible.iter().map(|&i| crisp(layout.px(self.group.events[i].x))).collect();
        nearest_line(&pxs, p.x, EVENT_REACH).map(|k| vec![visible[k]]).unwrap_or_default()
    }

    /// The tags over the first panel, each outlined in its event's colour (a count chip in `ink-muted`); highlighted ones filled.
    pub(super) fn draw_event_tags(&self, f: &mut Frame, t: &Tokens, layout: &Layout, lit: &[usize]) {
        for (events, rect) in self.tag_boxes(layout) {
            let single = events.len() == 1;
            let color = if single { self.group.events[events[0]].role.color().resolve(t) } else { t.ink_muted };
            let is_lit = events.iter().any(|e| lit.contains(e));
            f.fill_rectangle(rect.position(), rect.size(), if is_lit { color } else { t.bg_200 });
            f.stroke_rectangle(
                Point::new(rect.x + 0.5, rect.y + 0.5),
                Size::new(rect.width - 1.0, rect.height - 1.0),
                Stroke::default().with_color(color).with_width(1.0),
            );
            let text = if single { tag_text(&self.group.events[events[0]].label) } else { events.len().to_string() };
            let ink = if is_lit {
                t.bg_200
            } else if single {
                color
            } else {
                t.ink
            };
            let (at, ax) = if single { (rect.x + 4.0, Alignment::Left) } else { (rect.x + rect.width / 2.0, Alignment::Center) };
            put(f, &text, Point::new(at, rect.y + rect.height / 2.0), ink, FONT_SMALL, ax, alignment::Vertical::Center, MONO);
        }
    }

    /// The range a click at `p` on a count chip zooms to: its events' span with a margin ([`cluster_window`]). `None` elsewhere,
    /// and on a chip whose events fall at one instant.
    pub(super) fn cluster_zoom(&self, layout: &Layout, p: Point) -> Option<(f64, f64)> {
        let (events, _) = self.tag_boxes(layout).into_iter().find(|(e, r)| e.len() > 1 && r.contains(p))?;
        let xs = || events.iter().map(|&i| self.group.events[i].x);
        let spread = xs().fold(f64::NEG_INFINITY, f64::max) - xs().fold(f64::INFINITY, f64::min);
        (spread > (layout.full.1 - layout.full.0) * ONE_INSTANT).then(|| cluster_window(xs(), layout.window))
    }
}

impl PlotView<'_> {
    /// `x` snapped to the nearest event within [`SNAP_PX`] when Shift is held.
    pub(super) fn snap(&self, layout: &Layout, shift: bool, x: f64) -> f64 {
        if !shift {
            return x;
        }
        let px = layout.px(x);
        self.group
            .events
            .iter()
            .filter(|e| (layout.px(e.x) - px).abs() <= SNAP_PX)
            .min_by(|a, b| (layout.px(a.x) - px).abs().total_cmp(&(layout.px(b.x) - px).abs()))
            .map_or(x, |e| e.x)
    }

    pub(super) fn clamp_x(&self, layout: &Layout, x: f64) -> f64 {
        x.clamp(layout.window.0, layout.window.1)
    }

    pub(super) fn press(&self, st: &mut Interaction, layout: &Layout, p: Point) -> Option<Action<PlotMessage>> {
        let window = layout.window;
        if let Some((i, chip)) = self.chip_at(layout, p) {
            st.last_click = None;
            return Some(if chip.enabled { Action::publish(PlotMessage::Panel(i, chip.action, chip.rect)).and_capture() } else { Action::capture() });
        }
        if let Some(w) = self.cluster_zoom(layout, p) {
            st.last_click = None;
            return Some(Action::publish(PlotMessage::ZoomTo(w)).and_capture());
        }
        if layout.in_strip(p) && self.state.is_zoomed() {
            let x = layout.strip_x_at(p.x);
            if x >= window.0 && x <= window.1 {
                st.drag = Some(Drag::Strip { grab: x - window.0 });
                return Some(Action::capture());
            }
            let half = (window.1 - window.0) / 2.0;
            st.drag = Some(Drag::Strip { grab: half });
            return Some(Action::publish(PlotMessage::Window((x - half, x + half))).and_capture());
        }
        if !layout.in_plots(p) {
            return None;
        }
        let now = Instant::now();
        if let Some((then, at)) = st.last_click {
            if now.duration_since(then) < DOUBLE_CLICK && at.distance(p) < 6.0 {
                st.last_click = None;
                st.drag = None;
                return Some(Action::publish(PlotMessage::Reset).and_capture());
            }
        }
        st.last_click = Some((now, p));
        if st.space {
            st.drag = Some(Drag::Pan { window, from: p.x });
            return Some(Action::capture());
        }
        let x = self.clamp_x(layout, layout.x_at(p.x));
        st.drag = Some(match self.state.band() {
            Some((a, b)) if (p.x - layout.px(a)).abs() <= EDGE_GRAB => Drag::Edge { fixed: b },
            Some((a, b)) if (p.x - layout.px(b)).abs() <= EDGE_GRAB => Drag::Edge { fixed: a },
            Some((a, b)) if x >= a && x <= b => Drag::Slide { grab: x - a, len: b - a },
            _ => Drag::Band { anchor: x, from: p.x, moved: false },
        });
        Some(Action::capture())
    }

    pub(super) fn moved(&self, st: &mut Interaction, layout: &Layout, p: Option<Point>) -> Option<Action<PlotMessage>> {
        let shift = st.modifiers.shift();
        if let Some(drag) = st.drag {
            let p = p?;
            let band = |a: f64, b: f64| Some(Action::publish(PlotMessage::Band(Some((a, b)))).and_capture());
            return match drag {
                Drag::Band { anchor, from, moved } => {
                    if !moved && (p.x - from).abs() < DRAG_SLOP {
                        return None;
                    }
                    st.drag = Some(Drag::Band { anchor, from, moved: true });
                    let x = self.snap(layout, shift, self.clamp_x(layout, layout.x_at(p.x)));
                    band(anchor, x)
                }
                Drag::Edge { fixed } => {
                    let x = self.snap(layout, shift, self.clamp_x(layout, layout.x_at(p.x)));
                    band(fixed, x)
                }
                Drag::Slide { grab, len } => {
                    let lo = (layout.x_at(p.x) - grab).clamp(layout.window.0, (layout.window.1 - len).max(layout.window.0));
                    band(lo, lo + len)
                }
                Drag::Pan { window, from } => {
                    let dx = f64::from(from - p.x) * (window.1 - window.0) / f64::from(layout.width());
                    Some(Action::publish(PlotMessage::Window((window.0 + dx, window.1 + dx))).and_capture())
                }
                Drag::Strip { grab } => {
                    let lo = layout.strip_x_at(p.x) - grab;
                    let width = layout.window.1 - layout.window.0;
                    Some(Action::publish(PlotMessage::Window((lo, lo + width))).and_capture())
                }
            };
        }
        // The events under the pointer change as it moves over lines, tags and the strip, which may not move the crosshair.
        let hot = p.map(|p| self.hot_events(layout, p)).unwrap_or_default();
        let relit = hot != st.hot;
        st.hot = hot;
        let action = match p.filter(|p| layout.in_plots(*p)) {
            Some(p) => {
                st.hovering = true;
                let x = layout.x_at(p.x);
                let unchanged = self.state.hover_x().is_some_and(|h| (h - x).abs() < 1e-9 * (layout.window.1 - layout.window.0));
                (!unchanged).then(|| Action::publish(PlotMessage::Hover(Some(x))))
            }
            None => std::mem::take(&mut st.hovering).then(|| Action::publish(PlotMessage::Hover(None))),
        };
        action.or_else(|| relit.then(Action::request_redraw))
    }
}
