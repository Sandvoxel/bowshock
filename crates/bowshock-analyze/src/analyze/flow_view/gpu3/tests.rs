use super::super::scene3::tests::anf;
use super::super::scene3::Sheet;
use super::*;
use iced::futures::executor::block_on;
use iced::widget::shader::{Pipeline as _, Primitive as _, Program as _};
use iced::{mouse, Point};
use std::time::Instant;

/// A device for the tests, or `None` where there is no adapter.
fn device() -> Option<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
    let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    Some((adapter, device, queue))
}

/// The target a test renders into, and what reads it back.
struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: Pipeline,
    target: wgpu::Texture,
    view: wgpu::TextureView,
    readback: wgpu::Buffer,
    size: (u32, u32),
    background: wgpu::Color,
}

impl Rig {
    fn new(device: wgpu::Device, queue: wgpu::Queue, size: (u32, u32), background: wgpu::Color) -> Rig {
        // the app's colours are packed as written (iced's `web-colors`), for a target that is not sRGB
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let pipeline = Pipeline::new(&device, &queue, format);
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("flow3.test.target"),
            size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        assert_eq!((size.0 * 4) % 256, 0, "the readback rows must be a multiple of 256 bytes");
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("flow3.test.readback"),
            size: u64::from(size.0 * size.1 * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Rig { device, queue, pipeline, target, view, readback, size, background }
    }

    /// One frame of `draw`, optionally read back (RGBA8, top row first).
    fn frame(&mut self, draw: &Draw3, read: bool) -> Option<Vec<u8>> {
        let (w, h) = self.size;
        let bounds = Rectangle::new(Point::ORIGIN, Size::new(w as f32, h as f32));
        let viewport = Viewport::with_physical_size(Size::new(w, h), iced::advanced::renderer::Scale::default());
        let primitive = draw.draw(&(), mouse::Cursor::Unavailable, bounds);
        primitive.prepare(&mut self.pipeline, &self.device, &self.queue, &bounds, &viewport);
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("flow3.test") });
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("flow3.test.clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(self.background), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }));
        primitive.render(&self.pipeline, &mut encoder, &self.view, &Rectangle { x: 0, y: 0, width: w, height: h });
        if read {
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo { texture: &self.target, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                wgpu::TexelCopyBufferInfo {
                    buffer: &self.readback,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(h) },
                },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
        }
        self.queue.submit(Some(encoder.finish()));
        if !read {
            return None;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.readback.slice(..).map_async(wgpu::MapMode::Read, move |r| drop(tx.send(r)));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device finished");
        rx.recv().unwrap().expect("mapped");
        let pixels = self.readback.slice(..).get_mapped_range().expect("range").to_vec();
        self.readback.unmap();
        Some(pixels)
    }

    fn wait(&self) {
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the device finished");
    }
}

/// Writes RGBA8 `pixels` as a PNG.
fn save_png(path: &std::path::Path, pixels: &[u8], size: (u32, u32)) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), size.0, size.1);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(pixels).unwrap();
}

/// Looking at the solved half domain from its open side (`+X`, ahead of the nose): the cut sheet is behind the half body, nose to the right.
const FROM_PLUS_X: f32 = std::f32::consts::FRAC_PI_2 + 0.7;
/// Looking at the whole rocket from the `-X` side, ahead of the nose, nose to the left.
const FROM_MINUS_X: f32 = -std::f32::consts::FRAC_PI_2 - 0.7;

/// A three-quarter view of the rocket from above the lee side, from `yaw`. With `sheet` the box that is framed also holds the lee
/// half of the cut sheet's window.
fn camera_for(picture: &Prepared3, size: (u32, u32), sheet: bool, yaw: f32) -> Camera {
    let mut camera = Camera { yaw, pitch: 0.38, ..Camera::default() };
    let (lo, mut hi) = picture.bounds;
    if sheet {
        hi[1] = hi[1].max(0.6 * picture.window.r_max);
    }
    camera.fit(glam::Vec3::from(lo), glam::Vec3::from(hi), Size::new(size.0 as f32, size.1 as f32));
    camera
}

