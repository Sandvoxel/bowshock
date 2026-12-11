//! The curve view's data and canvases.

use iced::widget::canvas::{self, Frame, Geometry, LineDash, LineJoin, Path, Stroke, Text};
use iced::{alignment, mouse, Color, Pixels, Point, Rectangle, Renderer, Theme};

use super::{name, phase_of};
use crate::analyze::solve::{Outcome, Slot, Tracker, Unit};
use crate::analyze::Message;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::widgets::plot::ticks::{fmt_fixed, nice_ticks};
use bowshock_ui::widgets::plot::SeriesColor;

/// A solved point on the curve.
#[derive(Debug, Clone, PartialEq)]
pub struct SolvedMark {
    /// Mach number.
    pub x: f64,
    /// The value (the reference's, or the last solved, where the solver gave none).
    pub y: f64,
    /// How it ended.
    pub outcome: Outcome,
}

/// One curve: the points solved and the points to come.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveData {
    /// The curve's name (`Cd`, `CN at 6°`).
    pub label: String,
    /// Its colour.
    pub color: SeriesColor,
    /// The solved points, in Mach order.
    pub solved: Vec<SolvedMark>,
    /// The points to come (the one in flight included) at the value they are expected at.
    pub pending: Vec<(f64, f64)>,
}

/// What the curve view draws.
#[derive(Debug, Clone, PartialEq)]
pub struct PlotData {
    /// Mach range.
    pub x: (f64, f64),
    /// Value range (from zero).
    pub y: (f64, f64),
    /// The reference method's curve and its name.
    pub reference: Option<(String, Vec<(f64, f64)>)>,
    /// The curves: one for the drag table, one per angle for the 3D solve.
    pub curves: Vec<CurveData>,
    /// The points in flight (one per busy machine) at the monitor's value now.
    pub live: Vec<(f64, f64)>,
    /// The quantity (`Cd` or `CN`).
    pub quantity: &'static str,
}

/// Value of the piecewise-linear `curve` at `x`, held at its ends.
fn at(curve: &[(f64, f64)], x: f64) -> Option<f64> {
    let (first, last) = (curve.first()?, curve.last()?);
    if x <= first.0 {
        return Some(first.1);
    }
    if x >= last.0 {
        return Some(last.1);
    }
    let i = curve.partition_point(|p| p.0 <= x);
    let (a, b) = (curve[i - 1], curve[i]);
    Some(a.1 + (b.1 - a.1) * (x - a.0) / (b.0 - a.0))
}

