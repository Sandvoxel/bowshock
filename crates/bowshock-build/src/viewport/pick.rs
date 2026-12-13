//! Picking and screen-space geometry of airframe parts: a ray from the camera against each part's surface of revolution (an
//! internal part's drawn solid) and the part's screen bounds. (Handles live in `handles`.)

use bowshock_model::{InternalKind, PartId, PartKind, PieceKind, RadialKind, RadialPart, Rocket};
use glam::{DVec3, Vec3};
use iced::{Point, Rectangle, Size};

use super::pods::PodView;
use super::Camera;
use bowshock_app_core::render::mesh::{self, InternalShape};
use bowshock_app_core::render::radial::{self, Placement};

/// Samples around the axis when bounding a part on screen.
const ROUND: usize = 16;

/// What a click or hover landed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Axial(PartId),
    /// One copy of a radial part (every copy of a group selects the group).
    Radial {
        id: PartId,
        instance: usize,
    },
    /// An internal part of the core, where the view shows the inside (see [`Inside`]).
    Internal(PartId),
}

impl Pick {
    pub fn id(self) -> PartId {
        match self {
            Pick::Axial(id) | Pick::Internal(id) | Pick::Radial { id, .. } => id,
        }
    }
}

/// Where a radial part would sit on the surface under the cursor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceTarget {
    pub parent: PartId,
    /// From the parent's fore face to the fore edge of the radial part (already within the parent).
    pub offset: f64,
    /// Angle of the first copy: 0 is +Y, increasing towards +X.
    pub angle: f64,
    /// Which copy of the pod the parent is in, for a parent that is a part of a pod (0 for a part of the core): the copy the
    /// cursor is on, which is where the overlay marks the target.
    pub copy: usize,
}

/// The snap step of a plain or coarse drag of a station: `grid` (the view toolbar's step, metres), or 5 mm with Ctrl/Cmd.
/// Shift (snap to targets) and Alt (follow the surface) are handled by the overlays.
pub fn step(modifiers: iced::keyboard::Modifiers, grid: f64) -> Option<f64> {
    Some(if modifiers.control() || modifiers.logo() { 0.005 } else { grid })
}

/// `offset` on `parent` moved so the station of the part's fore edge is a multiple of `step` (any if `None`), then limited to
/// where `kind` may sit on the parent.
fn snapped_offset(rocket: &Rocket, parent: PartId, offset: f64, kind: &RadialKind, step: Option<f64>) -> Option<f64> {
    let station = rocket.stations()[rocket.index_of(parent)?];
    let offset = step.map_or(offset, |s| ((station + offset) / s).round() * s - station);
    rocket.clamp_offset(parent, offset, kind)
}

/// The viewing ray through viewport pixel `at`: its origin and unit direction (perspective or orthographic).
fn ray(camera: &Camera, at: Point, size: Size) -> (DVec3, DVec3) {
    let (origin, dir) = camera.ray(at, size);
    (origin.as_dvec3(), dir.as_dvec3())
}

/// Smallest ray parameter `t` where `o + t d` meets the surface of revolution about Z through `profile` (z, r) from `z0`.
fn hit_profile(o: DVec3, d: DVec3, z0: f64, profile: &[(f64, f64)]) -> Option<f64> {
    let mut best: Option<f64> = None;
    for w in profile.windows(2) {
        let ((za, ra), (zb, rb)) = ((z0 + w[0].0, w[0].1), (z0 + w[1].0, w[1].1));
        if zb <= za {
            continue;
        }
        let k = (rb - ra) / (zb - za);
        // The radius along the ray is s + k dz t; the ray is on the surface where x² + y² equals its square.
        let s = ra + k * (o.z - za);
        let a = d.x * d.x + d.y * d.y - k * k * d.z * d.z;
        let b = 2.0 * (o.x * d.x + o.y * d.y - s * k * d.z);
        let c = o.x * o.x + o.y * o.y - s * s;
        let mut roots = [None, None];
        if a.abs() < 1e-12 {
            if b.abs() > 1e-12 {
                roots[0] = Some(-c / b);
            }
        } else {
            let disc = b * b - 4.0 * a * c;
            if disc >= 0.0 {
                let q = disc.sqrt();
                roots = [Some((-b - q) / (2.0 * a)), Some((-b + q) / (2.0 * a))];
            }
        }
        for t in roots.into_iter().flatten() {
            let z = o.z + t * d.z;
            let eps = 1e-9;
            if z >= za - eps && z <= zb + eps && best.is_none_or(|b| t < b) {
                best = Some(t);
            }
        }
    }
    best
}