fn lit(pixels: &[u8], bg: [u8; 3]) -> usize {
    pixels.chunks(4).filter(|p| p[..3].iter().zip(bg).any(|(a, b)| (i32::from(*a) - i32::from(b)).abs() > 6)).count()
}

/// The view the tests start from: walls in every tile, the picture's own colour ranges, nothing cut.
fn view_of(picture: &Prepared3, camera: Camera) -> View3 {
    View3 {
        camera,
        scalar: Scalar3::Mach,
        wall_scalar: WallScalar::Cp,
        sheets: Vec::new(),
        window: picture.window,
        sheet_range: picture.ranges[Scalar3::Mach.index()],
        wall_range: picture.wall_ranges[WallScalar::Cp.index()],
        tile_walls: true,
        walls: true,
        dark: true,
    }
}

fn rig_for(size: (u32, u32)) -> Option<(wgpu::Adapter, Rig, [u8; 3])> {
    let (adapter, device, queue) = device()?;
    let bg = [0x0C, 0x0E, 0x11];
    let color = wgpu::Color { r: f64::from(bg[0]) / 255.0, g: f64::from(bg[1]) / 255.0, b: f64::from(bg[2]) / 255.0, a: 1.0 };
    Some((adapter, Rig::new(device, queue, size, color), bg))
}

/// The real render on a real device (skipped where there is no adapter) of the ANF fixture: walls coloured by Cp and a meridian Mach
/// sheet, the same tiled to the whole rocket, and the cost of a frame. With `BOWSHOCK_FLOW_OUT=<dir>` the pictures are written there.
#[test]
fn the_finner_renders_with_its_walls_and_sheets_and_costs_milliseconds_a_frame() {
    let size = (1280u32, 720u32);
    let Some((adapter, mut rig, bg)) = rig_for(size) else {
        eprintln!("no graphics adapter: flow3 render test skipped");
        return;
    };
    let picture = Arc::new(Prepared3::new(anf()));
    let k = picture.field.layer_of_theta(0.0);
    let plane = picture.sheet_draws(Sheet::Meridian(k), picture.window, false);
    let out = std::env::var_os("BOWSHOCK_FLOW_OUT").map(std::path::PathBuf::from);
    let shot = |name: &str, pixels: &[u8]| {
        if let Some(dir) = &out {
            save_png(&dir.join(name), pixels, size);
        }
    };

    // walls only, the solved half domain: the background is left alone far from the rocket and the rocket is drawn
    let walls_only = Draw3 { picture: picture.clone(), view: View3 { tile_walls: false, ..view_of(&picture, camera_for(&picture, size, false, FROM_PLUS_X)) } };
    let px = rig.frame(&walls_only, true).unwrap();
    assert_eq!(&px[..3], &bg, "the corner is the background");
    let wall_pixels = lit(&px, bg);
    assert!(wall_pixels > 5_000, "the rocket is drawn: {wall_pixels} px");
    shot("scene-walls-cp.png", &px);

    // the meridian plane with the half domain's walls, seen from its open side
    let solved = Draw3 {
        picture: picture.clone(),
        view: View3 { sheets: plane.clone(), tile_walls: false, ..view_of(&picture, camera_for(&picture, size, true, FROM_PLUS_X)) },
    };
    let px = rig.frame(&solved, true).unwrap();
    assert!(lit(&px, bg) > wall_pixels + 5_000, "the sheet adds area: {} vs {wall_pixels}", lit(&px, bg));
    shot("scene-walls-cp-meridian-mach.png", &px);

    // the whole rocket in its tiles, the whole plane
    let tiled = Draw3 { picture: picture.clone(), view: View3 { sheets: plane.clone(), ..view_of(&picture, camera_for(&picture, size, true, FROM_MINUS_X)) } };
    let px = rig.frame(&tiled, true).unwrap();
    shot("scene-walls-cp-meridian-mach-tiled.png", &px);

    // a cross-flow disc and the schlieren, from the side
    let cross = View3 {
        camera: Camera { yaw: -std::f32::consts::FRAC_PI_2, pitch: 0.2, ..camera_for(&picture, size, true, FROM_MINUS_X) },
        sheets: [plane.clone(), picture.sheet_draws(Sheet::Cross(picture.field.ni * 3 / 5), picture.window, false)].concat(),
        scalar: Scalar3::Schlieren,
        sheet_range: picture.ranges[Scalar3::Schlieren.index()],
        ..view_of(&picture, camera_for(&picture, size, true, FROM_MINUS_X))
    };
    let px = rig.frame(&Draw3 { picture: picture.clone(), view: cross }, true).unwrap();
    shot("scene-schlieren-cross-tiled.png", &px);

    // the cost of a frame: the uploads happened once; each frame is a uniform write and the draws
    let frames: usize = std::env::var("BOWSHOCK_FLOW_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    for (label, draw) in [("walls and the meridian plane, half domain", &solved), ("walls and the meridian plane, tiled", &tiled)] {
        rig.frame(draw, false);
        rig.wait();
        let t = Instant::now();
        for _ in 0..frames {
            rig.frame(draw, false);
            rig.wait();
        }
        let ms = t.elapsed().as_secs_f64() * 1e3 / frames as f64;
        eprintln!(
            "flow3 scene, ANF {} cells, {label}, {} x {} px: {ms:.2} ms a frame (submit to done), adapter {}",
            picture.field.cells(),
            size.0,
            size.1,
            adapter.get_info().name
        );
        assert!(ms < 250.0, "{ms} ms a frame");
    }
}

