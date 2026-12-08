//! The 3D replay of the shown flights (the Simulate screen's 3D view): the document's rocket flown along each recorded trajectory at
//! its recorded attitude, coming apart under its canopies as the recovery rig ([`super::rig`]) lays it out, with the motor's
//! flame, ejection puffs, event labels (staging included), name tags on separated bodies and a readout of the followed body;
//! play/pause, a speed choice, a scrubber and a camera that follows the reference flight's rocket (or one of its separated
//! bodies) or frames every flight. The ground, the sky and the clouds behind it are the scene's procedural environment.
//!
//! Frames: the simulation's world is x east, y north, z up ([`Sample::position`]); the replay's viewport world is
//! [`V`]`(e, n, u) = (e, -n, -u)`, so the upright camera's screen-up (world `-Z`) is up. The rocket mesh has its nose tip at the
//! origin and stations running down `+Z` (see [`bowshock_ui::camera`]).

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;

use bowshock_model::Rocket;
use bowshock_sim::{BranchKind, EventKind, FlightResult, Sample};
use glam::{DVec3, Mat3, Mat4, Quat, Vec3};
use iced::widget::canvas::{Frame, Geometry, LineDash, Path, Stroke, Text};
use iced::widget::{canvas, column, container, opaque, row, shader, slider, stack, text, Space};
use iced::{alignment, mouse, Color, Element, Fill, Point, Rectangle, Renderer, Size, Theme, Vector, Widget};

use super::phases;
use super::plots;
use super::rig::{self, BodyPose, CanopyPose, FlamePose, Pose, Puff, Rig};
use super::ropesim::{Baked, Cursor, RopeKind, SimFrame};
use bowshock_app_core::render::dynamic::DynamicGeometry;
use bowshock_app_core::render::mesh::{Cut, Marks, Mesh};
use bowshock_app_core::render::scene::{Environment, GroundImagery, InsideView, Instance, Nav, Scene};
use bowshock_app_core::Ctx;
use bowshock_ui::camera::Camera;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::units::{self, Quantity};
use bowshock_ui::widgets::button::icon_button;
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::plot::SeriesColor;
use bowshock_ui::widgets::segmented::{segmented_dense, segmented_dense_tips, Dense};

/// The rocket is drawn at least this long on screen (px), however far the camera is zoomed out.
const MIN_ROCKET_PX: f32 = 48.0;
/// How strongly a compared flight's rocket is tinted with its series colour.
const TINT: f32 = 0.35;
/// Half the width of the pad cross (px).
const PAD_PX: f32 = 8.0;
/// Meridians of a canopy's dome (its outline's samples round the axis).
const DOME_MERIDIANS: usize = 16;
/// Latitudes of a canopy's dome from the mouth to the apex.
const DOME_LATITUDES: usize = 4;
/// Gore lines drawn on a canopy.
const GORES: usize = 8;
/// Share of the view's smaller side the followed rig's diagonal takes.
const FOLLOW_SHARE: f32 = 0.45;
/// Least share of the view's height the followed rocket takes, however far its rig spreads.
const FOLLOW_ROCKET_SHARE: f32 = 1.0 / 6.0;
/// Time constant (s, wall clock) of the following camera's scale easing towards the rig's frame.
const FOLLOW_EASE: f64 = 0.6;
/// The least height (m) the camera's eye keeps over the terrain below it.
const EYE_CLEARANCE: f32 = 1.5;
/// Smallest (and inverse of the largest) zoom the user can add while following.
const MIN_FOLLOW_ZOOM: f32 = 0.02;
/// Size (px) of an off-screen flight's edge marker.
const EDGE_PX: f32 = 7.0;
/// Height (px) kept clear at the top of the view (the readout) by the edge markers.
const EDGE_TOP: f32 = 48.0;
/// Height (px) kept clear at the bottom of the view (the playback bar) by the edge markers.
const EDGE_BOTTOM: f32 = 48.0;
/// Least on-screen radius of the motor's flame at the nozzle (px).
const MIN_FLAME_PX: f32 = 4.0;
/// Least on-screen mouth radius of a parachute (px), however small it is next to the rocket.
const MIN_CANOPY_PX: f32 = 5.0;
/// Opacity of the simulated canopy fabric.
const FABRIC_ALPHA: f32 = 0.95;
/// Radius (m, life size) of a simulated shock cord as drawn.
const CORD_RADIUS: f32 = 0.005;
/// Least width (px) a simulated shock cord is drawn.
const CORD_MIN_PX: f32 = 1.5;
/// Facets round a shock cord's tube.
const CORD_SIDES: usize = 5;
/// Width (m, life size) of a simulated shroud line as drawn.
const LINE_WIDTH: f32 = 0.002;
/// Least width (px) a simulated shroud line is drawn.
const LINE_MIN_PX: f32 = 1.0;
/// Horizontal padding (px) of a tag's backing pill.
const TAG_PAD: f32 = 4.0;
/// Height (px) of a tag's backing pill, the step a crowded event label moves down by.
const TAG_H: f32 = TEXT_LABEL + 4.0;
/// Advance of one character of the tags' monospaced text, as a share of its size.
const MONO_ADVANCE: f32 = 0.6;
/// Opacity of a tag's backing pill.
const TAG_BACKING: f32 = 0.78;
/// Most shroud lines drawn on a canopy.
const MAX_LINES: u32 = 12;
/// How long (s) an ejection puff stays (as the rig makes them).
const PUFF_LIFE: f64 = 1.5;
/// The playback speeds offered, with their labels.
const SPEEDS: [(f32, &str); 5] = [(0.25, "¼×"), (0.5, "½×"), (1.0, "1×"), (2.0, "2×"), (4.0, "4×")];
/// Size of the bar's segmented controls.
const DENSE: Dense = Dense { height: 24.0, pad: 6.0, size: 12.0 };
/// Most characters a body's name takes in the playback bar's body choice; a longer one is shortened, the full name in its tooltip.
const BODY_LABEL_CHARS: usize = 18;

/// One flight the replay shows.
#[derive(Debug, Clone, Copy)]
pub struct ShownFlight<'a> {
    /// The flight's name.
    pub name: &'a str,
    /// Its series colour (as in the plots and the map).
    pub color: SeriesColor,
    /// Its last run.
    pub result: &'a Arc<FlightResult>,
}

/// Which rig simulation a flight needs: its result (by identity: the bake holds the result, so the address is not reused while
/// the key is in use), the document revision the rig comes from and the ground it lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BakeKey {
    /// `Arc::as_ptr` of the result.
    result: usize,
    /// The document revision of the rig.
    revision: u64,
    /// The rig's ground ([`rig::Ground::id`]).
    ground: u64,
}

/// A flight's rope and cloth simulation and its playback.
#[derive(Debug)]
struct Bake {
    /// What it simulates.
    key: BakeKey,
    /// The simulation.
    baked: Arc<Baked>,
    /// The live state played through.
    cursor: Cursor,
    /// The time (s) `life` and `drawn` show.
    time: Option<f64>,
    /// The frame at that time, life size: what following frames.
    life: Option<SimFrame>,
    /// The frame at that time at the display scale it holds: what is drawn.
    drawn: Option<(f32, SimFrame)>,
}

/// The replay's state: the time shown, playback, the camera, and the shown flights' rope and cloth simulations.
#[derive(Debug)]
pub struct Replay {
    /// Time shown (s).
    pub t: f64,
    /// Whether the replay is playing.
    pub playing: bool,
    /// Playback speed (replay seconds per wall-clock second).
    pub speed: f32,
    /// Whether the camera keeps the reference flight's rocket at its centre (otherwise it stays put, framing the flights).
    pub follow: bool,
    /// The body the camera follows: `None` the reference flight itself, `Some(i)` its branch `i` (a dropped stage or a released
    /// body) once that has separated.
    pub body: Option<usize>,
    /// The camera.
    pub camera: Camera,
    /// The wall-clock instant of the last tick while playing.
    last: Option<Instant>,
    /// The rocket mesh.
    mesh: Arc<Mesh>,
    /// The recovery rig of the rocket `mesh` was built from.
    rig: Rig,
    /// The document revision `mesh` and `rig` were built from.
    mesh_rev: Option<u64>,
    /// The size of the 3D view (zero until it reports one).
    size: Size,
    /// The flights the camera was last fitted to (see [`flights_key`]).
    fitted: Option<u64>,
    /// Following: the scale (px/m) the camera is easing through towards the reference pose's frame; `None` to jump to it.
    follow_scale: Option<f32>,
    /// Following: the user's zoom relative to the frame.
    zoom: f32,
    /// Following: the user's pan from the frame's centre (viewport m).
    nudge: Vec3,
    /// The shown flights' rope and cloth simulations for the current rig.
    bakes: Vec<Bake>,
    /// The bakes on a worker thread.
    baking: Vec<BakeKey>,
}

/// What the replay's controls and its 3D view send.
#[derive(Debug, Clone)]
pub enum ReplayMsg {
    /// Play (`true`) or pause.
    Play(bool),
    /// Set the playback speed.
    Speed(f32),
    /// Show this time (s) and pause.
    Seek(f64),
    /// Move the time by this much (s) and pause: the arrow keys' fine steps.
    Step(f64),
    /// Jump to the reference flight's next (`true`) or previous event (launch, rail exit, burnout, apogee, deployments,
    /// landing) and pause.
    Event(bool),
    /// Follow the rocket (`true`) or frame the whole flight.
    Follow(bool),
    /// Follow the reference flight itself (`None`) or its branch `i`.
    Body(Option<usize>),
    /// A camera gesture or size report from the 3D view.
    Nav(Nav),
    /// A flight's rope and cloth simulation is ready (`None` when its worker stopped).
    Baked(BakeKey, Option<Arc<Baked>>),
}

impl Default for Replay {
    /// See [`Replay::new`].
    fn default() -> Self {
        Replay::new()
    }
}

impl Replay {
    /// At `t = 0`, paused, at 1×, following, with the upright camera and an empty mesh and rig.
    pub fn new() -> Self {
        let empty = Rocket::default();
        Replay {
            t: 0.0,
            playing: false,
            speed: 1.0,
            follow: true,
            body: None,
            // A flight is hundreds of metres across: let the camera zoom out far enough to frame it.
            camera: Camera { min_scale: 0.01, ..Camera::upright() },
            last: None,
            mesh: Arc::new(Mesh::from_rocket(&empty, Marks::default())),
            rig: rig::rig(&empty),
            mesh_rev: None,
            size: Size::ZERO,
            fitted: None,
            follow_scale: None,
            zoom: 1.0,
            nudge: Vec3::ZERO,
            bakes: Vec::new(),
            baking: Vec::new(),
        }
    }

