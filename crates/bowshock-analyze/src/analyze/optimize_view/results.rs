//! The Pareto scatter plot, score convergence plot, and ranked candidates table.

use std::collections::HashSet;

use iced::advanced::text::Alignment;
use iced::widget::canvas::{self, Action, Canvas, Event, Frame, Geometry, LineJoin, Path, Stroke, Text};
use iced::widget::text::{Ellipsis, Wrapping};
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{alignment, mouse, Color, Element, Fill, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Widget};

use super::picks::nose_shape_label;
use super::{duplicates_axis, y_axis, Msg, Run, YSense};
use crate::analyze::optimize::{Goal, ParetoAxis, Stage};
use crate::analyze::Message;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_LABEL};
use bowshock_ui::ui;
use bowshock_ui::units::{Quantity, UnitSystem};
use bowshock_ui::widgets::field::rule;
use bowshock_ui::widgets::plot::ticks::{decimals_for, fmt_fixed, nice_step, nice_ticks};
use bowshock_ui::widgets::plot::{Axis, LabelAt, Panel, PlotGroup, Series, SeriesColor, YTicks};

const PAD_L: f32 = 54.0;
const PAD_R: f32 = 16.0;
const PAD_T: f32 = 22.0;
const PAD_B: f32 = 30.0;

const FONT_TICK: f32 = 10.5;
const FONT_SMALL: f32 = 9.5;
const HIT_PX: f32 = 12.0;

/// The score of every evaluation and the best so far (for `PlotView` convergence mode and tests).
pub(super) fn score_plot(run: &Run) -> PlotGroup {
    let mut sorted: Vec<f64> = run.rows.iter().map(|r| r.score).filter(|s| s.is_finite()).collect();
    sorted.sort_by(f64::total_cmp);
    let cap = sorted.get((sorted.len() * 9 / 10).min(sorted.len().saturating_sub(1))).copied().unwrap_or(0.0);
    let each: Vec<(f64, f64)> = run.rows.iter().filter(|r| r.score.is_finite()).map(|r| ((r.index + 1) as f64, r.score.min(cap))).collect();
    let mut best = f64::INFINITY;
    let mut so_far: Vec<(f64, f64)> = Vec::new();
    for r in run.rows.iter().filter(|r| r.score.is_finite()) {
        best = best.min(r.score);
        so_far.push(((r.index + 1) as f64, best.min(cap)));
    }
    let last = run.rows.last().map_or(2, |r| (r.index + 1).max(2)) as f64;
    let mut group = PlotGroup::new(Axis { label: "Evaluation".into(), unit: String::new(), prefix: "#".into(), decimals: 0 });
    group = group.panel(
        Panel::new("Score", "lower is better")
            .with(Series::new("Each design", each).color(SeriesColor::Muted))
            .with(Series::new("Best so far", so_far).color(SeriesColor::Accent).label_as("Best so far", LabelAt::End)),
    );
    group.x_range = Some((1.0, last));
    group.y_ticks = YTicks::Even(5);
    group
}

/// One plotted point in display units.
struct ScatterPoint {
    index: usize,
    motor: Option<String>,
    nose_shape: Option<String>,
    x: f64,
    y: f64,
    margin: f64,
    feasible: bool,
    pareto: bool,
    is_baseline: bool,
    is_best: bool,
    is_selected: bool,
}

struct ParetoCanvas {
    x_label: String,
    y_label: String,
    x_unit: &'static str,
    y_unit: &'static str,
    /// The target the frontier aims at, in display units (target goals).
    y_target: Option<f64>,
    points: Vec<ScatterPoint>,
    /// Indices into `points` along the Pareto frontier, sorted by ascending x.
    frontier: Vec<usize>,
    x_bounds: (f64, f64),
    y_bounds: (f64, f64),
}