/// A meridian cut is the whole plane through the axis, the lee and the windward half, and its edge at the window is straight: from the
/// side, with the walls hidden, the sheet fills the rows above and below the axis alike, and every row ends at the same column.
#[test]
fn a_meridian_cut_is_the_whole_plane_and_ends_in_a_straight_window_edge() {
    let size = (1280u32, 720u32);
    let Some((_, mut rig, bg)) = rig_for(size) else {
        eprintln!("no graphics adapter: flow3 render test skipped");
        return;
    };
    let picture = Arc::new(Prepared3::new(anf()));
    let k = picture.field.layer_of_theta(0.0);
    // a camera that holds the whole window, so the sheet's outline is all in the picture
    let w = picture.window;
    let mut cam = Camera { yaw: -std::f32::consts::FRAC_PI_2, pitch: 0.0, ..Camera::default() };
    cam.fit(glam::Vec3::new(-w.r_max, -w.r_max, w.x.0), glam::Vec3::new(w.r_max, w.r_max, w.x.1), Size::new(size.0 as f32, size.1 as f32));
    let mut view = view_of(&picture, cam);
    view.walls = false;
    view.sheets = picture.sheet_draws(Sheet::Meridian(k), picture.window, false);
    assert_eq!(view.sheets.len(), 2, "the layer and the one across the axis");
    let px = rig.frame(&Draw3 { picture: picture.clone(), view }, true).unwrap();
    let (w_px, h_px) = (size.0 as usize, size.1 as usize);
    let is_lit = |row: usize, x: usize| px[(row * w_px + x) * 4..][..3].iter().zip(bg).any(|(a, b)| (i32::from(*a) - i32::from(b)).abs() > 6);
    let covered = |row: usize| (0..w_px).filter(|&x| is_lit(row, x)).count();
    let (above, below) = ((0..h_px / 2).map(covered).sum::<usize>(), (h_px / 2..h_px).map(covered).sum::<usize>());
    assert!(above > 20_000 && below > 20_000, "both half planes are drawn: {above} above, {below} below");
    assert!((above as f64 / below as f64 - 1.0).abs() < 0.12, "and alike: {above} vs {below}");
    // the window's far edge is a straight line (the plane is turned about the axis by the layer's azimuth, so under perspective the edge
    // leans): the rows beside the body (there is no sheet inside it) end on the line through the first and the last of them, to a pixel
    let mid_row = h_px / 2;
    let rows: Vec<usize> = (mid_row - 250..mid_row - 130).chain(mid_row + 130..mid_row + 250).collect();
    let ends: Vec<(usize, usize)> = rows.iter().filter_map(|&row| Some((row, (0..w_px).rev().find(|&x| is_lit(row, x))?))).collect();
    let ((r0, e0), (r1, e1)) = (ends[0], ends[ends.len() - 1]);
    let worst = ends.iter().map(|&(r, e)| (e as f64 - (e0 as f64 + (e1 as f64 - e0 as f64) * (r - r0) as f64 / (r1 - r0) as f64)).abs()).fold(0.0, f64::max);
    assert!(worst <= 1.5, "the sheet ends at a straight edge: {worst} px off the line through ({r0}, {e0}) and ({r1}, {e1})");
}

