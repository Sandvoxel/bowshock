//! The replay's view: the 3D scene with its overlay and readout, and the playback bar under it.

use std::sync::Arc;

use bowshock_app_core::render::mesh::Cut;
use bowshock_app_core::render::scene::{Environment, GroundImagery, InsideView, Nav, Scene};
use bowshock_app_core::Ctx;
use bowshock_sim::FlightResult;
use bowshock_ui::camera::Camera;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use bowshock_ui::widgets::button::icon_button;
use bowshock_ui::widgets::glyph::Mark;
use bowshock_ui::widgets::plot::SeriesColor;
use bowshock_ui::widgets::segmented::{segmented_dense, segmented_dense_tips, Dense};
use glam::Vec3;
use iced::widget::{canvas, column, container, opaque, row, shader, slider, stack, text, Space};
use iced::{alignment, mouse, Color, Element, Fill, Widget};

use super::labels::{body_labels, hud};
use super::overlay::Overlay;
use super::rigged::{instances, rope_and_cloth, spread, spread_pose, Drawn, Rigged};
use super::space::from_view;
use super::{follow_target, followed, Replay, ReplayMsg, ShownFlight};
use crate::simulate::rig;

/// How strongly a compared flight's rocket is tinted with its series colour.
pub(super) const TINT: f32 = 0.35;
/// Opacity of the simulated canopy fabric.
const FABRIC_ALPHA: f32 = 0.95;
/// The playback speeds offered, with their labels.
const SPEEDS: [(f32, &str); 5] = [(0.25, "¼×"), (0.5, "½×"), (1.0, "1×"), (2.0, "2×"), (4.0, "4×")];
/// Size of the bar's segmented controls.
const DENSE: Dense = Dense { height: 24.0, pad: 6.0, size: 12.0 };

impl Replay {
    /// The 3D view of `flights` at the current time, the camera on `flights[reference]` (or its chosen body), the overlay and the playback bar.
    /// `ground` is the satellite imagery draped on the ground, `note` its credit and loading state, shown bottom right.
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
            instances: instances(rigs.iter().zip(&tints).map(|(r, tint)| (r.bodies(), *tint, r.scale(scale))), from_view(origin)),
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
        let mut controls = column![hud, Space::new().height(Fill)];
        if let Some(note) = note {
            let note = container(text(note).size(TEXT_LABEL).align_x(alignment::Horizontal::Right)).padding([2.0, SPACE_2]).style(theme::overlay);
            controls = controls.push(container(note).width(Fill).align_x(alignment::Horizontal::Right).padding([SPACE_1, SPACE_3]).boxed());
        }
        let controls = controls.push(self.playback_bar(end, followed));
        stack![scene.map(ReplayMsg::Nav), overlay, controls].width(Fill).height(Fill).boxed()
    }

    /// The playback bar: event steps and play/pause, speed, scrubber, clock, the body to follow (when the flight comes apart) and the camera mode.
    fn playback_bar<'a>(&self, end: f64, followed: Option<&Arc<FlightResult>>) -> Element<'a, ReplayMsg> {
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
        Element::from(opaque(bar))
    }
}
