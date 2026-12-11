//! The overlay drawn over the 3D view: paths, rigs, flames, puffs, event labels and name tags of the shown flights.

use bowshock_ui::camera::Camera;
use bowshock_ui::theme;
use bowshock_ui::tokens::Tokens;
use bowshock_ui::widgets::plot::SeriesColor;
use glam::DVec3;
use iced::widget::canvas::{self, Frame, Geometry, LineDash, Path, Stroke};
use iced::{mouse, Color, Point, Rectangle, Renderer, Size, Theme, Vector};

use super::canopy::draw_canopy;
use super::draw::{bounds_contain, clear_of, draw_edge_marker, draw_tag, place, polyline, tag_rect};
use super::labels::event_labels;
use super::rigged::{Drawn, Rigged};
use super::space::{from_view, sample_at, to_view};
use super::{path_of, ReplayMsg};
use crate::simulate::rig::{FlamePose, PUFF_LIFE};

/// Half the width of the pad cross (px).
const PAD_PX: f32 = 8.0;
/// Least on-screen radius of the motor's flame at the nozzle (px).
const MIN_FLAME_PX: f32 = 4.0;

/// The paths, rigs, labels and pad drawn over the 3D view (the ground, its grid and the sky are the scene's environment). It never
/// takes the mouse.
pub(super) struct Overlay<'a> {
    /// The replay's camera (the scene's sees the same picture).
    pub(super) camera: Camera,
    /// The shown flights.
    pub(super) flights: Vec<Drawn<'a>>,
    /// Index of the reference flight in `flights`.
    pub(super) reference: usize,
    /// The time shown (s).
    pub(super) t: f64,
    /// How far (px) the paths keep from the rocket at the time shown.
    pub(super) clear: f32,
    /// The camera is close on the reference rocket (following): a drop line to the ground shows where it is.
    pub(super) close: bool,
    /// The reference flight's branch the camera follows (`None` the flight itself): where the drop line hangs from.
    pub(super) target: Option<usize>,
}

