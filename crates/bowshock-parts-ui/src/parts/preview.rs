//! The live preview at the top of the Parts screen while the selected part is manufactured: in place of the rocket drawing, the part
//! as it will be printed or cut. A part to 3D print is the exact geometry of the export ([`bowshock_build::export::solid`]) drawn by
//! the app's 3D renderer ([`bowshock_app_core::render`], the one Build and Simulate share) in a view the user orbits, with a cutaway
//! to see the walls, the ring and the lip; the pieces stand on the print bed as the export lays them out, over a faint outline of
//! the bed (its side the bed height of the split) or a plain grid. A part to cut is its outline on the sheet of the export, on the
//! page of the PDF.

use std::sync::Arc;

use glam::{Mat4, Vec3};
use iced::widget::canvas::{self, Frame, Geometry, Path, Stroke, Text};
use iced::widget::{canvas as canvas_widget, container, row, shader, stack, text, Space};
use iced::{alignment, mouse, Color, Element, Fill, Point, Rectangle, Renderer, Size, Theme, Widget};

use bowshock_app_core::render::dynamic::DynamicGeometry;
use bowshock_app_core::render::mesh::{Cut, Mesh as RenderMesh};
use bowshock_app_core::render::scene::{InsideView, Instance, Nav, Scene};
use bowshock_app_core::render::solids::{GpuVertex, LAYER_CAP, LAYER_RADIAL, LAYER_SHELL, NO_EDGE};
use bowshock_build::export::solid::{self, Piece};
use bowshock_model::{PartId, PrintOptions, Rocket};
use bowshock_parts::dxf::{self, Shape};
use bowshock_parts::outline::{self, Page, Paper};
use bowshock_parts::Method;
use bowshock_ui::camera::Camera;
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::{Tokens, SPACE_2, SPACE_3, TEXT_LABEL};
use bowshock_ui::widgets::field::checkbox;

use super::export::{self, CutFormat};
use super::Message;

/// How far a triangle's normal may turn from its neighbour's and still be shaded as one smooth surface, as a cosine.
const CREASE: f64 = 0.8;
/// How far up a piece the close-up of its base reaches, mm.
const BASE_DEPTH: f64 = 70.0;
/// How far down from the tip the close-up of an open tip reaches, mm.
const TIP_DEPTH: f64 = 40.0;
/// Radius of the ring that marks an open tip's opening in the whole view, mm.
const HALO: f32 = 14.0;
/// How a bore (an inner surface that faces the axis) is marked for the shader.
const BORE: f32 = 2.0;
/// Space round the drawing of an outline, mm.
const OUTLINE_MARGIN: f64 = 10.0;
/// Side of a square of the plain grid under pieces that are small, and under big ones, mm.
const GRID_SMALL: f64 = 10.0;
const GRID_BIG: f64 = 50.0;

/// What the preview is of: everything that changes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Key {
    pub part: PartId,
    pub method: Method,
    pub print: PrintOptions,
    pub cut: CutFormat,
    pub paper: Paper,
    pub revision: u64,
}

/// What is drawn in place of the rocket.
#[derive(Debug)]
pub enum Preview {
    /// A part to 3D print.
    Solid(Arc<Solid>),
    /// A part to cut.
    Outline(Arc<Outline>),
    /// Why there is nothing to show (the options make no part).
    Failed(String),
}

/// The pieces of a part to print, on the bed, as the renderer draws them.
#[derive(Debug)]
pub struct Solid {
    pub mesh: Arc<RenderMesh>,
    /// One drawing of the mesh per piece, each at its place on the bed.
    pub instances: Vec<Instance>,
    /// The bed's outline or grid.
    pub bed: Arc<DynamicGeometry>,
    /// The bed with the ring round an open tip's opening, for the whole view.
    pub marked: Option<Arc<DynamicGeometry>>,
    /// The box round the pieces and the bed, for fitting the camera (metres, the renderer's frame).
    pub min: Vec3,
    pub max: Vec3,
    /// The box round the base of every piece (the lowest [`BASE_DEPTH`] mm): where a shoulder, its ring or lip and an eye-bolt hole
    /// are, for a close-up.
    pub base: (Vec3, Vec3),
    /// The box round the tip of a nose cone printed with an open tip (the topmost [`TIP_DEPTH`] mm of the first piece), for a
    /// close-up; `None` when the tip is closed.
    pub tip: Option<(Vec3, Vec3)>,
    /// What it is of: the part and how it is obtained. A new subject is framed afresh.
    pub subject: (PartId, Method),
    /// Whether the pieces are solids of revolution (a cutaway shows their walls).
    pub revolved: bool,
    /// What it is: `Nose cone · 2 pieces`.
    pub title: String,
}