/// The axial part surface under viewport pixel `at`: the part, the hit point and the ray parameter.
fn hit_axial(rocket: &Rocket, camera: &Camera, at: Point, size: Size) -> Option<(PartId, DVec3, f64)> {
    let (o, d) = ray(camera, at, size);
    let stations = rocket.stations();
    rocket
        .parts()
        .iter()
        .zip(&stations)
        .filter_map(|(part, &z0)| hit_profile(o, d, z0, &part.kind.profile()).map(|t| (part.id, o + d * t, t)))
        .min_by(|a, b| a.2.total_cmp(&b.2))
}

/// A radial part slid along the rocket (keeping `angle`) to the axis point nearest the cursor on screen, on whichever axial part is
/// there (the nearest end part beyond the ends). `None` looking straight down the axis or with no parts.
pub fn slide_target(rocket: &Rocket, camera: &Camera, at: Point, size: Size, kind: &RadialKind, angle: f64, step: Option<f64>) -> Option<SurfaceTarget> {
    slide_core(rocket, camera, at, size, kind, angle, step, 0)
}

/// [`slide_target`] for a group picked up from part `from`: one that came off a part of a pod slides along the pod copy nearest
/// the cursor instead.
pub fn slide_from(
    rocket: &Rocket,
    camera: &Camera,
    at: Point,
    size: Size,
    kind: &RadialKind,
    angle: f64,
    step: Option<f64>,
    from: PartId,
) -> Option<SurfaceTarget> {
    let Some(view) = PodView::of_part(rocket, from, camera) else {
        return slide_target(rocket, camera, at, size, kind, angle, step);
    };
    // The copy whose axis is nearest the cursor.
    let length = view.sub.parts().iter().map(|p| p.kind.length()).sum::<f64>();
    let copy = view
        .cameras
        .iter()
        .enumerate()
        .min_by(|a, b| {
            let d = |c: &Camera| c.project(Vec3::Z * (length / 2.0) as f32, size).distance(at);
            d(a.1).total_cmp(&d(b.1))
        })
        .map_or(0, |(i, _)| i);
    slide_core(&view.sub, &view.cameras[copy], at, size, kind, angle, step, copy)
}

fn slide_core(rocket: &Rocket, camera: &Camera, at: Point, size: Size, kind: &RadialKind, angle: f64, step: Option<f64>, copy: usize) -> Option<SurfaceTarget> {
    let z = axis_station(camera, at, size)?;
    let stations = rocket.stations();
    let index = stations[..stations.len() - 1].iter().rposition(|&s| s <= z).unwrap_or(0);
    let parent = rocket.parts().get(index)?.id;
    let offset = snapped_offset(rocket, parent, z - stations[index] - kind.extent() / 2.0, kind, step)?;
    Some(SurfaceTarget { parent, offset, angle, copy })
}

/// `t` moved so a radial part of `kind` sits flush with whichever end of its tube it is nearer: its fore edge on the tube's fore
/// end, or its aft edge on the aft end (Shift while placing or sliding).
pub fn flush(rocket: &Rocket, kind: &RadialKind, t: SurfaceTarget) -> SurfaceTarget {
    let Some(part) = rocket.part(t.parent) else { return t };
    let (length, extent) = (part.kind.length(), kind.extent());
    let offset = if t.offset + extent / 2.0 > length / 2.0 { (length - extent).max(0.0) } else { 0.0 };
    SurfaceTarget { offset: rocket.clamp_offset(t.parent, offset, kind).unwrap_or(t.offset), ..t }
}

/// How a radial part's position is rounded: the first copy's angle to a multiple of `angle` degrees (none if 0), and the
/// station of its fore edge to a multiple of `station` metres (none if `None`).
#[derive(Debug, Clone, Copy, Default)]
pub struct Snapping {
    pub angle: u8,
    pub station: Option<f64>,
}

