//! The viewer's state: what is on show, the camera, the colour range and the Mach and angle steppers. Session-only, not part of the document.

use super::camera::{Camera, ScreenTransform};
use super::map::{robust_range, Scalar};
use super::prepared::Prepared;
use super::scene3;
use super::scene_view::SceneState;
use super::{Emphasis, Hover, Mode, Msg};
use crate::analyze::solve::thousands;
use bowshock_cfd::Field3;
use iced::{Point, Size};
use std::sync::Arc;

#[cfg(test)]
mod tests;
mod view;

/// The index of `value` (a node of the table) in `values`.
pub(super) fn position_of(values: &[f64], value: Option<f64>) -> Option<usize> {
    value.and_then(|v| values.iter().position(|x| (x - v).abs() < 1e-9))
}

/// The node `by` places from `current` in `values`, held at the ends (the first when `current` is not one).
fn stepped(values: &[f64], current: Option<f64>, by: i32) -> Option<f64> {
    let at = position_of(values, current).unwrap_or(0) as i32;
    let to = (at + by).clamp(0, values.len().saturating_sub(1) as i32) as usize;
    values.get(to).copied()
}

/// The viewer's state: session-only, not part of the document.
pub struct State {
    /// What the picture is coloured by.
    pub scalar: Scalar,
    /// Whether the cell edges are drawn.
    pub grid: bool,
    /// The Flow field view of the finished table is on show.
    pub open: bool,
    /// What the solve screen emphasises.
    pub emphasis: Emphasis,
    /// The Mach number the Flow field view shows (a node of the table).
    pub selected: Option<f64>,
    /// The Mach numbers of the table on show, ascending, for the stepper.
    pub machs: Vec<f64>,
    /// The angle of attack (degrees) the Flow field view shows, and the angles the result has at the selected Mach number.
    pub selected_alpha: Option<f64>,
    pub alphas: Vec<f64>,
    /// How the user chose to draw the flow; `None`: the scene for a 3D field, side-on for a one-cell wedge.
    mode: Option<Mode>,
    /// The 3D scene's state.
    pub scene: SceneState,
    /// The field on show.
    field: Option<Arc<Field3>>,
    camera: Camera,
    /// The camera is the fit of the picture (nobody zoomed or panned since).
    fitted: bool,
    /// The picture's rectangle (without the wall plot).
    size: Size,
    /// The side view: the upper half, and the lower one when the flow is not the mirror of the upper (an angle of attack).
    picture: Option<Arc<Prepared>>,
    lower: Option<Arc<Prepared>>,
    /// The side view's colour range fitted to the screen, with the scalar it is for.
    fit: Option<(Scalar, (f32, f32))>,
    hover: Option<Hover>,
}

impl Default for State {
    fn default() -> Self {
        State::new()
    }
}

impl State {
    /// A viewer with nothing to show: Mach, no grid, fitted.
    pub fn new() -> State {
        State {
            scalar: Scalar::Mach,
            grid: false,
            open: false,
            emphasis: Emphasis::Flow,
            selected: None,
            machs: Vec::new(),
            selected_alpha: None,
            alphas: Vec::new(),
            mode: None,
            scene: SceneState::new(),
            field: None,
            camera: Camera { centre: (0.0, 0.0), scale: 1.0 },
            fitted: true,
            size: Size::ZERO,
            picture: None,
            lower: None,
            fit: None,
            hover: None,
        }
    }

    /// The mode in use: the user's choice, else the scene for a field with several cells around the axis, side-on for a wedge.
    pub fn mode(&self) -> Mode {
        match (&self.field, self.mode) {
            (Some(f), _) if f.nk <= 1 => Mode::Side,
            (_, Some(m)) => m,
            _ => Mode::Scene,
        }
    }

    /// Whether the field on show has cells round the axis (a scene to turn), not one wedge.
    fn is_3d(&self) -> bool {
        self.field.as_ref().is_some_and(|f| f.nk > 1)
    }

    /// Shows `field` (the picture the screen wants now), preparing it if it is not the one already on show.
    pub fn set_field(&mut self, field: Option<&Arc<Field3>>) {
        if let (Some(f), Some(g)) = (field, &self.field) {
            if Arc::ptr_eq(f, g) {
                return;
            }
        }
        if field.is_none() && self.field.is_none() {
            return;
        }
        self.field = field.cloned();
        self.hover = None;
        self.build();
    }

    /// Prepares the picture of the mode in use from the field on show.
    fn build(&mut self) {
        let Some(field) = self.field.clone() else {
            self.picture = None;
            self.lower = None;
            self.scene.set_field(None);
            return;
        };
        match self.mode() {
            Mode::Scene => {
                self.picture = None;
                self.lower = None;
                self.scene.set_field(Some(&field));
            }
            Mode::Side => {
                self.scene.set_field(None);
                let upper_layer = field.layer_of_theta(0.0);
                let mut upper = Prepared::of_layer(&field, upper_layer);
                // the other half of the plane through the axis: its own layer when the flow is not the same on both sides
                let mut lower = (field.nk > 1).then(|| {
                    let [_, (_, opposite)] = scene3::plane_through(&field, &field.symmetry.tiles(), upper_layer);
                    Prepared::of_layer(&field, opposite)
                });
                if let Some(l) = &mut lower {
                    upper.share_ranges(l);
                }
                self.picture = Some(Arc::new(upper));
                self.lower = lower.map(Arc::new);
                self.refit();
            }
        }
    }

