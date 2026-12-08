//! The shader widget program: input handling (camera navigation) and the per-frame primitive handed to the GPU pipeline.
//!
//! Navigation (design/components/Navigation): right-drag orbits, middle-drag pans, `Alt` + right-drag rolls, the wheel zooms about
//! the cursor, a trackpad's two-finger scroll orbits (pan in Profile), with `Shift` it pans and with `Cmd`/`Ctrl` it zooms.
//! A pinch zooms about the cursor (the vendored iced forwards winit's `PinchGesture`; `widgets::pinch`). Rotate gestures are not
//! forwarded, so `Alt` + right-drag is the roll, and `Cmd`/`Ctrl` + scroll is the zoom for machines the gesture does not reach.
//! The left button belongs to the selection and manipulation overlays above.

use std::fmt;
use std::sync::Arc;

use bowshock_sim::terrain::Terrain;

use iced::time::{Duration, Instant};
use iced::widget::shader::{self, Action};
use iced::{keyboard, mouse, Point, Rectangle, Size, Vector};

use super::capture::Capture;
use super::dynamic::DynamicGeometry;
use super::mesh::{Cut, Mesh};
use super::pipeline::{DrawPlan, InstanceUniforms, Pipeline, Uniforms};
use bowshock_ui::camera::Camera;
use bowshock_ui::tokens::Tokens;
use bowshock_ui::widgets::pinch;

/// A vertex as the radial-part emitters write it; [`super::solids::Sink::adopt`] turns it into a [`super::solids::GpuVertex`].
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    /// How the part is drawn: [`NORMAL`], [`GHOST`], [`HOVERED`] or [`SELECTED`].
    pub state: f32,
    /// 0 for the airframe's base colour, 1 for the fin colour (radial parts).
    pub material: f32,
}

/// Per-vertex part states (see `body.wgsl`).
pub const NORMAL: f32 = 0.0;
/// The part being dragged in: tinted towards the accent colour.
pub const GHOST: f32 = 1.0;
/// Under the cursor: slightly brighter.
pub const HOVERED: f32 = 2.0;
/// Selected: an accent tint on the silhouette edge.
pub const SELECTED: f32 = 3.0;

/// One drawing of the scene's mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Instance {
    /// Mesh to viewport world.
    pub model: glam::Mat4,
    /// The airframe parts drawn, first and last (inclusive) index in the drawn stack: each with everything on and in it
    /// ([`super::solids::GpuVertex::owner`]), wherever that reaches. Empty when the first is past the last.
    pub parts: (u32, u32),
    /// Colour mixed over the shaded surface, `tint[3]` the mix (0 = the materials' own colours). Straight sRGB like the theme's
    /// colours: it is packed for the target the same way.
    pub tint: [f32; 4],
}

impl Instance {
    /// The whole mesh placed by `model`, untinted.
    pub fn whole(model: glam::Mat4) -> Instance {
        Instance { model, parts: (0, u32::MAX), tint: [0.0; 4] }
    }

    /// The shader's block for this instance (the tint packed like the theme colours).
    fn uniforms(&self) -> InstanceUniforms {
        let [r, g, b, mix] = self.tint;
        let [r, g, b, _] = iced::advanced::graphics::color::pack(iced::Color::from_rgb(r, g, b)).components();
        InstanceUniforms { model: self.model.to_cols_array_2d(), parts: [self.parts.0 as f32, self.parts.1 as f32, 0.0, 0.0], tint: [r, g, b, mix] }
    }
}

/// The procedural daytime surroundings drawn behind the mesh (the Simulate replay's launch site): a textured ground plane with a
/// metric grid, the pad and haze, a sky with a sun and a cloud deck. World `-Z` is up (the replay's frame), the ground is the plane
/// `z = ground` of the environment's frame. Everything is computed per pixel in `environment.wgsl`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Environment {
    /// `z` of the ground plane in the environment's frame (m).
    pub ground: f32,
    /// Where the scene's coordinates (camera, instances, dynamic geometry) are measured from in the environment's frame. The
    /// replay measures them from the rocket it follows: kilometres up, single-precision coordinates are half a millimetre apart,
    /// coarser than the gaps that keep the mesh's nested surfaces apart, and they would fight in the depth buffer.
    pub origin: glam::Vec3,
}