/// Where a radial part of `kind` would go on the surface under `at`, with its centre under the cursor along the axis: on the
/// core, or (for anything but a pod) on a part of a pod, whichever is nearer the eye.
pub fn surface_target(rocket: &Rocket, camera: &Camera, at: Point, size: Size, kind: &RadialKind, snap: Snapping) -> Option<SurfaceTarget> {
    let core = surface_core(rocket, camera, at, size, kind, snap, 0);
    let pods = rocket.pods().filter(|_| !kind.is_pod()).filter_map(|pod| PodView::of_pod(rocket, pod, camera)).flat_map(|view| {
        view.cameras.iter().enumerate().filter_map(|(copy, cam)| surface_core(&view.sub, cam, at, size, kind, snap, copy)).collect::<Vec<_>>()
    });
    core.into_iter().chain(pods).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(target, _)| target)
}

fn surface_core(rocket: &Rocket, camera: &Camera, at: Point, size: Size, kind: &RadialKind, snap: Snapping, copy: usize) -> Option<(SurfaceTarget, f64)> {
    let (parent, point, t) = hit_axial(rocket, camera, at, size)?;
    let station = rocket.stations()[rocket.index_of(parent)?];
    let offset = snapped_offset(rocket, parent, point.z - station - kind.extent() / 2.0, kind, snap.station)?;
    let angle = point.x.atan2(point.y).rem_euclid(std::f64::consts::TAU);
    let angle = if snap.angle == 0 {
        angle
    } else {
        let step = f64::from(snap.angle).to_radians();
        ((angle / step).round() * step).rem_euclid(std::f64::consts::TAU)
    };
    let angle = rocket.rail_snapped(kind, angle);
    Some((SurfaceTarget { parent, offset, angle, copy }, t))
}

/// Where copy `instance` of `radial` stands.
pub fn placement(rocket: &Rocket, radial: &RadialPart, instance: usize) -> Option<Placement> {
    let angle = *radial.angles().get(instance)?;
    let cant = radial.effective(instance).cant as f32;
    Some(Placement { z0: rocket.radial_station(radial)? as f32, base: rocket.radial_base_radius(radial)? as f32, angle: angle as f32, cant })
}

/// `v` (a point when `point`, else a direction) turned back by a fin's cant, so a canted plate can be tested as if it were flat.
fn untilt(v: DVec3, at: Placement, point: bool) -> DVec3 {
    let (u, t) = radial::dirs(at.angle);
    let (u, t) = (u.as_dvec3(), t.as_dvec3());
    let (s, c) = f64::from(at.cant).sin_cos();
    let pivot = if point { DVec3::Z * f64::from(at.z0) } else { DVec3::ZERO };
    let rel = v - pivot;
    let (along, across) = (rel.z, rel.dot(t));
    pivot + u * rel.dot(u) + DVec3::Z * (along * c - across * s) + t * (across * c + along * s)
}

/// Distance of `p` inside the convex polygon `poly` (negative outside), as the least signed edge distance.
fn inside(poly: &[(f64, f64); 4], p: (f64, f64)) -> f64 {
    let area: f64 = (0..4).map(|i| poly[i].0 * poly[(i + 1) % 4].1 - poly[(i + 1) % 4].0 * poly[i].1).sum();
    let orient = area.signum();
    (0..4)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % 4]);
            let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(1e-12);
            orient * ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) / len
        })
        .fold(f64::INFINITY, f64::min)
}

