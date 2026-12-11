//! The side view's canvas overlay: the body, the axis, ticks, hover readout, wall Cp and the mouse.

use super::camera::{Camera, ScreenTransform};
use super::common::{compact_number, double_click, draw_text, readout_panel, stroke};
use super::prepared::Prepared;
use super::{Hover, Msg};
use bowshock_ui::theme;
use bowshock_ui::units::Unit;
use bowshock_ui::widgets::plot::ticks::{fmt_fixed, nice_ticks, range_decimals};
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, LineDash, Path, Stroke};
use iced::{alignment, mouse, Point, Rectangle, Renderer, Size, Theme, Vector};
use std::time::Instant;

const PLOT_TOP: f32 = 8.0;
const AXIS_H: f32 = 16.0;
/// Height of the wall Cp plot under the picture, axis labels included.
pub(super) const WALL_H: f32 = 84.0;

/// The mouse state of the overlay.
#[derive(Default)]
pub(super) struct Interaction {
    drag: Option<Point>,
    /// The drag began over the wall plot: it moves the picture along x only.
    drag_wall: bool,
    reported: Size,
    hovering: bool,
    last_click: Option<(Instant, Point)>,
}

pub(super) struct Overlay<'a> {
    pub(super) picture: &'a Prepared,
    /// The lower half, when the flow below the axis is not the mirror of the one above it.
    pub(super) lower: Option<&'a Prepared>,
    pub(super) camera: Camera,
    /// Height of the wall plot under the picture (0: none).
    pub(super) wall: f32,
    pub(super) hover: Option<&'a Hover>,
    pub(super) unit: &'static Unit,
    pub(super) caption: String,
}

impl Overlay<'_> {
    fn field(&self, bounds: Rectangle) -> Size {
        Size::new(bounds.width, (bounds.height - self.wall).max(1.0))
    }

    /// The picture of the half of the plane `lower` selects.
    fn half(&self, lower: bool) -> &Prepared {
        if lower {
            self.lower.unwrap_or(self.picture)
        } else {
            self.picture
        }
    }

    /// The line under the pointer: where it is, and what the flow there is.
    fn readout(&self) -> String {
        let Some(h) = self.hover else { return "hover for values · wheel zooms · drag pans".to_string() };
        let u = self.unit;
        let place = format!("x {:.1} {} · r {:.1} {}", u.from_si(h.x), u.symbol, u.from_si(h.r), u.symbol);
        match h.cell.filter(|_| h.in_field) {
            Some(c) => {
                let p = self.half(h.lower);
                // the density gradient per unit of the user's length, over the free-stream density
                let grad = f64::from(p.gradient[c]) * u.to_si;
                format!("{place} · M {:.2} · Cp {:+.2} · ∇ρ/ρ∞ {} /{}", p.mach[c], p.cp[c], compact_number(grad), u.symbol)
            }
            None if h.in_field => format!("{place} · body"),
            None => match self.half(h.lower).wall_cp_at(h.x) {
                Some(cp) => format!("x {:.1} {} · wall Cp {cp:+.3}", u.from_si(h.x), u.symbol),
                None => format!("x {:.1} {}", u.from_si(h.x), u.symbol),
            },
        }
    }
}

