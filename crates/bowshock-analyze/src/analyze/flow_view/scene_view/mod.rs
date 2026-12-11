//! The Scene mode of the flow viewer: the 3D picture ([`super::scene3`], [`super::gpu3`]), what the user chose to show of it ([`SceneState`]), its palette and the canvas on top.
//! Navigation follows the kit: right-drag orbits, middle-drag pans, the wheel and a pinch zoom about the cursor, two-finger scroll orbits (`Shift` pans, `Cmd`/`Ctrl` zooms), `F` or a double click fits.

mod overlay;
mod palette;
#[cfg(test)]
mod tests;

use super::gpu3::{Draw3, View3};
use super::map::robust_range;
use super::pick3::{self, Hit};
use super::scene3::{world, Extent, Prepared3, Scalar3, Sheet, SheetDraw, WallScalar};
use super::Msg;
use bowshock_app_core::Ctx;
use bowshock_cfd::Field3;
use bowshock_ui::camera::Camera;
use bowshock_ui::units::Unit;
use iced::widget::canvas;
use iced::{Element, Fill, Point, Size, Vector, Widget};
use std::sync::Arc;

/// A view direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// Three quarters, from ahead of the nose above the lee side.
    Iso,
    /// Side-on: looking along the cross-flow axis, the pitch plane face-on.
    Side,
    /// From above the lee side.
    Top,
    /// Looking at the nose.
    Front,
}

impl Preset {
    /// All four, in the order of the buttons.
    pub const ALL: [Preset; 4] = [Preset::Iso, Preset::Side, Preset::Top, Preset::Front];

    /// The button label.
    pub fn name(self) -> &'static str {
        match self {
            Preset::Iso => "3/4",
            Preset::Side => "Side",
            Preset::Top => "Top",
            Preset::Front => "Nose",
        }
    }

    /// `(yaw, pitch)` of the viewport's camera.
    fn angles(self) -> (f32, f32) {
        use std::f32::consts::{FRAC_PI_2, PI};
        match self {
            Preset::Iso => (-FRAC_PI_2 - 0.7, 0.38),
            Preset::Side => (-FRAC_PI_2, 0.0),
            Preset::Top => (-FRAC_PI_2, FRAC_PI_2 - 0.001),
            Preset::Front => (PI, 0.0),
        }
    }
}

/// The messages of the Scene mode.
#[derive(Debug, Clone)]
pub enum SceneMsg {
    /// Colour the sheets by another quantity.
    Scalar(Scalar3),
    /// Colour the walls by another quantity.
    WallScalar(WallScalar),
    /// Show or hide the meridian sheet.
    Meridian,
    /// The meridian sheet moves by this many cell layers around the axis.
    MeridianStep(i32),
    /// The meridian sheet is at the pitch plane (`false`) or the first fin's plane (`true`).
    MeridianAt(bool),
    /// Show or hide the cross-flow sheet.
    Cross,
    /// The cross-flow sheet is at this station (cell layer along the axis).
    Station(usize),
    /// The cross-flow sheet moves by this many cell layers.
    StationStep(i32),
    /// Draw the meridian sheet in every copy of the solved domain, not as the plane through the axis.
    TileSheets,
    /// Draw the walls in every copy of the solved domain (the whole rocket) or in the solved domain only.
    TileWalls,
    /// Show or hide the wall surface.
    Walls,
    /// How far from the rocket the sheets reach.
    Extent(Extent),
    /// Fit the colour ranges to what is on screen.
    FitRange,
    /// Back to the default colour ranges.
    ResetRange,
    /// Look from this direction.
    View(Preset),
    /// Frame the rocket again.
    Fit,
    /// Orbit by a drag of this many pixels.
    Orbit(Vector),
    /// Pan by a drag of this many pixels.
    Pan(Vector),
    /// Zoom by `factor` keeping the point `offset` px from the centre of the picture where it is.
    Zoom { factor: f32, offset: Vector },
    /// The pointer is at this pixel (`None`: it left).
    Hover(Option<Point>),
    /// The picture's rectangle has this size.
    Resized(Size),
}

/// What is under the pointer.
#[derive(Debug, Clone, Copy)]
pub struct Hover3 {
    /// The pixel in the picture.
    pub at: Point,
    pub hit: Hit,
}

/// The colour ranges the user fitted to the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Fitted {
    /// The sheet scalar and its range.
    pub sheet: Option<(Scalar3, (f32, f32))>,
    /// The wall scalar and its range.
    pub wall: Option<(WallScalar, (f32, f32))>,
}