/// Ray parameter where the ray meets one copy of a radial part, with `margin` metres of slack so thin parts can be hit.
fn hit_radial(o: DVec3, d: DVec3, kind: &RadialKind, at: Placement, margin: f64) -> Option<f64> {
    let (o, d) = if at.cant != 0.0 && kind.is_fin() { (untilt(o, at, true), untilt(d, at, false)) } else { (o, d) };
    let (u, t) = radial::dirs(at.angle);
    let (u, t) = (u.as_dvec3(), t.as_dvec3());
    let (z0, base) = (f64::from(at.z0), f64::from(at.base));
    match *kind {
        RadialKind::FinSet { .. } => {
            // The plate lies in the plane through the axis along `u`; meet it, then test the point against the outline.
            let outline = kind.fin_outline()?.map(|(z, h)| (z0 + z, base + h));
            let denom = d.dot(t);
            if denom.abs() < 1e-9 {
                return None;
            }
            let time = -o.dot(t) / denom;
            let p = o + d * time;
            (inside(&outline, (p.z, p.dot(u))) >= -margin).then_some(time)
        }
        RadialKind::LaunchLug { length, diameter } => {
            // A cylinder parallel to the axis through `centre`.
            let (centre, radius) = (u * (base + diameter / 2.0), diameter / 2.0 + margin);
            let (ox, oy) = (o.x - centre.x, o.y - centre.y);
            let (a, b, c) = (d.x * d.x + d.y * d.y, 2.0 * (ox * d.x + oy * d.y), ox * ox + oy * oy - radius * radius);
            let in_length = |time: f64| (z0 - margin..=z0 + length + margin).contains(&(o.z + d.z * time));
            if a < 1e-12 {
                // Looking along the axis: inside the circle, take the near end.
                return (c <= 0.0 && d.z.abs() > 1e-12).then_some((z0 - o.z) / d.z);
            }
            let disc = b * b - 4.0 * a * c;
            if disc < 0.0 {
                return None;
            }
            let q = disc.sqrt();
            [(-b - q) / (2.0 * a), (-b + q) / (2.0 * a)].into_iter().find(|&time| in_length(time))
        }
        RadialKind::RailButton { height, diameter } => {
            // A sphere around the middle of the button.
            let centre = u * (base + height / 2.0) + DVec3::Z * (z0 + diameter / 2.0);
            let radius = height.max(diameter) / 2.0 + margin;
            let l = centre - o;
            let along = l.dot(d);
            let miss = l.length_squared() - along * along;
            (miss <= radius * radius).then(|| along - (radius * radius - miss).sqrt())
        }
        RadialKind::EllipticalFin { .. } | RadialKind::FreeformFin { .. } => {
            let polygon: Vec<(f64, f64)> = kind.planform()?.into_iter().map(|(z, h)| (z0 + z, base + h)).collect();
            let denom = d.dot(t);
            if denom.abs() < 1e-9 {
                return None;
            }
            let time = -o.dot(t) / denom;
            let p = o + d * time;
            near_polygon(&polygon, (p.z, p.dot(u)), margin).then_some(time)
        }
        // A pod is picked through its parts (see `pick`).
        RadialKind::Pod { .. } => None,
    }
}

/// Whether `p` is inside the polygon (even-odd) or within `margin` of its outline.
fn near_polygon(poly: &[(f64, f64)], p: (f64, f64), margin: f64) -> bool {
    let n = poly.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        let (ab, ap) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
        let len2 = (ab.0 * ab.0 + ab.1 * ab.1).max(1e-18);
        let t = ((ap.0 * ab.0 + ap.1 * ab.1) / len2).clamp(0.0, 1.0);
        let foot = (a.0 + ab.0 * t, a.1 + ab.1 * t);
        if ((p.0 - foot.0).powi(2) + (p.1 - foot.1).powi(2)).sqrt() <= margin {
            return true;
        }
    }
    inside
}

/// The part under viewport pixel `at` (the one nearest the eye) of a view that shows no internal parts: a part of the core or
/// of a pod (a pod's parts are found through the pod's own frame). The shell hides what is inside it.
#[cfg(test)]
pub fn pick(rocket: &Rocket, camera: &Camera, at: Point, size: Size) -> Option<Pick> {
    pick_inside(rocket, camera, at, size, Inside::Hidden)
}

/// Which internal parts of the core the view shows, and so which a press can land on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Inside {
    /// Solid: the shell hides them.
    Hidden,
    /// Only this one (the selected internal part: the shell is ghosted around it in any view).
    Only(PartId),
    /// Cutaway and X-ray: all of them.
    All,
}

impl Inside {
    /// Whether internal part `id` can be picked.
    fn shows(self, id: PartId) -> bool {
        match self {
            Inside::Hidden => false,
            Inside::Only(only) => only == id,
            Inside::All => true,
        }
    }
}

/// [`pick`] where the view shows `inside`: an internal part is picked over the shell around it (a fin in front still wins) and over a
/// see-through coupler. Internal parts of pods are never picked.
pub fn pick_inside(rocket: &Rocket, camera: &Camera, at: Point, size: Size, inside: Inside) -> Option<Pick> {
    let core = pick_core(rocket, camera, at, size, inside);
    let pods = rocket
        .pods()
        .filter_map(|pod| PodView::of_pod(rocket, pod, camera))
        .flat_map(|view| view.cameras.iter().filter_map(|cam| pick_core(&view.sub, cam, at, size, Inside::Hidden)).collect::<Vec<_>>());
    core.into_iter().chain(pods).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(p, _)| p)
}

