//! Emits the internal parts and loaded motors of a rocket, laid out in the exploded view's side rows.

use bowshock_model::{Face, Hardware, InternalKind, InternalPart, MassRole, PartId, Rocket};
use glam::Vec3;

use super::bore::{drawn_extent, drawn_radii, parent_bore_radius, shift_across, tube_centres};
use super::build::Highlights;
use super::builder::{Builder, Section};
use super::discs::disc_solids;
use super::exploded::{exploded_rows, ExplodedItem};
use super::{system_slot, Leader, Marks, BOX_ASPECT, CORD_RADIUS, CORD_SWING, END_SET, INNER_SEGMENTS, INSET, SEGMENTS};
use crate::render::solids::{Sink, Tag, LAYER_CAP, LAYER_CORD, LAYER_FILL, LAYER_INTERNAL, LAYER_SKIN};

/// `(station, explode dz, owner)` of an axial part by id.
type StationOf<'a> = &'a dyn Fn(PartId) -> Option<(f64, f32, f32)>;

/// An internal part and where it stands, as drawn.
struct Placed<'a> {
    part: &'a InternalPart,
    parent_dz: f32,
    /// See [`GpuVertex::owner`](crate::render::solids::GpuVertex::owner): the parent's.
    owner: f32,
    z0: f32,
    ro: f32,
    len: f32,
    top: f32,
    bore: f32,
}

/// A motor loaded in a mount.
struct Loaded {
    mount: PartId,
    parent: PartId,
    parent_dz: f32,
    /// See [`GpuVertex::owner`](crate::render::solids::GpuVertex::owner): the mount's parent's.
    owner: f32,
    fore: f32,
    aft: f32,
    radius: f32,
    /// Where the motors stand across the axis: one at the middle for a lone tube, a cluster's pattern otherwise.
    centres: Vec<(f32, f32)>,
}

/// Every internal part and loaded motor is an exploded item, laid out together (see `exploded_rows`) before any is emitted, so
/// a part's row depends only on the rocket's geometry.
pub(super) fn emit(b: &mut Builder, rocket: &Rocket, marks: &Marks, rmax: f32, look: &Highlights, z_of: StationOf<'_>) {
    let placed: Vec<Placed> = rocket
        .internals()
        .iter()
        .filter_map(|part| {
            let ((parent_z, parent_dz, owner), (ro, ri)) = (z_of(part.parent)?, drawn_radii(rocket, part)?);
            let (len, top, bore) = drawn_extent(&part.kind, ro, ri);
            Some(Placed { part, parent_dz, owner, z0: (parent_z + part.offset) as f32, ro, len, top, bore })
        })
        .collect();
    let loaded = marks.motors.map_or_else(Vec::new, |db| loaded_motors(rocket, db, z_of));
    let items: Vec<ExplodedItem> = placed
        .iter()
        .map(|p| ExplodedItem {
            id: p.part.id,
            motor: false,
            parent: p.part.parent,
            z0: p.z0 + p.parent_dz,
            z1: p.z0 + p.len + p.parent_dz,
            r_out: p.top,
            r_in: p.bore,
        })
        .chain(loaded.iter().map(|m| ExplodedItem {
            id: m.mount,
            motor: true,
            parent: m.parent,
            z0: m.fore + m.parent_dz,
            z1: m.aft + m.parent_dz,
            r_out: m.radius,
            r_in: 0.0,
        }))
        .collect();
    let ys = exploded_rows(&items, rmax);

    for (p, &y) in placed.iter().zip(&ys) {
        let item = Item {
            part: p.part,
            state: look.state_of(p.part.id),
            sys: system_slot(p.part.kind.system()),
            explode: Vec3::new(0.0, y, p.parent_dz),
            owner: p.owner,
            z0: p.z0,
            len: p.len,
        };
        item.emit(b, rocket, p.ro, p.bore);
    }
    for (m, &y) in loaded.iter().zip(&ys[placed.len()..]) {
        emit_motor(b, m, y, look.state_of(m.mount));
    }
}