    /// Rebuilds the mesh and the rig from `rocket` when the document `revision` differs from the one they were built from (the
    /// rig keeps its ground).
    pub fn sync_mesh(&mut self, rocket: &Rocket, revision: u64) {
        if self.mesh_rev != Some(revision) {
            self.mesh = Arc::new(Mesh::from_rocket(rocket, Marks::default()));
            let ground = std::mem::take(&mut self.rig.ground);
            self.rig = rig::rig(rocket);
            self.rig.ground = ground;
            self.mesh_rev = Some(revision);
        }
    }

    /// Draws `terrain` (the site's, `None` for flat ground) under the replay and lands the rig on it.
    pub fn set_ground(&mut self, terrain: Option<Arc<bowshock_sim::terrain::Terrain>>) {
        let ground = rig::Ground(terrain);
        if self.rig.ground.id() != ground.id() {
            self.rig.ground = ground;
        }
    }

    /// Applies `msg` with `flights` on show (`reference` the one the camera follows). Returns the time the plots' crosshair
    /// should move to, if it should (a seek, or a replay restarted from 0).
    pub fn update(&mut self, msg: ReplayMsg, flights: &[ShownFlight], reference: usize) -> Option<f64> {
        self.refit_if_new(flights, reference);
        match msg {
            ReplayMsg::Play(false) => {
                self.pause();
                None
            }
            ReplayMsg::Play(true) => {
                let end = self.end(flights)?;
                self.playing = true;
                self.last = None;
                (self.t >= end).then(|| {
                    self.t = 0.0;
                    self.follow_scale = None;
                    0.0
                })
            }
            ReplayMsg::Speed(speed) => {
                self.speed = speed;
                None
            }
            ReplayMsg::Seek(t) => Some(self.seek(t, flights)),
            ReplayMsg::Step(dt) => Some(self.seek(self.t + dt, flights)),
            ReplayMsg::Event(next) => {
                let times = followed(flights, reference).map(|r| event_times(r)).unwrap_or_default();
                let at =
                    if next { times.iter().copied().find(|&e| e > self.t + EVENT_EPS) } else { times.iter().rev().copied().find(|&e| e < self.t - EVENT_EPS) };
                at.map(|t| self.seek(t, flights))
            }
            ReplayMsg::Follow(follow) => {
                self.follow = follow;
                if follow {
                    self.reset_follow();
                } else {
                    self.overview(flights);
                }
                None
            }
            ReplayMsg::Body(body) => {
                self.body = body;
                self.follow = true;
                self.reset_follow();
                None
            }
            ReplayMsg::Baked(key, baked) => {
                self.baking.retain(|k| *k != key);
                let wanted = flights.iter().any(|f| self.key_of(f.result) == Some(key));
                if let (Some(baked), true) = (baked, wanted) {
                    if !self.bakes.iter().any(|b| b.key == key) {
                        self.bakes.push(Bake { key, baked, cursor: Cursor::default(), time: None, life: None, drawn: None });
                    }
                }
                None
            }
            ReplayMsg::Nav(nav) => {
                // Following, zoom and pan are kept relative to the frame (a factor and an offset) so they survive its motion.
                let framed = self.follow.then(|| self.follow_camera(followed(flights, reference))).flatten();
                match nav {
                    Nav::Orbit(d) => self.camera.orbit(d),
                    Nav::RollBy(d) => self.camera.roll_by(d),
                    Nav::Pan(d) => match framed {
                        Some(c) => self.nudge += (-c.right() * d.x + c.up() * d.y) / c.scale,
                        None => self.camera.pan(d),
                    },
                    Nav::Zoom { factor, offset } => match framed {
                        Some(_) => self.zoom = (self.zoom * factor).clamp(MIN_FOLLOW_ZOOM, 1.0 / MIN_FOLLOW_ZOOM),
                        None => self.camera.zoom(factor, offset),
                    },
                    Nav::Resized(bounds) => {
                        // The first real size re-frames the flights fitted to the stand-in size.
                        let first = self.size.width <= 0.0 || self.size.height <= 0.0;
                        self.size = bounds.size();
                        if first || self.fitted.is_none() {
                            self.overview(flights);
                        }
                        self.follow_scale = None;
                    }
                    Nav::Fit(size) => {
                        self.size = size;
                        self.overview(flights);
                        self.reset_follow();
                    }
                }
                None
            }
        }
    }

    /// Advances playback to `now`: `t` moves on by the wall-clock time since the last tick times the speed, and playback stops
    /// at the end of the longest shown flight. A following camera eases its scale towards the reference pose's frame. Returns
    /// the new time while playing.
    pub fn tick(&mut self, now: Instant, flights: &[ShownFlight], reference: usize) -> Option<f64> {
        if !self.playing {
            return None;
        }
        self.refit_if_new(flights, reference);
        let Some(end) = self.end(flights) else {
            self.pause();
            return None;
        };
        let dt = self.last.map_or(0.0, |last| now.saturating_duration_since(last).as_secs_f64());
        self.t += dt * f64::from(self.speed);
        self.last = Some(now);
        if self.t >= end {
            self.t = end;
            self.pause();
        }
        if self.follow {
            if let Some((_, fresh)) = self.auto_frame(followed(flights, reference)) {
                let from = self.follow_scale.unwrap_or(fresh);
                let k = 1.0 - (-dt / FOLLOW_EASE).exp();
                self.follow_scale = Some(from * (fresh / from).powf(k as f32));
            }
        }
        Some(self.t)
    }

    /// Stops playback.
    pub fn pause(&mut self) {
        self.playing = false;
        self.last = None;
    }

    /// Shows time `t` (s), from a plot hover while paused. A following camera frames it when next drawn.
    pub fn set_time(&mut self, t: f64) {
        self.t = t.max(0.0);
        self.follow_scale = None;
    }

    /// The 3D view of `flights` at the current time (the camera on `flights[reference]` or the body of it chosen), the paths, rigs
    /// and readout drawn over it and the playback bar under it. `ground` is the site's satellite imagery draped over the ground and
    /// `note` its credit (and how its loading is going), shown over the bottom right.
    pub fn view<'a>(
        &'a self,
        flights: &[ShownFlight<'a>],
        reference: usize,
        ground: Option<Arc<GroundImagery>>,
        note: Option<String>,
        ctx: &'a Ctx,
    ) -> Element<'a, ReplayMsg> {
        let tokens = ctx.tokens();
        let followed = followed(flights, reference);
        let reference = reference.min(flights.len().saturating_sub(1));
        let end = self.end(flights).unwrap_or(0.0);
        let target = followed.and_then(|r| follow_target(r, self.body, self.t));
        let size = self.view_size();
        let (base, camera, scale) = self.cameras(flights, reference);