/// Satellite imagery draped over the [`Environment`]'s ground: square levels centred on the pad, each [`GroundImagery::ratio`] times
/// wider than the one inside it, sampled by ground position in `environment.wgsl` (the finest level that has imagery on top, the
/// procedural ground wherever none has arrived).
#[derive(Debug, Clone, PartialEq)]
pub struct GroundImagery {
    /// Identifies the set of levels (the site and the extent covered): the pipeline makes a new texture when it changes.
    pub id: u64,
    /// Texels along each side of a level (a power of two).
    pub size: u32,
    /// Half the side of level 0 (m).
    pub half: f32,
    /// How many times wider each level is than the one inside it.
    pub ratio: f32,
    /// One layer per level, finest first: `size × size` RGBA8 texels in rows from the north-west corner (east along a row, south
    /// down the rows), the sRGB colour premultiplied by its coverage in alpha (0 where no imagery has arrived yet). Each carries a
    /// revision that changes with its texels, so only changed layers are uploaded.
    pub layers: Vec<(u64, Arc<Vec<u8>>)>,
    /// Where one more level, the last layer, is centred (m east and north of the pad), `half` either side: the finest imagery laid
    /// over the concentric levels there. `None`: the layers are all concentric.
    pub focus: Option<[f32; 2]>,
}

/// Everything the shader widget needs for one frame.
#[derive(Debug)]
pub struct Scene {
    pub camera: Camera,
    pub tokens: Tokens,
    pub mesh: Arc<Mesh>,
    /// Each drawing of the mesh: `[Instance::whole(Mat4::IDENTITY)]` in Build; one per body of each shown flight in the Simulate
    /// replay.
    pub instances: Vec<Instance>,
    /// The cursor to show over the model (a grab hand over a part, a resize arrow over a handle). Reported here rather than by
    /// the overlay above because a stack hides the cursor from the layers below any layer that reports a cursor of its own,
    /// which would stop middle-button navigation working over a part.
    pub interaction: mouse::Interaction,
    /// Whether orbiting is allowed (a 3D view rather than a locked side view).
    pub orbit: bool,
    /// How the model is shown.
    pub inside: InsideView,
    /// The airframe is ghosted around a selected internal part.
    pub reveal: bool,
    /// Exploded-view animation, 0 (together) to 1 (apart).
    pub explode: f32,
    /// The removed wedge in Cutaway.
    pub cut: Cut,
    /// Parts aft of this station have dropped away in the phase on show: drawn faint.
    pub fade_from: Option<f32>,
    /// An image export in progress (see [`super::capture`]).
    pub capture: Option<Arc<Capture>>,
    /// The surroundings drawn behind the mesh: `None` in Build (the model alone over the sheet), `Some` in the Simulate replay.
    pub environment: Option<Environment>,
    /// Satellite imagery over the environment's ground (the replay of a site with a latitude and longitude); `None` draws the
    /// procedural ground alone.
    pub imagery: Option<Arc<GroundImagery>>,
    /// The site's terrain: the environment's ground raised and lowered by it (drawn as its polar mesh of flat triangles, the very
    /// ground the flight landed on) out to its radius, flat beyond; `None` keeps the ground flat.
    pub terrain: Option<Arc<Terrain>>,
    /// Geometry rebuilt every frame and drawn after the environment and the mesh (the replay's cords, lines and canopy fabric),
    /// in world coordinates: `None` in Build. Not part of an image export.
    pub dynamic: Option<Arc<DynamicGeometry>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gesture {
    Pan,
    Orbit,
    Roll,
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    last: Point,
    gesture: Gesture,
}

#[derive(Debug, Default)]
pub struct Input {
    modifiers: keyboard::Modifiers,
    drag: Option<Drag>,
    last_click: Option<(Instant, Point)>,
    /// The widget bounds last reported (zero size until the initial fit has been requested).
    bounds: Rectangle,
}

const DOUBLE_CLICK: Duration = Duration::from_millis(400);
const DOUBLE_CLICK_SLOP: f32 = 4.0;

/// How the shell is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsideView {
    /// Opaque.
    Solid,
    /// Cut in half.
    Cutaway,
    /// See-through.
    XRay,
    /// Parts pulled apart.
    Exploded,
}

impl fmt::Display for InsideView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            InsideView::Solid => "Solid",
            InsideView::Cutaway => "Cutaway",
            InsideView::XRay => "X-ray",
            InsideView::Exploded => "Exploded",
        })
    }
}