/// A part to cut, laid out as the export lays it out.
#[derive(Debug)]
pub struct Outline {
    /// The shapes in place (mm, y up).
    pub shapes: Vec<Shape>,
    /// The page of a PDF the outline is on.
    pub page: Option<Page>,
    /// The box round the outline (round the page for a PDF), mm.
    pub bounds: (f64, f64, f64, f64),
    pub title: String,
}

/// The preview of part `part` (`label`) obtained by `method`; `None` for any other method.
pub fn build(rocket: &Rocket, key: &Key, label: &str) -> Option<Preview> {
    match key.method {
        Method::Print => Some(solid_of(rocket, key, label).map_or_else(Preview::Failed, |s| Preview::Solid(Arc::new(s)))),
        Method::Cut => Some(outline_of(rocket, key, label).map_or_else(Preview::Failed, |o| Preview::Outline(Arc::new(o)))),
        Method::Buy => None,
    }
}

fn outline_of(rocket: &Rocket, key: &Key, label: &str) -> Result<Outline, String> {
    let (layout, shapes) = export::cut_layout(rocket, key.part)?;
    let placed = dxf::placed(&layout, &shapes);
    let (x0, y0, x1, y1) = outline::bounds(&placed).ok_or("this part has no outline")?;
    let page = (key.cut == CutFormat::Pdf).then(|| outline::pdf_page(&placed, key.paper)).flatten();
    let (shapes, bounds) = match page {
        Some(page) => {
            let moved = placed
                .into_iter()
                .map(|s| Shape {
                    outline: s.outline.into_iter().map(|r| r.into_iter().map(|(x, y)| (x + page.offset.0, y + page.offset.1)).collect()).collect(),
                    circles: s.circles.into_iter().map(|((x, y), r)| ((x + page.offset.0, y + page.offset.1), r)).collect(),
                })
                .collect();
            (moved, (0.0, 0.0, page.size.0, page.size.1))
        }
        None => (placed, (x0 - OUTLINE_MARGIN, y0 - OUTLINE_MARGIN, x1 + OUTLINE_MARGIN, y1 + OUTLINE_MARGIN)),
    };
    let sheet = match (page, key.cut) {
        (Some(p), _) => format!("PDF \u{b7} {} \u{d7} {} mm", trim(p.size.0), trim(p.size.1)),
        (None, f) => format!("{} \u{b7} {} \u{d7} {} mm", f.extension().to_uppercase(), trim(x1 - x0), trim(y1 - y0)),
    };
    Ok(Outline { shapes, page, bounds, title: format!("{label} \u{b7} Cut \u{b7} {sheet}") })
}

fn trim(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map_or(s.clone(), str::to_string)
}

/// Print frame (mm, Z up, bed at 0) relative to a piece's axis, to the renderer's frame (m, `+Z` down the screen).
fn world(p: [f64; 3], origin: (f64, f64)) -> Vec3 {
    Vec3::new(((p[0] - origin.0) / 1000.0) as f32, (-(p[1] - origin.1) / 1000.0) as f32, (-p[2] / 1000.0) as f32)
}