        let compare = flights.len() > 1;
        // Each flight's rig: its rope and cloth simulation's frame once baked, the kinematic rig until then.
        let rigs: Vec<Rigged<'a>> = flights
            .iter()
            .map(|f| match self.bake_of(f.result).and_then(|b| b.drawn.as_ref().map(|d| (b, d))) {
                Some((b, (s, frame))) => Rigged::Sim { frame, baked: &b.baked, scale: *s },
                None => {
                    let mut pose = rig::pose(&self.rig, f.result, self.t, f64::from(scale));
                    spread_pose(&mut pose, &spread(f.result, self.t, f64::from(scale)));
                    Rigged::Pose(pose)
                }
            })
            .collect();
        let tints: Vec<[f32; 4]> = flights
            .iter()
            .map(|f| {
                let c = f.color.resolve(tokens);
                if compare {
                    [c.r, c.g, c.b, TINT]
                } else {
                    [0.0; 4]
                }
            })
            .collect();
        let fabric: Vec<Color> = flights
            .iter()
            .map(|f| Color { a: FABRIC_ALPHA, ..if compare { f.color.resolve(tokens) } else { SeriesColor::Recovery.resolve(tokens) } })
            .collect();
        // The scene is drawn about the scene camera's target (the followed rocket): its coordinates are small there, so the
        // single-precision vertices keep the mesh's fine gaps however high the flight goes.
        let origin = camera.target;
        let local = Camera { target: Vec3::ZERO, ..camera };
        let scene: Element<'a, Nav> = shader(Scene {
            camera: local,
            tokens: *tokens,
            mesh: self.mesh.clone(),
            instances: instances(rigs.iter().zip(&tints).map(|(r, tint)| (r.bodies(), *tint, r.scale(scale))), enu(origin)),
            interaction: mouse::Interaction::default(),
            orbit: true,
            inside: InsideView::Solid,
            reveal: false,
            explode: 0.0,
            cut: Cut::default(),
            fade_from: None,
            capture: None,
            environment: Some(Environment { ground: 0.0, origin }),
            imagery: ground,
            terrain: self.rig.ground.0.clone(),
            dynamic: rope_and_cloth(&rigs, &fabric, &local, origin, size, tokens).map(Arc::new),
        })
        .width(Fill)
        .height(Fill)
        .boxed();
        let drawn = flights.iter().zip(rigs).map(|(f, rig)| Drawn { flight: *f, rig }).collect();
        // The paths stop short of each rocket so they do not stripe over it.
        let clear = 0.5 * self.rocket_length() * scale * camera.scale;
        let overlay = canvas(Overlay { camera: base, flights: drawn, reference, t: self.t, clear, close: self.follow, target }).width(Fill).height(Fill);

        let mut hud = followed.map(|r| hud(r, self.t, ctx, target)).unwrap_or_default();
        // While a flight's rope and cloth are being simulated its kinematic rig shows: say so.
        if flights.iter().any(|f| self.key_of(f.result).is_some_and(|k| self.baking.contains(&k))) {
            hud.push_str("\nSimulating cloth…");
        }
        let hud = container(text(hud).font(MONO).size(TEXT_BODY)).padding([2.0, SPACE_2]).style(theme::overlay);
        let hud = container(hud).padding([SPACE_2, SPACE_3]);
        let play: Element<'a, ReplayMsg> = if self.playing {
            icon_button(Mark::Pause, "Pause").shortcut("Space").on_press(ReplayMsg::Play(false)).into()
        } else {
            icon_button(Mark::Play, "Play").shortcut("Space").on_press(ReplayMsg::Play(true)).into()
        };
        let previous: Element<'a, ReplayMsg> = icon_button(Mark::ChevronLeft, "Previous event").on_press(ReplayMsg::Event(false)).into();
        let next: Element<'a, ReplayMsg> = icon_button(Mark::ChevronRight, "Next event").on_press(ReplayMsg::Event(true)).into();
        let speeds = segmented_dense(&SPEEDS, self.speed, ReplayMsg::Speed, DENSE, false);
        let scrub = slider(0.0..=end.max(1e-3), self.t.min(end), ReplayMsg::Seek).step(0.01).width(Fill);
        let clock = text(format!("{:.2} s", self.t)).font(MONO).size(TEXT_BODY).width(72);
        let camera_mode = segmented_dense(&[(true, "Follow"), (false, "Overview")], self.follow, ReplayMsg::Follow, DENSE, false);
        let mut bar = row![row![previous, play, next].spacing(SPACE_1), speeds, scrub, clock];
        // The bodies to follow, when the reference flight comes apart: the flight itself and each separated body.
        if let Some(r) = followed.filter(|r| !r.branches.is_empty()) {
            bar = bar.push(segmented_dense_tips(body_labels(r), self.body.filter(|&i| i < r.branches.len()), ReplayMsg::Body, DENSE));
        }
        let bar = container(bar.push(camera_mode).spacing(SPACE_3).align_y(iced::Center)).padding([SPACE_2, SPACE_3]).width(Fill).style(theme::panel);
        let mut controls = column![hud, Space::new().height(Fill)];
        if let Some(note) = note {
            let note = container(text(note).size(TEXT_LABEL).align_x(alignment::Horizontal::Right)).padding([2.0, SPACE_2]).style(theme::overlay);
            controls = controls.push(container(note).width(Fill).align_x(alignment::Horizontal::Right).padding([SPACE_1, SPACE_3]).boxed());
        }
        let controls = controls.push(Element::from(opaque(bar)));
        stack![scene.map(ReplayMsg::Nav), overlay, controls].width(Fill).height(Fill).boxed()
    }

    /// Shows time `t` (clamped to the flights) and pauses. The time it shows.
    fn seek(&mut self, t: f64, flights: &[ShownFlight]) -> f64 {
        self.t = t.clamp(0.0, self.end(flights).unwrap_or(0.0));
        self.pause();
        self.follow_scale = None;
        self.t
    }

    /// Re-frames the flights when they are not the ones the camera was last fitted to (the first, a new run, another set).
    pub fn refit_if_new(&mut self, flights: &[ShownFlight], _reference: usize) {
        if !flights.is_empty() && self.fitted != flights_key(flights) {
            self.overview(flights);
            self.follow_scale = None;
        }
    }

    /// The view's size: the one last reported, or a stand-in until the first report.
    fn view_size(&self) -> Size {
        if self.size.width > 0.0 && self.size.height > 0.0 {
            self.size
        } else {
            Size::new(800.0, 600.0)
        }
    }

    /// The time (s) the replay runs to: the end of the longest shown flight, or later where a flight's rope and cloth
    /// simulation runs on for its canopies to settle after landing.
    fn end(&self, flights: &[ShownFlight]) -> Option<f64> {
        let settled = flights.iter().filter_map(|f| self.bake_of(f.result)).map(|b| b.baked.end());
        end_of(flights).map(|end| settled.fold(end, f64::max))
    }

    /// Frames every shown flight (every trajectory, the pad and the ground below) in the view.
    fn overview(&mut self, flights: &[ShownFlight]) {
        let Some((min, max)) = flights.iter().filter_map(|f| bounds(f.result)).reduce(|(a, b), (c, d)| (a.min(c), b.max(d))) else { return };
        // A box a rocket length or more across, so a flight that barely moves still frames sensibly.
        let pad = Vec3::splat(self.rocket_length().max(1.0) / 2.0);
        self.camera.fit(min - pad, max + pad, self.view_size());
        self.fitted = flights_key(flights);
    }

    /// Following anew: the user's zoom and pan are dropped and the camera jumps to the frame.
    fn reset_follow(&mut self) {
        self.zoom = 1.0;
        self.nudge = Vec3::ZERO;
        self.follow_scale = None;
    }

    /// Length of the rocket mesh (m).
    fn rocket_length(&self) -> f32 {
        (self.mesh.max.z - self.mesh.min.z).max(0.0)
    }

    /// The frame of the followed body's rig at the time shown (the chosen branch's pieces once it has separated, else the
    /// flight's own), life size: its centre and the scale (px/m) that fits it (see [`follow_frame`]). The rope and cloth
    /// simulation's frame once the flight is baked, the kinematic rig until then.
    fn auto_frame(&self, followed: Option<&Arc<FlightResult>>) -> Option<(Vec3, f32)> {
        let result = followed?;
        let length = self.rocket_length();
        let branch = follow_target(result, self.body, self.t);
        let (min, max) = match self.bake_of(result).and_then(|b| b.life.as_ref()) {
            Some(frame) => sim_bounds(frame, length, branch).or_else(|| sim_bounds(frame, length, None)),
            None => {
                let pose = rig::pose(&self.rig, result, self.t, 1.0);
                pose_bounds(&pose, length, branch).or_else(|| pose_bounds(&pose, length, None))
            }
        }?;
        Some(follow_frame(min, max, length, self.view_size()))
    }

    /// The following camera: on the frame's centre moved by the user's pan, at the eased frame scale times the user's zoom.
    fn follow_camera(&self, followed: Option<&Arc<FlightResult>>) -> Option<Camera> {
        let (target, scale) = self.auto_frame(followed)?;
        Some(Camera { target: target + self.nudge, scale: self.follow_scale.unwrap_or(scale) * self.zoom, ..self.camera })
    }

    /// The overlay's camera (following or put), the scene's (the same picture, its target moved along the view to the followed
    /// body so the depth range round the target always holds it) and the display scale the rigs are drawn at (the rocket at
    /// least [`MIN_ROCKET_PX`] long).
    fn cameras(&self, flights: &[ShownFlight], reference: usize) -> (Camera, Camera, f32) {
        let followed = followed(flights, reference);
        let target = followed.and_then(|r| follow_target(r, self.body, self.t));
        let now = followed.and_then(|r| sample_at(path_of(r, target), self.t));
        let size = self.view_size();
        let at = now.map(|s| v(s.position)).unwrap_or(self.camera.target);
        let base = self.follow.then(|| self.follow_camera(followed)).flatten().unwrap_or(self.camera);
        let base = self.above_ground(base, size);
        let camera = scene_camera(&base, at, size);
        let length = self.rocket_length();
        let scale = if length > 0.0 { (MIN_ROCKET_PX / (length * camera.scale)).max(1.0) } else { 1.0 };
        (base, camera, scale)
    }

    /// `camera` raised, when its eye would be under the terrain, to [`EYE_CLEARANCE`] above it: a view zoomed in far from the pad
    /// aims at the ground's level at the pad, which is below the ground there when the terrain rises, and an eye under the ground sees
    /// the sky through it.
    fn above_ground(&self, camera: Camera, size: Size) -> Camera {
        let Some(terrain) = &self.rig.ground.0 else { return camera };
        if camera.is_ortho() {
            return camera;
        }
        // World coordinates are (east, -north, -up).
        let eye = camera.eye(size);
        let floor = terrain.height(f64::from(eye.x), f64::from(-eye.y)) as f32 + EYE_CLEARANCE;
        let lift = floor - (-eye.z);
        if lift > 0.0 {
            Camera { target: camera.target - Vec3::Z * lift, ..camera }
        } else {
            camera
        }
    }

    /// The key of `result`'s rope and cloth simulation for the current rig; `None` before the rig is built.
    fn key_of(&self, result: &Arc<FlightResult>) -> Option<BakeKey> {
        Some(BakeKey { result: Arc::as_ptr(result) as usize, revision: self.mesh_rev?, ground: self.rig.ground.id() })
    }

    /// `result`'s rope and cloth simulation for the current rig, if it is baked.
    fn bake_of(&self, result: &Arc<FlightResult>) -> Option<&Bake> {
        let key = self.key_of(result)?;
        self.bakes.iter().find(|b| b.key == key)
    }

    /// The rope and cloth simulations the shown flights need and lack (none for the current rig, none on a worker thread),
    /// marked as on their way: each one's key, the rig and the flight to bake. Bakes of flights no longer shown, or of an older
    /// rig, are dropped. Empty when nothing is missing, so calling it after every message starts each bake once.
    pub fn bake_requests(&mut self, flights: &[ShownFlight]) -> Vec<(BakeKey, Rig, Arc<FlightResult>)> {
        let wanted: Vec<(BakeKey, &Arc<FlightResult>)> = flights.iter().filter_map(|f| Some((self.key_of(f.result)?, f.result))).collect();
        self.bakes.retain(|b| wanted.iter().any(|(k, _)| *k == b.key));
        let mut requests = Vec::new();
        for (key, result) in wanted {
            if self.bakes.iter().any(|b| b.key == key) || self.baking.contains(&key) {
                continue;
            }
            self.baking.push(key);
            requests.push((key, self.rig.clone(), Arc::clone(result)));
        }
        requests
    }

    /// Brings the shown flights' simulation frames to the time shown: life size (what following frames) and at the display
    /// scale (what is drawn). While playing each bake's cursor steps on from where it was; paused (scrubbing, seeking) each frame
    /// comes from the snapshot before it. Cheap when nothing moved. Call after anything that changes the time, the camera or the
    /// flights.
    pub fn refresh(&mut self, flights: &[ShownFlight], reference: usize) {
        let shown: Vec<(BakeKey, &Arc<FlightResult>)> = flights.iter().filter_map(|f| Some((self.key_of(f.result)?, f.result))).collect();
        let keys: Vec<BakeKey> = shown.iter().map(|(k, _)| *k).collect();
        let (t, playing) = (self.t, self.playing);
        let frame = |b: &mut Bake, scale: f64| if playing { b.cursor.advance_to(&b.baked, t, scale) } else { b.baked.frame_at(t, scale) };
        for b in self.bakes.iter_mut().filter(|b| keys.contains(&b.key)) {
            if b.time != Some(t) {
                b.life = Some(frame(b, 1.0));
                b.drawn = None;
                b.time = Some(t);
            }
        }
        let (_, _, scale) = self.cameras(flights, reference);
        for b in self.bakes.iter_mut() {
            let Some(&(_, result)) = shown.iter().find(|(k, _)| *k == b.key) else { continue };
            let Some(life) = &b.life else { continue };
            if b.drawn.as_ref().is_none_or(|(s, _)| *s != scale) {
                let mut drawn = if scale == 1.0 { life.clone() } else { frame(b, f64::from(scale)) };
                spread_frame(&mut drawn, &spread(result, t, f64::from(scale)));
                b.drawn = Some((scale, drawn));
            }
        }
    }
}

/// How far (east-north-up, m) to move each branch of `result` (by index) when its pieces are drawn `scale` times life size at
/// time `t`, so the exaggerated pieces of separate bodies do not run into each other. Each body is drawn `scale` times life size
/// about its own place on its trajectory, so two bodies that have just come apart (a dropped stage and the sustainer, a canopy's
/// body and the airframe) would overlap, their coincident shells fighting in the depth buffer, until they are `scale` times
/// further apart than at the separation. A branch `r` from the flight's own trajectory, `r0` at its separation, is drawn
/// `sqrt(r² + (scale² - 1) r0²)` from it along the same line instead: `scale r0` at the separation (the pieces as they sat in
/// the exaggerated stack), never closer, and back to `r` once far apart. Zero before the separation and at life size.
fn spread(result: &FlightResult, t: f64, scale: f64) -> Vec<DVec3> {
    let at = |samples: &[Sample], t: f64| sample_at(samples, t).map(|s| DVec3::from_array(s.position));
    let own = &result.trajectory.samples;
    result
        .branches
        .iter()
        .map(|b| {
            let path = &b.trajectory.samples;
            let (Some(p), Some(q), Some(p0), Some(q0)) = (at(path, t), at(own, t), at(path, b.start), at(own, b.start)) else { return DVec3::ZERO };
            let d = p - q;
            let (r, r0) = (d.length(), (p0 - q0).length());
            if scale <= 1.0 || t < b.start || r < 1e-9 {
                return DVec3::ZERO;
            }
            d * ((r * r + (scale * scale - 1.0) * r0 * r0).sqrt() / r - 1.0)
        })
        .collect()
}

