//! The canvas on top of the 3D picture: the axes, the free-stream arrow, the readout under the pointer, the colour bars and the mouse.

use super::super::common::{colour_ramp, compact_number, double_click, draw_text, panel_width, readout_panel, stroke};
use super::super::pick3::HitKind;
use super::super::scene3::{Scalar3, WallScalar};
use super::super::Msg;
use super::{SceneMsg, SceneState};
use bowshock_ui::camera::Camera;
use bowshock_ui::theme;
use bowshock_ui::tokens::Tokens;
use bowshock_ui::units::Unit;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path};
use iced::{alignment, keyboard, mouse, Point, Rectangle, Renderer, Size, Theme, Vector};
use std::time::Instant;

impl SceneState {
    /// The lines under the pointer: what the flow or the wall there is, and where.
    pub fn readout(&self, unit: &'static Unit) -> Vec<String> {
        let (Some(h), Some(p)) = (&self.hover, &self.prepared) else { return vec!["hover for values · right-drag orbits · wheel zooms".to_string()] };
        let f = &*p.field;
        let at = h.hit.point;
        let place = format!("x {:.1} {} · r {:.1} {}", unit.from_si(f64::from(at[0])), unit.symbol, unit.from_si(f64::from(at[1].hypot(at[2]))), unit.symbol);
        match h.hit.kind {
            HitKind::Sheet { cell } => {
                let (i, j, k) = (cell % f.ni, cell / f.ni % f.nj, cell / (f.ni * f.nj));
                let v = p.cell_values(i, j, k);
                let rho = f.prim[cell][0];
                let grad = f64::from(f.density_gradient_at(i, j, k)) * unit.to_si;
                let eddy = if f.eddy_ratio.is_empty() { String::new() } else { format!(" · νt/ν {:.0}", v[3]) };
                vec![
                    format!("M {:.2} · Cp {:+.2} · ρ/ρ∞ {rho:.2}{eddy}", v[0], v[1]),
                    format!("{place} · ∇ρ/ρ∞ {} /{} · cell {i}, {j}, {k}", compact_number(grad), unit.symbol),
                ]
            }
            HitKind::Wall { face } => {
                let w = &f.walls[face];
                let cf = w.cf.iter().map(|c| c * c).sum::<f32>().sqrt();
                vec![format!("{} wall · Cp {:+.3} · |Cf| {:.4}", part_name(w.part), w.cp, cf), place]
            }
        }
    }

    /// The canvas on top of the picture.
    pub fn overlay(&self, caption: String, unit: &'static Unit, dark: bool) -> Overlay3 {
        let (fs, mach, alpha) = match &self.prepared {
            Some(p) => (p.field.freestream, p.field.mach, p.field.alpha_deg),
            None => ([1.0, 1.0, 0.0, 0.0, 0.7], 1.0, 0.0),
        };
        let mut bars = Vec::new();
        if self.walls {
            bars.push(Bar {
                stops: self.wall_scalar.stops(),
                labels: wall_labels(self.wall_scalar, self.wall_range()),
                mid: self.wall_scalar == WallScalar::Cp,
                title: "wall",
                fitted: self.fitted.wall.is_some_and(|(s, _)| s == self.wall_scalar),
            });
        }
        if !self.draws.is_empty() {
            bars.push(Bar {
                stops: self.scalar.stops(dark),
                labels: scalar_labels(self.scalar, self.sheet_range(), unit),
                mid: self.scalar == Scalar3::Cp,
                title: "sheet",
                fitted: self.fitted.sheet.is_some_and(|(s, _)| s == self.scalar),
            });
        }
        Overlay3 {
            camera: self.camera,
            hover: self.hover.map(|h| h.at),
            readout: self.readout(unit),
            caption,
            free_stream: [fs[2] as f32, fs[3] as f32, fs[1] as f32],
            mach,
            alpha,
            bars,
        }
    }
}