fn solid_of(rocket: &Rocket, key: &Key, label: &str) -> Result<Solid, String> {
    let pieces = export::print_pieces(rocket, key.part, &key.print)?;
    let bed = key.print.bed.map(|b| b * 1000.0).filter(|b| *b > 0.0);
    let mut layout = solid::layout(&pieces, bed);
    let revolved = pieces.iter().all(|p| p.section.is_some());
    if revolved {
        // The row runs across the view (the camera looks along X), not into it, so the pieces do not stand behind one another.
        layout.corners.iter_mut().for_each(|c| *c = (c.1, c.0));
        layout.extent = (layout.extent.1, layout.extent.0);
    }
    let (mut shell, mut caps) = (Vec::new(), Vec::new());
    let mut instances = Vec::with_capacity(pieces.len());
    let mut height = 0.0f64;
    let mut base_height = 0.0f64;
    let mut first: Option<((f64, f64), f64, f64)> = None;
    for (k, piece) in pieces.iter().enumerate() {
        // A solid of revolution is built about its own axis (the shader cuts about the axis of the mesh); a plate from its corner.
        let origin = piece.section.as_ref().map_or((0.0, 0.0), |s| (s.radius, s.radius));
        push_piece(piece, k, origin, &mut shell, &mut caps);
        let (lo, hi) = piece.mesh.bounds().ok_or("an empty piece")?;
        height = height.max(hi[2]);
        base_height = base_height.max(hi[2].min(BASE_DEPTH));
        let at = (layout.corners[k].0 + origin.0 - lo[0], layout.corners[k].1 + origin.1 - lo[1]);
        let model = Mat4::from_translation(Vec3::new((at.0 / 1000.0) as f32, (-at.1 / 1000.0) as f32, 0.0));
        instances.push(Instance { model, parts: (k as u32, k as u32), tint: [0.0; 4] });
        if k == 0 {
            first = Some((at, origin.0, hi[2]));
        }
    }
    let (w, d) = layout.extent;
    let side = bed.unwrap_or(0.0);
    let (bw, bd) = (w.max(side), d.max(side));
    let (inner, outer) = (Vec::new(), shell);
    let mesh = Arc::new(RenderMesh::custom(inner, caps, outer));
    let geometry = bed_geometry(bed, (bw, bd));
    let mut marked = geometry.clone();
    // An open tip is a hole a few millimetres wide on a part a quarter of a metre tall: ringed in the accent colour in the whole view,
    // and the close-up of the tip frames it.
    let open_tip = key.print.open_tip && !key.print.solid && matches!(rocket.part(key.part).map(|p| &p.kind), Some(bowshock_model::PartKind::NoseCone { .. }));
    let tip = match first.filter(|_| open_tip && revolved) {
        Some((at, radius, top)) => {
            let (cx, cy, cz) = ((at.0 / 1000.0) as f32, (-at.1 / 1000.0) as f32, (-top / 1000.0) as f32);
            let ring: Vec<Vec3> = (0..=48)
                .map(|i| i as f32 / 48.0 * std::f32::consts::TAU)
                .map(|a| Vec3::new(cx + HALO / 1000.0 * a.cos(), cy + HALO / 1000.0 * a.sin(), cz))
                .collect();
            marked.push_tube(&ring, 0.0008, 4, Color::from_rgb(1.0, 0.45, 0.1));
            let r = (radius / 1000.0) as f32;
            Some((Vec3::new(cx - r, cy - r, cz), Vec3::new(cx + r, cy + r, cz + (TIP_DEPTH / 1000.0) as f32)))
        }
        None => None,
    };
    let min = Vec3::new(0.0, (-bd / 1000.0) as f32, (-height / 1000.0) as f32);
    let max = Vec3::new((bw / 1000.0) as f32, 0.0, 0.0);
    let base = (Vec3::new(min.x, min.y, (-base_height / 1000.0) as f32), max);
    let n = pieces.len();
    let mut title = label.to_string();
    title.push_str(&format!(" \u{b7} 3D print \u{b7} {n} {}", if n == 1 { "piece" } else { "pieces" }));
    if let Some(side) = bed {
        title.push_str(&format!(" on a {} mm bed", trim(side)));
    }
    Ok(Solid {
        mesh,
        instances,
        bed: Arc::new(geometry),
        marked: tip.is_some().then(|| Arc::new(marked)),
        min,
        max,
        base,
        tip,
        subject: (key.part, key.method),
        revolved,
        title,
    })
}