/// The move of the pieces flying `branch` (`None` the flight's own trajectory, which stays put) out of `offsets` ([`spread`]).
fn offset_of(offsets: &[DVec3], branch: Option<usize>) -> DVec3 {
    branch.and_then(|i| offsets.get(i)).copied().unwrap_or(DVec3::ZERO)
}

/// `pose` with each branch's bodies, canopies and cords moved by its offset ([`spread`]).
fn spread_pose(pose: &mut Pose, offsets: &[DVec3]) {
    let shift = |p: &mut [f64; 3], d: DVec3| *p = (DVec3::from_array(*p) + d).to_array();
    for b in &mut pose.bodies {
        shift(&mut b.position, offset_of(offsets, b.branch));
    }
    for c in &mut pose.canopies {
        shift(&mut c.confluence, offset_of(offsets, c.branch));
    }
    for c in &mut pose.cords {
        let d = offset_of(offsets, c.branch);
        c.points.iter_mut().for_each(|p| shift(p, d));
    }
}

/// `frame` with each branch's bodies, fabric and ropes moved by its offset ([`spread`]).
fn spread_frame(frame: &mut SimFrame, offsets: &[DVec3]) {
    let shift = |p: &mut [f32; 3], d: DVec3| *p = [p[0] + d.x as f32, p[1] + d.y as f32, p[2] + d.z as f32];
    for b in &mut frame.bodies {
        b.position = (DVec3::from_array(b.position) + offset_of(offsets, b.branch)).to_array();
    }
    for c in &mut frame.canopies {
        let d = offset_of(offsets, c.branch);
        c.positions.iter_mut().for_each(|p| shift(p, d));
    }
    for r in &mut frame.ropes {
        let d = offset_of(offsets, r.branch);
        r.points.iter_mut().for_each(|p| shift(p, d));
    }
}

/// The viewport bounds of the part of a rig flying `branch` (`None` the flight's own trajectory): its bodies (each a rocket length
/// across about its pivot), canopy mouths, cords and (on the flight's own trajectory) flame. A dropped stage or a released body
/// flies its own path away from the rest, and framing both would pull the camera back until neither shows. `None` without such
/// bodies.
fn pose_bounds(pose: &Pose, rocket_length: f32, branch: Option<usize>) -> Option<(Vec3, Vec3)> {
    let half = Vec3::splat(rocket_length.max(0.05) / 2.0);
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    let mut take = |p: Vec3, pad: Vec3| {
        lo = lo.min(p - pad);
        hi = hi.max(p + pad);
    };
    for b in pose.bodies.iter().filter(|b| b.branch == branch) {
        take(v(b.position), half);
    }
    for c in pose.canopies.iter().filter(|c| c.branch == branch) {
        let mouth = DVec3::from_array(c.confluence) + DVec3::from_array(c.axis) * c.height;
        take(v(mouth.to_array()), Vec3::splat(c.radius as f32));
        take(v(c.confluence), Vec3::ZERO);
    }
    for p in pose.cords.iter().filter(|c| c.branch == branch).flat_map(|c| &c.points) {
        take(v(*p), Vec3::ZERO);
    }
    if let Some(f) = pose.flame.as_ref().filter(|_| branch.is_none()) {
        take(v((DVec3::from_array(f.nozzle) + DVec3::from_array(f.dir) * f.length).to_array()), Vec3::ZERO);
    }
    pose.bodies.iter().any(|b| b.branch == branch).then_some((lo, hi))
}

/// [`pose_bounds`] of a frame of the rope and cloth simulation: the bodies flying `branch` (each a rocket length across about its
/// pivot), their canopies' fabric and ropes, and (on the flight's own trajectory) the flame. `None` without such bodies.
fn sim_bounds(frame: &SimFrame, rocket_length: f32, branch: Option<usize>) -> Option<(Vec3, Vec3)> {
    let half = Vec3::splat(rocket_length.max(0.05) / 2.0);
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    let mut take = |p: Vec3, pad: Vec3| {
        lo = lo.min(p - pad);
        hi = hi.max(p + pad);
    };
    for b in frame.bodies.iter().filter(|b| b.branch == branch) {
        take(v(b.position), half);
    }
    let fabric = frame.canopies.iter().filter(|c| c.branch == branch).flat_map(|c| &c.positions);
    let ropes = frame.ropes.iter().filter(|r| r.branch == branch).flat_map(|r| &r.points);
    for p in fabric.chain(ropes) {
        take(vf(*p), Vec3::ZERO);
    }
    if let Some(f) = frame.flame.as_ref().filter(|_| branch.is_none()) {
        take(v((DVec3::from_array(f.nozzle) + DVec3::from_array(f.dir) * f.length).to_array()), Vec3::ZERO);
    }
    frame.bodies.iter().any(|b| b.branch == branch).then_some((lo, hi))
}

/// The branch of `result` the camera follows at `t` when `body` is chosen: `body` once that branch has separated, else `None`
/// (the flight itself).
fn follow_target(result: &FlightResult, body: Option<usize>, t: f64) -> Option<usize> {
    body.filter(|&i| result.branches.get(i).is_some_and(|b| t >= b.start))
}

/// The samples of `result`'s path `branch` (`None` its own trajectory).
fn path_of(result: &FlightResult, branch: Option<usize>) -> &[Sample] {
    branch.and_then(|i| result.branches.get(i)).map_or(&result.trajectory.samples, |b| &b.trajectory.samples)
}

/// An event label along one of a flight's paths.
#[derive(Debug, Clone, PartialEq)]
struct PathLabel {
    /// The path: `None` the flight's own trajectory, `Some(i)` its branch `i`.
    branch: Option<usize>,
    /// When (s).
    t: f64,
    /// What it says.
    name: String,
}

/// The event labels of `result`: its own trajectory's events named as the plots name them ([`plots::events`]: numbered stages,
/// separations, later ignitions), then for each branch its separation (unless the flight's own path marks one then), its highest
/// point (its apogee event, else its highest sample after the separation when it climbed), its burnouts, deployments and landing.
/// A branch's separation, apogee, burnout and landing carry its name (`Booster landing`), as does a deployment whose name the
/// flight's own path already uses.
fn event_labels(result: &FlightResult) -> Vec<PathLabel> {
    let own: Vec<PathLabel> = plots::events(result).into_iter().map(|m| PathLabel { branch: None, t: m.x, name: m.label }).collect();
    let mut labels = Vec::new();
    for (i, b) in result.branches.iter().enumerate() {
        let mut push = |t: f64, name: String| labels.push(PathLabel { branch: Some(i), t, name });
        let separated = result.trajectory.events.iter().any(|e| e.kind == EventKind::Separation && (e.t - b.start).abs() < EVENT_EPS);
        if !separated {
            push(b.start, format!("{} separation", b.name));
        }
        let samples = &b.trajectory.samples;
        let highest = samples.iter().max_by(|a, c| a.altitude.total_cmp(&c.altitude));
        let climbed = highest.filter(|h| samples.first().is_some_and(|s| h.t > s.t + EVENT_EPS && h.altitude > s.altitude + 0.5)).map(|h| h.t);
        if let Some(t) = b.trajectory.events.iter().find(|e| e.kind == EventKind::Apogee).map(|e| e.t).or(climbed) {
            push(t, format!("{} apogee", b.name));
        }
        for e in &b.trajectory.events {
            match &e.kind {
                EventKind::Burnout => push(e.t, format!("{} burnout", b.name)),
                EventKind::Deploy(name) if own.iter().any(|l| &l.name == name) => push(e.t, format!("{} {name}", b.name)),
                EventKind::Deploy(name) => push(e.t, name.clone()),
                EventKind::Landing => push(e.t, format!("{} landing", b.name)),
                _ => {}
            }
        }
    }
    own.into_iter().chain(labels).collect()
}

/// The close frame of a rig spanning `min..max` (viewport m) in a view of `size`: its centre, and the scale (px/m) at which its
/// diagonal takes [`FOLLOW_SHARE`] of the view's smaller side, but no less than makes the rocket ([`FOLLOW_ROCKET_SHARE`] of
/// the view's height) easy to see.
fn follow_frame(min: Vec3, max: Vec3, rocket_length: f32, size: Size) -> (Vec3, f32) {
    let fit = FOLLOW_SHARE * size.width.min(size.height) / (max - min).length().max(1e-3);
    let floor = FOLLOW_ROCKET_SHARE * size.height / rocket_length.max(0.05);
    ((min + max) / 2.0, fit.max(floor))
}

/// The playback bar's body choice for `result`: the flight itself (`Sustainer` once a stage drops away, else `Rocket`) and each
/// branch by its name, shortened to [`BODY_LABEL_CHARS`]; each with its full name as the tooltip when the label does not show it.
fn body_labels(result: &FlightResult) -> Vec<(Option<usize>, String, Option<String>)> {
    let staged = result.branches.iter().any(|b| b.kind == BranchKind::Stage);
    let own = if staged { "Sustainer" } else { "Rocket" };
    let own_tip = Some(result.summary.body.clone()).filter(|b| !b.is_empty() && b != own);
    let branches = result.branches.iter().enumerate().map(|(i, b)| {
        let label = shorten(&b.name, BODY_LABEL_CHARS);
        let tip = (label != b.name).then(|| b.name.clone());
        (Some(i), label, tip)
    });
    std::iter::once((None, own.to_string(), own_tip)).chain(branches).collect()
}

/// `name` cut to at most `max` characters, ending in `…` when cut.
fn shorten(name: &str, max: usize) -> String {
    if name.chars().count() <= max {
        name.to_string()
    } else {
        format!("{}…", name.chars().take(max.saturating_sub(1)).collect::<String>().trim_end())
    }
}

/// The flight the camera follows: `flights[reference]`, else the first.
fn followed<'a>(flights: &[ShownFlight<'a>], reference: usize) -> Option<&'a Arc<FlightResult>> {
    flights.get(reference).or(flights.first()).map(|f| f.result)
}

/// A key telling one set of shown results from another for refitting: each one's sample count and last sample's time.
fn flights_key(flights: &[ShownFlight]) -> Option<u64> {
    let mut h = DefaultHasher::new();
    for f in flights {
        let samples = &f.result.trajectory.samples;
        (samples.len(), samples.last()?.t.to_bits()).hash(&mut h);
    }
    (!flights.is_empty()).then(|| h.finish())
}