/// What the curve view draws for `t`. A point to come (or one without a value) sits on the reference curve, else at the nearest
/// solved point of its curve, else at 0.5.
pub fn plot_data(t: &Tracker, reference: Option<(String, Vec<(f64, f64)>)>) -> PlotData {
    let phase = t.phase();
    let in_phase = |u: &Unit| phase_of(u) == phase;
    let mut machs: Vec<f64> = Vec::new();
    for u in t.units().iter().filter(|u| in_phase(u)) {
        if machs.last().is_none_or(|l| (l - u.mach).abs() > 1e-9) {
            machs.push(u.mach);
        }
    }
    let (lo, hi) = (machs.first().copied().unwrap_or(0.0), machs.last().copied().unwrap_or(1.0));
    let pad = if hi > lo { 0.04 * (hi - lo) } else { 0.1 };
    let mut alphas: Vec<Option<f64>> = Vec::new();
    for u in t.units().iter().filter(|u| in_phase(u)) {
        if !alphas.contains(&u.alpha_deg) {
            alphas.push(u.alpha_deg);
        }
    }
    let quantity = name(phase);
    let ref_curve = reference.as_ref().map(|r| r.1.as_slice()).unwrap_or_default();
    let mut curves = Vec::new();
    for (k, alpha) in alphas.iter().enumerate() {
        let units: Vec<(usize, &Unit)> = t.units().iter().enumerate().filter(|(_, u)| u.alpha_deg == *alpha).collect();
        let solved_values: Vec<(f64, f64)> =
            units.iter().filter_map(|(i, u)| if let Slot::Done(d) = t.slot(*i) { d.value.map(|v| (u.mach, v)) } else { None }).collect();
        let expected = |mach: f64| -> f64 {
            at(ref_curve, mach).or_else(|| solved_values.iter().min_by(|a, b| (a.0 - mach).abs().total_cmp(&(b.0 - mach).abs())).map(|p| p.1)).unwrap_or(0.5)
        };
        let (mut solved, mut pending) = (Vec::new(), Vec::new());
        for (i, u) in &units {
            match t.slot(*i) {
                Slot::Done(d) => solved.push(SolvedMark { x: u.mach, y: d.value.unwrap_or_else(|| expected(u.mach)), outcome: d.outcome }),
                _ => pending.push((u.mach, expected(u.mach))),
            }
        }
        let (label, color) = match alpha {
            None => (quantity.to_string(), SeriesColor::Ink),
            Some(a) => (format!("{quantity} at {a:.0}°"), SeriesColor::Series(k as u8 + 1)),
        };
        curves.push(CurveData { label, color, solved, pending });
    }
    let mut top = ref_curve.iter().filter(|p| p.0 >= lo - pad && p.0 <= hi + pad).map(|p| p.1).fold(0.0f64, f64::max);
    for c in &curves {
        top = c.solved.iter().map(|m| m.y).chain(c.pending.iter().map(|p| p.1)).fold(top, f64::max);
    }
    let y = (0.0, (top * 1.12).max(0.1));
    // The solver's first iterations swing far off the answer (a real run reports a Cd of 1.43 before it settles at 0.41): the ring
    // is held at the edge of the range, not the range stretched to it.
    let live = t.lives().filter_map(|(u, l)| l.monitor.is_finite().then_some((u.mach, l.monitor.clamp(y.0, y.1)))).collect();
    PlotData { x: (lo - pad, hi + pad), y, reference, curves, live, quantity }
}

/// The canvas of [`PlotData`].
pub(super) struct SolvePlot {
    pub(super) data: PlotData,
}

const GUTTER_L: f32 = 46.0;
const GUTTER_R: f32 = 18.0;
const GUTTER_T: f32 = 34.0;
const GUTTER_B: f32 = 40.0;

fn put(frame: &mut Frame, content: &str, at: Point, color: Color, size: f32, ax: iced::advanced::text::Alignment, ay: alignment::Vertical) {
    frame.fill_text(Text { content: content.to_string(), position: at, color, size: Pixels(size), font: MONO, align_x: ax, align_y: ay, ..Text::default() });
}

fn polyline(points: &[Point]) -> Path {
    Path::new(|b| {
        b.move_to(points[0]);
        points[1..].iter().for_each(|p| b.line_to(*p));
    })
}

fn stroke<'a>(color: Color, width: f32, dash: Option<&'a [f32]>) -> Stroke<'a> {
    let s = Stroke::default().with_color(color).with_width(width).with_line_join(LineJoin::Round);
    match dash {
        Some(segments) => Stroke { line_dash: LineDash { segments, offset: 0 }, ..s },
        None => s,
    }
}

impl canvas::Program<Message> for SolvePlot {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        use iced::advanced::text::Alignment::{Center, Left, Right};
        let t = theme::tokens(theme);
        let d = &self.data;
        let mut f = Frame::new(renderer, bounds.size());
        let plot = Rectangle {
            x: GUTTER_L,
            y: GUTTER_T,
            width: (bounds.width - GUTTER_L - GUTTER_R).max(10.0),
            height: (bounds.height - GUTTER_T - GUTTER_B).max(10.0),
        };
        let px = |x: f64| plot.x + ((x - d.x.0) / (d.x.1 - d.x.0)) as f32 * plot.width;
        let py = |y: f64| plot.y + plot.height - ((y - d.y.0) / (d.y.1 - d.y.0)) as f32 * plot.height;