/// Adds the triangles of `piece` (owner `k`) as the shader draws them: smooth shaded, a revolved piece's bores marked and its section's
/// faces at the cutaway's two planes, a plate in the fin colour.
fn push_piece(piece: &Piece, k: usize, origin: (f64, f64), shell: &mut Vec<GpuVertex>, caps: &mut Vec<GpuVertex>) {
    let mesh = &piece.mesh;
    let normals = smooth_normals(mesh);
    let (layer, plate) = if piece.section.is_some() { (LAYER_SHELL, 0.0) } else { (LAYER_RADIAL, 1.0) };
    for (t, ns) in mesh.triangles.iter().zip(&normals) {
        let p = t.map(|i| mesh.vertices[i as usize]);
        // The inner surface of a hollow part faces its axis.
        let material = if piece.section.is_some() {
            let c = [(p[0][0] + p[1][0] + p[2][0]) / 3.0 - origin.0, (p[0][1] + p[1][1] + p[2][1]) / 3.0 - origin.1];
            let l = c[0].hypot(c[1]);
            let face = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let n = unit(face);
            if l > 1e-9 && (n[0] * c[0] + n[1] * c[1]) / l < -0.25 {
                BORE
            } else {
                0.0
            }
        } else {
            plate
        };
        for i in 0..3 {
            let w = world(p[i], origin);
            // The mesh's turn about X, which keeps its handedness, turns its normals the same way.
            let n = Vec3::new(ns[i][0] as f32, -ns[i][1] as f32, -ns[i][2] as f32);
            shell.push(vertex(w, n, material, layer, k));
        }
    }
    let Some(section) = &piece.section else { return };
    let Ok(tris) = solid::section_triangles(&section.profile) else { return };
    let cut = Cut::default();
    let [lo, hi] = cut.edges();
    let dir = |a: f32| (a.cos(), a.sin());
    let (e0, e1) = (dir(lo), dir(hi));
    // Each plane's normal faces into the wedge that is cut away.
    for (e, n) in [(e0, (-e0.1, e0.0)), (e1, (e1.1, -e1.0))] {
        let normal = Vec3::new(n.0, n.1, 0.0);
        for t in &tris {
            let mut p: Vec<Vec3> = t.iter().map(|&(r, h)| Vec3::new(e.0 * r as f32 / 1000.0, e.1 * r as f32 / 1000.0, -h as f32 / 1000.0)).collect();
            if (p[1] - p[0]).cross(p[2] - p[0]).dot(normal) < 0.0 {
                p.swap(1, 2);
            }
            for v in p {
                caps.push(vertex(v, normal, 0.0, LAYER_CAP, k));
            }
        }
    }
}