impl canvas::Program<Msg> for Overlay<'_> {
    type State = Interaction;

    fn update(&self, st: &mut Interaction, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Msg>> {
        let field = self.field(bounds);
        if st.reported != field {
            st.reported = field;
            return Some(Action::publish(Msg::Resized(field)));
        }
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let p = cursor.position_in(bounds)?;
                if double_click(&mut st.last_click, p) {
                    return Some(Action::publish(Msg::Fit).and_capture());
                }
                st.drag = Some(p);
                st.drag_wall = p.y >= field.height;
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => st.drag.take().map(|_| Action::capture()),
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let local = cursor.position_in(bounds);
                if let (Some(from), Some(p)) = (st.drag, local) {
                    st.drag = Some(p);
                    let by = Vector::new(p.x - from.x, if st.drag_wall { 0.0 } else { p.y - from.y });
                    return Some(Action::publish(Msg::Pan(by)).and_capture());
                }
                match local {
                    Some(p) => {
                        st.hovering = true;
                        Some(Action::publish(Msg::Hover(Some(p))))
                    }
                    None => std::mem::take(&mut st.hovering).then(|| Action::publish(Msg::Hover(None))),
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                st.drag = None;
                std::mem::take(&mut st.hovering).then(|| Action::publish(Msg::Hover(None)))
            }
            Event::Mouse(mouse::Event::WheelScrolled { .. } | mouse::Event::PinchGesture { .. }) => {
                let p = cursor.position_in(bounds)?;
                let factor = match event {
                    Event::Mouse(mouse::Event::PinchGesture { delta, .. }) => bowshock_ui::widgets::pinch::factor(*delta),
                    Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                        let lines = match delta {
                            mouse::ScrollDelta::Lines { y, .. } => *y,
                            mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                        };
                        1.176f32.powf(lines)
                    }
                    _ => return None,
                };
                // over the wall plot the zoom keeps the x under the pointer and the picture's own y
                let at = if p.y >= field.height { Point::new(p.x, field.height / 2.0) } else { p };
                Some(Action::publish(Msg::Zoom { factor, at }).and_capture())
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, st: &Interaction, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if st.drag.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }

    fn draw(&self, _: &Interaction, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        use iced::advanced::text::Alignment::{Center, Left, Right};
        let t = theme::tokens(theme);
        let field = self.field(bounds);
        let xf = ScreenTransform { camera: self.camera, size: field };
        let mut f = Frame::new(renderer, bounds.size());
        let picture = self.picture;

        // inside the picture: the axis, the body on top of the flow, the pointer
        f.with_clip(Rectangle::new(Point::ORIGIN, field), |f| {
            let axis = xf.to_screen(0.0, 0.0).y.floor() + 0.5;
            f.stroke(
                &Path::line(Point::new(0.0, axis), Point::new(field.width, axis)),
                Stroke { line_dash: LineDash { segments: &[5.0, 4.0], offset: 0 }, ..stroke(t.ink_muted.scale_alpha(0.6), 1.0) },
            );
            let low = self.half(true);
            if picture.outline.len() > 2 {
                let body = Path::new(|b| {
                    let up = |p: &[f32; 2]| xf.to_screen(f64::from(p[0]), f64::from(p[1]));
                    let down = |p: &[f32; 2]| xf.to_screen(f64::from(p[0]), -f64::from(p[1]));
                    b.move_to(up(&picture.outline[0]));
                    picture.outline[1..].iter().for_each(|p| b.line_to(up(p)));
                    low.outline.iter().rev().for_each(|p| b.line_to(down(p)));
                    b.close();
                });
                f.fill(&body, t.part_body);
                f.stroke(&body, stroke(t.ink, 1.2));
            }
            if let Some(h) = self.hover.filter(|h| h.in_field) {
                f.stroke(&Path::circle(h.at, 4.0), stroke(t.accent, 1.5));
            }
        });
        f.stroke(&Path::rectangle(Point::ORIGIN, field), stroke(t.line_200, 1.0));

        // the x axis the picture and the wall plot share: ticks in the user's unit
        let (x_lo, x_hi) = (xf.to_data(Point::ORIGIN).0, xf.to_data(Point::new(field.width, 0.0)).0);
        let (u_lo, u_hi) = (self.unit.from_si(x_lo), self.unit.from_si(x_hi));
        let decimals = range_decimals(u_hi - u_lo);
        let x_ticks: Vec<(f32, String)> =
            nice_ticks(u_lo, u_hi, 8).into_iter().map(|v| (xf.to_screen(self.unit.to_si(v), 0.0).x.floor() + 0.5, fmt_fixed(v, decimals.min(3)))).collect();
        for (x, _) in &x_ticks {
            f.stroke(&Path::line(Point::new(*x, field.height - 5.0), Point::new(*x, field.height)), stroke(t.line_200, 1.0));
        }

        // the readout has the corner; the caption keeps the other one only if the two fit side by side
        let readout = self.readout();
        if !self.caption.is_empty() && 6.6 * (self.caption.chars().count() + readout.chars().count()) as f32 + 48.0 < field.width {
            readout_panel(&mut f, t, &self.caption, Point::new(field.width - 8.0, 8.0), true);
        }
        readout_panel(&mut f, t, &readout, Point::new(8.0, 8.0), false);

        // the wall Cp
        if self.wall > 0.0 {
            let (top, bottom) = (field.height + PLOT_TOP, bounds.height - AXIS_H);
            let wall = &picture.wall;
            let low_wall: &[(f64, f64)] = self.lower.map_or(&[], |l| &l.wall);
            let (lo, hi) = wall.iter().chain(low_wall).fold((0.0f64, 0.0f64), |(l, h), p| (l.min(p.1), h.max(p.1)));
            let (lo, hi) = if hi - lo < 0.1 { (lo - 0.05, hi + 0.05) } else { (lo, hi) };
            let pad = 0.06 * (hi - lo);
            let (lo, hi) = (lo - pad, hi + pad);
            let py = |cp: f64| top + (1.0 - ((cp - lo) / (hi - lo)) as f32) * (bottom - top);
            f.with_clip(Rectangle::new(Point::new(0.0, field.height), Size::new(bounds.width, self.wall)), |f| {
                for (x, _) in &x_ticks {
                    f.stroke(&Path::line(Point::new(*x, top), Point::new(*x, bottom)), stroke(t.line_100, 1.0));
                }
                for v in nice_ticks(lo, hi, 3) {
                    let y = py(v).floor() + 0.5;
                    f.stroke(&Path::line(Point::new(0.0, y), Point::new(bounds.width, y)), stroke(if v == 0.0 { t.line_200 } else { t.line_100 }, 1.0));
                    draw_text(f, &fmt_fixed(v, 1), Point::new(4.0, y - 1.0), t.ink_faint, 10.0, Left, alignment::Vertical::Bottom);
                }
                let curve = |points: &[(f64, f64)]| {
                    Path::new(|b| {
                        let at = |p: &(f64, f64)| Point::new(xf.to_screen(p.0, 0.0).x, py(p.1));
                        b.move_to(at(&points[0]));
                        points[1..].iter().for_each(|p| b.line_to(at(p)));
                    })
                };
                if wall.len() > 1 {
                    f.stroke(&curve(&wall[..]), stroke(t.ink, 1.5));
                }
                if low_wall.len() > 1 {
                    f.stroke(&curve(low_wall), Stroke { line_dash: LineDash { segments: &[5.0, 3.0], offset: 0 }, ..stroke(t.ink_muted, 1.5) });
                }
                let label = if self.lower.is_some() { "Cp at the wall · lee solid, windward dashed" } else { "Cp at the wall" };
                draw_text(f, label, Point::new(bounds.width - 6.0, top + 1.0), t.ink_faint, 10.0, Right, alignment::Vertical::Top);
                if let Some(h) = self.hover {
                    let x = xf.to_screen(h.x, 0.0).x;
                    f.stroke(&Path::line(Point::new(x, top), Point::new(x, bottom)), stroke(t.accent.scale_alpha(0.8), 1.0));
                    let shown = self.half(h.lower);
                    if let Some(cp) = shown.wall_cp_at(h.x) {
                        f.stroke(&Path::circle(Point::new(x, py(cp)), 3.0), stroke(t.accent, 1.5));
                    }
                }
            });
            for (x, label) in &x_ticks {
                draw_text(&mut f, label, Point::new(*x, bottom + 3.0), t.ink_faint, 10.0, Center, alignment::Vertical::Top);
            }
            draw_text(&mut f, self.unit.symbol, Point::new(bounds.width - 4.0, bottom + 3.0), t.ink_faint, 10.0, Right, alignment::Vertical::Top);
        } else {
            for (x, label) in &x_ticks {
                draw_text(&mut f, label, Point::new(*x, field.height - 8.0), t.ink_faint, 10.0, Center, alignment::Vertical::Bottom);
            }
        }
        vec![f.into_geometry()]
    }
}
