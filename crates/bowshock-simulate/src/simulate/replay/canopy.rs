//! A canopy on the overlay: a parachute's dome and shroud lines, a streamer, or the fabric lying collapsed on the ground.

use bowshock_ui::tokens::Tokens;
use glam::DVec3;
use iced::widget::canvas::{Frame, Path, Stroke};
use iced::{Color, Point, Rectangle, Size};

use super::draw::polyline;
use super::overlay::Pen;
use crate::simulate::rig::CanopyPose;

/// Meridians of a canopy's dome (its outline's samples round the axis).
const DOME_MERIDIANS: usize = 16;
/// Latitudes of a canopy's dome from the mouth to the apex.
const DOME_LATITUDES: usize = 4;
/// Gore lines drawn on a canopy.
const GORES: usize = 8;
/// Least on-screen mouth radius of a parachute (px), however small it is next to the rocket.
const MIN_CANOPY_PX: f32 = 5.0;
/// Most shroud lines drawn on a canopy.
const MAX_LINES: u32 = 12;

/// A canopy: a parachute's dome (outline, gores, rim) with shroud lines to the confluence, or a streamer as a ribbon; one collapsing after its body
/// landed fades into the fabric lying flat ([`laid_out`]).
pub(super) fn draw_canopy(f: &mut Frame, pen: &Pen, c: &CanopyPose, colour: Color, t: &Tokens) {
    let Some(axis) = DVec3::from_array(c.axis).try_normalize() else { return };
    let confluence = DVec3::from_array(c.confluence);
    let mouth = confluence + axis * c.height;
    if c.lines == 0 {
        let width = (2.0 * pen.radius(c.confluence, c.radius)).max(2.0);
        f.stroke(&Path::line(pen.at(c.confluence), pen.at(mouth.to_array())), Stroke::default().with_color(colour).with_width(width));
        return;
    }
    let collapse = c.collapse.clamp(0.0, 1.0);
    if collapse > 0.0 {
        draw_fabric(f, pen, c, colour, t, collapse as f32);
    }
    // The dome fades out as the fabric settles; gone once it lies flat.
    let fly = (1.0 - collapse) as f32;
    if fly <= 0.02 {
        return;
    }
    let (u, w) = axis.any_orthonormal_pair();
    let inflation = c.inflation.clamp(0.0, 1.0);
    // A canopy far smaller than its rocket on screen still shows as a canopy.
    let px = pen.radius(mouth.to_array(), c.radius);
    let radius = if px > 0.0 && px < MIN_CANOPY_PX { c.radius * f64::from(MIN_CANOPY_PX / px) } else { c.radius };
    let dome = radius * (0.25 + 0.45 * inflation);
    let point = |theta: f64, phi: f64| {
        let ring = (u * theta.cos() + w * theta.sin()) * (radius * phi.cos());
        pen.at((mouth + axis * (dome * phi.sin()) + ring).to_array())
    };
    let theta = |i: usize, n: usize| std::f64::consts::TAU * i as f64 / n as f64;
    let phi = |j: usize| std::f64::consts::FRAC_PI_2 * j as f64 / DOME_LATITUDES as f64;
    let outline =
        hull((0..DOME_MERIDIANS).flat_map(|i| (0..=DOME_LATITUDES).map(move |j| (i, j))).map(|(i, j)| point(theta(i, DOME_MERIDIANS), phi(j))).collect());
    if outline.len() >= 3 {
        let shape = Path::new(|b| {
            b.move_to(outline[0]);
            for p in &outline[1..] {
                b.line_to(*p);
            }
            b.close();
        });
        f.fill(&shape, Color { a: (0.55 + 0.3 * inflation as f32) * fly, ..colour });
    }
    let seam = Stroke::default().with_color(Color { a: 0.35 * fly, ..t.bg_000 }).with_width(0.75);
    for i in 0..GORES {
        let gore = (0..=DOME_LATITUDES).map(|j| point(theta(i, GORES), phi(j)));
        f.stroke(&polyline(gore, Rectangle::new(Point::new(-1e5, -1e5), Size::new(2e5, 2e5))), seam);
    }
    let rim = (0..=DOME_MERIDIANS * 2).map(|i| point(theta(i, DOME_MERIDIANS * 2), 0.0));
    f.stroke(
        &polyline(rim, Rectangle::new(Point::new(-1e5, -1e5), Size::new(2e5, 2e5))),
        Stroke::default().with_color(Color { a: fly, ..colour }).with_width(1.0),
    );
    let lines = c.lines.min(MAX_LINES) as usize;
    let to = pen.at(c.confluence);
    let shroud = Stroke::default().with_color(Color { a: 0.6 * fly, ..colour }).with_width(0.75);
    for i in 0..lines {
        f.stroke(&Path::line(point(theta(i, lines), 0.0), to), shroud);
    }
}