impl canvas::Program<ReplayMsg> for Overlay<'_> {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let size = bounds.size();
        let mut f = Frame::new(renderer, size);
        let pen = Pen { camera: &self.camera, size, back: from_view(self.camera.back()), right: from_view(self.camera.right()) };
        let thin = |color| Stroke::default().with_color(color).with_width(1.0);
        // Paths are cut to a margin round the view: zoomed in on the rocket, the rest of a flight projects thousands of pixels
        // away, and stroking (above all dashing) that would tessellate without bound.
        let view = Rectangle::new(Point::new(-size.width, -size.height), Size::new(3.0 * size.width.max(1.0), 3.0 * size.height.max(1.0)));
        let compare = self.flights.len() > 1;

        // The pad: a cross on the ground at the origin.
        let pad = pen.at([0.0; 3]);
        f.stroke(&Path::line(Point::new(pad.x - PAD_PX, pad.y), Point::new(pad.x + PAD_PX, pad.y)), thin(t.ink_muted));
        f.stroke(&Path::line(Point::new(pad.x, pad.y - PAD_PX), Point::new(pad.x, pad.y + PAD_PX)), thin(t.ink_muted));

        // Each flight's paths, the reference's last so it lies on top: flown so far solid, still to come dashed.
        let order = (0..self.flights.len()).filter(|i| *i != self.reference).chain((self.reference < self.flights.len()).then_some(self.reference));
        for i in order.clone() {
            let d = &self.flights[i];
            let colour = if compare { d.flight.color.resolve(t) } else { t.accent };
            let faint = if compare { Color { a: 0.45, ..colour } } else { t.ink_faint };
            for branch in &d.flight.result.branches {
                f.stroke(&polyline(branch.trajectory.samples.iter().map(|s| pen.at(s.position)), view), thin(faint));
            }
            let samples = &d.flight.result.trajectory.samples;
            let split = samples.partition_point(|s| s.t <= self.t);
            let here = sample_at(samples, self.t).map(|s| pen.at(s.position));
            let flown: Vec<Point> = samples[..split].iter().map(|s| pen.at(s.position)).collect();
            let ahead: Vec<Point> = samples[split..].iter().map(|s| pen.at(s.position)).collect();
            let (flown, ahead) = match here {
                Some(here) => (clear_of(flown, here, self.clear, true), clear_of(ahead, here, self.clear, false)),
                None => (flown, ahead),
            };
            // Close on the rig the path is a long straight stroke through it: lighter, so the rig stays the subject.
            let (width, colour) = match (self.close, i == self.reference) {
                (true, _) => (1.25, Color { a: 0.5, ..colour }),
                (false, true) => (2.0, colour),
                (false, false) => (1.5, colour),
            };
            f.stroke(&polyline(flown.into_iter(), view), Stroke::default().with_color(colour).with_width(width));
            f.stroke(&polyline(ahead.into_iter(), view), Stroke { line_dash: LineDash { segments: &[5.0, 4.0], offset: 0 }, ..thin(faint) });
        }

        // The reference's events along its paths, each a dot and a tag. Tags that would print over one another (a drogue opening
        // at apogee, a body's name over its landing) stack downwards.
        let mut placed: Vec<Rectangle> = Vec::new();
        if let Some(d) = self.flights.get(self.reference) {
            let r = d.flight.result;
            for label in event_labels(r) {
                let Some(s) = sample_at(path_of(r, label.branch), label.t) else { continue };
                let p = pen.at(s.position);
                if !bounds_contain(size, p) {
                    continue;
                }
                f.fill(&Path::circle(p, 2.5), t.ink);
                let rect = place(&mut placed, tag_rect(p + Vector::new(8.0, -8.0), &label.name));
                draw_tag(&mut f, rect, label.name, t.ink, t);
            }
        }

        // Close on the followed body: a drop line down to the ground below it, so height reads without the pad in view.
        let followed = self.close.then(|| self.flights.get(self.reference)).flatten();
        if let Some(s) = followed.and_then(|d| sample_at(path_of(d.flight.result, self.target), self.t)) {
            let ground = [s.position[0], s.position[1], 0.0];
            let below = pen.at(ground);
            let drop = Stroke { line_dash: LineDash { segments: &[2.0, 3.0], offset: 0 }, ..thin(t.ink_faint) };
            f.stroke(&polyline([pen.at(s.position), below].into_iter(), view), drop);
            f.fill(&Path::circle(below, 2.5), t.ink_faint);
        }

        // The rigs: the kinematic rig's cords and canopies (a baked flight's are the scene's rope and cloth), flames and puffs.
        for i in order {
            let d = &self.flights[i];
            if let Rigged::Pose(pose) = &d.rig {
                let canopy_colour = if compare { d.flight.color.resolve(t) } else { SeriesColor::Recovery.resolve(t) };
                for cord in &pose.cords {
                    f.stroke(&polyline(cord.points.iter().map(|p| pen.at(*p)), view), Stroke::default().with_color(t.ink_muted).with_width(1.5));
                }
                for c in &pose.canopies {
                    draw_canopy(&mut f, &pen, c, canopy_colour, t);
                }
            }
            if let Some(flame) = d.rig.flame() {
                self.flame(&mut f, &pen, flame, t);
            }
            for puff in d.rig.puffs() {
                let life = (1.0 - puff.age / PUFF_LIFE).clamp(0.0, 1.0) as f32;
                if life > 0.0 {
                    let centre = pen.at(puff.at);
                    let r = pen.radius(puff.at, puff.radius).max(2.0);
                    f.fill(&Path::circle(centre, r), Color { a: 0.45 * life, ..t.ink_muted });
                }
            }
            if compare && i != self.reference {
                if let Some(s) = sample_at(&d.flight.result.trajectory.samples, self.t) {
                    let p = pen.at(s.position);
                    let colour = d.flight.color.resolve(t);
                    let content = d.flight.name.to_string();
                    if bounds_contain(size, p) {
                        draw_tag(&mut f, tag_rect(p + Vector::new(12.0, 6.0), &content), content, colour, t);
                    } else {
                        draw_edge_marker(&mut f, size, p, content, colour, t);
                    }
                }
            }
        }

        // The reference flight's separated bodies: a name tag on each in view, an edge marker towards each out of it.
        if let Some(d) = self.flights.get(self.reference) {
            for (i, b) in d.flight.result.branches.iter().enumerate() {
                let Some(body) = d.rig.bodies().iter().find(|p| p.branch == Some(i)) else { continue };
                let p = pen.at(body.position);
                if bounds_contain(size, p) {
                    let rect = place(&mut placed, tag_rect(p + Vector::new(12.0, 6.0), &b.name));
                    draw_tag(&mut f, rect, b.name.clone(), t.ink, t);
                } else {
                    draw_edge_marker(&mut f, size, p, b.name.clone(), t.ink, t);
                }
            }
        }
        vec![f.into_geometry()]
    }
}