/// The name of a part for the readout.
fn part_name(part: bowshock_cfd::Part) -> String {
    use bowshock_cfd::Part;
    match part {
        Part::Nose => "Nose".to_string(),
        Part::Body => "Body".to_string(),
        Part::Base => "Base".to_string(),
        Part::Fin(n) => format!("Fin set {}", n + 1),
        Part::Appendage(n) => format!("Appendage {}", n + 1),
        Part::Jet => "Jet".to_string(),
        Part::Other => "Sting".to_string(),
    }
}

/// The labels at the ends of the sheet colour bar.
fn scalar_labels(s: Scalar3, (lo, hi): (f32, f32), unit: &'static Unit) -> (String, String) {
    match s {
        Scalar3::Mach => (format!("{lo:.2}"), format!("{hi:.2}")),
        Scalar3::Cp => (format!("{lo:+.2}"), format!("{hi:+.2}")),
        Scalar3::Schlieren => {
            let per = |log: f32| compact_number(10f64.powf(f64::from(log)) * unit.to_si);
            (per(lo), format!("{} /{}", per(hi), unit.symbol))
        }
        Scalar3::Eddy => (format!("{lo:.0}"), format!("{hi:.0}")),
    }
}

fn wall_labels(s: WallScalar, (lo, hi): (f32, f32)) -> (String, String) {
    match s {
        WallScalar::Cp => (format!("{lo:+.2}"), format!("{hi:+.2}")),
        WallScalar::Cf => (compact_number(f64::from(lo)), compact_number(f64::from(hi))),
    }
}

/// A colour bar with its end labels and a title.
struct Bar {
    stops: &'static [[u8; 3]],
    labels: (String, String),
    /// A tick at the middle (Cp: zero).
    mid: bool,
    title: &'static str,
    /// The range is the user's fit, not the default.
    fitted: bool,
}

impl Bar {
    /// Draws the bar on a panel with its top left at `at`, `width` wide.
    fn draw(&self, f: &mut Frame, at: Point, width: f32, t: &Tokens) {
        use iced::advanced::text::Alignment::{Left, Right};
        let (x0, x1) = (at.x + 100.0, at.x + width - 72.0);
        f.fill_rectangle(at, Size::new(width, 22.0), t.bg_100.scale_alpha(0.86));
        let outline = if self.fitted { t.accent } else { t.line_200 };
        colour_ramp(f, self.stops, (x0, x1), at.y + 6.0, 40, outline, self.mid.then_some(t.ink_muted));
        let cy = at.y + 11.0;
        draw_text(f, self.title, Point::new(at.x + 5.0, cy), t.ink_faint, 11.0, Left, alignment::Vertical::Center);
        draw_text(f, &self.labels.0, Point::new(x0 - 4.0, cy), t.ink_muted, 11.0, Right, alignment::Vertical::Center);
        draw_text(f, &self.labels.1, Point::new(x1 + 4.0, cy), t.ink_muted, 11.0, Left, alignment::Vertical::Center);
    }
}

/// The mouse state of the overlay.
#[derive(Default)]
pub struct Interaction3 {
    drag: Option<(Point, Drag)>,
    reported: Size,
    hovering: bool,
    last_click: Option<(Instant, Point)>,
    modifiers: keyboard::Modifiers,
}

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    Orbit,
    Pan,
}

/// The canvas on top of the 3D picture.
pub struct Overlay3 {
    camera: Camera,
    hover: Option<Point>,
    readout: Vec<String>,
    caption: String,
    /// The free-stream direction in the world frame.
    free_stream: [f32; 3],
    mach: f64,
    alpha: f64,
    /// The colour bars in use: the walls', the sheets'.
    bars: Vec<Bar>,
}

impl Overlay3 {
    /// Width and left edge of the colour bars, bottom right.
    pub(super) fn bars_at(width: f32) -> (f32, f32) {
        let w = 300.0f32.min(width * 0.6);
        (w, width - w - 8.0)
    }