/// Samples along a laid-out canopy, from its skirt (the lines' end) to its apex.
const FABRIC_SAMPLES: usize = 24;
/// A laid-out canopy's length over its flat radius: the fabric from skirt to apex, not stretched taut.
const FABRIC_LENGTH: f64 = 2.2;
/// Height (m) the fabric is drawn above the ground, so the ground grid does not strike through it.
const FABRIC_LIFT: f64 = 0.01;

/// A collapsed canopy lying on the ground: its outline (ENU, both edges, skirt to apex and back) and the skirt's centre, down-wind of the confluence:
/// a narrow skirt widening to a rounded crown, its edges rippled by the folds.
fn laid_out(confluence: DVec3, axis: DVec3, height: f64, flat_radius: f64) -> (Vec<DVec3>, DVec3) {
    let along = DVec3::new(axis.x, axis.y, 0.0).try_normalize().unwrap_or(DVec3::X);
    let across = DVec3::new(-along.y, along.x, 0.0);
    let ground = |p: DVec3| DVec3::new(p.x, p.y, FABRIC_LIFT);
    let skirt = ground(confluence + along * height.max(0.0));
    let length = FABRIC_LENGTH * flat_radius;
    let edge = |s: f64, side: f64| {
        // Bunched at the skirt, widest towards the crown, rounded off at the apex; the folds ripple the edge.
        let width = flat_radius * (0.12 + 0.68 * (std::f64::consts::PI * s.powf(0.7)).sin().max(0.0));
        let ripple = 1.0 + 0.08 * (std::f64::consts::TAU * 3.5 * s + side).sin();
        skirt + along * (length * s) + across * (side * width * ripple)
    };
    let s = |i: usize| i as f64 / FABRIC_SAMPLES as f64;
    let mut outline: Vec<DVec3> = (0..=FABRIC_SAMPLES).map(|i| edge(s(i), 1.0)).collect();
    outline.extend((0..=FABRIC_SAMPLES).rev().map(|i| edge(s(i), -1.0)));
    (outline, skirt)
}

/// A landed canopy's fabric on the ground (see [`laid_out`]), drawn `opacity` strong: filled, with lengthwise folds and its
/// shroud lines gathered from the skirt to the confluence.
fn draw_fabric(f: &mut Frame, pen: &Pen, c: &CanopyPose, colour: Color, t: &Tokens, opacity: f32) {
    let (Some(axis), true) = (DVec3::from_array(c.axis).try_normalize(), c.flat_radius > 0.0) else { return };
    let confluence = DVec3::from_array(c.confluence);
    let (outline, skirt) = laid_out(confluence, axis, c.height, c.flat_radius);
    let points: Vec<Point> = outline.iter().map(|p| pen.at(p.to_array())).collect();
    if points.iter().any(|p| !(p.x.is_finite() && p.y.is_finite())) {
        return;
    }
    let shape = Path::new(|b| {
        b.move_to(points[0]);
        for p in &points[1..] {
            b.line_to(*p);
        }
        b.close();
    });
    f.fill(&shape, Color { a: 0.75 * opacity, ..colour });
    // Folds: from the skirt towards both sides of the crown and its middle.
    let crown = FABRIC_SAMPLES * 3 / 4;
    let apex = outline[FABRIC_SAMPLES];
    let fold = Stroke::default().with_color(Color { a: 0.3 * opacity, ..t.bg_000 }).with_width(0.75);
    for far in [outline[crown], apex, outline[outline.len() - 1 - crown]] {
        f.stroke(&Path::line(pen.at(skirt.to_array()), pen.at(skirt.lerp(far, 0.9).to_array())), fold);
    }
    let lines = Stroke::default().with_color(Color { a: 0.6 * opacity, ..colour }).with_width(0.75);
    f.stroke(&Path::line(pen.at(skirt.to_array()), pen.at(c.confluence)), lines);
}

/// The convex hull of `points`, anticlockwise on screen (Andrew's monotone chain); non-finite points are dropped.
pub(super) fn hull(mut points: Vec<Point>) -> Vec<Point> {
    points.retain(|p| p.x.is_finite() && p.y.is_finite());
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: Point, a: Point, b: Point| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut out: Vec<Point> = Vec::with_capacity(points.len() * 2);
    for pass in [&points[..], &points.iter().rev().copied().collect::<Vec<_>>()[..]] {
        let floor = out.len();
        for p in pass {
            while out.len() >= floor + 2 && cross(out[out.len() - 2], out[out.len() - 1], *p) <= 0.0 {
                out.pop();
            }
            out.push(*p);
        }
        out.pop();
    }
    out
}