impl Overlay<'_> {
    /// The motor's flame: a tapered tongue from the nozzle along `dir`, amber round a pale core, flickering with the time shown.
    fn flame(&self, f: &mut Frame, pen: &Pen, flame: &FlamePose, t: &Tokens) {
        let nozzle = DVec3::from_array(flame.nozzle);
        let dir = DVec3::from_array(flame.dir).normalize_or_zero();
        if dir == DVec3::ZERO || flame.length <= 0.0 {
            return;
        }
        // Across the flame and across the line of sight, so the tongue shows its width from any side.
        let across = dir.cross(pen.back).try_normalize().unwrap_or_else(|| dir.any_orthonormal_vector());
        let flicker = 1.0 + 0.08 * (self.t * 41.0).sin() + 0.05 * (self.t * 97.0 + 1.3).sin();
        let tongue = |length: f64, radius: f64| {
            let p = |along: f64, side: f64| pen.at((nozzle + dir * along + across * side).to_array());
            Path::new(|b| {
                b.move_to(p(0.0, radius));
                b.line_to(p(length * 0.3, radius * 0.85));
                b.line_to(p(length * 0.7, radius * 0.4));
                b.line_to(p(length, 0.0));
                b.line_to(p(length * 0.7, -radius * 0.4));
                b.line_to(p(length * 0.3, -radius * 0.85));
                b.line_to(p(0.0, -radius));
                b.close();
            })
        };
        // A thin motor's flame is a hairline next to the exaggerated rocket: keep it a few pixels wide.
        let px = pen.radius(flame.nozzle, flame.radius);
        let radius = if px > 0.0 && px < MIN_FLAME_PX { flame.radius * f64::from(MIN_FLAME_PX / px) } else { flame.radius };
        let outer = t.warn;
        f.fill(&tongue(flame.length * flicker, radius), Color { a: 0.85, ..outer });
        let core = Color::from_rgba(mix(outer.r, 1.0, 0.7), mix(outer.g, 1.0, 0.7), mix(outer.b, 0.85, 0.7), 0.95);
        f.fill(&tongue(flame.length * 0.5 * (2.0 - flicker), radius * 0.5), core);
    }
}

/// Projects east-north-up points through the replay's camera.
pub(super) struct Pen<'a> {
    /// The camera.
    camera: &'a Camera,
    /// The view's size.
    size: Size,
    /// Towards the eye, in east-north-up.
    back: DVec3,
    /// Screen right, in east-north-up.
    right: DVec3,
}

impl Pen<'_> {
    /// The screen point of `p` (ENU, m).
    pub(super) fn at(&self, p: [f64; 3]) -> Point {
        self.camera.project(to_view(p), self.size)
    }

    /// The on-screen length (px) of `length` metres across the view at `p`.
    pub(super) fn radius(&self, p: [f64; 3], length: f64) -> f32 {
        let q = (DVec3::from_array(p) + self.right * length).to_array();
        self.at(p).distance(self.at(q))
    }
}

/// `a` moved towards `b` by the share `k`.
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