/// The nearest internal part of the own stack that `inside` shows under the ray, with its ray parameter: each as the solid it is drawn
/// as, grown by `margin` m. Couplers are see-through; stretches outside the rocket are exposed in every view; bulkhead hardware picks its part.
fn hit_internal(rocket: &Rocket, o: DVec3, d: DVec3, inside: Inside, margin: f64) -> Option<(PartId, f64)> {
    let length = rocket.length();
    let mut hits: Vec<(PartId, f64, bool)> = rocket
        .internals()
        .iter()
        .filter_map(|p| {
            let (z0, shape) = (rocket.part_station(p.id)?, mesh::internal_shape(rocket, p)?);
            let hit = if inside.shows(p.id) {
                hit_shape(o, d, z0, shape, margin)
            } else {
                exposed(p, z0, shape, length).into_iter().filter_map(|(z0, shape)| hit_shape(o, d, z0, shape, margin)).min_by(f64::total_cmp)
            };
            hit.map(|t| (p.id, t, p.kind.is_coupler()))
        })
        .collect();
    hits.extend(rocket.internals().iter().filter(|p| inside.shows(p.id)).filter_map(|p| Some((p.id, hit_hardware(rocket, p.id, o, d, margin)?, false))));
    // The sides of a cup are part of it, aft of the disc.
    let sides = rocket.internals().iter().filter(|p| inside.shows(p.id)).filter_map(|p| {
        let (at, shape) = mesh::cup_wall_shape(rocket, p)?;
        Some((p.id, hit_shape(o, d, rocket.part_station(p.id)? + at, shape, margin)?, false))
    });
    hits.extend(sides);
    let nearest = |skin: bool| hits.iter().filter(|h| h.2 == skin).min_by(|a, b| a.1.total_cmp(&b.1)).map(|&(id, t, _)| (id, t));
    nearest(false).or_else(|| nearest(true))
}

/// The nearest hit on the U-bolts and eyebolts of bulkhead or bay coupler `id`: each the cylinder its loop stands in, with its axis
/// where the mesh draws it (off the part's axis along +X by the piece's offset).
fn hit_hardware(rocket: &Rocket, id: PartId, o: DVec3, d: DVec3, margin: f64) -> Option<f64> {
    let z0 = rocket.part_station(id)?;
    let bolts = rocket.bulkhead_pieces(id).into_iter().chain(rocket.bay_pieces(id));
    bolts
        .filter(|q| matches!(q.kind, PieceKind::UBolt | PieceKind::Eyebolt))
        .filter_map(|q| {
            let (fore, aft) = (q.fore.min(q.aft), q.fore.max(q.aft));
            let shape = InternalShape::Tube { length: (aft - fore) as f32, outer: (q.diameter / 2.0) as f32, bore: 0.0 };
            hit_shape(o - DVec3::new(q.axis_offset, 0.0, 0.0), d, z0 + fore, shape, margin)
        })
        .min_by(f64::total_cmp)
}

/// The stretches of inner tube or coupler `part` (its fore face at station `z0`, drawn as `shape`) that lie outside a rocket `length`
/// long, each as its own fore station and shape: nothing of the airframe covers them. Empty for any other part.
fn exposed(part: &bowshock_model::InternalPart, z0: f64, shape: InternalShape, length: f64) -> Vec<(f64, InternalShape)> {
    let (InternalKind::InnerTube { .. } | InternalKind::Coupler { .. }, InternalShape::Tube { length: extent, outer, bore }) = (&part.kind, shape) else {
        return Vec::new();
    };
    let z1 = z0 + f64::from(extent);
    let mut out = Vec::new();
    if z1 > length {
        let from = z0.max(length);
        out.push((from, InternalShape::Tube { length: (z1 - from) as f32, outer, bore }));
    }
    if z0 < 0.0 {
        out.push((z0, InternalShape::Tube { length: (z1.min(0.0) - z0) as f32, outer, bore }));
    }
    out
}