        // grid and ticks
        for v in nice_ticks(d.y.0, d.y.1, ((plot.height / 24.0) as usize).clamp(2, 5)) {
            let y = py(v).floor() + 0.5;
            f.stroke(&Path::line(Point::new(plot.x, y), Point::new(plot.x + plot.width, y)), stroke(t.line_100, 1.0, None));
            put(&mut f, &fmt_fixed(v, if d.y.1 > 2.0 { 1 } else { 2 }), Point::new(plot.x - 6.0, y), t.ink_faint, 10.5, Right, alignment::Vertical::Center);
        }
        for v in nice_ticks(d.x.0, d.x.1, 8) {
            let x = px(v).floor() + 0.5;
            f.stroke(&Path::line(Point::new(x, plot.y), Point::new(x, plot.y + plot.height)), stroke(t.line_100, 1.0, None));
            put(&mut f, &fmt_fixed(v, 1), Point::new(x, plot.y + plot.height + 5.0), t.ink_faint, 10.5, Center, alignment::Vertical::Top);
        }
        put(&mut f, "Mach number", Point::new(plot.x + plot.width / 2.0, plot.y + plot.height + 20.0), t.ink_faint, 10.5, Center, alignment::Vertical::Top);
        put(&mut f, d.quantity, Point::new(plot.x - 6.0, plot.y - 2.0), t.ink_faint, 10.5, Right, alignment::Vertical::Bottom);
        f.stroke(&Path::rectangle(Point::new(plot.x, plot.y), plot.size()), stroke(t.line_200, 1.0, None));

        // the reference: faint, under everything
        if let Some((label, curve)) = &d.reference {
            let pts: Vec<Point> = curve.iter().filter(|p| p.0 >= d.x.0 && p.0 <= d.x.1).map(|p| Point::new(px(p.0), py(p.1))).collect();
            if pts.len() > 1 {
                f.stroke(&polyline(&pts), stroke(t.ink_faint, 1.4, None));
                // the reference's name: in the header row, left, clear of the data
                put(&mut f, label, Point::new(plot.x, 10.0), t.ink_faint, 10.5, Left, alignment::Vertical::Center);
            }
        }

        for c in &d.curves {
            let color = c.color.resolve(t);
            // the solved curve, solid
            let solved: Vec<Point> = c.solved.iter().map(|m| Point::new(px(m.x), py(m.y))).collect();
            if solved.len() > 1 {
                f.stroke(&polyline(&solved), stroke(color, 1.8, None));
            }
            // the rest, dashed from the last solved point through the points to come
            let mut rest: Vec<Point> = solved.last().copied().into_iter().collect();
            rest.extend(c.pending.iter().map(|p| Point::new(px(p.0), py(p.1))));
            if rest.len() > 1 {
                f.stroke(&polyline(&rest), stroke(t.ink_muted, 1.2, Some(&[5.0, 4.0])));
            }
            for p in &c.pending {
                f.fill(&Path::circle(Point::new(px(p.0), py(p.1)), 3.6), t.bg_000);
                f.stroke(&Path::circle(Point::new(px(p.0), py(p.1)), 3.6), stroke(t.ink_muted, 1.3, None));
            }
            for m in &c.solved {
                let at = Point::new(px(m.x), py(m.y));
                if m.outcome.is_settled() {
                    f.fill(&Path::circle(at, 3.8), color);
                } else {
                    // a point that did not settle (or has no value): a warning triangle
                    let tri = Path::new(|b| {
                        b.move_to(Point::new(at.x, at.y - 6.0));
                        b.line_to(Point::new(at.x + 5.5, at.y + 4.0));
                        b.line_to(Point::new(at.x - 5.5, at.y + 4.0));
                        b.close();
                    });
                    f.fill(&tri, t.warn);
                    if m.outcome == Outcome::Fallback {
                        f.stroke(&tri, stroke(t.bg_000, 1.2, None));
                    }
                }
            }
        }
        for &(mach, y) in &d.live {
            let at = Point::new(px(mach), py(y));
            f.stroke(&Path::circle(at, 7.0), stroke(t.accent, 1.8, None));
            f.fill(&Path::circle(at, 2.2), t.accent);
        }