/// What the Scene mode shows and from where. Session-only.
#[derive(Debug)]
pub struct SceneState {
    pub scalar: Scalar3,
    pub wall_scalar: WallScalar,
    /// The meridian sheet is on, at this cell layer around the axis (`None`: the default, the pitch plane).
    pub meridian: bool,
    layer: Option<usize>,
    /// The cross-flow sheet is on, at this station (`None`: near the fins).
    pub cross: bool,
    station: Option<usize>,
    pub tile_sheets: bool,
    pub tile_walls: bool,
    pub walls: bool,
    pub extent: Extent,
    pub camera: Camera,
    /// The camera is the fit (nobody orbited, panned or zoomed since).
    fitted_view: bool,
    pub size: Size,
    pub fitted: Fitted,
    prepared: Option<Arc<Prepared3>>,
    /// The sheets as drawn, rebuilt when what they depend on changes.
    draws: Vec<SheetDraw>,
    hover: Option<Hover3>,
    /// A snapshot replaced a fitted picture: fit the sheet and wall ranges (the flags) again once the sheets are rebuilt.
    pending_fit: Option<(bool, bool)>,
}

impl Default for SceneState {
    fn default() -> Self {
        SceneState::new()
    }
}

impl SceneState {
    /// A scene with nothing to show: the meridian plane on, the walls, the three-quarter view.
    pub fn new() -> SceneState {
        let (yaw, pitch) = Preset::Iso.angles();
        SceneState {
            scalar: Scalar3::Mach,
            wall_scalar: WallScalar::Cp,
            meridian: true,
            layer: None,
            cross: false,
            station: None,
            tile_sheets: false,
            tile_walls: true,
            walls: true,
            extent: Extent::Near,
            camera: Camera { yaw, pitch, ..Camera::default() },
            fitted_view: true,
            size: Size::ZERO,
            fitted: Fitted::default(),
            prepared: None,
            draws: Vec::new(),
            hover: None,
            pending_fit: None,
        }
    }

    /// The picture on show.
    pub fn picture(&self) -> Option<&Arc<Prepared3>> {
        self.prepared.as_ref()
    }

    /// Shows `field` (the picture the screen wants now), preparing it if it is not the one already on show. The meridian layer and the
    /// station stay where they were while the mesh is the same (the snapshots of a run); a new mesh starts at the defaults.
    pub fn set_field(&mut self, field: Option<&Arc<Field3>>) {
        match (field, &self.prepared) {
            (Some(f), Some(p)) if Arc::ptr_eq(f, &p.field) => {}
            (Some(f), prev) => {
                let same_mesh = prev.as_ref().is_some_and(|p| p.field.mesh_id == f.mesh_id && p.field.nk == f.nk && p.field.ni == f.ni);
                self.prepared = Some(Arc::new(Prepared3::new(f.clone())));
                if !same_mesh {
                    self.layer = None;
                    self.station = None;
                    self.fitted = Fitted::default();
                    self.hover = None;
                    self.refit();
                }
                self.refit_ranges_to_picture();
                self.rebuild();
            }
            (None, Some(_)) => {
                self.prepared = None;
                self.draws.clear();
                self.hover = None;
            }
            (None, None) => {}
        }
    }

    /// The fitted ranges follow a new picture of the same mesh (a snapshot) by being fitted again.
    fn refit_ranges_to_picture(&mut self) {
        if self.fitted == Fitted::default() {
            return;
        }
        // the screen is the same, the values moved: fit again at the next rebuild
        let (sheet, wall) = (self.fitted.sheet.is_some(), self.fitted.wall.is_some());
        self.fitted = Fitted::default();
        self.pending_fit = Some((sheet, wall));
    }

    /// The cell layer of the meridian sheet: the chosen one, else the pitch plane's (azimuth 0).
    pub fn meridian_layer(&self) -> usize {
        match (&self.prepared, self.layer) {
            (Some(p), Some(k)) => k.min(p.field.nk - 1),
            (Some(p), None) => p.field.layer_of_theta(0.0),
            _ => 0,
        }
    }

    /// The station of the cross-flow sheet: the chosen one, else the nearest to 85 % of the way along the rocket.
    pub fn cross_station(&self) -> usize {
        let Some(p) = &self.prepared else { return 0 };
        match self.station {
            Some(i) => i.min(p.field.ni - 1),
            None => {
                let (lo, hi) = p.bounds;
                let want = lo[2] + 0.85 * (hi[2] - lo[2]);
                (0..p.field.ni).min_by(|&a, &b| (p.stations[a] - want).abs().total_cmp(&(p.stations[b] - want).abs())).unwrap_or(0)
            }
        }
    }