/// Ray parameters `(enter, exit)` of the stretch where a ray along one axis (origin `o`, direction `d`) is within `lo..=hi`;
/// `None` when it never is.
fn slab(o: f64, d: f64, lo: f64, hi: f64) -> Option<(f64, f64)> {
    if d.abs() < 1e-12 {
        return (lo..=hi).contains(&o).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    let (a, b) = ((lo - o) / d, (hi - o) / d);
    Some((a.min(b), a.max(b)))
}

/// Ray parameters `(enter, exit)` of the stretch where `o + t d` is within `r` of the Z axis; `None` when it never is.
fn within(o: DVec3, d: DVec3, r: f64) -> Option<(f64, f64)> {
    let a = d.x * d.x + d.y * d.y;
    let c = o.x * o.x + o.y * o.y - r * r;
    if a < 1e-12 {
        return (c <= 0.0).then_some((f64::NEG_INFINITY, f64::INFINITY));
    }
    let b = 2.0 * (o.x * d.x + o.y * d.y);
    let disc = b * b - 4.0 * a * c;
    (disc >= 0.0).then(|| ((-b - disc.sqrt()) / (2.0 * a), (-b + disc.sqrt()) / (2.0 * a)))
}

/// Ray parameter where `o + t d` first enters solid `shape` standing with its fore face at station `z0`, grown by `margin` all
/// round: through its side or an end face (a bulkhead seen end-on), never through the hole down a tube.
fn hit_shape(o: DVec3, d: DVec3, z0: f64, shape: InternalShape, margin: f64) -> Option<f64> {
    let span = |length: f32| slab(o.z, d.z, z0 - margin, z0 + f64::from(length) + margin);
    match shape {
        InternalShape::Tube { length, outer, bore } => {
            let ((z_in, z_out), (r_in, r_out)) = (span(length)?, within(o, d, f64::from(outer) + margin)?);
            let (enter, exit) = (z_in.max(r_in), z_out.min(r_out));
            if enter > exit {
                return None;
            }
            // Coming in down the hole (looking into a ring end-on): the solid starts where the ray leaves the hole.
            let hole = f64::from(bore) - margin;
            match (hole > 0.0).then(|| within(o, d, hole)).flatten() {
                Some((h_in, h_out)) if h_in <= enter && enter < h_out => (h_out <= exit).then_some(h_out),
                _ => Some(enter),
            }
        }
        InternalShape::Box { length, half_w, half_h } => {
            let (w, h) = (f64::from(half_w) + margin, f64::from(half_h) + margin);
            let (x, y, z) = (slab(o.x, d.x, -w, w)?, slab(o.y, d.y, -h, h)?, span(length)?);
            let (enter, exit) = (x.0.max(y.0).max(z.0), x.1.min(y.1).min(z.1));
            (enter <= exit).then_some(enter)
        }
    }
}

/// The nearest part of `rocket`'s own stack (and what stands on or in it) under `at`, with its ray parameter.
fn pick_core(rocket: &Rocket, camera: &Camera, at: Point, size: Size, inside: Inside) -> Option<(Pick, f64)> {
    let (o, d) = ray(camera, at, size);
    // A few px of slack so a thin fin or small lug can be hit.
    let margin = 4.0 / f64::from(camera.scale);
    // An internal part that is shown is what the press is on, not the shell around it.
    let internal = hit_internal(rocket, o, d, inside, margin).map(|(id, t)| (Pick::Internal(id), t));
    let axial = if internal.is_some() { None } else { hit_axial(rocket, camera, at, size).map(|(id, _, t)| (Pick::Axial(id), t)) };
    let radials = rocket.radials().iter().flat_map(|r| {
        (0..r.angles().len()).filter_map(move |i| {
            let at = placement(rocket, r, i)?;
            hit_radial(o, d, &r.effective(i).kind, at, margin).map(|t| (Pick::Radial { id: r.id, instance: i }, t))
        })
    });
    // Radial parts are small and sit on the surface: prefer them when within a hair of the body's depth.
    let bias = margin;
    axial.into_iter().chain(internal).chain(radials.map(|(p, t)| (p, t - bias))).min_by(|a, b| a.1.total_cmp(&b.1))
}

/// The station of the point of the axis nearest viewport pixel `at` on screen; `None` when looking straight down the axis.
pub fn axis_station(camera: &Camera, at: Point, size: Size) -> Option<f64> {
    let origin = camera.project(Vec3::ZERO, size);
    let one_metre = camera.project(Vec3::Z, size) - origin;
    let n = one_metre.x * one_metre.x + one_metre.y * one_metre.y;
    (n >= 1e-6).then(|| f64::from(((at.x - origin.x) * one_metre.x + (at.y - origin.y) * one_metre.y) / n))
}

/// The convex hull of `points` (Andrew's monotone chain), anticlockwise.
fn hull(mut points: Vec<Point>) -> Vec<Point> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let cross = |o: Point, a: Point, b: Point| (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
    let mut chain: Vec<Point> = Vec::with_capacity(points.len() * 2);
    for pass in 0..2 {
        let start = chain.len();
        for &p in &points {
            while chain.len() >= start + 2 && cross(chain[chain.len() - 2], chain[chain.len() - 1], p) <= 0.0 {
                chain.pop();
            }
            chain.push(p);
        }
        chain.pop();
        if pass == 0 {
            points.reverse();
        }
    }
    chain
}

/// Distance (px) from `p` to the convex polygon `poly`: 0 inside.
fn distance_to_hull(poly: &[Point], p: Point) -> f32 {
    let mut inside = poly.len() >= 3;
    let mut best = f32::MAX;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let ab = b - a;
        let len2 = ab.x * ab.x + ab.y * ab.y;
        let t = if len2 > 0.0 { (((p.x - a.x) * ab.x + (p.y - a.y) * ab.y) / len2).clamp(0.0, 1.0) } else { 0.0 };
        best = best.min(p.distance(Point::new(a.x + ab.x * t, a.y + ab.y * t)));
        inside &= ab.x * (p.y - a.y) - ab.y * (p.x - a.x) >= 0.0;
    }
    if inside {
        0.0
    } else {
        best
    }
}