impl ParetoCanvas {
    fn from_run(run: &Run, axis: ParetoAxis, units: UnitSystem) -> Self {
        let (x_q, x_name) = match axis {
            ParetoAxis::Mass => (Quantity::Mass, "Liftoff mass"),
            ParetoAxis::Drift => (Quantity::Altitude, "Landing drift"),
        };
        let x_u = x_q.unit_for(units);
        let y_axis = y_axis(run.goal, axis);
        let y_u = y_axis.metric.quantity().unit_for(units);
        let y_target = match y_axis.sense {
            YSense::Target(t) => Some(y_u.from_si(t)).filter(|t| t.is_finite()),
            _ => None,
        };
        let pareto_idx = run.pareto_indices(axis);
        let pareto_set: HashSet<usize> = pareto_idx.iter().copied().collect();
        let best_idx = run.best().map(|b| b.index);
        let sel_idx = run.selected_row().map(|s| s.index);

        let mut points = Vec::with_capacity(run.rows.len());
        let (mut xlo, mut xhi) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut ylo, mut yhi) = (f64::INFINITY, f64::NEG_INFINITY);
        for r in &run.rows {
            let Some(m) = r.metrics else { continue };
            let Some(y_si) = y_axis.value(r) else { continue };
            let x = x_u.from_si(axis.value(&m));
            let y = y_u.from_si(y_si);
            if !(x.is_finite() && y.is_finite()) {
                continue;
            }
            xlo = xlo.min(x);
            xhi = xhi.max(x);
            ylo = ylo.min(y);
            yhi = yhi.max(y);
            points.push(ScatterPoint {
                index: r.index,
                motor: r.motor.as_ref().map(|m| m.designation.clone()),
                nose_shape: r.nose_shape.map(|(_, s)| nose_shape_label(s)),
                x,
                y,
                margin: m.margin,
                feasible: r.feasible,
                pareto: pareto_set.contains(&r.index),
                is_baseline: r.stage == Stage::Baseline,
                is_best: Some(r.index) == best_idx,
                is_selected: Some(r.index) == sel_idx,
            });
        }
        let frontier: Vec<usize> = pareto_idx.iter().filter_map(|&idx| points.iter().position(|p| p.index == idx)).collect();
        if let Some(t) = y_target {
            ylo = ylo.min(t);
            yhi = yhi.max(t);
        }
        let pad = |lo: f64, hi: f64| -> (f64, f64) {
            if !lo.is_finite() || !hi.is_finite() {
                return (0.0, 1.0);
            }
            let span = (hi - lo).abs();
            let margin = if span < 1e-6 { hi.abs().max(1.0) * 0.1 } else { span * 0.08 };
            (lo - margin, hi + margin)
        };
        ParetoCanvas {
            x_label: format!("{x_name} · {}", x_u.symbol),
            y_label: format!("{} · {}", y_axis.metric.label(), y_u.symbol),
            x_unit: x_u.symbol,
            y_unit: y_u.symbol,
            y_target,
            points,
            frontier,
            x_bounds: pad(xlo, xhi),
            y_bounds: pad(ylo, yhi),
        }
    }

    fn plot_rect(&self, bounds: Rectangle) -> Rectangle {
        Rectangle::new(Point::new(PAD_L, PAD_T), Size::new((bounds.width - PAD_L - PAD_R).max(1.0), (bounds.height - PAD_T - PAD_B).max(1.0)))
    }

    fn to_px(&self, plot: Rectangle, x: f64, y: f64) -> Point {
        let (x0, x1) = self.x_bounds;
        let (y0, y1) = self.y_bounds;
        let px = plot.x + ((x - x0) / (x1 - x0).max(1e-12)) as f32 * plot.width;
        let py = plot.y + plot.height - ((y - y0) / (y1 - y0).max(1e-12)) as f32 * plot.height;
        Point::new(px, py)
    }

    fn nearest(&self, plot: Rectangle, cursor: Point) -> Option<usize> {
        let mut best: Option<(usize, f32)> = None;
        for (i, p) in self.points.iter().enumerate() {
            let d = self.to_px(plot, p.x, p.y).distance(cursor);
            if d <= HIT_PX && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((i, d));
            }
        }
        best.map(|(i, _)| i)
    }
}

