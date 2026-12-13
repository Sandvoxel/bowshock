//! The Simulate screen's 3D replay: each shown flight's rocket flown along its recorded trajectory, coming apart under the canopies laid out by [`super::rig`].
//! World is east-north-up; the viewport is `(e, -n, -u)` (`to_view`) so the upright camera's up is up; the mesh has its nose at the origin, stations down `+Z`.

mod bake;
mod camera;
mod canopy;
mod draw;
mod labels;
mod overlay;
mod rigged;
mod space;
#[cfg(test)]
mod tests;
mod view;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Instant;

use bowshock_app_core::render::mesh::{Marks, Mesh};
use bowshock_app_core::render::scene::Nav;
use bowshock_model::Rocket;
use bowshock_sim::{FlightResult, Sample};
use bowshock_ui::camera::Camera;
use bowshock_ui::widgets::plot::SeriesColor;
use glam::Vec3;
use iced::Size;

use super::rig::{self, Rig};
use super::ropesim::Baked;
use bake::Bake;
use labels::{event_times, EVENT_EPS};
use space::bounds;

pub use bake::BakeKey;
pub(super) use space::sample_at;

/// Time constant (s, wall clock) of the following camera's scale easing towards the rig's frame.
const FOLLOW_EASE: f64 = 0.6;
/// Smallest (and inverse of the largest) zoom the user can add while following.
const MIN_FOLLOW_ZOOM: f32 = 0.02;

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

/// The replay's state: the time shown, playback, the camera, and the shown flights' rope and cloth simulations.
#[derive(Debug)]
pub struct Replay {
    /// Time shown (s).
    pub t: f64,
    /// Whether the replay is playing.
    pub playing: bool,
    /// Playback speed (replay seconds per wall-clock second).
    speed: f32,
    /// Whether the camera keeps the reference flight's rocket at its centre (otherwise it stays put, framing the flights).
    follow: bool,
    /// The body the camera follows: `None` the reference flight itself, `Some(i)` its branch `i` (a dropped stage or a released
    /// body) once that has separated.
    body: Option<usize>,
    /// The camera.
    camera: Camera,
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
    /// should move to when playback or the body being followed changes it.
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
                Some(self.t)
            }
            ReplayMsg::Baked(key, baked) => {
                self.baking.retain(|k| *k != key);
                let wanted = flights.iter().any(|f| self.key_of(f.result) == Some(key));
                if let (Some(baked), true) = (baked, wanted) {
                    if !self.bakes.iter().any(|b| b.key == key) {
                        self.bakes.push(Bake::new(key, baked));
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

    /// Advances `t` by the wall-clock time since the last tick times the speed, stopping at the end of the longest flight; a following camera eases its scale
    /// towards the frame. Returns the new time while playing.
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

    /// Shows time `t` (s) from a linked view. A following camera frames it when next drawn.
    pub fn set_time(&mut self, t: f64) {
        self.t = t.max(0.0);
        self.follow_scale = None;
    }

    pub(super) fn followed_branch(&self, result: &FlightResult) -> Option<usize> {
        follow_target(result, self.body, self.t)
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

    /// The time (s) the replay runs to: the end of the last trajectory, or later where a flight's rope and cloth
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
}

/// The flight the camera follows: `flights[reference]`, else the first.
fn followed<'a>(flights: &[ShownFlight<'a>], reference: usize) -> Option<&'a Arc<FlightResult>> {
    flights.get(reference).or(flights.first()).map(|f| f.result)
}

/// The branch of `result` the camera follows at `t` when `body` is chosen: `body` once that branch has separated, else `None`
/// (the flight itself).
fn follow_target(result: &FlightResult, body: Option<usize>, t: f64) -> Option<usize> {
    body.filter(|&i| result.branches.get(i).is_some_and(|b| t >= b.start))
}

/// The samples of `result`'s path `branch` (`None` its own trajectory).
pub(super) fn path_of(result: &FlightResult, branch: Option<usize>) -> &[Sample] {
    branch.and_then(|i| result.branches.get(i)).map_or(&result.trajectory.samples, |b| &b.trajectory.samples)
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

/// The time of the latest last sample of the shown flights' trajectories (s).
fn end_of(flights: &[ShownFlight]) -> Option<f64> {
    flights
        .iter()
        .flat_map(|f| std::iter::once(&f.result.trajectory).chain(f.result.branches.iter().map(|b| &b.trajectory)))
        .filter_map(|trajectory| trajectory.samples.last().map(|s| s.t))
        .reduce(f64::max)
}