/// The cost of the 3D scene at solver sizes: the level 0 finner (352 800 cells, `field3_dump --case level0`, if its file is there) and synthetic bodies of 0.5 and 2 million cells;
/// prints `FLOW3` lines. `cargo nextest run --release -p bowshock flow3_cost --run-ignored only --no-capture`.
#[test]
#[ignore = "measures the 3D scene at 0.35, 0.5 and 2 million cells"]
fn flow3_cost_at_solver_sizes() {
    use super::super::scene3::tests::synthetic;
    let size = (1280u32, 720u32);
    let Some((adapter, mut rig, _)) = rig_for(size) else {
        eprintln!("no graphics adapter: flow3 cost skipped");
        return;
    };
    let mut cases: Vec<(String, Arc<bowshock_cfd::Field3>)> = Vec::new();
    if let Ok(bytes) = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../out/field3/anf-level0.field3")) {
        cases.push(("anf-level0".into(), Arc::new(super::super::scene3::decode_fixture(&bytes).unwrap())));
    }
    cases.push(("synthetic-0.5M".into(), Arc::new(synthetic(160, 60, 52))));
    cases.push(("synthetic-2M".into(), Arc::new(synthetic(200, 100, 100))));
    let frames = 60usize;
    for (name, field) in cases {
        let cells = field.cells();
        let t0 = Instant::now();
        let picture = Arc::new(Prepared3::new(field.clone()));
        let new_ms = t0.elapsed().as_secs_f64() * 1e3;
        let k = field.layer_of_theta(0.0);
        let t1 = Instant::now();
        let meridian = picture.sheet_draws(Sheet::Meridian(k), picture.window, false);
        let meridian_ms = t1.elapsed().as_secs_f64() * 1e3;
        let t2 = Instant::now();
        let cross = picture.sheet_draws(Sheet::Cross(field.ni / 2), picture.window, false);
        let cross_ms = t2.elapsed().as_secs_f64() * 1e3;
        let view = View3 {
            scalar: Scalar3::Schlieren,
            sheets: [meridian, cross].concat(),
            sheet_range: picture.ranges[Scalar3::Schlieren.index()],
            ..view_of(&picture, camera_for(&picture, size, true, FROM_MINUS_X))
        };
        let draw = Draw3 { picture: picture.clone(), view };
        let t_first = Instant::now();
        rig.frame(&draw, false);
        rig.wait();
        let first_ms = t_first.elapsed().as_secs_f64() * 1e3;
        let t3 = Instant::now();
        for _ in 0..frames {
            rig.frame(&draw, false);
            rig.wait();
        }
        let frame_ms = t3.elapsed().as_secs_f64() * 1e3 / frames as f64;
        println!(
            "FLOW3 {{\"case\":\"{name}\",\"cells\":{cells},\"walls\":{},\"tiles\":{},\"new_ms\":{new_ms:.1},\"meridian_plane_ms\":{meridian_ms:.1},\"cross_disc_ms\":{cross_ms:.1},\"first_frame_with_upload_ms\":{first_ms:.1},\"frame_ms\":{frame_ms:.2},\"adapter\":\"{}\"}}",
            field.walls.len(),
            picture.tiles.len(),
            adapter.get_info().name
        );
    }
}