fn vertex(position: Vec3, normal: Vec3, material: f32, layer: f32, owner: usize) -> GpuVertex {
    GpuVertex {
        position: position.to_array(),
        normal: normal.to_array(),
        explode: [0.0; 3],
        edge: NO_EDGE,
        state: 0.0,
        material,
        system: 0.0,
        layer,
        owner: owner as f32,
    }
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(a: [f64; 3]) -> [f64; 3] {
    let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    if l > 0.0 {
        [a[0] / l, a[1] / l, a[2] / l]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// The normal at each corner of each triangle: the average of the area-weighted normals of the triangles that share the vertex and
/// lie within [`CREASE`] of this one, so a curved surface shades smoothly and a step or an edge stays sharp.
fn smooth_normals(mesh: &solid::Mesh) -> Vec<[[f64; 3]; 3]> {
    let faces: Vec<[f64; 3]> = mesh
        .triangles
        .iter()
        .map(|t| {
            let v = |i: u32| mesh.vertices[i as usize];
            cross(sub(v(t[1]), v(t[0])), sub(v(t[2]), v(t[0])))
        })
        .collect();
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); mesh.vertices.len()];
    for (n, t) in mesh.triangles.iter().enumerate() {
        for &i in t {
            around[i as usize].push(n as u32);
        }
    }
    mesh.triangles
        .iter()
        .enumerate()
        .map(|(n, t)| {
            let own = unit(faces[n]);
            t.map(|i| {
                let mut sum = [0.0; 3];
                for &m in &around[i as usize] {
                    let f = faces[m as usize];
                    let u = unit(f);
                    if own[0] * u[0] + own[1] * u[1] + own[2] * u[2] > CREASE {
                        sum = [sum[0] + f[0], sum[1] + f[1], sum[2] + f[2]];
                    }
                }
                unit(sum)
            })
        })
        .collect()
}

/// The bed as faint lines: a square outline of `side` mm when the bed has a height, else a grid of [`GRID`] squares over the
/// `extent` mm the pieces cover.
fn bed_geometry(bed: Option<f64>, extent: (f64, f64)) -> DynamicGeometry {
    let mut g = DynamicGeometry::default();
    let line = |g: &mut DynamicGeometry, a: (f64, f64), b: (f64, f64), radius: f32, color: Color| {
        let p = |q: (f64, f64)| Vec3::new((q.0 / 1000.0) as f32, (-q.1 / 1000.0) as f32, radius);
        g.push_tube(&[p(a), p(b)], radius, 4, color);
    };
    match bed {
        Some(side) => {
            let color = Color::from_rgba(0.62, 0.7, 0.85, 0.55);
            let corners = [(0.0, 0.0), (side, 0.0), (side, side), (0.0, side)];
            for i in 0..4 {
                line(&mut g, corners[i], corners[(i + 1) % 4], 0.0007, color);
            }
        }
        None => {
            let color = Color::from_rgba(0.62, 0.7, 0.85, 0.28);
            let grid = if extent.0.max(extent.1) < 120.0 { GRID_SMALL } else { GRID_BIG };
            let (w, d) = ((extent.0 / grid).ceil().max(1.0) * grid, (extent.1 / grid).ceil().max(1.0) * grid);
            let (w, d) = (w + grid, d + grid);
            let mut x = 0.0;
            while x <= w + 1e-9 {
                line(&mut g, (x, 0.0), (x, d), 0.0004, color);
                x += grid;
            }
            let mut y = 0.0;
            while y <= d + 1e-9 {
                line(&mut g, (0.0, y), (w, y), 0.0004, color);
                y += grid;
            }
        }
    }
    g
}

/// The camera that looks at the pieces: three-quarter from above and the left (the Build view's home), steeper over a flat part;
/// for the close-up of the base, square on to the cutaway's section (side-on and orthographic, the section's edge to edge).
pub fn view_of(revolved: bool, close_up: bool) -> Camera {
    let camera = Camera::upright();
    let (dir, ortho_blend) = match (revolved, close_up) {
        (true, true) => (Vec3::new(-1.0, 0.0, 0.0), 1.0),
        (true, false) => (Vec3::new(-1.0, 0.55, -0.3), 0.0),
        (false, _) => (Vec3::new(-0.6, 0.5, -1.4), 0.0),
    };
    let (yaw, pitch) = camera.facing(dir);
    Camera { yaw, pitch, roll: 0.0, ortho_blend, ..camera }
}

/// The camera of `camera`'s orientation framing the box `min`..`max` in a view of `size`.
pub fn framed(camera: Camera, min: Vec3, max: Vec3, size: Size, close_up: bool) -> Camera {
    let mut c = camera;
    c.fit_in(min, max, size, iced::Vector::new(16.0, if close_up { 30.0 } else { 10.0 }));
    c
}

/// The 3D view: the renderer's scene, with the title and the cutaway switch over its corner.
pub fn solid_view<'a>(s: &Solid, camera: Camera, cutaway: bool, close_up: (bool, bool), tokens: &Tokens) -> Element<'a, Message> {
    let scene = Scene {
        camera,
        tokens: *tokens,
        mesh: s.mesh.clone(),
        instances: s.instances.clone(),
        interaction: mouse::Interaction::default(),
        orbit: true,
        inside: if cutaway && s.revolved { InsideView::Cutaway } else { InsideView::Solid },
        reveal: false,
        explode: 0.0,
        cut: Cut::default(),
        fade_from: None,
        capture: None,
        environment: None,
        imagery: None,
        terrain: None,
        dynamic: Some(if close_up.1 { s.bed.clone() } else { s.marked.clone().unwrap_or_else(|| s.bed.clone()) }),
    };
    let model: Element<'a, Nav> = shader(scene).width(Fill).height(Fill).boxed();
    let model: Element<'a, Message> = model.map(Message::PreviewNav).boxed();
    let mut bar: Vec<Element<'a, Message>> = vec![text(s.title.clone()).font(MONO).size(TEXT_LABEL + 1.0).style(theme::muted).boxed()];
    if s.revolved {
        bar.push(Space::new().width(SPACE_3).boxed());
        bar.push(checkbox("Cutaway", cutaway, Message::Cutaway));
        bar.push(checkbox("Close-up of the base", close_up.0, Message::CloseUp));
        if s.tip.is_some() {
            bar.push(checkbox("Close-up of the tip", close_up.1, Message::TipCloseUp));
        }
    }
    let overlay = container(row(bar).spacing(SPACE_2).align_y(iced::Center)).padding([SPACE_2, SPACE_3]);
    stack![model, overlay.boxed()].width(Fill).height(Fill).boxed()
}

/// The outline's view: a canvas drawing it to scale on its page.
pub fn outline_view<'a>(o: Arc<Outline>, tokens: &'static Tokens) -> Element<'a, Message> {
    canvas_widget(OutlineCanvas { outline: o, tokens }).width(Fill).height(Fill).boxed()
}