        // the key: a header row above the plot, right-aligned, so no label sits on data
        let labels = ["solved", "to come", "not settled", "solving now"];
        let shown = if d.live.is_empty() { &labels[..3] } else { &labels[..] };
        let width: f32 = shown.iter().map(|l| 28.0 + 6.3 * l.chars().count() as f32).sum::<f32>() - 14.0;
        let mut x = (plot.x + plot.width - width).max(plot.x);
        let y = 10.0;
        let mut key = |f: &mut Frame, glyph: &dyn Fn(&mut Frame, Point), label: &str| {
            glyph(f, Point::new(x + 4.0, y));
            put(f, label, Point::new(x + 14.0, y), t.ink_muted, 10.5, Left, alignment::Vertical::Center);
            x += 14.0 + 6.3 * label.chars().count() as f32 + 14.0;
        };
        let ink = d.curves.first().map_or(t.ink, |c| c.color.resolve(t));
        key(&mut f, &|f, p| f.fill(&Path::circle(p, 3.8), ink), "solved");
        key(
            &mut f,
            &|f, p| {
                f.fill(&Path::circle(p, 3.6), t.bg_000);
                f.stroke(&Path::circle(p, 3.6), stroke(t.ink_muted, 1.3, None));
            },
            "to come",
        );
        key(
            &mut f,
            &|f, p| {
                f.fill(
                    &Path::new(|b| {
                        b.move_to(Point::new(p.x, p.y - 5.0));
                        b.line_to(Point::new(p.x + 5.0, p.y + 4.0));
                        b.line_to(Point::new(p.x - 5.0, p.y + 4.0));
                        b.close();
                    }),
                    t.warn,
                );
            },
            "not settled",
        );
        if !d.live.is_empty() {
            key(
                &mut f,
                &|f, p| {
                    f.stroke(&Path::circle(p, 5.5), stroke(t.accent, 1.6, None));
                    f.fill(&Path::circle(p, 2.0), t.accent);
                },
                "solving now",
            );
        }
        vec![f.into_geometry()]
    }
}

/// The trace of the monitor of the point in flight, with the band the stop rule wants its range to fit in.
pub(super) struct Trace<'a> {
    pub(super) history: &'a [(usize, f64)],
    pub(super) tolerance: Option<f64>,
}

impl<M> canvas::Program<M> for Trace<'_> {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let mut f = Frame::new(renderer, bounds.size());
        f.stroke(&Path::rectangle(Point::ORIGIN, bounds.size()), stroke(t.line_100, 1.0, None));
        let h = self.history;
        if h.len() >= 2 {
            let window = &h[h.len().saturating_sub(10)..];
            let mean = window.iter().map(|p| p.1).sum::<f64>() / window.len() as f64;
            let (mut lo, mut hi) = h.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, u), p| (l.min(p.1), u.max(p.1)));
            let band = self.tolerance.map(|tol| tol * mean.abs());
            if let Some(b) = band {
                lo = lo.min(mean - 0.5 * b);
                hi = hi.max(mean + 0.5 * b);
            }
            let span = (hi - lo).max(1e-12);
            let (x0, x1) = (h[0].0 as f64, h[h.len() - 1].0 as f64);
            let pad = 6.0;
            let px = |i: usize| pad + ((i as f64 - x0) / (x1 - x0).max(1.0)) as f32 * (bounds.width - 2.0 * pad);
            let py = |v: f64| pad + (1.0 - ((v - lo) / span) as f32) * (bounds.height - 2.0 * pad);
            if let Some(b) = band {
                let (top, bottom) = (py(mean + 0.5 * b), py(mean - 0.5 * b));
                f.fill_rectangle(
                    Point::new(px(window[0].0), top),
                    iced::Size::new(bounds.width - pad - px(window[0].0), (bottom - top).max(1.5)),
                    t.ok.scale_alpha(0.25),
                );
            }
            let trace: Vec<Point> = h.iter().map(|p| Point::new(px(p.0), py(p.1))).collect();
            f.stroke(&polyline(&trace), stroke(t.ink, 1.4, None));
        }
        vec![f.into_geometry()]
    }
}