    /// Top left of the free-stream label of width `w`: beside the arrow of the axes (bottom left) when it ends before the bars start, else above the axes, which
    /// the bars (the bottom rows) never reach.
    pub(super) fn label_at(size: Size, w: f32) -> Point {
        let (origin_x, origin_y) = (40.0, size.height - 40.0);
        let beside = Point::new(origin_x + 96.0 + 44.0, origin_y - 9.0);
        if beside.x + w + 8.0 <= Self::bars_at(size.width).1 {
            beside
        } else {
            Point::new(8.0, origin_y - 60.0)
        }
    }
}

impl canvas::Program<Msg> for Overlay3 {
    type State = Interaction3;

    fn update(&self, st: &mut Interaction3, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Msg>> {
        if st.reported != bounds.size() {
            st.reported = bounds.size();
            return Some(Action::publish(Msg::Scene(SceneMsg::Resized(bounds.size()))));
        }
        let scene = |m: SceneMsg| Some(Action::publish(Msg::Scene(m)).and_capture());
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                st.modifiers = *m;
                None
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                let plain = !modifiers.shift() && !modifiers.control() && !modifiers.alt() && !modifiers.logo();
                let is_f = matches!(key, keyboard::Key::Character(c) if c.as_str() == "f");
                (is_f && plain && cursor.position_over(bounds).is_some()).then(|| Action::publish(Msg::Scene(SceneMsg::Fit)).and_capture())
            }
            Event::Mouse(mouse::Event::ButtonPressed(button @ (mouse::Button::Left | mouse::Button::Right | mouse::Button::Middle))) => {
                let p = cursor.position_in(bounds)?;
                if *button == mouse::Button::Left && double_click(&mut st.last_click, p) {
                    return scene(SceneMsg::Fit);
                }
                let kind = if *button == mouse::Button::Middle || st.modifiers.shift() { Drag::Pan } else { Drag::Orbit };
                st.drag = Some((p, kind));
                Some(Action::capture())
            }
            Event::Mouse(mouse::Event::ButtonReleased(_)) => st.drag.take().map(|_| Action::capture()),
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let local = cursor.position_in(bounds);
                if let (Some((from, kind)), Some(p)) = (st.drag, local) {
                    st.drag = Some((p, kind));
                    let by = p - from;
                    return scene(if kind == Drag::Pan { SceneMsg::Pan(by) } else { SceneMsg::Orbit(by) });
                }
                match local {
                    Some(p) => {
                        st.hovering = true;
                        Some(Action::publish(Msg::Scene(SceneMsg::Hover(Some(p)))))
                    }
                    None => std::mem::take(&mut st.hovering).then(|| Action::publish(Msg::Scene(SceneMsg::Hover(None)))),
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                st.drag = None;
                std::mem::take(&mut st.hovering).then(|| Action::publish(Msg::Scene(SceneMsg::Hover(None))))
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let p = cursor.position_in(bounds)?;
                let offset = p - Point::new(bounds.width / 2.0, bounds.height / 2.0);
                match *delta {
                    mouse::ScrollDelta::Lines { y, .. } => scene(SceneMsg::Zoom { factor: 1.2f32.powf(y), offset }),
                    mouse::ScrollDelta::Pixels { x, y } => {
                        if st.modifiers.logo() || st.modifiers.control() {
                            scene(SceneMsg::Zoom { factor: (y * 0.01).exp(), offset })
                        } else if st.modifiers.shift() {
                            scene(SceneMsg::Pan(Vector::new(x, y)))
                        } else {
                            scene(SceneMsg::Orbit(Vector::new(-x, -y)))
                        }
                    }
                }
            }
            Event::Mouse(mouse::Event::PinchGesture { delta, .. }) => {
                let p = cursor.position_in(bounds)?;
                let offset = p - Point::new(bounds.width / 2.0, bounds.height / 2.0);
                scene(SceneMsg::Zoom { factor: bowshock_ui::widgets::pinch::factor(*delta), offset })
            }
            _ => None,
        }
    }

    fn mouse_interaction(&self, st: &Interaction3, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        match st.drag {
            Some(_) => mouse::Interaction::Grabbing,
            None if cursor.is_over(bounds) => mouse::Interaction::Crosshair,
            None => mouse::Interaction::default(),
        }
    }

    fn draw(&self, _: &Interaction3, renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let mut f = Frame::new(renderer, bounds.size());
        f.stroke(&Path::rectangle(Point::ORIGIN, bounds.size()), stroke(t.line_200, 1.0));
        if let Some(at) = self.hover {
            f.stroke(&Path::circle(at, 4.0), stroke(t.accent, 1.5));
        }
        // the axes of the solver's frame, drawn through the camera: x along the rocket, y across, z up the lee side
        let (right, up) = (self.camera.right(), self.camera.up());
        let screen = |w: glam::Vec3| Vector::new(w.dot(right), -w.dot(up));
        let origin = Point::new(40.0, bounds.height - 40.0);
        for (name, world_dir) in [("x", glam::Vec3::Z), ("y", glam::Vec3::X), ("z", glam::Vec3::Y)] {
            let s = screen(world_dir);
            let to = Point::new(origin.x + 26.0 * s.x, origin.y + 26.0 * s.y);
            f.stroke(&Path::line(origin, to), stroke(t.ink_muted, 1.4));
            draw_text(
                &mut f,
                name,
                Point::new(origin.x + 33.0 * s.x, origin.y + 33.0 * s.y),
                t.ink_muted,
                11.0,
                iced::advanced::text::Alignment::Center,
                alignment::Vertical::Center,
            );
        }
        // the free stream: where the air comes from (the arrow points the way it goes)
        let fs = glam::Vec3::from(self.free_stream).normalize_or_zero();
        let s = screen(fs);
        let base = Point::new(origin.x + 96.0, origin.y);
        let tip = Point::new(base.x + 34.0 * s.x, base.y + 34.0 * s.y);
        if (s.x * s.x + s.y * s.y).sqrt() > 0.12 {
            f.stroke(&Path::line(Point::new(base.x - 34.0 * s.x, base.y - 34.0 * s.y), tip), stroke(t.ink, 1.8));
            let ang = s.y.atan2(s.x);
            let head = |da: f32| Point::new(tip.x - 8.0 * (ang + da).cos(), tip.y - 8.0 * (ang + da).sin());
            f.stroke(
                &Path::new(|b| {
                    b.move_to(head(0.45));
                    b.line_to(tip);
                    b.line_to(head(-0.45));
                }),
                stroke(t.ink, 1.8),
            );
        } else {
            f.stroke(&Path::circle(base, 5.0), stroke(t.ink, 1.8));
            f.fill(&Path::circle(base, 1.8), t.ink);
        }
        // The label sits beside the arrow when it ends before the colour bars start (bottom right, `bars_at`); in a picture too narrow for both it goes above the
        // axes instead, clear of the bars whatever the size (they take the bottom two or three rows, from the picture's lower edge up).
        let fs_text = format!("V∞ · M {:.2} · α {:.1}°", self.mach, self.alpha);
        let (bar_w, bars_x) = Self::bars_at(bounds.width);
        let fs_at = Self::label_at(bounds.size(), panel_width(&fs_text));
        readout_panel(&mut f, t, &fs_text, fs_at, false);

        // the readout under the pointer (a line or two) and the caption: beside the readout when there is room, else under it
        let widest = self.readout.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        let caption_beside = 6.6 * (self.caption.chars().count() + widest) as f32 + 48.0 < bounds.width && self.readout.len() == 1;
        for (n, l) in self.readout.iter().enumerate() {
            readout_panel(&mut f, t, l, Point::new(8.0, 8.0 + 19.0 * n as f32), false);
        }
        if !self.caption.is_empty() {
            if caption_beside {
                readout_panel(&mut f, t, &self.caption, Point::new(bounds.width - 8.0, 8.0), true);
            } else {
                readout_panel(&mut f, t, &self.caption, Point::new(8.0, 8.0 + 19.0 * self.readout.len() as f32), false);
            }
        }
        // the colour bars, bottom right
        for (n, b) in self.bars.iter().rev().enumerate() {
            b.draw(&mut f, Point::new(bars_x, bounds.height - 24.0 - 24.0 * n as f32), bar_w, t);
        }
        vec![f.into_geometry()]
    }
}