    /// Rebuilds the cut sheets from the picture and the choices.
    fn rebuild(&mut self) {
        self.draws.clear();
        let Some(p) = self.prepared.clone() else { return };
        let window = p.window_of(self.extent);
        if self.meridian {
            self.draws.extend(p.sheet_draws(Sheet::Meridian(self.meridian_layer()), window, self.tile_sheets));
        }
        if self.cross {
            self.draws.extend(p.sheet_draws(Sheet::Cross(self.cross_station()), window, false));
        }
        self.hover = None;
        if let Some((sheet, wall)) = self.pending_fit.take() {
            self.fit_ranges(sheet, wall);
        }
    }

    /// The camera framing the vehicle, and the lee half of the sheet window when a sheet is on.
    fn fit_camera(&mut self) {
        let Some(p) = &self.prepared else { return };
        if self.size.width < 2.0 {
            return;
        }
        let (lo, mut hi) = p.bounds;
        if self.meridian || self.cross {
            let w = p.window_of(self.extent);
            hi[1] = hi[1].max(0.6 * w.r_max.min(3.0 * (hi[2] - lo[2])));
        }
        self.camera.fit(glam::Vec3::from(lo), glam::Vec3::from(hi), self.size);
        self.fitted_view = true;
    }

    fn refit(&mut self) {
        if self.fitted_view {
            self.fit_camera();
        }
    }

    /// The colour range of the sheet scalar in use: the fitted one, else the picture's.
    pub fn sheet_range(&self) -> (f32, f32) {
        match (&self.fitted.sheet, &self.prepared) {
            (Some((s, r)), _) if *s == self.scalar => *r,
            (_, Some(p)) => p.ranges[self.scalar.index()],
            _ => (0.0, 1.0),
        }
    }

    /// The colour range of the wall scalar in use.
    pub fn wall_range(&self) -> (f32, f32) {
        match (&self.fitted.wall, &self.prepared) {
            (Some((s, r)), _) if *s == self.wall_scalar => *r,
            (_, Some(p)) => p.wall_ranges[self.wall_scalar.index()],
            _ => (0.0, 1.0),
        }
    }

    /// Whether either colour range is the user's fit.
    pub fn is_fitted(&self) -> bool {
        self.fitted.sheet.is_some_and(|(s, _)| s == self.scalar) || self.fitted.wall.is_some_and(|(s, _)| s == self.wall_scalar)
    }

    /// Fits the colour ranges to what is on screen: robust percentiles of the sheet values and wall values that project inside the picture.
    fn fit_ranges(&mut self, sheet: bool, wall: bool) {
        let Some(p) = self.prepared.clone() else { return };
        let on_screen = |pos: [f32; 3]| {
            let s = self.camera.project(glam::Vec3::from(world(pos)), self.size);
            s.x >= 0.0 && s.y >= 0.0 && s.x <= self.size.width && s.y <= self.size.height
        };
        if sheet && !self.draws.is_empty() {
            let which = self.scalar.index();
            let mut values: Vec<f32> = Vec::new();
            for d in &self.draws {
                values.extend(d.mesh.vertices.iter().filter(|v| v.values[which].is_finite() && on_screen(v.pos)).map(|v| v.values[which]));
            }
            if let Some(r) = robust_range(self.scalar == Scalar3::Cp, self.scalar == Scalar3::Schlieren, &mut values) {
                self.fitted.sheet = Some((self.scalar, r));
            }
        }
        if wall && self.walls {
            let which = self.wall_scalar.index();
            let m = &p.walls;
            let body = m.triangles[..m.body_indices as usize].iter().copied().max().map_or(0, |i| i as usize + 1);
            let mut values: Vec<f32> = m.vertices[..body].iter().filter(|v| on_screen(v.pos)).map(|v| v.values[which]).filter(|v| v.is_finite()).collect();
            if let Some(r) = robust_range(self.wall_scalar == WallScalar::Cp, false, &mut values) {
                self.fitted.wall = Some((self.wall_scalar, r));
            }
        }
    }