/// What the scene reports of the user steering its camera: the one thing it publishes. The screen that shows the scene maps these to
/// its own message and moves its [`Camera`].
#[derive(Debug, Clone)]
pub enum Nav {
    /// The widget was given this size and place (every change is reported; the first also makes the view fit its model).
    Resized(Rectangle),
    /// Fit the model into a viewport of this logical size.
    Fit(Size),
    /// Orbit by a drag of this many px.
    Orbit(Vector),
    /// Roll by a drag of this many px.
    RollBy(Vector),
    /// Pan by a drag of this many px.
    Pan(Vector),
    /// Zoom by `factor` about `offset` px from the viewport centre (y down).
    Zoom { factor: f32, offset: Vector },
}

impl shader::Program<Nav> for Scene {
    type State = Input;
    type Primitive = Primitive;

    fn update(&self, state: &mut Input, event: &iced::Event, bounds: Rectangle, cursor: mouse::Cursor) -> Option<Action<Nav>> {
        if bounds.width > 0.0 && bounds.height > 0.0 && state.bounds != bounds {
            // Every size or place of the widget is reported; the first one also makes the view fit its model.
            state.bounds = bounds;
            return Some(Action::publish(Nav::Resized(bounds)));
        }
        match event {
            iced::Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
                None
            }
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                let plain = !modifiers.shift() && !modifiers.control() && !modifiers.alt() && !modifiers.logo();
                let is_f = matches!(key, keyboard::Key::Character(c) if c.as_str() == "f");
                (is_f && plain && cursor.position_over(bounds).is_some()).then(|| Action::publish(Nav::Fit(bounds.size())).and_capture())
            }
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Middle)) => {
                let position = cursor.position_over(bounds)?;
                let now = Instant::now();
                let double = state.last_click.is_some_and(|(at, p)| now.duration_since(at) <= DOUBLE_CLICK && position.distance(p) <= DOUBLE_CLICK_SLOP);
                if double {
                    state.last_click = None;
                    state.drag = None;
                    return Some(Action::publish(Nav::Fit(bounds.size())).and_capture());
                }
                state.last_click = Some((now, position));
                let gesture = if state.modifiers.shift() && self.orbit { Gesture::Orbit } else { Gesture::Pan };
                state.drag = Some(Drag { last: position, gesture });
                Some(Action::capture())
            }
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if !self.orbit {
                    return None;
                }
                let position = cursor.position_over(bounds)?;
                let gesture = if state.modifiers.alt() { Gesture::Roll } else { Gesture::Orbit };
                state.drag = Some(Drag { last: position, gesture });
                Some(Action::capture())
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Middle | mouse::Button::Right)) => state.drag.take().map(|_| Action::capture()),
            iced::Event::Mouse(mouse::Event::CursorMoved { position }) => {
                let drag = state.drag.as_mut()?;
                let delta = *position - drag.last;
                drag.last = *position;
                let message = match drag.gesture {
                    Gesture::Orbit => Nav::Orbit(delta),
                    Gesture::Roll => Nav::RollBy(delta),
                    Gesture::Pan => Nav::Pan(delta),
                };
                Some(Action::publish(message).and_capture())
            }
            iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let position = cursor.position_over(bounds)?;
                let offset = position - bounds.center();
                let message = match *delta {
                    mouse::ScrollDelta::Lines { y, .. } => Nav::Zoom { factor: 1.2f32.powf(y), offset },
                    mouse::ScrollDelta::Pixels { x, y } => {
                        if state.modifiers.logo() || state.modifiers.control() {
                            Nav::Zoom { factor: (y * 0.01).exp(), offset }
                        } else if state.modifiers.shift() || !self.orbit {
                            Nav::Pan(Vector::new(x, y))
                        } else {
                            Nav::Orbit(Vector::new(-x, -y))
                        }
                    }
                };
                Some(Action::publish(message).and_capture())
            }
            // A trackpad pinch zooms about the cursor like the wheel does. Two-finger scroll stays orbit / pan (above).
            iced::Event::Mouse(mouse::Event::PinchGesture { delta, .. }) => {
                let position = cursor.position_over(bounds)?;
                let factor = pinch::factor(*delta);
                Some(Action::publish(Nav::Zoom { factor, offset: position - bounds.center() }).and_capture())
            }
            _ => None,
        }
    }

    fn draw(&self, _state: &Input, _cursor: mouse::Cursor, bounds: Rectangle) -> Primitive {
        let camera = &self.camera;
        let light = (-0.45 * camera.right() + 0.75 * camera.up() + 0.5 * camera.back()).normalize();
        let back = camera.back();
        let size = bounds.size();
        let eye = camera.eye(size);
        let t = &self.tokens;
        let colors = [
            t.part_body,
            t.part_fin,
            t.accent,
            t.part_body,
            t.sys_aero,
            t.sys_propulsion,
            t.sys_recovery,
            t.sys_avionics,
            t.cut_face,
            t.cut_interior,
            t.bg_000,
            t.ink,
        ]
        // Packed like the rest of the UI's colours: iced's default (web-colors) draws them as written, an sRGB build wants them
        // linear.
        .map(|c| iced::advanced::graphics::color::pack(c).components());
        let (mode, translucent) = match self.inside {
            InsideView::Solid => (0.0, self.reveal),
            InsideView::Cutaway => (1.0, false),
            InsideView::XRay => (2.0, true),
            InsideView::Exploded => (3.0, false),
        };
        let centre = (self.cut.centre.cos(), self.cut.centre.sin());
        // Whether packing converts the theme's colours to linear (an sRGB target): the environment's colours follow suit.
        let linear = iced::advanced::graphics::color::pack(iced::Color::from_rgb(0.5, 0.5, 0.5)).components()[0] < 0.4;
        let (sky, origin) = match self.environment {
            Some(env) => ([1.0, f32::from(linear), env.ground, 0.0], env.origin.extend(0.0).to_array()),
            None => ([0.0; 4], [0.0; 4]),
        };
        let imagery = self.environment.and(self.imagery.clone());
        let terrain = self.environment.and(self.terrain.clone());
        let ground = [
            imagery.as_ref().map_or(0.0, |i| i.half),
            imagery.as_ref().map_or(0.0, |i| (i.layers.len() - usize::from(i.focus.is_some())) as f32),
            imagery.as_ref().map_or(0.0, |i| i.ratio),
            terrain.as_ref().map_or(0.0, |t| t.radius() as f32),
        ];
        let focus = imagery.as_ref().and_then(|i| i.focus.map(|[e, n]| [e, n, i.half, 0.0])).unwrap_or([0.0; 4]);
        let uniforms = |camera: &Camera, size: Size| Uniforms {
            view_proj: camera.view_proj(size).to_cols_array_2d(),
            light_dir: [light.x, light.y, light.z, 0.0],
            eye: [eye.x, eye.y, eye.z, if camera.is_ortho() { 0.0 } else { 1.0 }],
            view_dir: [back.x, back.y, back.z, 0.0],
            params: [mode, f32::from(self.reveal), self.explode, self.fade_from.unwrap_or(1.0e9)],
            cut: [centre.0, centre.1, (self.cut.span / 2.0).cos(), 1.0],
            screen: [camera.scale, 0.0, 0.0, 0.0],
            colors,
            sky_right: camera.right().extend(half_extent(camera, size, size.width)).to_array(),
            sky_up: camera.up().extend(half_extent(camera, size, size.height)).to_array(),
            sky,
            origin,
            imagery: ground,
            focus,
        };
        // An image export frames the model like the viewport does (the same field of view, the same share of the height) at its
        // own size. Its pixels are final: the device pixel ratio is 1.
        let capture = self.capture.clone().filter(|c| !c.is_done()).map(|c| {
            let scaled = Camera { scale: camera.scale * c.height as f32 / bounds.height.max(1.0), ..*camera };
            let mut u = uniforms(&scaled, Size::new(c.width as f32, c.height as f32));
            u.screen = [scaled.scale, 1.0, 0.0, 0.0];
            (c, u)
        });
        Primitive {
            uniforms: uniforms(camera, size),
            instances: self.instances.iter().map(Instance::uniforms).collect(),
            plan: DrawPlan { caps: self.inside == InsideView::Cutaway, translucent, environment: self.environment.is_some() },
            mesh: self.mesh.clone(),
            dynamic: self.dynamic.clone(),
            imagery,
            terrain,
            capture,
        }
    }

    fn mouse_interaction(&self, state: &Input, bounds: Rectangle, cursor: mouse::Cursor) -> mouse::Interaction {
        if state.drag.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            self.interaction
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Half of a view `extent` px across, as the environment's rays need it: the tangent of the half angle in perspective, metres on
/// the target plane when orthographic.
fn half_extent(camera: &Camera, size: Size, extent: f32) -> f32 {
    let metres = extent / 2.0 / camera.scale;
    if camera.is_ortho() {
        metres
    } else {
        metres / camera.distance(size)
    }
}

#[derive(Debug)]
pub struct Primitive {
    uniforms: Uniforms,
    /// One block per drawing of the mesh.
    instances: Vec<InstanceUniforms>,
    plan: DrawPlan,
    mesh: Arc<Mesh>,
    /// The frame's dynamic geometry, if any.
    dynamic: Option<Arc<DynamicGeometry>>,
    /// The ground's satellite imagery, when the environment is drawn with some.
    imagery: Option<Arc<GroundImagery>>,
    /// The site's terrain, when the environment is drawn over some.
    terrain: Option<Arc<Terrain>>,
    /// An image export waiting for its render, with the uniforms for its size.
    capture: Option<(Arc<Capture>, Uniforms)>,
}

impl shader::Primitive for Primitive {
    type Pipeline = Pipeline;

    fn prepare(&self, pipeline: &mut Pipeline, device: &iced::wgpu::Device, queue: &iced::wgpu::Queue, bounds: &Rectangle, viewport: &shader::Viewport) {
        pipeline.prepare(
            device,
            queue,
            &self.uniforms,
            &self.instances,
            self.plan,
            &self.mesh,
            self.dynamic.as_deref(),
            (self.imagery.as_deref(), self.terrain.as_deref()),
            bounds,
            viewport,
        );
        if let Some((capture, uniforms)) = &self.capture {
            if capture.claim() {
                capture.finish(pipeline.capture(device, queue, uniforms, &self.instances, self.plan, capture));
            }
        }
    }

    fn render(&self, pipeline: &Pipeline, encoder: &mut iced::wgpu::CommandEncoder, target: &iced::wgpu::TextureView, clip_bounds: &Rectangle<u32>) {
        pipeline.render(encoder, target, clip_bounds);
    }
}

#[cfg(test)]
mod tests {
    use super::super::mesh::Marks;
    use super::*;
    use iced::futures::executor::block_on;
    use iced::wgpu;
    use iced::widget::shader::Pipeline as _;
    use iced::widget::shader::Program as _;

    /// The real capture path on a real device (skipped where there is no adapter): a 640 × 360 transparent render of the example
    /// has the model in it and clear corners. `BOWSHOCK_CAPTURE_PNG=<file>` also writes it out to look at.
    #[test]
    fn a_capture_renders_the_model_at_its_own_size() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())) else {
            eprintln!("no graphics adapter: capture test skipped");
            return;
        };
        let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("a device");
        let rocket = bowshock_model::Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).expect("the example loads");
        let mesh = Arc::new(Mesh::from_rocket(&rocket, Marks::default()));
        let pipeline = Pipeline::new(&device, &queue, wgpu::TextureFormat::Bgra8UnormSrgb);
        for (w, h) in [(640u32, 360u32), (3840, 2160)] {
            let (capture, _pixels) = Capture::new(w, h, true, [0.0; 4], mesh.clone());
            let camera = Camera { target: (mesh.min + mesh.max) / 2.0, scale: 600.0, ..Camera::upright() };
            let scene = Scene {
                camera,
                tokens: bowshock_ui::tokens::DARK,
                mesh: mesh.clone(),
                instances: vec![Instance::whole(glam::Mat4::IDENTITY)],
                interaction: mouse::Interaction::default(),
                orbit: true,
                inside: InsideView::Solid,
                reveal: false,
                explode: 0.0,
                cut: Cut::default(),
                fade_from: None,
                capture: Some(capture),
                environment: None,
                imagery: None,
                terrain: None,
                dynamic: None,
            };
            let primitive = scene.draw(&Input::default(), mouse::Cursor::Unavailable, Rectangle::new(Point::ORIGIN, iced::Size::new(800.0, 450.0)));
            let (request, uniforms) = primitive.capture.as_ref().expect("the scene carries the capture");
            assert!(request.claim());
            let rgba = pipeline.capture(&device, &queue, uniforms, &primitive.instances, primitive.plan, request).expect("rendered");
            let (w, h) = (w as usize, h as usize);
            assert_eq!(rgba.len(), w * h * 4);
            let alpha = |x: usize, y: usize| rgba[(y * w + x) * 4 + 3];
            assert!([(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().all(|&(x, y)| alpha(x, y) == 0), "corners are clear");
            let solid = rgba.as_chunks::<4>().0.iter().filter(|p| p[3] == 255).count();
            assert!(solid > 2000, "{solid} opaque pixels");
            if let Some(file) = crate::env::Env::from_process(false).capture_png.filter(|_| w == 3840) {
                let mut encoder = png::Encoder::new(std::fs::File::create(file).unwrap(), w as u32, h as u32);
                encoder.set_color(png::ColorType::Rgba);
                encoder.write_header().unwrap().write_image_data(&rgba).unwrap();
            }
        }
    }
}