/// The loaded motors of the active configuration, each in its mount.
fn loaded_motors(rocket: &Rocket, db: &bowshock_motors::MotorDb, z_of: StationOf<'_>) -> Vec<Loaded> {
    let mut loaded = Vec::new();
    for slot in &rocket.active_configuration().motors {
        let (Some(motor_ref), Some(mount)) = (&slot.motor, rocket.internal(slot.mount)) else {
            continue;
        };
        let (Some(motor), Some((parent_z, parent_dz, owner)), InternalKind::InnerTube { length, overhang, thickness, .. }) =
            (bowshock_sim::from_model::find_motor(db, motor_ref), z_of(mount.parent), &mount.kind)
        else {
            continue;
        };
        // The mount's bore as drawn (the mount may be held inside a neck, see `parent_bore_radius`).
        let bore = drawn_radii(rocket, mount).map_or(0.0, |(ro, _)| 2.0 * f64::from((ro - *thickness as f32).max(0.0)));
        let radius = (motor.diameter.min(if bore > 0.0 { bore } else { motor.diameter }) / 2.0) as f32;
        let aft = (parent_z + mount.offset + length + overhang) as f32;
        let centres = tube_centres(rocket, mount);
        loaded.push(Loaded { mount: mount.id, parent: mount.parent, parent_dz, owner, fore: aft - motor.length as f32, aft, radius, centres });
    }
    loaded
}

/// The case of a loaded motor in its mount, in the exploded row `y`.
fn emit_motor(b: &mut Builder, m: &Loaded, y: f32, state: f32) {
    let Loaded { parent_dz, owner, fore, aft, radius, .. } = *m;
    let explode = Vec3::new(0.0, y, parent_dz);
    b.inner.tag = Some(Tag { state, material: 0.0, system: 2.0, layer: LAYER_INTERNAL, explode, owner });
    b.caps.tag = Some(Tag { state, material: 0.0, system: 2.0, layer: LAYER_FILL, explode, owner });
    // The case sits a hair inside the bore, set back from both ends, so it shares no surface with the mount or its rings.
    tubes_at(&mut b.inner, &m.centres, (radius - INSET, 0.0), (fore + END_SET, aft - END_SET));
    if let [_] = m.centres[..] {
        b.cap_section(Section::Cylinder(radius), fore, aft, 2.0, state);
    } else {
        for &c in &m.centres {
            b.cap_offset_tube(c, radius, 0.0, fore, aft, 2.0, state);
        }
    }
    b.leaders.push(Leader {
        origin: Vec3::new(0.0, 0.0, (fore + aft) / 2.0),
        offset: explode,
        radius,
        #[cfg(test)]
        half_length: (aft - fore) / 2.0,
    });
}

/// A tube `(outer, inner)` from `z0` to `z1` at each of `centres` across the axis.
fn tubes_at(s: &mut Sink, centres: &[(f32, f32)], (outer, inner): (f32, f32), (z0, z1): (f32, f32)) {
    for &c in centres {
        let from = s.vertices.len();
        s.tube(outer, inner, z0, z1, INNER_SEGMENTS);
        shift_across(&mut s.vertices[from..], c);
    }
}

/// One internal part as it is emitted: its look, its place in the exploded view and where it stands.
struct Item<'a> {
    part: &'a InternalPart,
    state: f32,
    sys: f32,
    explode: Vec3,
    owner: f32,
    z0: f32,
    len: f32,
}