fn put(f: &mut Frame, content: &str, at: Point, color: Color, size: f32, ax: Alignment, ay: alignment::Vertical) {
    f.fill_text(Text { content: content.to_string(), position: at, color, size: Pixels(size), font: MONO, align_x: ax, align_y: ay, ..Text::default() });
}

fn crisp(v: f32) -> f32 {
    v.floor() + 0.5
}

impl canvas::Program<Message> for ParetoCanvas {
    type State = Option<usize>;

    fn update(&self, hovered: &mut Self::State, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Message>> {
        let plot = self.plot_rect(bounds);
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let next = cursor.position_in(bounds).and_then(|p| self.nearest(plot, p));
                if *hovered != next {
                    *hovered = next;
                    return Some(Action::request_redraw());
                }
                None
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if hovered.take().is_some() {
                    return Some(Action::request_redraw());
                }
                None
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                let i = self.nearest(plot, p)?;
                Some(Action::publish(Message::Optimize(Msg::Select(self.points[i].index))).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, hovered: &Self::State, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let mut f = Frame::new(renderer, bounds.size());
        f.fill_rectangle(Point::ORIGIN, bounds.size(), t.bg_200);
        let plot = self.plot_rect(bounds);
        let bottom = plot.y + plot.height;
        let right = plot.x + plot.width;

        // Grid & ticks.
        let y_target = ((plot.height / 36.0) as usize).clamp(2, 6);
        let y_dec = decimals_for(nice_step(self.y_bounds.1 - self.y_bounds.0, y_target));
        for v in nice_ticks(self.y_bounds.0, self.y_bounds.1, y_target) {
            let y = crisp(self.to_px(plot, self.x_bounds.0, v).y);
            if y < plot.y - 1.0 || y > bottom + 1.0 {
                continue;
            }
            f.stroke(&Path::line(Point::new(plot.x, y), Point::new(right, y)), Stroke::default().with_color(t.line_100).with_width(1.0));
            put(&mut f, &fmt_fixed(v, y_dec), Point::new(plot.x - 6.0, y), t.ink_faint, FONT_TICK, Alignment::Right, alignment::Vertical::Center);
        }
        let x_target = ((plot.width / 80.0) as usize).clamp(2, 8);
        let x_dec = decimals_for(nice_step(self.x_bounds.1 - self.x_bounds.0, x_target));
        for v in nice_ticks(self.x_bounds.0, self.x_bounds.1, x_target) {
            let x = crisp(self.to_px(plot, v, self.y_bounds.0).x);
            if x < plot.x - 1.0 || x > right + 1.0 {
                continue;
            }
            f.stroke(&Path::line(Point::new(x, plot.y), Point::new(x, bottom)), Stroke::default().with_color(t.line_100).with_width(1.0));
            put(&mut f, &fmt_fixed(v, x_dec), Point::new(x, bottom + 4.0), t.ink_faint, FONT_TICK, Alignment::Center, alignment::Vertical::Top);
        }
        f.stroke_rectangle(plot.position(), plot.size(), Stroke::default().with_color(t.line_200).with_width(1.0));

        // Axis captions.
        put(&mut f, &self.y_label, Point::new(plot.x, plot.y - 6.0), t.ink_faint, FONT_SMALL, Alignment::Left, alignment::Vertical::Bottom);
        put(&mut f, &self.x_label, Point::new(right, bottom + 17.0), t.ink_faint, FONT_SMALL, Alignment::Right, alignment::Vertical::Top);

        // Target line the frontier aims at.
        if let Some(target) = self.y_target {
            let y = crisp(self.to_px(plot, self.x_bounds.0, target).y);
            if y >= plot.y && y <= bottom {
                let dashed = Stroke {
                    line_dash: canvas::LineDash { segments: &[5.0, 4.0], offset: 0 },
                    ..Stroke::default().with_color(Color { a: 0.5, ..t.ink_faint }).with_width(1.0)
                };
                f.stroke(&Path::line(Point::new(plot.x, y), Point::new(right, y)), dashed);
            }
        }

        // 1. Infeasible candidates: small dim × marks.
        let bad_color = Color { a: 0.45, ..t.err };
        for p in self.points.iter().filter(|p| !p.feasible) {
            let c = self.to_px(plot, p.x, p.y);
            let r = 2.8;
            f.stroke(&Path::line(Point::new(c.x - r, c.y - r), Point::new(c.x + r, c.y + r)), Stroke::default().with_color(bad_color).with_width(1.2));
            f.stroke(&Path::line(Point::new(c.x - r, c.y + r), Point::new(c.x + r, c.y - r)), Stroke::default().with_color(bad_color).with_width(1.2));
        }

        // 2. Feasible non-Pareto candidates: filled series_1 dots.
        let feas_fill = Color { a: 0.65, ..t.series_1 };
        for p in self.points.iter().filter(|p| p.feasible && !p.pareto) {
            let c = self.to_px(plot, p.x, p.y);
            f.fill(&Path::circle(c, 3.5), feas_fill);
        }

        // 3. Pareto frontier polyline and dots.
        if self.frontier.len() >= 2 {
            let line = Path::new(|b| {
                for (k, &idx) in self.frontier.iter().enumerate() {
                    let p = &self.points[idx];
                    let pt = self.to_px(plot, p.x, p.y);
                    if k == 0 {
                        b.move_to(pt);
                    } else {
                        b.line_to(pt);
                    }
                }
            });
            f.stroke(&line, Stroke::default().with_color(t.accent).with_width(1.75).with_line_join(LineJoin::Round));
        }
        for &idx in &self.frontier {
            let p = &self.points[idx];
            let c = self.to_px(plot, p.x, p.y);
            f.fill(&Path::circle(c, 5.5), t.bg_200);
            f.fill(&Path::circle(c, 4.2), t.accent);
        }

        // 4. Run baseline marker: diamond in warn.
        if let Some(base) = self.points.iter().find(|p| p.is_baseline) {
            let c = self.to_px(plot, base.x, base.y);
            let diamond = |r: f32| {
                Path::new(|b| {
                    b.move_to(Point::new(c.x, c.y - r));
                    b.line_to(Point::new(c.x + r, c.y));
                    b.line_to(Point::new(c.x, c.y + r));
                    b.line_to(Point::new(c.x - r, c.y));
                    b.close();
                })
            };
            f.fill(&diamond(7.0), t.bg_200);
            f.fill(&diamond(5.2), t.warn);
        }

        // 5. Best feasible marker: bold ok dot with halo.
        if let Some(best) = self.points.iter().find(|p| p.is_best) {
            let c = self.to_px(plot, best.x, best.y);
            f.fill(&Path::circle(c, 7.5), t.bg_200);
            f.fill(&Path::circle(c, 5.5), t.ok);
            f.stroke(&Path::circle(c, 7.0), Stroke::default().with_color(t.ok).with_width(1.5));
        }

        // 6. Selected candidate highlight ring (when inspecting another design).
        if let Some(sel) = self.points.iter().find(|p| p.is_selected && !p.is_best) {
            let c = self.to_px(plot, sel.x, sel.y);
            f.stroke(&Path::circle(c, 7.5), Stroke::default().with_color(t.ink).with_width(1.8));
        }

        // 7. Hover callout.
        if let Some(&i) = hovered.as_ref().filter(|&&i| i < self.points.len()) {
            let p = &self.points[i];
            let c = self.to_px(plot, p.x, p.y);
            f.stroke(&Path::circle(c, 8.0), Stroke::default().with_color(t.ink_muted).with_width(1.2));
            let tag = if p.is_best {
                " · Best"
            } else if p.pareto {
                " · Pareto"
            } else if !p.feasible {
                " · Infeasible"
            } else {
                ""
            };
            let motor_part = p.motor.as_deref().map_or_else(String::new, |m| format!(" · {m}"));
            let nose_part = p.nose_shape.as_deref().map_or_else(String::new, |s| format!(" · {s}"));
            let raw_tip =
                format!("#{}{motor_part}{nose_part} · {:.1} {} · {:.2} {} · {:.2} cal{tag}", p.index + 1, p.y, self.y_unit, p.x, self.x_unit, p.margin);
            let max_w = (plot.width - 8.0).max(24.0);
            let max_chars = ((max_w - 12.0) / 6.2).floor().max(1.0) as usize;
            let tip = if raw_tip.chars().count() > max_chars {
                let mut s: String = raw_tip.chars().take(max_chars.saturating_sub(1)).collect();
                s.push('…');
                s
            } else {
                raw_tip
            };
            let w = (tip.chars().count() as f32 * 6.2 + 12.0).min(max_w);
            let bx = (c.x + 10.0).min(right - w - 4.0).max(plot.x + 4.0);
            let by = (c.y - 24.0).clamp(plot.y + 4.0, (bottom - 22.0).max(plot.y + 4.0));
            f.fill_rectangle(Point::new(bx, by), Size::new(w, 18.0), t.bg_400);
            f.stroke_rectangle(Point::new(bx, by), Size::new(w, 18.0), Stroke::default().with_color(t.line_200).with_width(1.0));
            put(&mut f, &tip, Point::new(bx + 6.0, by + 9.0), t.ink, FONT_SMALL, Alignment::Left, alignment::Vertical::Center);
        }

        vec![f.into_geometry()]
    }

    fn mouse_interaction(&self, hovered: &Self::State, _bounds: Rectangle, _cursor: mouse::Cursor) -> mouse::Interaction {
        if hovered.is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

/// External legend chips for the Pareto plot header bar.
pub(super) fn pareto_legend<'a>() -> Element<'a, Message> {
    let entries: [(SeriesColor, &str); 5] = [
        (SeriesColor::Series(1), "Feasible"),
        (SeriesColor::Err, "Infeasible"),
        (SeriesColor::Accent, "Pareto"),
        (SeriesColor::Warn, "Baseline"),
        (SeriesColor::Ok, "Best"),
    ];
    let chips: Vec<Element<'a, Message>> = entries
        .into_iter()
        .map(|(color, name)| {
            let swatch = container(Space::new())
                .width(7)
                .height(7)
                .style(move |theme: &Theme| container::Style { background: Some(color.resolve(theme::tokens(theme)).into()), ..container::Style::default() });
            let label = text(name).font(MONO).size(10.5).style(theme::muted);
            container(row![swatch, label].spacing(SPACE_1 + 1.0).align_y(alignment::Vertical::Center))
                .padding([2.0, 6.0])
                .style(|theme: &Theme| {
                    let t = theme::tokens(theme);
                    container::Style { background: Some(t.bg_200.into()), border: theme::frame(t.line_100), ..container::Style::default() }
                })
                .boxed()
        })
        .collect();
    row(chips).spacing(SPACE_1 + 2.0).align_y(alignment::Vertical::Center).boxed()
}

/// Interactive Pareto scatter plot (legend lives in the header bar above).
pub(super) fn pareto_plot<'a>(run: &'a Run, axis: ParetoAxis, units: UnitSystem) -> Element<'a, Message> {
    Canvas::new(ParetoCanvas::from_run(run, axis, units)).width(Fill).height(Fill).boxed()
}

/// Whether `val` improves on `base` for `goal`.
fn improved_goal(goal: Goal, val: f64, base: f64) -> bool {
    match goal {
        Goal::MaxApogee | Goal::MaxVelocity => val > base,
        Goal::MinApogee | Goal::MinVelocity | Goal::MinLandingDistance | Goal::MinMass => val < base,
        Goal::TargetApogee(t) | Goal::TargetMargin(t) => (val - t).abs() < (base - t).abs(),
    }
}

/// Ranked top-candidates table with fixed scannable columns (variable diff lives in the right panel).
pub(super) fn table<'a>(run: &'a Run, axis: ParetoAxis, units: UnitSystem) -> Element<'a, Message> {
    let best = run.best().map(|b| b.index);
    let selected = run.selected_row().map(|s| s.index);
    let pareto: HashSet<usize> = run.pareto_indices(axis).into_iter().collect();
    let base_goal = run.baseline().map(|b| b.goal).filter(|v| v.is_finite());