    /// Handles a message of the scene.
    pub fn update(&mut self, msg: SceneMsg) {
        match msg {
            SceneMsg::Scalar(s) => {
                self.scalar = s;
                self.fitted.sheet = self.fitted.sheet.filter(|(f, _)| *f == s);
            }
            SceneMsg::WallScalar(s) => {
                self.wall_scalar = s;
                self.fitted.wall = self.fitted.wall.filter(|(f, _)| *f == s);
            }
            SceneMsg::Meridian => {
                self.meridian = !self.meridian;
                self.rebuild();
                self.refit();
            }
            SceneMsg::MeridianStep(by) => {
                let Some(p) = &self.prepared else { return };
                let nk = p.field.nk as i32;
                self.layer = Some(((self.meridian_layer() as i32 + by).rem_euclid(nk)) as usize);
                self.meridian = true;
                self.rebuild();
            }
            SceneMsg::MeridianAt(fin) => {
                let Some(p) = &self.prepared else { return };
                let theta = if fin { p.field.fin_theta.first().copied().unwrap_or(0.0) } else { 0.0 };
                self.layer = Some(p.field.layer_of_theta(theta));
                self.meridian = true;
                self.rebuild();
            }
            SceneMsg::Cross => {
                self.cross = !self.cross;
                self.rebuild();
                self.refit();
            }
            SceneMsg::Station(i) => {
                self.station = Some(i);
                self.cross = true;
                self.rebuild();
            }
            SceneMsg::StationStep(by) => {
                let Some(p) = &self.prepared else { return };
                let at = self.cross_station() as i32 + by;
                self.station = Some(at.clamp(0, p.field.ni as i32 - 1) as usize);
                self.cross = true;
                self.rebuild();
            }
            SceneMsg::TileSheets => {
                self.tile_sheets = !self.tile_sheets;
                self.rebuild();
            }
            SceneMsg::TileWalls => {
                self.tile_walls = !self.tile_walls;
                self.hover = None;
            }
            SceneMsg::Walls => self.walls = !self.walls,
            SceneMsg::Extent(e) => {
                self.extent = e;
                self.rebuild();
                self.refit();
            }
            SceneMsg::FitRange => self.fit_ranges(true, true),
            SceneMsg::ResetRange => self.fitted = Fitted::default(),
            SceneMsg::View(preset) => {
                (self.camera.yaw, self.camera.pitch) = preset.angles();
                self.camera.roll = 0.0;
                self.fit_camera();
            }
            SceneMsg::Fit => self.fit_camera(),
            SceneMsg::Orbit(by) => {
                self.camera.orbit(by);
                self.fitted_view = false;
            }
            SceneMsg::Pan(by) => {
                self.camera.pan(by);
                self.fitted_view = false;
            }
            SceneMsg::Zoom { factor, offset } => {
                self.camera.zoom(factor, offset);
                self.fitted_view = false;
            }
            SceneMsg::Hover(at) => self.hover = at.and_then(|at| self.pick(at)),
            SceneMsg::Resized(size) => {
                self.size = size;
                self.refit();
            }
        }
    }

    /// What the ray through the pixel `at` meets first.
    fn pick(&self, at: Point) -> Option<Hover3> {
        let p = self.prepared.as_ref()?;
        let (o, d) = self.camera.ray(at, self.size);
        let hit = pick3::pick(p, o.to_array(), d.to_array(), &self.draws, p.window_of(self.extent), self.walls, self.tile_walls)?;
        Some(Hover3 { at, hit })
    }

    /// The draw of the current picture and choices, for a picture of `dark` or light theme.
    pub fn draw(&self, dark: bool) -> Option<Draw3> {
        let picture = self.prepared.clone()?;
        let view = View3 {
            camera: self.camera,
            scalar: self.scalar,
            wall_scalar: self.wall_scalar,
            sheets: self.draws.clone(),
            window: picture.window_of(self.extent),
            sheet_range: self.sheet_range(),
            wall_range: self.wall_range(),
            tile_walls: self.tile_walls,
            walls: self.walls,
            dark,
        };
        Some(Draw3 { picture, view })
    }
}

/// The picture of the scene as an element: the GPU draw, the canvas over it.
pub fn picture<'a>(scene: &'a SceneState, ctx: &'a Ctx, caption: String, unit: &'static Unit) -> Option<Element<'a, Msg>> {
    let draw = scene.draw(ctx.dark)?;
    let gpu = iced::widget::shader(draw).width(Fill).height(Fill);
    let overlay = canvas::Canvas::new(scene.overlay(caption, unit, ctx.dark)).width(Fill).height(Fill);
    Some(iced::widget::stack![gpu.boxed(), overlay.boxed()].width(Fill).height(Fill).boxed())
}