    #[cfg(all(any(test, feature = "test-support"), feature = "cfd"))]
    /// `(Mach number, iteration, cells along i, cells along j)` of the picture on show.
    pub fn picture_info(&self) -> Option<(f64, usize, usize, usize)> {
        self.field.as_ref().map(|f| (f.mach, f.iteration, f.ni, f.nj))
    }

    /// Whether there is a field on show.
    pub fn has_picture(&self) -> bool {
        self.field.is_some()
    }

    /// The Mach number of the picture on show.
    pub fn picture_mach(&self) -> Option<f64> {
        self.field.as_ref().map(|f| f.mach)
    }

    /// The line in the corner of the picture: Mach number, angle of attack, iterations, cells.
    pub fn caption(&self) -> String {
        let Some(f) = &self.field else { return String::new() };
        let cells = if f.nk > 1 { format!("{} × {} × {}", f.ni, f.nj, f.nk) } else { format!("{} × {}", f.ni, f.nj) };
        let alpha = if f.alpha_deg.abs() > 1e-9 { format!(" · α {:.1}°", f.alpha_deg) } else { String::new() };
        if f.iteration == 0 {
            format!("M {:.2}{alpha} · free stream · {cells} cells", f.mach)
        } else {
            format!("M {:.2}{alpha} · {} iterations · {cells} cells", f.mach, thousands(f.iteration))
        }
    }

    /// Frames the body when the camera is still the fit.
    fn refit(&mut self) {
        if let (true, Some(p)) = (self.fitted && self.size.width > 1.0, &self.picture) {
            self.camera = Camera::fit(p.fit_box(), self.size);
        }
    }

    /// Scale limits of the zoom: from a tenth of the fit to a few hundred times it.
    fn limits(&self) -> (f64, f64) {
        let fit = self.picture.as_ref().map_or(1.0, |p| Camera::fit(p.fit_box(), self.size).scale);
        (0.1 * fit, 400.0 * fit)
    }

    /// The colour range of the side view: the fitted one, else the picture's.
    pub fn range(&self) -> (f32, f32) {
        match (&self.fit, &self.picture) {
            (Some((s, r)), _) if *s == self.scalar => *r,
            (_, Some(p)) => p.ranges[self.scalar.index()],
            _ => (0.0, 1.0),
        }
    }

    /// Handles a message of the viewer.
    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Scalar(s) => {
                self.scalar = s;
                self.fit = self.fit.filter(|(f, _)| *f == s);
            }
            Msg::Grid => self.grid = !self.grid,
            Msg::Fit => {
                self.fitted = true;
                self.refit();
            }
            Msg::Pan(by) => {
                self.camera = self.camera.panned(by);
                self.fitted = false;
            }
            Msg::Zoom { factor, at } => {
                self.camera = self.camera.zoomed(f64::from(factor), at, self.size, self.limits());
                self.fitted = false;
            }
            Msg::Hover(at) => self.hover = at.and_then(|at| self.hover_at(at)),
            Msg::Resized(size) => {
                self.size = size;
                self.refit();
            }
            Msg::Open(on) => self.open = on,
            Msg::Step(by) => self.selected = stepped(&self.machs, self.selected, by),
            Msg::Pick(mach) => self.selected = Some(mach),
            Msg::AlphaStep(by) => self.selected_alpha = stepped(&self.alphas, self.selected_alpha, by),
            Msg::Emphasis(e) => self.emphasis = e,
            Msg::Mode(m) => {
                self.mode = Some(m);
                self.build();
            }
            Msg::Scene(m) => self.scene.update(m),
            Msg::FitRange => self.fit_range(),
            Msg::ResetRange => self.fit = None,
        }
    }

    /// Fits the side view's colour range to the cells on screen: robust percentiles of the scalar over the flow cells whose centre is in
    /// the picture (both halves).
    fn fit_range(&mut self) {
        let Some(p) = &self.picture else { return };
        let xf = ScreenTransform { camera: self.camera, size: self.size };
        let ((x0, r0), (x1, r1)) = (xf.to_data(Point::ORIGIN), xf.to_data(Point::new(self.size.width, self.size.height)));
        let r_max = r0.abs().max(r1.abs()) as f32;
        let mut values: Vec<f32> = Vec::new();
        for pic in std::iter::once(p).chain(self.lower.iter()) {
            let m = &pic.mer;
            for c in 0..m.cells() {
                if m.solid[c] {
                    continue;
                }
                let (x, r) = m.centre(c % m.ni, c / m.ni);
                if f64::from(x) >= x0 && f64::from(x) <= x1 && r <= r_max {
                    let v = pic.value(self.scalar, c);
                    if v.is_finite() {
                        values.push(v);
                    }
                }
            }
        }
        if let Some(r) = robust_range(self.scalar == Scalar::Cp, self.scalar == Scalar::Schlieren, &mut values) {
            self.fit = Some((self.scalar, r));
        }
    }

    fn hover_at(&self, at: Point) -> Option<Hover> {
        let p = self.picture.as_ref()?;
        let in_field = at.y < self.size.height;
        let (x, r) = ScreenTransform { camera: self.camera, size: self.size }.to_data(at);
        // below the axis the pointer reads the lower half, if the field has one of its own
        let lower = r < 0.0 && self.lower.is_some();
        let pic = if lower { self.lower.as_ref()? } else { p };
        let cell = if in_field { pic.cell_at(x as f32, r.abs() as f32) } else { None };
        Some(Hover { at, x, r: r.abs(), in_field, cell, lower })
    }

    #[cfg(test)]
    /// What is under the pointer now.
    pub fn hover(&self) -> Option<&Hover> {
        self.hover.as_ref()
    }
}