    let duplicate_axis = duplicates_axis(run.goal, axis);
    let (primary_q, primary_label) = if duplicate_axis { (Quantity::Altitude, "Apogee") } else { run.goal_kind.quantity() };
    let (axis_q, axis_label) = match axis {
        ParetoAxis::Mass => (Quantity::Mass, "Mass"),
        ParetoAxis::Drift => (Quantity::Altitude, "Drift"),
    };
    let robust_note = if run.robust.is_some() { " · 90%" } else { "" };
    let (delta_q, _) = run.goal_kind.quantity();
    let delta_u = delta_q.unit_for(units);

    let head_cell = |s: String, width: Length, left: bool| -> Element<'a, Message> {
        let t = text(s).font(MONO).size(TEXT_LABEL).width(width).wrapping(Wrapping::None).ellipsis(Ellipsis::End).style(theme::faint);
        (if left { t } else { t.align_x(alignment::Horizontal::Right) }).boxed()
    };
    let val_cell = |s: String, width: Length, left: bool, style: fn(&Theme) -> text::Style| -> Element<'a, Message> {
        let t = text(s).font(MONO).size(12.0).width(width).wrapping(Wrapping::None).ellipsis(Ellipsis::End).style(style);
        (if left { t } else { t.align_x(alignment::Horizontal::Right) }).boxed()
    };

    let has_motor = run.has_motor();
    let has_nose = run.has_nose_shape();
    let mut heads = vec![head_cell("Eval".into(), Length::Fixed(38.0), true), head_cell("Stage".into(), Length::Fixed(48.0), true)];
    if has_motor {
        heads.push(head_cell("Motor".into(), Length::Fixed(96.0), true));
    }
    if has_nose {
        heads.push(head_cell("Nose".into(), Length::Fixed(96.0), true));
    }
    heads.extend([
        head_cell(format!("{primary_label} · {}{robust_note}", primary_q.unit_for(units).symbol), Length::FillPortion(2), false),
        head_cell("Margin".into(), Length::Fixed(58.0), false),
        head_cell("Flutter".into(), Length::Fixed(58.0), false),
        head_cell(format!("{axis_label} · {}", axis_q.unit_for(units).symbol), Length::FillPortion(2), false),
        head_cell("Δ".into(), Length::Fixed(72.0), false),
        head_cell("State".into(), Length::Fixed(48.0), false),
    ]);
    let head = container(row(heads).spacing(SPACE_2)).padding([SPACE_2, SPACE_3]);

    let ranked = run.ranked();
    let rows = column(
        ranked
            .into_iter()
            .map(|r| {
                let is_best = Some(r.index) == best;
                let is_selected = Some(r.index) == selected;
                let is_pareto = pareto.contains(&r.index);
                let evaluation = format!("#{}", r.index + 1);
                let rank_style: fn(&Theme) -> text::Style =
                    if is_best && r.feasible { |th| text::Style { color: Some(theme::tokens(th).ok), selection: None } } else { theme::ink };
                let primary_val = if duplicate_axis {
                    r.metrics.map_or_else(|| "—".into(), |m| ui::readout(m.apogee, primary_q, units).0)
                } else if r.goal.is_finite() {
                    ui::readout(r.goal, primary_q, units).0
                } else {
                    "—".into()
                };
                let margin_str = r.metrics.map_or_else(|| "—".into(), |m| format!("{:.2}", m.margin));
                let flutter_str = r.metrics.and_then(|m| m.flutter_margin).map_or_else(|| "—".into(), |f| format!("{f:.2}×"));
                let axis_str = r.metrics.map_or_else(|| "—".into(), |m| ui::readout(axis.value(&m), axis_q, units).0);

                let (delta_str, delta_style): (String, fn(&Theme) -> text::Style) = if r.stage == Stage::Baseline {
                    ("base".into(), theme::faint)
                } else if let (Some(bg), true) = (base_goal, r.goal.is_finite()) {
                    let d = delta_u.from_si(r.goal) - delta_u.from_si(bg);
                    let eps = 10f64.powi(-(delta_u.decimals as i32)) * 0.5;
                    if d.abs() < eps {
                        ("0".into(), theme::faint)
                    } else {
                        let sign = if d > 0.0 { "+" } else { "" };
                        let st: fn(&Theme) -> text::Style = if improved_goal(run.goal, r.goal, bg) {
                            |th| text::Style { color: Some(theme::tokens(th).ok), selection: None }
                        } else {
                            |th| text::Style { color: Some(theme::tokens(th).warn), selection: None }
                        };
                        (format!("{sign}{d:.prec$}", prec = delta_u.decimals), st)
                    }
                } else {
                    ("—".into(), theme::faint)
                };

                let (ok_str, ok_style): (&str, fn(&Theme) -> text::Style) = match (r.feasible, is_pareto) {
                    _ if r.metrics.is_none() || !r.score.is_finite() => ("Failed", |th| text::Style { color: Some(theme::tokens(th).err), selection: None }),
                    (true, true) => ("★", |th| text::Style { color: Some(theme::tokens(th).accent), selection: None }),
                    (true, false) => ("✓", |th| text::Style { color: Some(theme::tokens(th).ok), selection: None }),
                    (false, _) => ("✗", |th| text::Style { color: Some(theme::tokens(th).err), selection: None }),
                };

                let mut cells =
                    vec![val_cell(evaluation, Length::Fixed(38.0), true, rank_style), val_cell(r.stage.tag().into(), Length::Fixed(48.0), true, theme::faint)];
                if has_motor {
                    let motor_str = r.motor.as_ref().map_or_else(|| "—".into(), |m| m.designation.clone());
                    cells.push(val_cell(motor_str, Length::Fixed(96.0), true, theme::ink));
                }
                if has_nose {
                    let nose_str = r.nose_shape.map_or_else(|| "—".into(), |(_, s)| nose_shape_label(s));
                    cells.push(val_cell(nose_str, Length::Fixed(96.0), true, theme::ink));
                }
                cells.extend([
                    val_cell(primary_val, Length::FillPortion(2), false, theme::ink),
                    val_cell(margin_str, Length::Fixed(58.0), false, theme::ink),
                    val_cell(flutter_str, Length::Fixed(58.0), false, theme::muted),
                    val_cell(axis_str, Length::FillPortion(2), false, theme::ink),
                    val_cell(delta_str, Length::Fixed(72.0), false, delta_style),
                    val_cell(ok_str.into(), Length::Fixed(48.0), false, ok_style),
                ]);

                let idx = r.index;
                button(row(cells).spacing(SPACE_2).align_y(alignment::Vertical::Center))
                    .width(Fill)
                    .padding([5.0, SPACE_3])
                    .on_press(Message::Optimize(Msg::Select(idx)))
                    .style(move |theme: &Theme, status| {
                        let t = theme::tokens(theme);
                        let background = if is_selected {
                            Some(t.bg_300.into())
                        } else if matches!(status, button::Status::Hovered) {
                            Some(t.bg_200.into())
                        } else {
                            None
                        };
                        let border = if is_selected { theme::frame(t.accent) } else { iced::Border::default() };
                        button::Style { background, border, text_color: t.ink, ..button::Style::default() }
                    })
                    .boxed()
            })
            .collect::<Vec<_>>(),
    )
    .spacing(1);

    column![head, rule(), scrollable(rows).direction(theme::thin_scrollbar()).style(theme::scroll).height(Fill)].boxed()
}