/// The time of the latest last sample of the shown flights' main trajectories (s).
fn end_of(flights: &[ShownFlight]) -> Option<f64> {
    flights.iter().filter_map(|f| f.result.trajectory.samples.last()).map(|s| s.t).reduce(f64::max)
}

/// Events closer than this (s) to the time shown count as where it is: the next one is the one after.
const EVENT_EPS: f64 = 1e-3;

/// The times of `result`'s events (launch at 0 first, then its trajectory's events), ascending, once each.
fn event_times(result: &FlightResult) -> Vec<f64> {
    let mut times: Vec<f64> = std::iter::once(0.0)
        .chain(result.trajectory.events.iter().filter(|e| e.kind != EventKind::IgnitionInhibited).map(|e| e.t))
        .filter(|t| t.is_finite())
        .collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < EVENT_EPS);
    times
}

/// The replay's viewport point of a simulation position (east, north, up): `(e, -n, -u)`.
fn v(p: [f64; 3]) -> Vec3 {
    Vec3::new(p[0] as f32, -p[1] as f32, -p[2] as f32)
}

/// A viewport direction in east-north-up (the inverse of [`v`], which is its own inverse).
fn enu(d: Vec3) -> DVec3 {
    DVec3::new(f64::from(d.x), -f64::from(d.y), -f64::from(d.z))
}

/// The viewport bounds of every trajectory of `result` and the pad.
fn bounds(result: &FlightResult) -> Option<(Vec3, Vec3)> {
    let mut points = result.trajectory.samples.iter().chain(result.branches.iter().flat_map(|b| &b.trajectory.samples)).map(|s| v(s.position)).peekable();
    points.peek()?;
    Some(points.fold((Vec3::ZERO, Vec3::ZERO), |(lo, hi), p| (lo.min(p), hi.max(p))))
}

/// The readout of `result` (its branch `branch`, named first, when one is followed) at `t`:
/// `T+ 12.3 s · ALT 612 m · 87 m/s · M 0.25 · Under Drogue`.
fn hud(result: &FlightResult, t: f64, ctx: &Ctx, branch: Option<usize>) -> String {
    let body = branch.and_then(|i| result.branches.get(i));
    let trajectory = body.map_or(&result.trajectory, |b| &b.trajectory);
    let Some(s) = sample_at(&trajectory.samples, t) else { return String::new() };
    let landed = trajectory.events.iter().find(|e| e.kind == EventKind::Landing).map(|e| e.t).or(trajectory.samples.last().map(|s| s.t));
    // Once down, the rocket lies still: the last sample's descent speed would read as if it were still falling.
    let down = landed.is_some_and(|l| t > l);
    let (speed_si, mach) = if down { (0.0, 0.0) } else { (s.speed, s.mach) };
    let alt = units::with_unit_scaled(s.altitude, Quantity::Altitude, ctx.units, 0);
    let speed = units::with_unit_scaled(speed_si, Quantity::Velocity, ctx.units, 0);
    let breakdown = phases::breakdown(result).into_iter().nth(body.and(branch).map_or(0, |i| i + 1));
    let phase = if down {
        " · Landed".to_string()
    } else {
        breakdown.and_then(|b| b.rows.into_iter().take_while(|r| r.from <= t).last()).map(|r| format!(" · {}", r.name)).unwrap_or_default()
    };
    let name = body.map(|b| format!("{} · ", b.name)).unwrap_or_default();
    format!("{name}T+ {:.1} s · ALT {alt} · {speed} · M {mach:.2}{phase}", t.max(0.0))
}

/// `camera` with its target moved along the view direction to the depth of `at` and its scale changed to match, so the eye and
/// the picture stay the same while `at` sits on the target plane, inside the projection's depth range. `camera` itself when it
/// is (partly) orthographic, when `at` is not in front of the eye, or when the move would bring the eye's distance under its least.
fn scene_camera(camera: &Camera, at: Vec3, size: Size) -> Camera {
    if camera.ortho_blend > 0.0 {
        return *camera;
    }
    let d = camera.distance(size);
    let z = (at - camera.target).dot(camera.back());
    if d - z <= 0.0 {
        return *camera;
    }
    let moved = Camera { target: camera.target + camera.back() * z, scale: camera.scale * d / (d - z), ..*camera };
    if (moved.eye(size) - camera.eye(size)).length() <= 1e-3 * d.max(1.0) {
        moved
    } else {
        *camera
    }
}

/// The mesh-to-viewport matrix of a piece of airframe whose station `pivot` is at `position` (ENU, m) turned by `attitude`
/// (`[w, x, y, z]`, body x along the nose, into ENU), drawn `scale` times life size about `pivot`:
/// `T(V(position)) · C · R(attitude) · B · S(scale) · T(0, 0, -pivot)`. `T(0, 0, -pivot)` puts the pivot (station `pivot` on the
/// mesh's `+Z` axis) at the origin; `B` turns the mesh into the body frame (mesh `-Z`, towards the nose, to body `+x`; mesh `+X`
/// to body `+y`; mesh `+Y` to body `-z`); `R` is the attitude (body to east-north-up); `C = diag(1, -1, -1)` turns east-north-up
/// into the viewport's axes.
pub fn model_matrix(position: [f64; 3], attitude: [f64; 4], pivot: f64, scale: f32) -> Mat4 {
    let [w, x, y, z] = attitude.map(|c| c as f32);
    let r = Quat::from_xyzw(x, y, z, w).normalize();
    let b = Mat3::from_cols(Vec3::Y, Vec3::NEG_Z, Vec3::NEG_X);
    let c = Mat3::from_diagonal(Vec3::new(1.0, -1.0, -1.0));
    Mat4::from_translation(v(position))
        * Mat4::from_mat3(c)
        * Mat4::from_quat(r)
        * Mat4::from_mat3(b)
        * Mat4::from_scale(Vec3::splat(scale))
        * Mat4::from_translation(Vec3::new(0.0, 0.0, -(pivot as f32)))
}

/// One mesh instance per body of every flight: each flight's bodies, the tint of its flight, and the scale (times life size)
/// they are drawn at. Each body draws its own airframe parts ([`BodyPose::parts`]) with everything mounted on and in them,
/// wherever it reaches, rather than a slice of the mesh between stations: an avionics bay's coupler is drawn whole with its
/// switch band, its shoulders out of both tubes once they part, and the tubes are empty where it was. Positions are measured from
/// `origin` (east-north-up, m).
fn instances<'b>(flights: impl Iterator<Item = (&'b [BodyPose], [f32; 4], f32)>, origin: DVec3) -> Vec<Instance> {
    flights
        .flat_map(|(bodies, tint, scale)| {
            bodies.iter().map(move |b| Instance {
                model: model_matrix((DVec3::from_array(b.position) - origin).to_array(), b.attitude, b.pivot, scale),
                parts: b.parts,
                tint,
            })
        })
        .collect()
}

/// The shock cords, shroud lines and canopy fabric of every flight drawn from its rope and cloth simulation, in the viewport's
/// axes: each canopy's fabric in `fabric[i]` (its flight's), the cords as tubes and the lines as ribbons facing the eye, each at
/// its real width times the display scale but never thinner than a pixel or so, measured from `origin` (viewport axes) like
/// `camera`. `None` when no flight is baked yet.
fn rope_and_cloth(rigs: &[Rigged], fabric: &[Color], camera: &Camera, origin: Vec3, size: Size, t: &Tokens) -> Option<DynamicGeometry> {
    let mut g = DynamicGeometry::default();
    // East-north-up to the viewport's axes is a half turn about east (determinant +1): windings and normals carry over. Then
    // measured from `origin`, as the camera is.
    let to_view = Mat4::from_translation(-origin) * Mat4::from_scale(Vec3::new(1.0, -1.0, -1.0));
    let eye = camera.eye(size);
    let line = Color { a: 0.9, ..t.ink_muted };
    for (rig, colour) in rigs.iter().zip(fabric) {
        let Rigged::Sim { frame, baked, scale } = rig else { continue };
        for c in &frame.canopies {
            g.push_mesh(&c.positions, &c.normals, baked.canopy_triangles(c.canopy), to_view, *colour);
        }
        for r in &frame.ropes {
            let points: Vec<Vec3> = r.points.iter().map(|p| vf(*p) - origin).collect();
            let Some(&mid) = points.get(points.len() / 2) else { continue };
            let px = 1.0 / camera.pixels_per_metre(mid, size).max(1e-6);
            match r.kind {
                RopeKind::Cord => g.push_tube(&points, (CORD_RADIUS * scale).max(CORD_MIN_PX * px / 2.0), CORD_SIDES, t.ink_muted),
                RopeKind::Line => g.push_ribbon(&points, (LINE_WIDTH * scale).max(LINE_MIN_PX * px), eye, line),
            }
        }
    }
    (!g.is_empty()).then_some(g)
}

/// The replay's viewport point of a single-precision east-north-up point (see [`v`]).
fn vf(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], -p[1], -p[2])
}

/// The state at time `t` between the recorded samples (clamped to the first and last): position and CG interpolated linearly, the
/// attitude by normalised linear interpolation along the shorter arc; every other field is the earlier sample's. `None` without
/// samples.
pub fn sample_at(samples: &[Sample], t: f64) -> Option<Sample> {
    let (first, last) = (samples.first()?, samples.last()?);
    if t <= first.t {
        return Some(*first);
    }
    if t >= last.t {
        return Some(*last);
    }
    let i = samples.partition_point(|s| s.t <= t);
    let (a, b) = (&samples[i - 1], &samples[i]);
    let span = b.t - a.t;
    let k = if span > 0.0 { (t - a.t) / span } else { 0.0 };
    let lerp = |p: f64, q: f64| p + (q - p) * k;
    let dot: f64 = a.attitude.iter().zip(&b.attitude).map(|(p, q)| p * q).sum();
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    let q: [f64; 4] = std::array::from_fn(|j| lerp(a.attitude[j], sign * b.attitude[j]));
    let n = q.iter().map(|c| c * c).sum::<f64>().sqrt();
    let attitude = if n > 1e-12 { q.map(|c| c / n) } else { a.attitude };
    Some(Sample { t, position: std::array::from_fn(|j| lerp(a.position[j], b.position[j])), cg: lerp(a.cg, b.cg), attitude, ..*a })
}

/// A shown flight with its rig at the time shown.
struct Drawn<'a> {
    /// The flight.
    flight: ShownFlight<'a>,
    /// Its rig.
    rig: Rigged<'a>,
}

/// A flight's rig as drawn: the kinematic rig until its rope and cloth simulation is baked, then the simulation's frame.
enum Rigged<'a> {
    /// [`rig::pose`] at the display scale: bodies as instances, cords and canopies drawn by the overlay.
    Pose(Pose),
    /// A frame of the simulation drawn `scale` times life size: bodies as instances, ropes and fabric as the scene's dynamic
    /// geometry.
    Sim {
        /// The frame at the time shown.
        frame: &'a SimFrame,
        /// The simulation (its canopies' triangles).
        baked: &'a Baked,
        /// The display scale the frame was taken at.
        scale: f32,
    },
}