impl Item<'_> {
    fn emit(&self, b: &mut Builder, rocket: &Rocket, ro: f32, bore: f32) {
        let Item { part, z0, len, .. } = *self;
        match &part.kind {
            InternalKind::InnerTube { .. } => self.inner_tube(b, rocket, ro, bore),
            InternalKind::Bulkhead(disc) => self.bulkhead(b, rocket, disc, ro, bore),
            InternalKind::Coupler { .. } => self.coupler(b, rocket, ro, bore),
            InternalKind::Parachute { .. } | InternalKind::Streamer { .. } => self.cylinder(b, ro),
            InternalKind::ShockCord { .. } => {
                let amp = ro * CORD_SWING;
                self.put(
                    b,
                    LAYER_CORD,
                    ro,
                    &|s| {
                        const ZIGS: usize = 16;
                        let pt = |i: usize| Vec3::new(0.0, if i.is_multiple_of(2) { -amp } else { amp }, z0 + len * i as f32 / ZIGS as f32);
                        for i in 0..ZIGS {
                            s.segment(pt(i), pt(i + 1), CORD_RADIUS);
                        }
                    },
                    None,
                );
            }
            InternalKind::MassComponent { role, .. } => match role {
                MassRole::Altimeter | MassRole::Battery | MassRole::Tracker => {
                    let (hw, hh) = (ro, ro * BOX_ASPECT);
                    self.put(b, LAYER_INTERNAL, hh, &|s| s.cuboid(hw, hh, z0, z0 + len), Some((Section::Box { half_w: hw, half_h: hh }, z0, z0 + len)));
                }
                _ => self.cylinder(b, ro),
            },
            InternalKind::EjectionCharge { .. } => {
                // A short canister (its diameter already capped to the bore by `drawn_radii`) with a thin wire stub off its aft end.
                let stub = ro * 0.2;
                self.put(
                    b,
                    LAYER_INTERNAL,
                    ro,
                    &|s| {
                        s.tube(ro, 0.0, z0, z0 + len, INNER_SEGMENTS);
                        s.segment(Vec3::new(0.0, 0.0, z0 + len), Vec3::new(0.0, 0.0, z0 + len + stub), CORD_RADIUS);
                    },
                    Some((Section::Cylinder(ro), z0, z0 + len)),
                );
            }
        }
    }

    /// Emits the solid with `fill` and its cutaway caps from `section`, bounds it and adds its leader of `radius`. A skin (a coupler)
    /// goes with the airframe's surfaces, drawn last and see-through in X-ray; every other part with the internal solids.
    fn put(&self, b: &mut Builder, layer: f32, radius: f32, fill: &dyn Fn(&mut Sink), section: Option<(Section, f32, f32)>) {
        let Item { part, state, sys, explode, owner, z0, len } = *self;
        b.caps.tag = Some(Tag { state, material: 0.0, system: sys, layer: LAYER_CAP, explode, owner });
        let start = b.marks();
        let sink = if layer == LAYER_SKIN { &mut b.outer } else { &mut b.inner };
        sink.tag = Some(Tag { state, material: 0.0, system: sys, layer, explode, owner });
        fill(sink);
        if let Some((section, a, c)) = section {
            b.cap_section(section, a, c, sys, state);
        }
        b.bound(Some(part.id), start, explode);
        b.leaders.push(Leader {
            origin: Vec3::new(0.0, 0.0, z0 + len / 2.0),
            offset: explode,
            radius,
            #[cfg(test)]
            half_length: len / 2.0,
        });
    }

    /// A plain solid cylinder of radius `ro` along the part's length.
    fn cylinder(&self, b: &mut Builder, ro: f32) {
        let (z0, len) = (self.z0, self.len);
        self.put(b, LAYER_INTERNAL, ro, &|s| s.tube(ro, 0.0, z0, z0 + len, INNER_SEGMENTS), Some((Section::Cylinder(ro), z0, z0 + len)));
    }

    /// Tags the cap and internal sinks for the extras (closures, rods, hardware) that stand with the part, then emits them with
    /// `solids` and bounds them with the part (selection and the leaders follow the part).
    fn extras(&self, b: &mut Builder, solids: impl FnOnce(&mut Builder)) {
        let Item { part, state, sys, explode, owner, .. } = *self;
        b.caps.tag = Some(Tag { state, material: 0.0, system: sys, layer: LAYER_CAP, explode, owner });
        b.inner.tag = Some(Tag { state, material: 0.0, system: sys, layer: LAYER_INTERNAL, explode, owner });
        let start = b.marks();
        solids(b);
        b.bound(Some(part.id), start, explode);
    }

    fn inner_tube(&self, b: &mut Builder, rocket: &Rocket, ro: f32, bore: f32) {
        let (z0, z1) = (self.z0, self.z0 + self.len);
        // A cluster is one tube at each of its centres; the cutaway caps of a tube off the axis are cut by its own chord.
        let centres = tube_centres(rocket, self.part);
        let section = (centres.len() == 1).then_some((Section::Tube { outer: ro, inner: bore }, z0, z1));
        let reach = centres.iter().map(|c| c.0.hypot(c.1)).fold(0.0, f32::max) + ro;
        self.put(b, LAYER_INTERNAL, reach, &|s| tubes_at(s, &centres, (ro, bore), (z0, z1)), section);
        if centres.len() > 1 {
            for &c in &centres {
                b.cap_offset_tube(c, ro, bore, z0, z1, self.sys, self.state);
            }
        }
    }

    fn bulkhead(&self, b: &mut Builder, rocket: &Rocket, disc: &bowshock_model::Bulkhead, ro: f32, ri: f32) {
        let (part, z0, t) = (self.part, self.z0, self.len);
        // The face against its cap is set off the cap's back face.
        let step = rocket.bulkhead_step(part.id);
        let (f0, f1) = match step.map(|s| s.outward) {
            Some(Face::Fore) => (z0 + END_SET, z0 + t),
            Some(Face::Aft) => (z0, z0 + t - END_SET),
            None => (z0, z0 + t),
        };
        // A clustered tube through it: a hole at each tube's centre.
        let holes: Vec<(f32, f32)> = rocket.ring_holes(part.id).into_iter().map(|(x, y)| (x as f32, y as f32)).collect();
        if ri > 0.0 && holes.len() > 1 {
            self.put(b, LAYER_INTERNAL, ro, &|s| s.perforated(ro - INSET, &holes, ri - INSET, f0, f1, INNER_SEGMENTS), None);
            b.cap_perforated(ro, (&holes, ri), (f0, f1), self.sys, self.state);
        } else if ri > 0.0 {
            self.put(
                b,
                LAYER_INTERNAL,
                ro,
                &|s| s.tube(ro - INSET, ri + INSET, f0, f1, INNER_SEGMENTS),
                Some((Section::Tube { outer: ro, inner: ri }, f0, f1)),
            );
        } else {
            self.put(b, LAYER_INTERNAL, ro, &|s| s.tube(ro, 0.0, f0, f1, INNER_SEGMENTS), Some((Section::Cylinder(ro), f0, f1)));
        }
        // Its cap and hardware stand with the internal solids, bounded with the disc.
        if step.is_some() || disc.disc.hardware != Hardware::None || rocket.bulkhead_cup(part.id).is_some() {
            let bore = parent_bore_radius(rocket, part);
            self.extras(b, |b| disc_solids(b, rocket, part.id, z0, (bore, ro), self.sys, self.state));
        }
    }

    fn coupler(&self, b: &mut Builder, rocket: &Rocket, ro: f32, ri: f32) {
        // Part of the body: a shell like the tubes it joins (its wall, its bore, its end faces), cut away in Cutaway and
        // see-through in X-ray.
        let (z0, l) = (self.z0, self.len);
        let (outer, inner) = (ro - INSET, ri + INSET);
        self.put(
            b,
            LAYER_SKIN,
            ro,
            &|s| {
                s.revolve(&[(z0, outer), (z0 + l, outer)], SEGMENTS, Some((z0, z0 + l)));
                if inner > 0.0 {
                    let wall = s.tag;
                    s.tag = wall.map(|t| Tag { material: 2.0, ..t });
                    s.revolve(&[(z0 + l, inner), (z0, inner)], SEGMENTS, None);
                    s.tag = wall;
                }
                s.annulus(inner.max(0.0), outer, z0 + END_SET, false, SEGMENTS, None);
                s.annulus(inner.max(0.0), outer, z0 + l - END_SET, true, SEGMENTS, None);
            },
            Some((Section::Tube { outer: ro, inner: ri }, z0, z0 + l)),
        );
        // A bay's closures, rods and hardware stand with the internal solids, bounded with the coupler.
        if self.part.kind.bay().is_some() {
            self.extras(b, |b| disc_solids(b, rocket, self.part.id, z0, (ro - INSET, ri), self.sys, self.state));
        }
    }
}