/// How far (px) `at` is from the surface of the stack holding `parent` (the core, or the nearest pod copy): 0 anywhere over the
/// stack. The silhouette is the convex hull of each part's projected profile.
pub fn stack_distance(rocket: &Rocket, camera: &Camera, at: Point, size: Size, parent: PartId) -> f32 {
    let of = |rocket: &Rocket, camera: &Camera| {
        let stations = rocket.stations();
        rocket
            .parts()
            .iter()
            .zip(&stations)
            .map(|(part, &z0)| distance_to_hull(&hull(profile_points(camera, size, z0, &part.kind)), at))
            .fold(f32::MAX, f32::min)
    };
    match PodView::of_part(rocket, parent, camera) {
        Some(view) => view.cameras.iter().map(|cam| of(&view.sub, cam)).fold(f32::MAX, f32::min),
        None => of(rocket, camera),
    }
}

/// Screen positions of `kind`'s profile sampled round the axis, its fore face at station `z0`.
fn profile_points(camera: &Camera, size: Size, z0: f64, kind: &PartKind) -> Vec<Point> {
    kind.profile()
        .into_iter()
        .flat_map(|(z, r)| {
            (0..ROUND).map(move |i| {
                let (s, c) = (std::f32::consts::TAU * i as f32 / ROUND as f32).sin_cos();
                Vec3::new(r as f32 * c, r as f32 * s, (z0 + z) as f32)
            })
        })
        .map(|p| camera.project(p, size))
        .collect()
}

/// The screen rectangle enclosing one copy of a radial part.
pub fn radial_bounds(camera: &Camera, size: Size, kind: &RadialKind, at: Placement) -> Rectangle {
    bounds_of(radial::outline_points(kind, at).into_iter().map(|p| camera.project(p, size)))
}

fn bounds_of(points: impl Iterator<Item = Point>) -> Rectangle {
    let (mut min, mut max) = (Point::new(f32::MAX, f32::MAX), Point::new(f32::MIN, f32::MIN));
    for p in points {
        (min.x, min.y, max.x, max.y) = (min.x.min(p.x), min.y.min(p.y), max.x.max(p.x), max.y.max(p.y));
    }
    Rectangle::new(min, Size::new(max.x - min.x, max.y - min.y))
}

/// The screen rectangle enclosing a part of `kind` whose fore face is at station `z0`.
pub fn screen_bounds(camera: &Camera, size: Size, z0: f64, kind: &PartKind) -> Rectangle {
    bounds_of(profile_points(camera, size, z0, kind).into_iter())
}

#[cfg(test)]
mod tests;