impl Rigged<'_> {
    /// The pieces of airframe.
    fn bodies(&self) -> &[BodyPose] {
        match self {
            Rigged::Pose(pose) => &pose.bodies,
            Rigged::Sim { frame, .. } => &frame.bodies,
        }
    }

    /// The motor's flame.
    fn flame(&self) -> Option<&FlamePose> {
        match self {
            Rigged::Pose(pose) => pose.flame.as_ref(),
            Rigged::Sim { frame, .. } => frame.flame.as_ref(),
        }
    }

    /// The ejection puffs.
    fn puffs(&self) -> &[Puff] {
        match self {
            Rigged::Pose(pose) => &pose.puffs,
            Rigged::Sim { frame, .. } => &frame.puffs,
        }
    }

    /// The display scale the bodies are drawn at: the frame's own once baked, else `display` (the kinematic rig's).
    fn scale(&self, display: f32) -> f32 {
        match self {
            Rigged::Pose(_) => display,
            Rigged::Sim { scale, .. } => *scale,
        }
    }
}

/// The paths, rigs, labels and pad drawn over the 3D view (the ground, its grid and the sky are the scene's environment). It never
/// takes the mouse.
struct Overlay<'a> {
    /// The replay's camera (the scene's sees the same picture).
    camera: Camera,
    /// The shown flights.
    flights: Vec<Drawn<'a>>,
    /// Index of the reference flight in `flights`.
    reference: usize,
    /// The time shown (s).
    t: f64,
    /// How far (px) the paths keep from the rocket at the time shown.
    clear: f32,
    /// The camera is close on the reference rocket (following): a drop line to the ground shows where it is.
    close: bool,
    /// The reference flight's branch the camera follows (`None` the flight itself): where the drop line hangs from.
    target: Option<usize>,
}

impl canvas::Program<ReplayMsg> for Overlay<'_> {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, theme: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let t = theme::tokens(theme);
        let size = bounds.size();
        let mut f = Frame::new(renderer, size);
        let pen = Pen { camera: &self.camera, size, back: enu(self.camera.back()), right: enu(self.camera.right()) };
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
                tag(&mut f, rect, label.name, t.ink, t);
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
                    canopy(&mut f, &pen, c, canopy_colour, t);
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
                        tag(&mut f, tag_rect(p + Vector::new(12.0, 6.0), &content), content, colour, t);
                    } else {
                        edge_marker(&mut f, size, p, content, colour, t);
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
                    tag(&mut f, rect, b.name.clone(), t.ink, t);
                } else {
                    edge_marker(&mut f, size, p, b.name.clone(), t.ink, t);
                }
            }
        }
        vec![f.into_geometry()]
    }
}

/// `rect` moved down past every tag already `placed`, then added to them.
fn place(placed: &mut Vec<Rectangle>, mut rect: Rectangle) -> Rectangle {
    while placed.iter().any(|q| q.intersection(&rect).is_some()) {
        rect.y += TAG_H + 1.0;
    }
    placed.push(rect);
    rect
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
struct Pen<'a> {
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
    fn at(&self, p: [f64; 3]) -> Point {
        self.camera.project(v(p), self.size)
    }

    /// The on-screen length (px) of `length` metres across the view at `p`.
    fn radius(&self, p: [f64; 3], length: f64) -> f32 {
        let q = (DVec3::from_array(p) + self.right * length).to_array();
        self.at(p).distance(self.at(q))
    }
}