struct OutlineCanvas {
    outline: Arc<Outline>,
    tokens: &'static Tokens,
}

impl canvas::Program<Message> for OutlineCanvas {
    type State = ();

    fn draw(&self, _state: &(), renderer: &Renderer, _theme: &Theme, bounds: Rectangle, _cursor: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let o = &*self.outline;
        let t = self.tokens;
        let (x0, y0, x1, y1) = o.bounds;
        let (pad_x, pad_y) = (24.0f32, 30.0f32);
        let scale = ((bounds.width - 2.0 * pad_x) / (x1 - x0) as f32).min((bounds.height - 2.0 * pad_y) / (y1 - y0) as f32).max(0.01);
        let (left, top) = ((bounds.width - (x1 - x0) as f32 * scale) / 2.0, (bounds.height - (y1 - y0) as f32 * scale + 12.0) / 2.0 + 6.0);
        let at = |(x, y): (f64, f64)| Point::new(left + (x - x0) as f32 * scale, top + (y1 - y) as f32 * scale);
        let ink = if o.page.is_some() { Color::from_rgb(0.1, 0.11, 0.13) } else { t.ink };
        if o.page.is_some() {
            let corner = at((x0, y1));
            frame.fill_rectangle(corner, Size::new((x1 - x0) as f32 * scale, (y1 - y0) as f32 * scale), Color::from_rgb(0.97, 0.97, 0.95));
            frame.stroke(
                &Path::rectangle(corner, Size::new((x1 - x0) as f32 * scale, (y1 - y0) as f32 * scale)),
                Stroke::default().with_color(t.line_100).with_width(1.0),
            );
        }
        for shape in &o.shapes {
            for ring in shape.outline.iter().filter(|r| r.len() >= 2) {
                let path = Path::new(|b| {
                    b.move_to(at(ring[0]));
                    for &p in &ring[1..] {
                        b.line_to(at(p));
                    }
                    b.close();
                });
                frame.fill(&path, Color { a: 0.14, ..t.accent });
                frame.stroke(&path, Stroke::default().with_color(ink).with_width(1.4));
            }
            for &(c, r) in &shape.circles {
                let path = Path::circle(at(c), (r as f32 * scale).max(0.5));
                frame.fill(&path, if o.page.is_some() { Color::from_rgb(0.97, 0.97, 0.95) } else { t.bg_000 });
                frame.stroke(&path, Stroke::default().with_color(ink).with_width(1.4));
            }
        }
        frame.fill_text(Text {
            content: o.title.clone(),
            position: Point::new(12.0, 8.0),
            color: t.ink_muted,
            size: iced::Pixels(TEXT_LABEL + 1.0),
            font: MONO,
            align_x: alignment::Horizontal::Left.into(),
            align_y: alignment::Vertical::Top,
            ..Text::default()
        });
        vec![frame.into_geometry()]
    }
}