/// A canopy: a parachute's dome (its outline filled, gores from the apex, the mouth's rim) with its shroud lines down to the
/// confluence, or a streamer as a ribbon. A canopy collapsing after its body landed fades from the dome to the fabric lying flat
/// on the ground ([`laid_out`]).
fn canopy(f: &mut Frame, pen: &Pen, c: &CanopyPose, colour: Color, t: &Tokens) {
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
        fabric(f, pen, c, colour, t, collapse as f32);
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

/// A canopy lying collapsed on the ground: its outline (ENU, both edges, skirt to apex and back) and the skirt's centre, where the
/// shroud lines gather. It lies down-wind of the confluence along the canopy's horizontal axis, a narrow bunched skirt widening
/// to a rounded crown, its edges rippled by the gores' folds.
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
fn fabric(f: &mut Frame, pen: &Pen, c: &CanopyPose, colour: Color, t: &Tokens, opacity: f32) {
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
fn hull(mut points: Vec<Point>) -> Vec<Point> {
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

/// The path `points` led on towards `centre` at its `end` (else its start) but stopping `r` px short of it: points within `r`
/// are dropped and the path ends on that circle, on the line to the last point outside it.
fn clear_of(mut points: Vec<Point>, centre: Point, r: f32, end: bool) -> Vec<Point> {
    if !end {
        points.reverse();
    }
    while points.last().is_some_and(|p| p.distance(centre) < r) {
        points.pop();
    }
    if let Some(&last) = points.last() {
        let d = last.distance(centre);
        if d > 0.0 {
            let k = r / d;
            points.push(Point::new(centre.x + (last.x - centre.x) * k, centre.y + (last.y - centre.y) * k));
        }
    }
    if !end {
        points.reverse();
    }
    points
}

/// `a` moved towards `b` by the share `k`.
fn mix(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// A marker on the edge of a view of `size` pointing towards `p` (off the view), with `name` tagged beside it on the inside.
fn edge_marker(f: &mut Frame, size: Size, p: Point, name: String, colour: Color, t: &Tokens) {
    let c = Point::new(size.width / 2.0, size.height / 2.0);
    let (dx, dy) = (p.x - c.x, p.y - c.y);
    let len = dx.hypot(dy);
    if !(len.is_finite() && len > 0.0) {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    // Clear of the readout at the top and the playback bar at the bottom.
    let inset = 2.0 * EDGE_PX + 4.0;
    let room = |before: f32, after: f32, d: f32| {
        let space = if d < 0.0 { before } else { after };
        if d.abs() < 1e-6 {
            f32::INFINITY
        } else {
            (space - inset).max(0.0) / d.abs()
        }
    };
    let k = room(c.x, size.width - c.x, ux).min(room(c.y - EDGE_TOP, size.height - c.y - EDGE_BOTTOM, uy));
    let at = Point::new(c.x + ux * k, c.y + uy * k);
    let arrow = Path::new(|b| {
        b.move_to(Point::new(at.x + ux * EDGE_PX, at.y + uy * EDGE_PX));
        b.line_to(Point::new(at.x - ux * EDGE_PX - uy * EDGE_PX * 0.7, at.y - uy * EDGE_PX + ux * EDGE_PX * 0.7));
        b.line_to(Point::new(at.x - ux * EDGE_PX + uy * EDGE_PX * 0.7, at.y - uy * EDGE_PX - ux * EDGE_PX * 0.7));
        b.close();
    });
    f.fill(&arrow, colour);
    let position = Point::new(at.x - ux * (EDGE_PX + 4.0) - ux.signum() * 4.0, at.y - uy * (EDGE_PX + 4.0));
    // The tag ends at `position` when the marker is on the right, starts there when on the left.
    let mut rect = tag_rect(position, &name);
    if ux > 0.0 {
        rect.x = position.x + TAG_PAD - rect.width;
    }
    tag(f, rect, name, colour, t);
}

/// The pill a tag reading `content` takes with its text starting at `at` (the text's left end and vertical centre).
fn tag_rect(at: Point, content: &str) -> Rectangle {
    let width = content.chars().count() as f32 * MONO_ADVANCE * TEXT_LABEL + 2.0 * TAG_PAD;
    Rectangle::new(Point::new(at.x - TAG_PAD, at.y - TAG_H / 2.0), Size::new(width, TAG_H))
}

/// A tag: `content` in `ink` on a translucent pill of the view's background colour, so it reads over the sky, the ground and the
/// paths alike. `rect` comes from [`tag_rect`].
fn tag(f: &mut Frame, rect: Rectangle, content: String, ink: Color, t: &Tokens) {
    f.fill(&Path::rounded_rectangle(rect.position(), rect.size(), (TAG_H / 2.0).into()), Color { a: TAG_BACKING, ..t.bg_000 });
    let position = Point::new(rect.x + TAG_PAD, rect.center_y());
    f.fill_text(Text { content, position, color: ink, size: TEXT_LABEL.into(), font: MONO, align_y: alignment::Vertical::Center, ..Text::default() });
}

/// Whether `p` lies inside a view of `size`.
fn bounds_contain(size: Size, p: Point) -> bool {
    p.x >= 0.0 && p.y >= 0.0 && p.x <= size.width && p.y <= size.height
}

/// A path through `points` in order, keeping only the parts inside `clip` (each segment cut to it; the path breaks where it
/// leaves and picks up where it comes back).
fn polyline(points: impl Iterator<Item = Point>, clip: Rectangle) -> Path {
    Path::new(|b| {
        let mut prev: Option<Point> = None;
        let mut pen: Option<Point> = None;
        for p in points {
            if let Some(a) = prev {
                match clip_segment(a, p, clip) {
                    Some((s, e)) => {
                        if pen.is_none_or(|q| q != s) {
                            b.move_to(s);
                        }
                        b.line_to(e);
                        pen = Some(e);
                    }
                    None => pen = None,
                }
            }
            prev = Some(p);
        }
    })
}

/// The part of segment `a`–`b` inside `r` (Liang–Barsky), `None` when it misses `r` or is not finite.
fn clip_segment(a: Point, b: Point, r: Rectangle) -> Option<(Point, Point)> {
    if !(a.x.is_finite() && a.y.is_finite() && b.x.is_finite() && b.y.is_finite()) {
        return None;
    }
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for (p, q) in [(-dx, a.x - r.x), (dx, r.x + r.width - a.x), (-dy, a.y - r.y), (dy, r.y + r.height - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else {
            let u = q / p;
            if p < 0.0 {
                t0 = t0.max(u);
            } else {
                t1 = t1.min(u);
            }
        }
    }
    (t0 <= t1).then(|| (Point::new(a.x + t0 * dx, a.y + t0 * dy), Point::new(a.x + t1 * dx, a.y + t1 * dy)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_eye_under_rising_terrain_is_lifted_to_stand_over_it() {
        let mut replay = Replay::new();
        let size = Size::new(800.0, 600.0);
        let flat = replay.camera;
        assert_eq!(replay.above_ground(flat, size), flat, "no terrain: nothing to stand over");
        // Ground 40 m over the pad's level everywhere, a camera aimed at the pad's level.
        replay.set_ground(Some(Arc::new(bowshock_sim::terrain::Terrain::sampled(0.0, 5000.0, |_, _| 40.0))));
        let lifted = replay.above_ground(Camera { target: Vec3::ZERO, scale: 10.0, ..flat }, size);
        let eye = lifted.eye(size);
        assert!(-eye.z >= 40.0 + EYE_CLEARANCE - 0.01, "the eye is {} m up", -eye.z);
        // One already above it is left alone.
        let high = Camera { target: Vec3::new(0.0, 0.0, -100.0), scale: 10.0, ..flat };
        assert_eq!(replay.above_ground(high, size), high);
    }
    use crate::simulate::rig::BodyPose;
    use crate::simulate::ropesim::{RigSim, RopeFrame};
    use bowshock_sim::{Branch, BranchKind, Event, Trajectory};

    /// An empty flight's rig baked (nothing to simulate: one snapshot).
    fn empty_bake(result: &Arc<FlightResult>) -> Baked {
        RigSim::bake(&rig::rig(&Rocket::default()), result)
    }

    #[test]
    fn each_shown_flight_is_baked_once_per_rig_and_stale_bakes_are_dropped() {
        let result = Arc::new(FlightResult::default());
        let flights = [ShownFlight { name: "A", color: SeriesColor::Series(1), result: &result }];
        let mut replay = Replay::new();
        assert!(replay.bake_requests(&flights).is_empty(), "no rig yet");
        let rocket = Rocket::default();
        replay.sync_mesh(&rocket, 1);
        let requests = replay.bake_requests(&flights);
        assert_eq!(requests.len(), 1);
        assert!(replay.bake_requests(&flights).is_empty(), "already on its way");
        let key = requests[0].0;
        let baked = Arc::new(empty_bake(&result));
        replay.update(ReplayMsg::Baked(key, Some(baked.clone())), &flights, 0);
        assert!(replay.bake_of(&result).is_some() && replay.baking.is_empty());
        assert!(replay.bake_requests(&flights).is_empty(), "baked");
        replay.refresh(&flights, 0);
        assert!(replay.bakes[0].life.is_some() && replay.bakes[0].drawn.is_some(), "the frames follow the time shown");
        // The document changed: the old rig's bake goes, a new one is asked for, and the old one landing late is not kept.
        replay.sync_mesh(&rocket, 2);
        assert_eq!(replay.bake_requests(&flights).len(), 1);
        assert!(replay.bakes.is_empty());
        replay.update(ReplayMsg::Baked(key, Some(baked)), &flights, 0);
        assert!(replay.bake_of(&result).is_none());
        // A stopped worker frees its key to be asked for again.
        let pending = replay.baking[0];
        replay.update(ReplayMsg::Baked(pending, None), &flights, 0);
        assert_eq!(replay.bake_requests(&flights).len(), 1);
    }

    #[test]
    fn baked_cords_are_tubes_and_lines_ribbons_never_thinner_than_a_pixel() {
        let result = Arc::new(FlightResult::default());
        let baked = empty_bake(&result);
        let rope = |kind| RopeFrame { points: vec![[0.0, 0.0, 10.0], [0.0, 0.0, 11.0], [0.0, 0.0, 12.0]], kind, branch: None, rest: 2.0 };
        let frame = SimFrame { ropes: vec![rope(RopeKind::Cord), rope(RopeKind::Line)], ..SimFrame::default() };
        let rigs = [Rigged::Sim { frame: &frame, baked: &baked, scale: 1.0 }, Rigged::Pose(Pose::default())];
        let camera = Camera { target: Vec3::new(0.0, 0.0, -11.0), scale: 50.0, ..Camera::upright() };
        let size = Size::new(800.0, 600.0);
        let g = rope_and_cloth(&rigs, &[Color::WHITE; 2], &camera, Vec3::ZERO, size, &bowshock_ui::tokens::DARK).expect("the baked flight draws");
        // The cord: `CORD_SIDES` facets of two triangles over each of its two segments; the line: two triangles per segment.
        assert_eq!(g.indices.len() / 3, CORD_SIDES * 2 * 2 + 2 * 2);
        // At 50 px/m the cord's real 5 mm radius would be a quarter of a pixel: it is drawn `CORD_MIN_PX` wide instead.
        let first = vf([0.0, 0.0, 10.0]);
        let radius = g.vertices[..CORD_SIDES].iter().map(|p| (Vec3::from(p.position) - first).length()).fold(0.0, f32::max);
        assert!((2.0 * radius * 50.0 - CORD_MIN_PX).abs() < 1e-3, "{radius}");
        // A flight still on its kinematic rig draws nothing here.
        assert!(rope_and_cloth(&rigs[1..], &[Color::WHITE], &camera, Vec3::ZERO, size, &bowshock_ui::tokens::DARK).is_none());
    }

    /// An event at `t` (stage `stage`).
    fn event(t: f64, kind: EventKind, stage: Option<usize>) -> Event {
        Event { t, kind, altitude: 0.0, stage }
    }

    /// A sample at `t` at `altitude` (m up).
    fn at_height(t: f64, altitude: f64) -> Sample {
        Sample { t, altitude, position: [0.0, 0.0, altitude], ..Sample::default() }
    }

    /// A two-stage flight: the booster drops at 1.2 s, coasts up to its highest point at 2 s, opens a chute named like the
    /// sustainer's and lands at 30 s; a nose cone is released at 50 s (no separation on the main path) and lands at 70 s.
    fn two_stage() -> FlightResult {
        let main = vec![
            event(0.0, EventKind::Ignition, Some(0)),
            event(1.0, EventKind::Burnout, Some(0)),
            event(1.2, EventKind::Separation, Some(0)),
            event(1.5, EventKind::Ignition, Some(1)),
            event(3.0, EventKind::Burnout, Some(1)),
            event(10.0, EventKind::Apogee, None),
            event(10.0, EventKind::Deploy("Main".to_string()), None),
            event(60.0, EventKind::Landing, None),
        ];
        let booster = Branch {
            name: "Booster".to_string(),
            start: 1.2,
            trajectory: Trajectory {
                samples: vec![at_height(1.2, 50.0), at_height(2.0, 60.0), at_height(30.0, 0.0)],
                events: vec![
                    event(1.2, EventKind::Separation, Some(0)),
                    event(4.0, EventKind::Deploy("Main".to_string()), None),
                    event(30.0, EventKind::Landing, None),
                ],
            },
            ..Branch::default()
        };
        let nose = Branch {
            kind: BranchKind::Body,
            name: "Nose cone".to_string(),
            start: 50.0,
            trajectory: Trajectory { samples: vec![at_height(50.0, 100.0), at_height(70.0, 0.0)], events: vec![event(70.0, EventKind::Landing, None)] },
            ..Branch::default()
        };
        FlightResult {
            trajectory: Trajectory { samples: vec![at_height(0.0, 0.0), at_height(60.0, 0.0)], events: main },
            branches: vec![booster, nose],
            ..FlightResult::default()
        }
    }

    #[test]
    fn event_labels_name_the_stages_and_each_separated_body() {
        let labels = event_labels(&two_stage());
        let named: Vec<(Option<usize>, f64, &str)> = labels.iter().map(|l| (l.branch, l.t, l.name.as_str())).collect();
        assert_eq!(
            named,
            [
                (None, 1.0, "Burnout 1"),
                (None, 1.2, "Separation 1"),
                (None, 1.5, "Ignition 2"),
                (None, 3.0, "Burnout 2"),
                (None, 10.0, "Apogee"),
                (None, 10.0, "Main"),
                (None, 60.0, "Landing"),
                // The main path marks the booster's separation; its highest point has no event; its chute shares a name.
                (Some(0), 2.0, "Booster apogee"),
                (Some(0), 4.0, "Booster Main"),
                (Some(0), 30.0, "Booster landing"),
                // A released body: nothing on the main path marks it, and it only falls.
                (Some(1), 50.0, "Nose cone separation"),
                (Some(1), 70.0, "Nose cone landing"),
            ]
        );
    }

    #[test]
    fn a_chosen_body_is_followed_once_it_has_separated() {
        let result = two_stage();
        assert_eq!(follow_target(&result, None, 5.0), None);
        assert_eq!(follow_target(&result, Some(0), 1.0), None, "before the separation the camera stays on the flight");
        assert_eq!(follow_target(&result, Some(0), 1.2), Some(0));
        assert_eq!(follow_target(&result, Some(1), 20.0), None);
        assert_eq!(follow_target(&result, Some(1), 55.0), Some(1));
        assert_eq!(follow_target(&result, Some(5), 55.0), None, "a body the flight does not have");
        assert_eq!(path_of(&result, Some(0)).len(), 3);
        assert_eq!(path_of(&result, None).len(), 2);
        // Choosing a body follows it, from the overview too.
        let mut replay = Replay { follow: false, ..Replay::new() };
        replay.update(ReplayMsg::Body(Some(0)), &[], 0);
        assert!(replay.follow && replay.body == Some(0));
    }

    #[test]
    fn the_body_choice_names_the_sustainer_and_shortens_long_branch_names() {
        let mut result = two_stage();
        result.summary.body = "Rocket + Drogue Parachute".to_string();
        result.branches[1].name = "Rocket + Drogue Parachute + Light HP Parachute".to_string();
        let full = Some(result.branches[1].name.clone());
        assert_eq!(
            body_labels(&result),
            [
                (None, "Sustainer".to_string(), Some("Rocket + Drogue Parachute".to_string())),
                (Some(0), "Booster".to_string(), None),
                (Some(1), "Rocket + Drogue P…".to_string(), full),
            ]
        );
        // Without a dropped stage the flight is the rocket.
        result.branches.remove(0);
        assert_eq!(body_labels(&result)[0].1, "Rocket");
    }

    #[test]
    fn exaggerated_bodies_start_apart_as_stacked_and_close_in_on_their_paths() {
        // The booster drops 2 m below the sustainer's reference at 1 s; by 3 s it is 200 m below.
        let mut result = two_stage();
        result.trajectory.samples = vec![at_height(1.0, 100.0), at_height(3.0, 300.0)];
        result.branches.truncate(1);
        result.branches[0].start = 1.0;
        result.branches[0].trajectory.samples = vec![at_height(1.0, 98.0), at_height(3.0, 100.0)];
        // At the separation the pieces sit ten times as far apart drawn ten times life size: 20 m, the booster below.
        let at_start = spread(&result, 1.0, 10.0)[0];
        assert!((at_start - DVec3::new(0.0, 0.0, -18.0)).length() < 1e-9, "{at_start}");
        // Far apart, nearly on their paths.
        let later = spread(&result, 3.0, 10.0)[0];
        assert!(later.z < 0.0 && later.z > -1.0 && later.x == 0.0, "{later}");
        // Before the separation and at life size nothing moves.
        assert_eq!(spread(&result, 0.5, 10.0)[0], DVec3::ZERO);
        assert_eq!(spread(&result, 2.0, 1.0)[0], DVec3::ZERO);
        // The move applies to the branch's pieces only.
        let body = |branch| BodyPose { parts: (0, 1), pivot: 0.0, position: [0.0, 0.0, 100.0], attitude: [1.0, 0.0, 0.0, 0.0], branch };
        let mut pose = Pose { bodies: vec![body(None), body(Some(0))], canopies: Vec::new(), cords: Vec::new(), flame: None, puffs: Vec::new() };
        spread_pose(&mut pose, &[at_start]);
        assert_eq!(pose.bodies[0].position, [0.0, 0.0, 100.0]);
        assert_eq!(pose.bodies[1].position, [0.0, 0.0, 82.0]);
    }

    /// A sample at `t` at `position` with CG station `cg` and `attitude`.
    fn sample(t: f64, position: [f64; 3], cg: f64, attitude: [f64; 4]) -> Sample {
        Sample { t, position, cg, attitude, ..Sample::default() }
    }

    #[test]
    fn a_vertical_launch_stands_the_nose_above_the_cg() {
        let h = 0.5f64.sqrt();
        // Body x (the nose) straight up: a rotation of -90 degrees about north.
        let (position, cg, scale) = ([3.0, 4.0, 50.0], 0.8, 2.0);
        let m = model_matrix(position, [h, 0.0, -h, 0.0], cg, scale);
        let at_cg = m.transform_point3(Vec3::new(0.0, 0.0, 0.8));
        let nose = m.transform_point3(Vec3::ZERO);
        assert!((at_cg - v(position)).length() < 1e-4, "the CG sits at the sample's position: {at_cg:?}");
        let expected = v(position) + Vec3::new(0.0, 0.0, -0.8 * scale);
        assert!((nose - expected).length() < 1e-4, "the nose is cg * scale above the CG (viewport -Z is up): {nose:?} vs {expected:?}");
        // The upright camera's screen-up is viewport -Z, so the nose projects above the CG.
        let size = Size::new(800.0, 600.0);
        let camera = Camera { target: at_cg, scale: 100.0, ..Camera::upright() };
        assert!(camera.project(nose, size).y < camera.project(at_cg, size).y);
    }

    #[test]
    fn the_pivot_station_lands_on_the_position_and_the_rest_scales_about_it() {
        // Identity attitude: the nose points east.
        let (position, pivot, scale) = ([10.0, -2.0, 30.0], 1.5, 3.0);
        let m = model_matrix(position, [1.0, 0.0, 0.0, 0.0], pivot, scale);
        assert!((m.transform_point3(Vec3::new(0.0, 0.0, 1.5)) - v(position)).length() < 1e-4);
        // The nose tip is `pivot * scale` east of it; a station 1 m aft of the pivot `scale` metres west.
        let nose = m.transform_point3(Vec3::ZERO);
        assert!((nose - (v(position) + Vec3::new(4.5, 0.0, 0.0))).length() < 1e-4, "{nose:?}");
        let aft = m.transform_point3(Vec3::new(0.0, 0.0, 2.5));
        assert!((aft - (v(position) - Vec3::new(3.0, 0.0, 0.0))).length() < 1e-4, "{aft:?}");
    }

    #[test]
    fn following_frames_the_rig_and_keeps_the_rocket_large() {
        let size = Size::new(800.0, 600.0);
        // A rocket alone, 1.5 m: the frame fits its box to 45% of the smaller side, which is more than the floor.
        let pose = Pose {
            bodies: vec![BodyPose { parts: (0, 1), pivot: 0.8, position: [0.0, 0.0, 100.0], attitude: [1.0, 0.0, 0.0, 0.0], branch: None }],
            ..Pose::default()
        };
        let (min, max) = pose_bounds(&pose, 1.5, None).unwrap();
        let (target, scale) = follow_frame(min, max, 1.5, size);
        assert!((target - v([0.0, 0.0, 100.0])).length() < 1e-4);
        assert!((scale - FOLLOW_SHARE * 600.0 / (1.5 * 3f32.sqrt())).abs() < 1e-3, "{scale}");
        assert!(1.5 * scale > MIN_ROCKET_PX, "the rocket is drawn life size");
        // A long cord up to a canopy: the frame pulls back to fit it, centred between them, but not past the floor.
        let cord = vec![[0.0, 0.0, 100.0], [0.0, 0.0, 106.0]];
        let rigged = Pose { cords: vec![rig::CordPose { points: cord, branch: None }], ..pose.clone() };
        let (min, max) = pose_bounds(&rigged, 1.5, None).unwrap();
        let (target, wide) = follow_frame(min, max, 1.5, size);
        assert!(wide < scale && (target.z - v([0.0, 0.0, 102.625]).z).abs() < 1e-3, "{wide} {target:?}");
        let (_, far) = follow_frame(Vec3::splat(-500.0), Vec3::splat(500.0), 1.5, size);
        assert!((far - FOLLOW_ROCKET_SHARE * 600.0 / 1.5).abs() < 1e-3);
        assert!(pose_bounds(&Pose::default(), 1.5, None).is_none());
        // A dropped stage flying its own path far away is not framed: the camera stays on the flight, unless it follows the stage.
        let far_stage = BodyPose { position: [800.0, 0.0, 20.0], branch: Some(0), ..pose.bodies[0] };
        let dropped = Pose { bodies: vec![pose.bodies[0], far_stage], ..Pose::default() };
        assert_eq!(pose_bounds(&dropped, 1.5, None), pose_bounds(&pose, 1.5, None));
        let (min, max) = pose_bounds(&dropped, 1.5, Some(0)).unwrap();
        assert!(((min + max) / 2.0 - v([800.0, 0.0, 20.0])).length() < 1e-4);
        assert!(pose_bounds(&dropped, 1.5, Some(1)).is_none());
    }

    #[test]
    fn every_body_of_every_flight_is_one_tinted_instance() {
        let body = |pivot: f64| BodyPose { parts: (0, 1), pivot, position: [0.0, 0.0, 10.0], attitude: [1.0, 0.0, 0.0, 0.0], branch: None };
        let one = Pose { bodies: vec![body(0.5)], ..Pose::default() };
        let two = Pose { bodies: vec![body(0.2), body(0.8)], ..Pose::default() };
        let tints = [[1.0, 0.0, 0.0, TINT], [0.0, 0.0, 1.0, TINT]];
        let drawn = instances([(&one.bodies[..], tints[0], 1.0), (&two.bodies[..], tints[1], 2.0)].into_iter(), DVec3::ZERO);
        assert_eq!(drawn.len(), 3);
        assert_eq!(drawn.iter().map(|i| i.tint).collect::<Vec<_>>(), [tints[0], tints[1], tints[1]]);
        assert!(drawn.iter().all(|i| i.parts == (0, 1)), "each draws its body's parts");
        // Measured from a point 10 m up (the scene's origin), a body there has its pivot station at the origin.
        let local = instances([(&one.bodies[..], tints[0], 1.0)].into_iter(), DVec3::new(0.0, 0.0, 10.0));
        assert!(local[0].model.transform_point3(Vec3::new(0.0, 0.0, 0.5)).length() < 1e-6);
    }

    #[test]
    fn a_body_draws_its_own_parts_with_what_is_mounted_in_them() {
        // Nose (0.3) | fore tube (0.5) | switch band (25 mm) | aft tube (0.6), the band's coupler 0.3 long: the mesh tags the
        // coupler with the band, shoulders and all, and its tubes with nothing of it.
        let mut r = Rocket::default();
        let nose = bowshock_model::PartKind::NoseCone { shape: bowshock_model::NoseShape::TangentOgive, length: 0.3, diameter: 0.0762, tip_radius: 0.0 };
        r.insert(0, nose).unwrap();
        r.insert(1, bowshock_model::PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let band = r.insert(2, bowshock_model::PartKind::BodyTube { length: 0.025, diameter: 0.0762 }).unwrap();
        r.insert(3, bowshock_model::PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
        let coupler =
            r.attach_internal(band, 0.0, bowshock_model::InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.3, bay: None }).unwrap();
        r.move_internal(coupler, band, -0.1375).unwrap();
        let mesh = Mesh::from_rocket(&r, Marks::default());
        let owned = |owner: f32| mesh.vertices.iter().filter(move |v| v.owner == owner);
        let (lo, hi) = owned(2.0).fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| (lo.min(v.position[2]), hi.max(v.position[2])));
        assert!(lo < 0.665 && hi > 0.96, "the band's parts reach {lo} to {hi}: both shoulders");
        assert!(owned(1.0).all(|v| v.position[2] <= 0.8 + 1e-4) && owned(3.0).all(|v| v.position[2] >= 0.825 - 1e-4), "the tubes hold none of it");
        assert_eq!(owned(0.0).count() + owned(1.0).count() + owned(2.0).count() + owned(3.0).count(), mesh.vertices.len(), "every vertex has an owner");
    }

    #[test]
    fn the_hull_of_a_square_and_its_centre_is_the_square() {
        let pts = [(0.0, 0.0), (2.0, 0.0), (2.0, 2.0), (0.0, 2.0), (1.0, 1.0), (1.0, 0.0)].map(|(x, y)| Point::new(x, y)).to_vec();
        let h = hull(pts);
        assert_eq!(h.len(), 4, "{h:?}");
        assert!(!h.contains(&Point::new(1.0, 1.0)));
    }

    #[test]
    fn a_path_stops_on_the_circle_round_the_rocket() {
        let line = [0.0, 10.0, 20.0, 28.0].map(|x| Point::new(x, 0.0)).to_vec();
        let rocket = Point::new(30.0, 0.0);
        assert_eq!(clear_of(line.clone(), rocket, 5.0, true), [0.0, 10.0, 20.0, 25.0].map(|x| Point::new(x, 0.0)));
        // The path ahead starts on the circle and goes on from the first point outside it.
        let ahead = [32.0, 40.0, 50.0].map(|x| Point::new(x, 0.0)).to_vec();
        assert_eq!(clear_of(ahead, rocket, 5.0, false), [35.0, 40.0, 50.0].map(|x| Point::new(x, 0.0)));
        assert!(clear_of(vec![Point::new(29.0, 0.0)], rocket, 5.0, true).is_empty());
    }

    #[test]
    fn sampling_between_two_attitudes_stays_unit_and_halves_the_position() {
        let h = 0.5f64.sqrt();
        let a = sample(0.0, [0.0, 0.0, 0.0], 1.0, [1.0, 0.0, 0.0, 0.0]);
        // The same turn written with the opposite sign: interpolation must take the short way.
        let b = sample(2.0, [10.0, -4.0, 20.0], 0.9, [-h, 0.0, -h, 0.0]);
        let m = sample_at(&[a, b], 1.0).unwrap();
        let n = m.attitude.iter().map(|c| c * c).sum::<f64>().sqrt();
        assert!((n - 1.0).abs() < 1e-12, "unit quaternion: {:?}", m.attitude);
        assert_eq!(m.position, [5.0, -2.0, 10.0]);
        assert!((m.cg - 0.95).abs() < 1e-12);
        // Half way along the short arc from identity to a quarter turn about y: an eighth turn.
        let angle = 2.0 * m.attitude[0].abs().acos();
        assert!((angle - std::f64::consts::FRAC_PI_4).abs() < 1e-9, "{angle}");
        assert!(sample_at(&[], 1.0).is_none());
        assert_eq!(sample_at(&[a, b], 5.0).unwrap().position, b.position);
    }
}
