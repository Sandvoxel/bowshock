//! The model mesh: everything the viewport draws of a [`Rocket`] as one triangle list, grouped into draw ranges.
//!
//! The airframe is a surface of revolution per part; internal parts (inner tubes, rings, bulkheads, couplers,
//! packed recovery gear, shock cord, avionics) and the loaded motors of the active configuration are tubes, cylinders and boxes
//! inside it; fins of every planform, lugs and buttons stand on the outside. Each vertex carries its part's system, layer and
//! its offset in the exploded view, so the view modes (solid, cutaway, X-ray, exploded) are decided in the shader and a mode
//! change never rebuilds the mesh. The mesh does depend on the [`Cut`] (the cap faces of the cutaway are real geometry).

use std::f32::consts::PI;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use bowshock_model::{
    hardware_wire, AssemblyDef, Face, InternalKind, InternalPart, MassRole, Part, PartId, PartKind, PieceKind, RadialKind, RadialPart, Rocket, System,
    CHARGE_LENGTH,
};
use bowshock_motors::MotorDb;
use glam::{Vec2, Vec3};

use super::held::{self, Origin};
use super::radial::{self, Placement};
use super::scene::{GHOST, HOVERED, NORMAL, SELECTED};
use super::solids::{GpuVertex, Sink, Tag, LAYER_CAP, LAYER_CORD, LAYER_FILL, LAYER_INTERNAL, LAYER_RADIAL, LAYER_SHELL, LAYER_SKIN};

/// Segments around the axis of the airframe's surfaces.
const SEGMENTS: usize = 64;
/// Segments around the axis of internal parts.
const INNER_SEGMENTS: usize = 32;
/// How far (metres) an internal part is held inside the surface it sits against (the bore it fills, the ring it passes
/// through), so no two surfaces share a cylinder and z-fight.
const INSET: f32 = 0.0002;
/// The thinnest wall (metres) a shell is drawn with: a tube stored with no wall would have its bore in its skin.
const MIN_WALL: f32 = 0.0005;
/// How far (metres) a part's end faces are set inside its ends, so the faces of stacked parts and of whatever sits flush
/// with an end never share a plane.
const END_SET: f32 = 0.00015;
/// Half-height of an avionics, battery or tracker box, as a fraction of its half-width (the part's drawn radius).
const BOX_ASPECT: f32 = 0.6;
/// How far the packed shock cord's zigzag swings either side of the axis, as a fraction of the part's drawn radius.
const CORD_SWING: f32 = 0.7;
/// Radius (metres) of the shock cord's strands.
const CORD_RADIUS: f32 = 0.0015;
/// Facets of the half-round of a U-bolt's loop and of half an eyebolt's eye.
const LOOP_FACETS: usize = 24;
/// Facets around the wire of a U-bolt or an eyebolt.
const WIRE_SIDES: usize = 12;

/// The part of the cutaway that is removed: a wedge about the axis, `span` wide, centred on direction `centre` in the XY plane
/// (an angle from +X towards +Y). The default is the left half, which faces the home view and the side-on profile: the cut
/// plane shows the internals in section and the far half-shell stands behind them, lit pale like the design kit's InsideViews.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    /// Direction of the middle of the removed wedge, radians.
    pub centre: f32,
    /// Width of the removed wedge, radians (half cut is `pi`).
    pub span: f32,
}

impl Default for Cut {
    fn default() -> Self {
        Cut { centre: PI, span: PI }
    }
}

impl Cut {
    /// Smallest and largest wedge the handle can make.
    pub const SPAN_RANGE: (f32, f32) = (PI / 6.0, PI * 1.75);

    /// The two directions bounding the wedge (low edge, high edge), radians.
    pub fn edges(self) -> [f32; 2] {
        [self.centre - self.span / 2.0, self.centre + self.span / 2.0]
    }

    /// Whether the point `xy` (off the axis) is in the removed wedge (the shader's test, for the tests).
    #[cfg(test)]
    pub fn removes(self, xy: Vec2) -> bool {
        let n = xy.normalize_or_zero();
        n != Vec2::ZERO && n.dot(Vec2::new(self.centre.cos(), self.centre.sin())) > (self.span / 2.0).cos()
    }
}

/// What to draw besides the rocket as it is.
#[derive(Debug, Clone, Copy, Default)]
pub struct Marks<'a> {
    /// A part shown inserted at this node index, later parts shifted aft by its length.
    pub ghost: Option<Ghost<'a>>,
    /// A radial part shown placed on an axial part.
    pub ghost_radial: Option<GhostRadial<'a>>,
    /// A part shown inserted at this node of a pod's stack: `(pod, ghost)`.
    pub ghost_pod: Option<(PartId, Ghost<'a>)>,
    /// A carried part held in the air, clear of every target: drawn at the cursor in the ghost state, never part of the rocket (not
    /// listed in `parts`, not pickable, outside the bounds). See [`Free`].
    pub free: Option<Free<'a>>,
    /// Parts drawn in the ghost state whatever else they are (what a ghost carries).
    pub ghosted: &'a [PartId],
    /// Axial, radial or internal part under the cursor.
    pub hovered: Option<PartId>,
    /// Axial, radial or internal part selected.
    pub selected: Option<PartId>,
    /// The other parts of a multi-selection (drawn selected like `selected`).
    pub also_selected: &'a [PartId],
    /// The motor database: with it the motors of the active configuration are drawn in their mounts.
    pub motors: Option<&'a MotorDb>,
    /// The cutaway wedge.
    pub cut: Cut,
    /// The part that was just dropped or edited: `(part, outline strength 0..1, height above its place in metres)`. See
    /// [`crate::flash`].
    pub flash: Option<(PartId, f32, f32)>,
}

/// A part shown inserted into a stack.
#[derive(Debug, Clone, Copy)]
pub struct Ghost<'a> {
    /// The attach node index.
    pub index: usize,
    /// The part as it would be inserted (matched to its neighbours).
    pub kind: &'a PartKind,
    /// What was picked up with it, if it came from the rocket: it is drawn too, where a drop would put it.
    pub carried: Option<Carried<'a>>,
}

/// A part picked up from the rocket with its radial and internal parts, and the rocket as it was before the drag (for the motors).
#[derive(Debug, Clone, Copy)]
pub struct Carried<'a> {
    pub origin: &'a Origin,
    pub base: Option<&'a Rocket>,
}

/// A carried part held in the air.
#[derive(Debug, Clone, Copy)]
pub struct Free<'a> {
    pub what: FreeKind<'a>,
    /// World position of the part's fore face on its axis (an axial part), or of the fore face of the stand-in tube (a radial or
    /// internal one: its fore end, at the axis through the free pose).
    pub at: Vec3,
}

/// What is held in the air.
#[derive(Debug, Clone, Copy)]
pub enum FreeKind<'a> {
    /// An axial part, with what it carries when it was picked up off the rocket (a part from the bin has the placeholder origin
    /// [`held::bin_origin`] and carries nothing).
    Axial(Carried<'a>),
    /// A radial group: `count` copies of `kind` round an axis, the first at `angle`, on a body of radius `radius`.
    Radial { kind: &'a RadialKind, count: u8, angle: f64, radius: f64 },
    /// An internal part inside a body whose bore is `bore` wide.
    Internal { kind: &'a InternalKind, bore: f64 },
    /// A whole assembly: every member, on its stand-in host for a surface or internal one.
    Instance(&'a AssemblyDef),
}

/// A radial part being dragged onto the rocket: every copy is drawn as a ghost.
#[derive(Debug, Clone, Copy)]
pub struct GhostRadial<'a> {
    pub kind: &'a RadialKind,
    pub parent: PartId,
    pub offset: f64,
    pub angle: f64,
    pub count: u8,
}

/// World bounds of one part and how far it moves in the fully exploded view.
#[derive(Debug, Clone, Copy)]
pub struct PartBox {
    pub id: PartId,
    pub min: Vec3,
    pub max: Vec3,
    /// Offset at full explosion (the first copy's, for a radial group).
    pub explode: Vec3,
}

/// A dashed line in the exploded view joining an internal part to its station: from `origin + (0, 0, offset.z * t)` on the axis
/// down to `origin + offset * t + (0, radius, 0)`, `t` being the explosion (0 to 1).
#[derive(Debug, Clone, Copy)]
pub struct Leader {
    pub origin: Vec3,
    pub offset: Vec3,
    pub radius: f32,
    /// Half the part's length along the axis (the part spans `origin.z ± half_length` before it moves).
    #[cfg(test)]
    pub half_length: f32,
}

/// The triangle list in three draw ranges: `inner` (internal solids), `caps` (cutaway faces) and `outer` (airframe, fins).
#[derive(Debug)]
pub struct Mesh {
    pub id: u64,
    pub vertices: Vec<GpuVertex>,
    /// Internal parts, drawn first (opaque).
    pub inner: Range<u32>,
    /// Cutaway cap faces (drawn in Cutaway only).
    pub caps: Range<u32>,
    /// Airframe and radial parts, drawn last (alpha-blended in X-ray).
    pub outer: Range<u32>,
    pub min: Vec3,
    pub max: Vec3,
    pub parts: Vec<PartBox>,
    pub leaders: Vec<Leader>,
}

static NEXT_MESH_ID: AtomicU64 = AtomicU64::new(1);

/// The shape of an internal part's cross-section, for cutting it open.
#[derive(Debug, Clone, Copy)]
enum Section {
    Tube { outer: f32, inner: f32 },
    Cylinder(f32),
    Box { half_w: f32, half_h: f32 },
}

impl Section {
    /// Radial extent `(from, to)` of the section along the unit direction `e` in the cut plane.
    fn range(self, e: Vec2) -> (f32, f32) {
        match self {
            Section::Tube { outer, inner } => (inner.min(outer).max(0.0), outer),
            Section::Cylinder(r) => (0.0, r),
            Section::Box { half_w, half_h } => (0.0, (half_w / e.x.abs().max(1e-6)).min(half_h / e.y.abs().max(1e-6))),
        }
    }
}

/// Accumulates the three sinks, the per-part bounds and the leaders.
struct Builder {
    inner: Sink,
    caps: Sink,
    outer: Sink,
    parts: Vec<PartBox>,
    leaders: Vec<Leader>,
    cut: Cut,
    /// The part that settles into place and how far above it still is (metres, along +Y).
    lift: Option<(PartId, f32)>,
}

impl Builder {
    fn bound(&mut self, id: Option<PartId>, from: (usize, usize, usize), explode: Vec3) {
        let Some(id) = id else {
            return;
        };
        // A part that was just released settles from above its place: lift what it just emitted.
        if let Some((_, lift)) = self.lift.filter(|&(lifted, _)| lifted == id) {
            for v in self.inner.vertices[from.0..].iter_mut().chain(&mut self.outer.vertices[from.1..]).chain(&mut self.caps.vertices[from.2..]) {
                v.position[1] += lift;
            }
        }
        let (mut min, mut max) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for v in self.inner.vertices[from.0..].iter().chain(&self.outer.vertices[from.1..]) {
            let p = Vec3::from(v.position);
            min = min.min(p);
            max = max.max(p);
        }
        if min.x > max.x {
            return;
        }
        match self.parts.iter_mut().find(|b| b.id == id) {
            Some(b) => {
                b.min = b.min.min(min);
                b.max = b.max.max(max);
            }
            None => self.parts.push(PartBox { id, min, max, explode }),
        }
    }

    fn marks(&self) -> (usize, usize, usize) {
        (self.inner.vertices.len(), self.outer.vertices.len(), self.caps.vertices.len())
    }

    /// Cap faces of a prism along Z (`z0` to `z1`) with cross-section `section` at both edges of the removed wedge.
    fn cap_section(&mut self, section: Section, z0: f32, z1: f32, system: f32, state: f32) {
        let structure = system == 0.0;
        self.caps.tag = Some(Tag {
            state,
            material: 0.0,
            system,
            layer: if structure { LAYER_CAP } else { LAYER_FILL },
            explode: self.caps.tag.map_or(Vec3::ZERO, |t| t.explode),
            owner: self.caps.tag.map_or(0.0, |t| t.owner),
        });
        for (e, n) in self.cap_planes() {
            let (t0, t1) = section.range(e);
            if t1 - t0 < 1e-6 {
                continue;
            }
            let p = |z: f32, t: f32| Vec3::new(e.x * t, e.y * t, z);
            self.caps.fan(&[p(z0, t0), p(z1, t0), p(z1, t1), p(z0, t1)], n.extend(0.0));
        }
    }

    /// Cap faces of a tube along Z (`z0` to `z1`) whose axis stands at `centre` across the rocket's axis, where the cutaway's two half-planes (which
    /// both contain the rocket's axis) cross its wall: the chord of the tube's wall on each side of the cut, or of the whole disc when it has no bore.
    /// What lies behind the axis of a half-plane is not in it.
    fn cap_offset_tube(&mut self, centre: (f32, f32), outer: f32, inner: f32, z0: f32, z1: f32, system: f32, state: f32) {
        let structure = system == 0.0;
        self.caps.tag = Some(Tag {
            state,
            material: 0.0,
            system,
            layer: if structure { LAYER_CAP } else { LAYER_FILL },
            explode: self.caps.tag.map_or(Vec3::ZERO, |t| t.explode),
            owner: self.caps.tag.map_or(0.0, |t| t.owner),
        });
        let c = Vec2::new(centre.0, centre.1);
        for (e, n) in self.cap_planes() {
            // Along the half-plane (distance `t` from the axis) the tube is cut at `along` plus or minus the half-chord of each circle.
            let (along, across) = (c.dot(e), c.dot(n));
            let half = |r: f32| (r * r - across * across).max(0.0).sqrt();
            let (wo, wi) = (if across.abs() < outer { half(outer) } else { continue }, if inner > 0.0 && across.abs() < inner { half(inner) } else { 0.0 });
            let spans = if wi > 0.0 { vec![(along - wo, along - wi), (along + wi, along + wo)] } else { vec![(along - wo, along + wo)] };
            let p = |z: f32, t: f32| Vec3::new(e.x * t, e.y * t, z);
            for (t0, t1) in spans {
                let (t0, t1) = (t0.max(0.0), t1.max(0.0));
                if t1 - t0 < 1e-6 {
                    continue;
                }
                self.caps.fan(&[p(z0, t0), p(z1, t0), p(z1, t1), p(z0, t1)], n.extend(0.0));
            }
        }
    }

    /// Cap faces of a disc of radius `outer` on the rocket's axis, from `z0` to `z1`, with a round hole of radius `inner` at each of `centres`, where the
    /// cutaway's two half-planes cross it: the chord of the disc on each side of the cut less the chords of the holes.
    fn cap_perforated(&mut self, outer: f32, (centres, inner): (&[(f32, f32)], f32), (z0, z1): (f32, f32), system: f32, state: f32) {
        let structure = system == 0.0;
        self.caps.tag = Some(Tag {
            state,
            material: 0.0,
            system,
            layer: if structure { LAYER_CAP } else { LAYER_FILL },
            explode: self.caps.tag.map_or(Vec3::ZERO, |t| t.explode),
            owner: self.caps.tag.map_or(0.0, |t| t.owner),
        });
        for (e, n) in self.cap_planes() {
            // Along the half-plane the disc is cut from the axis out to `outer`; each hole takes its chord out of that.
            let mut gaps: Vec<(f32, f32)> = centres
                .iter()
                .filter_map(|&(x, y)| {
                    let c = Vec2::new(x, y);
                    let (along, across) = (c.dot(e), c.dot(n));
                    (across.abs() < inner).then(|| {
                        let half = (inner * inner - across * across).sqrt();
                        (along - half, along + half)
                    })
                })
                .collect();
            gaps.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut spans = Vec::new();
            let mut at = 0.0_f32;
            for (g0, g1) in gaps {
                if g0 > at {
                    spans.push((at, g0.min(outer)));
                }
                at = at.max(g1);
            }
            spans.push((at, outer));
            let p = |z: f32, t: f32| Vec3::new(e.x * t, e.y * t, z);
            for (t0, t1) in spans {
                if t1 - t0 >= 1e-6 {
                    self.caps.fan(&[p(z0, t0), p(z1, t0), p(z1, t1), p(z0, t1)], n.extend(0.0));
                }
            }
        }
    }

    /// Cap faces of a shell part: the wall between its outer and inner profile.
    fn cap_shell(&mut self, profile: &[(f32, f32)], inner: &[f32], state: f32) {
        let (explode, owner) = self.caps.tag.map_or((Vec3::ZERO, 0.0), |t| (t.explode, t.owner));
        self.caps.tag = Some(Tag { state, material: 0.0, system: 0.0, layer: LAYER_CAP, explode, owner });
        for (e, n) in self.cap_planes() {
            let p = |z: f32, t: f32| Vec3::new(e.x * t, e.y * t, z);
            for i in 0..profile.len().saturating_sub(1) {
                let ((za, ra), (zb, rb)) = (profile[i], profile[i + 1]);
                if ra <= 0.0 && rb <= 0.0 {
                    continue;
                }
                let (ia, ib) = (inner[i].min(ra).max(0.0), inner[i + 1].min(rb).max(0.0));
                self.caps.fan(&[p(za, ia), p(zb, ib), p(zb, rb), p(za, ra)], n.extend(0.0));
            }
        }
    }

    /// The two half-planes bounding the wedge: the unit direction in the XY plane and the normal facing into the wedge.
    fn cap_planes(&self) -> [(Vec2, Vec2); 2] {
        let [lo, hi] = self.cut.edges();
        let dir = |a: f32| Vec2::new(a.cos(), a.sin());
        let (e0, e1) = (dir(lo), dir(hi));
        [(e0, Vec2::new(-e0.y, e0.x)), (e1, Vec2::new(e1.y, -e1.x))]
    }
}

/// Emits the solids of bay coupler or bulkhead `id` beside the part's own body (see [`Rocket::bay_pieces`] and
/// [`Rocket::bulkhead_pieces`]): a bay's end discs as bulkheads (the plug at the bore, the cap at the coupler's outer diameter) and a
/// bulkhead's cap, a cup's sides (an annulus aft of its disc, as tall as the cup is deep), rods as thin cylinders at their circle and
/// angle, and the hardware as thin wire in the YZ plane on its face (a U-bolt's two legs and half-round loop, an eyebolt's shaft and
/// ring), off the axis on a ring; a cup's reaches through the disc and on aft into the mount, as far as it takes room there. `z0` is the part's fore face, `outer`
/// the radius a cap may fill and `bore` the one a bay's plug may, as drawn. A bulkhead's own disc is drawn by the caller. Tags are
/// set by the caller; the cutaway caps the discs.
fn disc_solids(b: &mut Builder, rocket: &Rocket, id: PartId, z0: f32, (outer, bore): (f32, f32), system: f32, state: f32) {
    let bay = rocket.bay(id).is_some();
    let pieces = if bay { rocket.bay_pieces(id) } else { rocket.bulkhead_pieces(id) };
    let disc = pieces.iter().find(|p| p.kind == PieceKind::Disc);
    let wire = disc.map_or(0.0, |p| hardware_wire(p.diameter) as f32);
    // The shaft or legs sink a wire diameter into the closure; a cup's go through the disc and on into the mount.
    let sink = match disc {
        Some(d) if rocket.cup_intrusion(id) > 0.0 => (d.length() + rocket.cup_intrusion(id)) as f32,
        _ => wire,
    };
    for piece in pieces {
        let (fore, aft) = (z0 + piece.fore as f32, z0 + piece.aft as f32);
        match piece.kind {
            PieceKind::Disc | PieceKind::Cap if piece.kind == PieceKind::Disc && !bay => {}
            PieceKind::Disc | PieceKind::Cap => {
                let limit = if piece.kind == PieceKind::Disc { bore } else { outer };
                let r = (piece.diameter as f32 / 2.0).min(limit);
                let hole = (piece.inner as f32 / 2.0).min(r);
                // The plug's inside face is set off the cap's back face, which lies in the coupler's end plane.
                let (fore, aft) = match (piece.kind, piece.side) {
                    (PieceKind::Disc, Some(Face::Fore)) => (fore + END_SET, aft),
                    (PieceKind::Disc, _) => (fore, aft - END_SET),
                    _ => (fore, aft),
                };
                if piece.holes > 1 && !bay {
                    // A clustered tube through a bulkhead's cap: a hole at each tube's centre.
                    let holes: Vec<(f32, f32)> = rocket.ring_holes(id).into_iter().map(|(x, y)| (x as f32, y as f32)).collect();
                    let hole = (hole - INSET).max(0.0);
                    b.inner.perforated(r, &holes, hole, fore, aft, INNER_SEGMENTS);
                    b.cap_perforated(r, (&holes, hole), (fore, aft), system, state);
                    continue;
                }
                b.inner.tube(r, hole, fore, aft, INNER_SEGMENTS);
                let section = if hole > 0.0 { Section::Tube { outer: r, inner: hole } } else { Section::Cylinder(r) };
                b.cap_section(section, fore, aft, system, state);
            }
            PieceKind::Wall => {
                // Inside the bore it is drawn in and against the mount it fills in to, as a ring's face is (see the disc's own).
                let r = (piece.diameter as f32 / 2.0).min(bore);
                let hole = (piece.inner as f32 / 2.0).min(r);
                let fore = fore + END_SET;
                b.inner.tube(r - INSET, hole + INSET, fore, aft, INNER_SEGMENTS);
                b.cap_section(Section::Tube { outer: r, inner: hole }, fore, aft, system, state);
            }
            PieceKind::Rod => {
                let (s, c) = (piece.angle as f32).sin_cos();
                let at = |z: f32| Vec3::new(c, s, 0.0) * piece.axis_offset as f32 + Vec3::Z * z;
                b.inner.segment(at(fore), at(aft), piece.diameter as f32 / 2.0);
            }
            PieceKind::UBolt | PieceKind::Eyebolt => {
                // The piece spans from the disc's outer face out to the loop's tip; which end is the face tells the way out.
                let out = if piece.side == Some(Face::Fore) { -1.0 } else { 1.0 };
                let face = if out < 0.0 { aft } else { fore };
                hardware(&mut b.inner, piece.kind, (face, out), (wire, (aft - fore).abs(), piece.diameter as f32, sink), piece.axis_offset as f32);
            }
        }
    }
}

/// A U-bolt or eyebolt on the face at `face.0`, reaching out along `face.1` (+1 aft, -1 fore), of wire diameter `dims.0`, `dims.1`
/// out and `dims.2` wide, its legs or shaft `dims.3` sunk into the closure, its axis `lift` off the part's along +X. Both lie in the plane of the axis and Y: the loop is `width` wide
/// outside, so its centre line stands half of `width - wire` either side of its axis, and its tip is `stand` out.
fn hardware(s: &mut Sink, kind: PieceKind, (face, out): (f32, f32), (wire, stand, width, sink): (f32, f32, f32, f32), lift: f32) {
    let r = wire / 2.0;
    let half = (width - wire) / 2.0;
    let at = |y: f32, z: f32| Vec3::new(lift, y, face + out * z);
    let sink = -sink;
    match kind {
        PieceKind::UBolt => {
            // One wire: up one leg, over the half-round, down the other.
            let centre = (stand - r - half).max(0.0);
            let mut path = vec![at(-half, sink), at(-half, centre)];
            path.extend((1..LOOP_FACETS).map(|i| {
                let t = PI * (1.0 - i as f32 / LOOP_FACETS as f32);
                at(half * t.cos(), centre + half * t.sin())
            }));
            path.extend([at(half, centre), at(half, sink)]);
            s.wire(&path, r, WIRE_SIDES, false);
        }
        _ => {
            // A shaft, and the eye as a torus on its end.
            let centre = stand / 2.0;
            s.wire(&[at(0.0, sink), at(0.0, centre - half)], r, WIRE_SIDES, false);
            let ring: Vec<Vec3> = (0..2 * LOOP_FACETS)
                .map(|i| {
                    let t = std::f32::consts::TAU * i as f32 / (2 * LOOP_FACETS) as f32;
                    at(half * t.sin(), centre - half * t.cos())
                })
                .collect();
            s.wire(&ring, r, WIRE_SIDES, true);
        }
    }
}

/// One item of the exploded view's side rows: an internal part or a loaded motor, as the layout sees it.
#[derive(Debug, Clone, Copy)]
pub struct ExplodedItem {
    /// The part's id (a motor carries its mount's id).
    pub id: PartId,
    /// Whether this is the loaded motor of mount `id` rather than the part itself.
    pub motor: bool,
    /// The airframe part it sits in; only items of one parent nest.
    pub parent: PartId,
    /// Axial span in rocket coordinates, including the parent's own exploded shift.
    pub z0: f32,
    pub z1: f32,
    pub r_out: f32,
    /// Bore radius (0 for solids).
    pub r_in: f32,
}

/// Axial clearance (metres) kept between neighbours on one sub-row.
const ROW_Z_GAP: f32 = 0.008;
/// Tolerance when asking whether a part fits in another's bore.
const NEST_TOL: f32 = 1e-6;

/// The lateral offset `y` (negative = below the rocket) of each item in the exploded view, in the order given. A pure function
/// of the items' geometry and ids.
///
/// Items are banded by nesting depth (how long a chain of parts, each inside the bore of the one above, contains it), the
/// shallowest nearest the rocket; inside a band they are packed first-fit by `z0` into sub-rows of axially disjoint items
/// (`ROW_Z_GAP` apart). Sub-rows are stacked outwards, each as tall as its widest item, `max(12 mm, rmax / 4)` apart, the first
/// one `rmax + 30 mm` below the axis.
pub fn exploded_rows(items: &[ExplodedItem], rmax: f32) -> Vec<f32> {
    let n = items.len();
    let overlap = |a: &ExplodedItem, b: &ExplodedItem| a.z0 < b.z1 && b.z0 < a.z1;
    let contains =
        |a: &ExplodedItem, b: &ExplodedItem| a.parent == b.parent && a.r_in > 0.0 && b.r_out < a.r_out && b.r_out <= a.r_in + NEST_TOL && overlap(a, b);
    // Containers are strictly wider, so visiting widest first sees every container before what it holds.
    let mut by_width: Vec<usize> = (0..n).collect();
    by_width.sort_by(|&a, &b| items[b].r_out.total_cmp(&items[a].r_out).then(a.cmp(&b)));
    let mut depth = vec![0usize; n];
    for (k, &b) in by_width.iter().enumerate() {
        depth[b] = by_width[..k].iter().filter(|&&a| contains(&items[a], &items[b])).map(|&a| depth[a] + 1).max().unwrap_or(0);
    }

    let mut rows: Vec<Vec<usize>> = Vec::new();
    for d in 0..=depth.iter().copied().max().unwrap_or(0) {
        let mut band: Vec<usize> = (0..n).filter(|&i| depth[i] == d).collect();
        band.sort_by(|&a, &b| items[a].z0.total_cmp(&items[b].z0).then(items[a].id.cmp(&items[b].id)).then(items[a].motor.cmp(&items[b].motor)));
        let first = rows.len();
        for i in band {
            let it = &items[i];
            let fits = |row: &Vec<usize>| row.iter().all(|&j| it.z0 >= items[j].z1 + ROW_Z_GAP || items[j].z0 >= it.z1 + ROW_Z_GAP);
            match rows[first..].iter().position(fits) {
                Some(r) => rows[first + r].push(i),
                None => rows.push(vec![i]),
            }
        }
    }

    let gap = (0.25 * rmax).max(0.012);
    let mut edge = rmax + 0.03;
    let mut y = vec![0.0; n];
    for row in &rows {
        let height = row.iter().map(|&i| 2.0 * items[i].r_out).fold(0.0f32, f32::max);
        for &i in row {
            y[i] = -(edge + height / 2.0);
        }
        edge += height + gap;
    }
    y
}

/// The radii `(outer, inner)` internal part `part` of `rocket` is drawn with: its resolved ones, held a hair inside the bore
/// it sits in (see [`parent_bore_radius`]). `None` if it is not an internal part of `rocket`.
fn drawn_radii(rocket: &Rocket, part: &InternalPart) -> Option<(f32, f32)> {
    let res = rocket.resolved(part.id)?;
    let (od, id_) = (res.outer_diameter as f32, res.inner_diameter as f32);
    // Drawn a hair inside the parent's bore as it is drawn: a part as wide as the bore (a body tube that is its own motor mount,
    // a coupler) would share the shell's surface and flicker against it.
    let ro = (od / 2.0).min(parent_bore_radius(rocket, part));
    Some((ro, (id_ / 2.0).min(ro)))
}

/// Where the tubes of internal part `part` stand across the rocket's axis, `(x, y)` in metres: the middle for a lone tube, the centres of a cluster's
/// pattern otherwise ([`MotorCluster::offsets`](bowshock_model::MotorCluster::offsets)).
fn tube_centres(rocket: &Rocket, part: &InternalPart) -> Vec<(f32, f32)> {
    match (part.cluster_of(), rocket.resolved(part.id)) {
        (Some(c), Some(res)) => c.offsets(res.outer_diameter).into_iter().map(|(x, y)| (x as f32, y as f32)).collect(),
        _ => vec![(0.0, 0.0)],
    }
}

/// Moves vertices `by` across the axis.
fn shift_across(vertices: &mut [GpuVertex], by: (f32, f32)) {
    for v in vertices {
        v.position[0] += by.0;
        v.position[1] += by.1;
    }
}

/// The radius of the bore (metres) of airframe part `p` at `z` from its fore face: its outer radius less the wall as drawn.
fn bore_radius(p: &Part, z: f64) -> f32 {
    p.kind.radius_at(z) as f32 - (p.thickness as f32).max(MIN_WALL)
}

/// The radius internal part `part` may fill: the bore of the airframe part it sits in where it starts, held a hair inside. An inner
/// tube is one cylinder through everything it reaches, so it is held inside the narrowest bore along it ([`narrowest_bore_along`]): a
/// motor mount hanging out of the back of its tube into a boattail, or up into the nose cone, would otherwise stand through the skin of
/// the narrower part. (A coupler joins two sections by design; it is sized to the tube it is in.)
fn parent_bore_radius(rocket: &Rocket, part: &InternalPart) -> f32 {
    let start = rocket.part(part.parent).map_or(f32::INFINITY, |p| bore_radius(p, part.offset));
    let bore = if matches!(part.kind, InternalKind::InnerTube { .. }) { start.min(narrowest_bore_along(rocket, part)) } else { start };
    (bore - INSET).max(0.0)
}

/// Least stretch (metres) of a body part that internal part must lie in for the part to be in it: one that merely ends at a joint is
/// not in the part beyond it.
const IN_BORE: f64 = 1e-6;

/// The narrowest bore radius of the body parts along the stretch internal part `part` spans, counting only the stretch in each; infinite
/// where it spans none (it sits on a part of a pod, which has no station here) or lies outside the rocket.
fn narrowest_bore_along(rocket: &Rocket, part: &InternalPart) -> f32 {
    let (mut station, mut fore) = (0.0, None);
    for p in rocket.parts() {
        if p.id == part.parent {
            fore = Some(station);
            break;
        }
        station += p.kind.length();
    }
    let Some(fore) = fore else { return f32::INFINITY };
    let (from, to) = (fore + part.offset, fore + part.offset + part.kind.extent());
    let (mut narrowest, mut a) = (f32::INFINITY, 0.0);
    for p in rocket.parts() {
        let b = a + p.kind.length();
        let (lo, hi) = (from.max(a), to.min(b));
        // A body part's bore only narrows or widens one way along it, so its narrowest is at one end of the stretch in it.
        if hi - lo > IN_BORE {
            narrowest = narrowest.min(bore_radius(p, lo - a)).min(bore_radius(p, hi - a));
        }
        a = b;
    }
    narrowest
}

/// What an internal part is drawn as: `(length along the axis, outer radius of the drawn body, bore radius)`; `ro`/`ri` are its
/// resolved outer and inner radii.
fn drawn_extent(kind: &InternalKind, ro: f32, ri: f32) -> (f32, f32, f32) {
    match kind {
        InternalKind::InnerTube { thickness, length, .. } => (*length as f32, ro, (ro - *thickness as f32).max(0.0)),
        InternalKind::Bulkhead(b) => (b.disc.thickness as f32, ro, ri),
        InternalKind::Coupler { length, .. } => (*length as f32, ro, ri),
        InternalKind::Parachute { packed_length, .. } | InternalKind::ShockCord { packed_length, .. } => (*packed_length as f32, ro, 0.0),
        InternalKind::EjectionCharge { .. } => (CHARGE_LENGTH as f32, ro, 0.0),
        InternalKind::Streamer { width, .. } => (*width as f32, ro, 0.0),
        InternalKind::MassComponent { role, length, .. } => match role {
            MassRole::Altimeter | MassRole::Battery | MassRole::Tracker => (*length as f32, ro * BOX_ASPECT, 0.0),
            _ => (*length as f32, ro, 0.0),
        },
    }
}

/// The solid an internal part fills as it is drawn, in its own frame (its fore face at `z = 0`, on the axis), for picking it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InternalShape {
    /// A tube `length` long of radius `outer` with a hole of radius `bore` down it (0: a solid cylinder). The packed shock cord
    /// is the cylinder its zigzag swings in.
    Tube { length: f32, outer: f32, bore: f32 },
    /// A box `length` long, `half_w` either side of the axis along X and `half_h` along Y (avionics, batteries, trackers).
    Box { length: f32, half_w: f32, half_h: f32 },
}

/// The solid internal part `part` of `rocket` fills as it is drawn. An inner tube counts as solid: a loaded motor down its bore
/// is drawn as part of it. `None` if it is not an internal part of `rocket`.
pub fn internal_shape(rocket: &Rocket, part: &InternalPart) -> Option<InternalShape> {
    let (ro, ri) = drawn_radii(rocket, part)?;
    let (length, top, bore) = drawn_extent(&part.kind, ro, ri);
    Some(match part.kind {
        InternalKind::ShockCord { .. } => InternalShape::Tube { length, outer: ro * CORD_SWING + CORD_RADIUS, bore: 0.0 },
        InternalKind::MassComponent { role: MassRole::Altimeter | MassRole::Battery | MassRole::Tracker, .. } => {
            InternalShape::Box { length, half_w: ro, half_h: top }
        }
        // A cluster is picked as the cylinder that holds all its tubes.
        InternalKind::InnerTube { .. } => {
            InternalShape::Tube { length, outer: tube_centres(rocket, part).iter().map(|c| c.0.hypot(c.1)).fold(0.0, f32::max) + top, bore: 0.0 }
        }
        _ => InternalShape::Tube { length, outer: top, bore },
    })
}

/// The sides of cup `part` as the solid they are drawn, for picking it: how far aft of the part's fore face they start, and the
/// ring they fill. `None` if `part` is not a cup.
pub fn cup_wall_shape(rocket: &Rocket, part: &InternalPart) -> Option<(f64, InternalShape)> {
    let (cup, InternalKind::Bulkhead(b)) = (rocket.bulkhead_cup(part.id)?, &part.kind) else { return None };
    let (ro, _) = drawn_radii(rocket, part)?;
    Some((b.disc.thickness, InternalShape::Tube { length: cup.depth as f32, outer: ro, bore: (cup.mount_diameter as f32 / 2.0).min(ro) }))
}

impl Mesh {
    /// The rocket as a mesh, each part at its station (world z, metres). See [`Marks`] for the ghost, hover and selection and
    /// the motors and cutaway. A ghost that carries what it was picked up with is that part landed on the rocket (as a drop would
    /// land it) with all of it drawn in the ghost state; one pulled free is its own small rocket drawn at the cursor.
    pub fn from_rocket(rocket: &Rocket, marks: Marks) -> Mesh {
        let landed = marks.ghost.and_then(|g| {
            let carried = g.carried?;
            let mut landed = rocket.clone();
            held::land_carried(&mut landed, g.index.min(rocket.parts().len()), &carried.origin.part.kind, carried.origin, carried.base)?;
            Some((landed, held::carried_ids(carried.origin)))
        });
        let mut mesh = match &landed {
            Some((landed, ids)) => {
                let ghosted = [marks.ghosted, ids.as_slice()].concat();
                Mesh::build(landed, Marks { ghost: None, ghosted: &ghosted, ..marks })
            }
            None => Mesh::build(rocket, marks),
        };
        if let Some(free) = marks.free {
            if let Some(part) = Mesh::free_part(&free.what, marks.motors, marks.cut) {
                mesh.append(part, free.at);
            }
        }
        mesh
    }

    /// A held part as a mesh of its own, at the origin (its fore end on the axis at `z = 0`), only what is drawn in the ghost
    /// state: the part and what it carries, without the stand-in tube a radial or internal part is built on. `None` when the
    /// stand-in cannot be made.
    pub fn free_part(what: &FreeKind, motors: Option<&MotorDb>, cut: Cut) -> Option<Mesh> {
        let (sub, ids, radial) = match *what {
            FreeKind::Axial(c) => (held::free_rocket(c.origin, c.base), held::carried_ids(c.origin), None),
            FreeKind::Radial { kind, count, angle, radius } => {
                let (sub, tube) = held::stand_in_tube(radius, kind.extent())?;
                (sub, Vec::new(), Some(GhostRadial { kind, parent: tube, offset: 0.0, angle, count }))
            }
            FreeKind::Internal { kind, bore } => {
                let (sub, id) = held::stand_in_internal(kind, bore)?;
                (sub, vec![id], None)
            }
            FreeKind::Instance(def) => (def.to_rocket(), held::instance_ids(def), None),
        };
        Some(Mesh::build(&sub, Marks { ghosted: &ids, ghost_radial: radial, motors, cut, ..Marks::default() }))
    }

    /// Adds the ghost-state vertices of `other` to the mesh, moved by `shift`: its parts and leaders are not listed (a free ghost
    /// is not pickable) and the bounds stay the rocket's.
    pub fn append(&mut self, other: Mesh, shift: Vec3) {
        let theirs = [&other.inner, &other.caps, &other.outer];
        let ghosts: usize = theirs.iter().map(|r| other.vertices[r.start as usize..r.end as usize].iter().filter(|v| v.state == GHOST).count()).sum();
        let mut vertices = Vec::with_capacity(self.vertices.len() + ghosts);
        let mut ranges = Vec::with_capacity(3);
        for (mine, theirs) in [(&self.inner, theirs[0]), (&self.caps, theirs[1]), (&self.outer, theirs[2])] {
            let start = vertices.len() as u32;
            vertices.extend_from_slice(&self.vertices[mine.start as usize..mine.end as usize]);
            vertices.extend(other.vertices[theirs.start as usize..theirs.end as usize].iter().filter(|v| v.state == GHOST).map(|v| {
                let mut v = *v;
                v.position = (Vec3::from(v.position) + shift).to_array();
                v
            }));
            ranges.push(start..vertices.len() as u32);
        }
        self.vertices = vertices;
        let mut ranges = ranges.into_iter();
        (self.inner, self.caps, self.outer) = (ranges.next().unwrap_or(0..0), ranges.next().unwrap_or(0..0), ranges.next().unwrap_or(0..0));
    }

    fn build(rocket: &Rocket, marks: Marks) -> Mesh {
        let hovered: Vec<PartId> = match marks.hovered {
            Some(h) => match rocket.instance_of(h) {
                Some(instance) => rocket.members(instance.id),
                None => vec![h],
            },
            None => Vec::new(),
        };
        let state_of = |id: PartId| {
            if marks.ghosted.contains(&id) {
                return GHOST;
            }
            let selected = marks.selected == Some(id) || marks.also_selected.contains(&id);
            match marks.flash {
                // The flash: 4 + strength, or 6 + strength on a selected part (which keeps its full outline).
                Some((flashed, level, _)) if flashed == id => (if selected { 6.0 } else { 4.0 }) + level,
                _ if selected => SELECTED,
                _ if hovered.contains(&id) => HOVERED,
                _ => NORMAL,
            }
        };
        let mut stack: Vec<(Option<PartId>, &PartKind, f32)> = rocket.parts().iter().map(|p| (Some(p.id), &p.kind, state_of(p.id))).collect();
        if let Some(Ghost { index, kind, .. }) = marks.ghost {
            stack.insert(index.min(stack.len()), (None, kind, GHOST));
        }

        let n = stack.len();
        let rmax = stack.iter().map(|(_, k, _)| k.fore_diameter().max(k.aft_diameter()) as f32 / 2.0).fold(0.0f32, f32::max);
        // Exploded view: sections spread along the axis, centred on the middle of the stack.
        let gap = (rmax * 0.7).max(0.02);
        let dz = |i: usize| (i as f32 - (n as f32 - 1.0) / 2.0) * gap;

        let mut b = Builder {
            inner: Sink::default(),
            caps: Sink::default(),
            outer: Sink::default(),
            parts: Vec::new(),
            leaders: Vec::new(),
            cut: marks.cut,
            lift: marks.flash.map(|(id, _, lift)| (id, lift)).filter(|&(_, lift)| lift > 0.0),
        };
        // (id, station, explode dz, index in the stack: the owner of everything on and in it) of each axial part as drawn (a
        // ghost shifts the parts behind it).
        let mut axial: Vec<(PartId, f64, f32, f32)> = Vec::new();
        let mut z = 0.0f64;
        for (i, (id, kind, state)) in stack.iter().enumerate() {
            let explode = Vec3::new(0.0, 0.0, dz(i));
            let z0 = z as f32;
            let z1 = z0 + kind.length() as f32;
            let owner = i as f32;
            let tag = Tag { state: *state, material: 0.0, system: 0.0, layer: LAYER_SHELL, explode, owner };
            b.outer.tag = Some(tag);
            b.caps.tag = Some(tag);
            let start = b.marks();
            let profile: Vec<(f32, f32)> = kind.profile().iter().map(|&(pz, r)| (z0 + pz as f32, r as f32)).collect();
            // The wall as built (a ghost has the default wall of its stock): hollow unless the wall reaches the axis. A wall of
            // nothing (an imported tube with no thickness) is drawn `MIN_WALL` thick, or its bore would lie in its skin.
            let wall =
                (id.and_then(|id| rocket.part(id)).map_or_else(|| kind.default_material().material().default_wall, |p| p.thickness) as f32).max(MIN_WALL);
            let inner: Vec<f32> = profile.iter().map(|&(_, r)| (r - wall).max(0.0)).collect();
            let hollow = inner.iter().any(|&r| r > 0.0);
            b.outer.revolve(&profile, SEGMENTS, Some((z0, z1)));
            if hollow {
                // The bore: the inner surface faces the axis (material 2 marks it for the shader).
                let bore: Vec<(f32, f32)> = profile.iter().zip(&inner).map(|(&(z, _), &r)| (z, r)).rev().collect();
                b.outer.tag = Some(Tag { material: 2.0, ..tag });
                b.outer.revolve(&bore, SEGMENTS, None);
                b.outer.tag = Some(tag);
            }
            // End faces are annuli of the real wall (discs only for solid parts), set a hair inside the part so the stacked
            // parts' faces and whatever sits flush with an end (rings, mount, motor) never share a plane.
            let (first, last) = (profile[0], profile[profile.len() - 1]);
            let (fore_in, aft_in) = (inner[0], inner[inner.len() - 1]);
            if first.1 > 0.0 {
                b.outer.annulus(fore_in, first.1, z0 + END_SET, false, SEGMENTS, None);
            }
            if last.1 > 0.0 {
                b.outer.annulus(aft_in, last.1, z1 - END_SET, true, SEGMENTS, None);
            }
            if let Some(id) = id {
                if rocket.part(*id).is_some() {
                    b.cap_shell(&profile, &inner, *state);
                    // Shoulders: tubes of the part's material reaching into the neighbouring airframe, seen with the shell
                    // cut away or see-through.
                    for aft in [false, true] {
                        let (Some(s), Some(d)) = (rocket.shoulder(*id, aft).filter(|s| s.is_some()), rocket.shoulder_diameter(*id, aft)) else {
                            continue;
                        };
                        let (ro, len) = (d as f32 / 2.0, s.length as f32);
                        let ri = (ro - s.thickness as f32).max(0.0);
                        // Set a hair inside the tube it enters, whose bore is now drawn.
                        let ro = ro - INSET;
                        let (za, zb) = if aft { (z1, z1 + len) } else { (z0 - len, z0) };
                        b.inner.tag = Some(Tag { state: *state, material: 0.0, system: 0.0, layer: LAYER_INTERNAL, explode, owner });
                        b.inner.tube(ro, ri, za, zb, INNER_SEGMENTS);
                        b.cap_section(Section::Tube { outer: ro, inner: ri }, za, zb, 0.0, *state);
                    }
                }
                axial.push((*id, z, explode.z, owner));
            }
            b.bound(*id, start, explode);
            z += kind.length();
        }
        let z_of = |id: PartId| axial.iter().find(|(a, ..)| *a == id).map(|&(_, z, dz, owner)| (z, dz, owner));

        // Radial parts.
        let place = |b: &mut Builder, radial: &RadialPart, state: f32| {
            let (Some((parent_z, parent_dz, owner)), Some(base)) = (z_of(radial.parent), rocket.radial_base_radius(radial)) else {
                return;
            };
            let pull = if radial.kind.is_fin() { radial.kind.fin_span().unwrap_or(0.04) as f32 * 0.6 } else { 0.03 };
            for (index, angle) in radial.angles().into_iter().enumerate() {
                // Each copy stands as it is: the group's values with its own overrides (a canted fin B) on top.
                let own = radial.effective(index);
                let (u, _) = radial::dirs(angle as f32);
                let explode = Vec3::Z * parent_dz + u * pull;
                b.outer.tag = Some(Tag { state, material: 1.0, system: 1.0, layer: LAYER_RADIAL, explode, owner });
                let at = Placement { z0: (parent_z + radial.offset) as f32, base: base as f32, angle: angle as f32, cant: own.cant as f32 };
                let start = b.marks();
                match &own.kind {
                    RadialKind::EllipticalFin { thickness, .. } | RadialKind::FreeformFin { thickness, .. } => {
                        let outline: Vec<(f32, f32)> = own.kind.planform().unwrap_or_default().iter().map(|&(pz, h)| (pz as f32, h as f32)).collect();
                        b.outer.plate(&outline, at.z0, at.base, at.angle, at.cant, *thickness as f32);
                    }
                    kind => {
                        let mut tmp = Vec::new();
                        radial::emit(&mut tmp, kind, at, state);
                        b.outer.adopt(&tmp);
                    }
                }
                // A through-the-wall tab: the root plate carried on down through the wall (hidden by the shell in Solid; the
                // cutaway and X-ray show it reaching the mount).
                if let (Some(tab), Some(thickness)) = (radial.tab.filter(|_| own.kind.is_fin()), own.kind.thickness()) {
                    let (fore, aft) = (tab.position as f32, (tab.position + tab.length) as f32);
                    let depth = (tab.height as f32).min(at.base);
                    b.outer.plate(&[(fore, 0.0), (aft, 0.0), (aft, -depth), (fore, -depth)], at.z0, at.base, at.angle, at.cant, thickness as f32);
                }
                if radial.fillet_radius > 0.0 && own.kind.is_fin() {
                    b.outer.fillet(
                        at.z0,
                        own.kind.extent() as f32,
                        at.base,
                        at.angle,
                        at.cant,
                        own.kind.thickness().unwrap_or(0.0) as f32,
                        radial.fillet_radius as f32,
                        radial.fillet_shape == bowshock_model::FilletShape::Curved,
                    );
                }
                b.bound(Some(radial.id), start, explode);
            }
        };
        for radial in rocket.radials() {
            place(&mut b, radial, state_of(radial.id));
        }
        if let Some(g) = marks.ghost_radial {
            let offset = rocket.clamp_offset(g.parent, g.offset, g.kind).unwrap_or(0.0);
            place(&mut b, &RadialPart::new(PartId::MAX, g.kind.clone(), g.parent, offset, g.angle, g.count), GHOST);
        }
        // Pods: each copy of each pod is the pod's own mesh carried to its place (see `pods`).
        super::pods::append(&mut b.outer.vertices, &mut b.parts, rocket, &marks, &z_of);

        // Internal parts and loaded motors: every one is an exploded item, laid out together (see `exploded_rows`) before any is
        // emitted, so a part's row depends only on the rocket's geometry.
        struct Placed<'a> {
            part: &'a bowshock_model::InternalPart,
            parent_dz: f32,
            /// See [`GpuVertex::owner`]: the parent's.
            owner: f32,
            z0: f32,
            ro: f32,
            ri: f32,
            len: f32,
            top: f32,
            inner: f32,
        }
        let placed: Vec<Placed> = rocket
            .internals()
            .iter()
            .filter_map(|part| {
                let ((parent_z, parent_dz, owner), (ro, ri)) = (z_of(part.parent)?, drawn_radii(rocket, part)?);
                let z0 = (parent_z + part.offset) as f32;
                let (len, top, hollow) = drawn_extent(&part.kind, ro, ri);
                Some(Placed { part, parent_dz, owner, z0, ro, ri, len, top, inner: hollow })
            })
            .collect();
        struct Loaded {
            mount: PartId,
            parent: PartId,
            parent_dz: f32,
            /// See [`GpuVertex::owner`]: the mount's parent's.
            owner: f32,
            fore: f32,
            aft: f32,
            radius: f32,
            /// Where the motors stand across the axis: one at the middle for a lone tube, a cluster's pattern otherwise.
            centres: Vec<(f32, f32)>,
        }
        let mut loaded: Vec<Loaded> = Vec::new();
        if let Some(db) = marks.motors {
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
        }
        let items: Vec<ExplodedItem> = placed
            .iter()
            .map(|p| ExplodedItem {
                id: p.part.id,
                motor: false,
                parent: p.part.parent,
                z0: p.z0 + p.parent_dz,
                z1: p.z0 + p.len + p.parent_dz,
                r_out: p.top,
                r_in: p.inner,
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
            let Placed { part, parent_dz, owner, z0, ro, ri, len, .. } = *p;
            let state = state_of(part.id);
            let sys = system_slot(part.kind.system());
            // Skin (a coupler) goes with the airframe's surfaces, drawn last and see-through in X-ray; every other internal part
            // with the internal solids.
            let put = |b: &mut Builder, layer: f32, radius: f32, f: &dyn Fn(&mut Sink), section: Option<(Section, f32, f32)>| {
                let explode = Vec3::new(0.0, y, parent_dz);
                b.caps.tag = Some(Tag { state, material: 0.0, system: sys, layer: LAYER_CAP, explode, owner });
                let start = b.marks();
                let sink = if layer == LAYER_SKIN { &mut b.outer } else { &mut b.inner };
                sink.tag = Some(Tag { state, material: 0.0, system: sys, layer, explode, owner });
                f(sink);
                if let Some((section, a, c)) = section {
                    b.cap_section(section, a, c, sys, state);
                }
                b.bound(Some(part.id), start, explode);
                let mid = z0 + len / 2.0;
                b.leaders.push(Leader {
                    origin: Vec3::new(0.0, 0.0, mid),
                    offset: explode,
                    radius,
                    #[cfg(test)]
                    half_length: len / 2.0,
                });
            };
            match &part.kind {
                InternalKind::InnerTube { thickness, length, .. } => {
                    let wall = *thickness as f32;
                    let l = *length as f32;
                    let ri_t = (ro - wall).max(0.0);
                    // A cluster is one tube at each of its centres; the cutaway caps of a tube off the axis are cut by its own chord.
                    let centres = tube_centres(rocket, part);
                    let section = (centres.len() == 1).then_some((Section::Tube { outer: ro, inner: ri_t }, z0, z0 + l));
                    put(
                        &mut b,
                        LAYER_INTERNAL,
                        centres.iter().map(|c| c.0.hypot(c.1)).fold(0.0, f32::max) + ro,
                        &|s| {
                            for &c in &centres {
                                let from = s.vertices.len();
                                s.tube(ro, ri_t, z0, z0 + l, INNER_SEGMENTS);
                                shift_across(&mut s.vertices[from..], c);
                            }
                        },
                        section,
                    );
                    if centres.len() > 1 {
                        for &c in &centres {
                            b.cap_offset_tube(c, ro, ri_t, z0, z0 + l, sys, state);
                        }
                    }
                }
                InternalKind::Bulkhead(disc) => {
                    let t = disc.disc.thickness as f32;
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
                        put(&mut b, LAYER_INTERNAL, ro, &|s| s.perforated(ro - INSET, &holes, ri - INSET, f0, f1, INNER_SEGMENTS), None);
                        b.cap_perforated(ro, (&holes, ri), (f0, f1), sys, state);
                    } else if ri > 0.0 {
                        put(
                            &mut b,
                            LAYER_INTERNAL,
                            ro,
                            &|s| s.tube(ro - INSET, ri + INSET, f0, f1, INNER_SEGMENTS),
                            Some((Section::Tube { outer: ro, inner: ri }, f0, f1)),
                        );
                    } else {
                        put(&mut b, LAYER_INTERNAL, ro, &|s| s.tube(ro, 0.0, f0, f1, INNER_SEGMENTS), Some((Section::Cylinder(ro), f0, f1)));
                    }
                    // Its cap and hardware stand with the internal solids, bounded with the disc.
                    if step.is_some() || disc.disc.hardware != bowshock_model::Hardware::None || rocket.bulkhead_cup(part.id).is_some() {
                        let explode = Vec3::new(0.0, y, parent_dz);
                        b.caps.tag = Some(Tag { state, material: 0.0, system: sys, layer: LAYER_CAP, explode, owner });
                        b.inner.tag = Some(Tag { state, material: 0.0, system: sys, layer: LAYER_INTERNAL, explode, owner });
                        let start = b.marks();
                        let bore = parent_bore_radius(rocket, part);
                        disc_solids(&mut b, rocket, part.id, z0, (bore, ro), sys, state);
                        b.bound(Some(part.id), start, explode);
                    }
                }
                InternalKind::Coupler { length, .. } => {
                    // Part of the body: a shell like the tubes it joins (its wall, its bore, its end faces), cut away in
                    // Cutaway and see-through in X-ray.
                    let (l, outer, inner) = (*length as f32, ro - INSET, ri + INSET);
                    put(
                        &mut b,
                        LAYER_SKIN,
                        ro,
                        &|s| {
                            let faces = Some((z0, z0 + l));
                            s.revolve(&[(z0, outer), (z0 + l, outer)], SEGMENTS, faces);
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
                    // A bay's closures, rods and hardware stand with the internal solids, bounded with the coupler (selection and
                    // the leaders follow the coupler).
                    if part.kind.bay().is_some() {
                        let explode = Vec3::new(0.0, y, parent_dz);
                        b.caps.tag = Some(Tag { state, material: 0.0, system: sys, layer: LAYER_CAP, explode, owner });
                        b.inner.tag = Some(Tag { state, material: 0.0, system: sys, layer: LAYER_INTERNAL, explode, owner });
                        let start = b.marks();
                        disc_solids(&mut b, rocket, part.id, z0, (ro - INSET, ri), sys, state);
                        b.bound(Some(part.id), start, explode);
                    }
                }
                InternalKind::Parachute { packed_length, .. } => {
                    let l = *packed_length as f32;
                    put(&mut b, LAYER_INTERNAL, ro, &|s| s.tube(ro, 0.0, z0, z0 + l, INNER_SEGMENTS), Some((Section::Cylinder(ro), z0, z0 + l)));
                }
                InternalKind::Streamer { width, .. } => {
                    let l = *width as f32;
                    put(&mut b, LAYER_INTERNAL, ro, &|s| s.tube(ro, 0.0, z0, z0 + l, INNER_SEGMENTS), Some((Section::Cylinder(ro), z0, z0 + l)));
                }
                InternalKind::ShockCord { packed_length, .. } => {
                    let l = *packed_length as f32;
                    let amp = ro * CORD_SWING;
                    put(
                        &mut b,
                        LAYER_CORD,
                        ro,
                        &|s| {
                            const ZIGS: usize = 16;
                            let pt = |i: usize| Vec3::new(0.0, if i.is_multiple_of(2) { -amp } else { amp }, z0 + l * i as f32 / ZIGS as f32);
                            for i in 0..ZIGS {
                                s.segment(pt(i), pt(i + 1), CORD_RADIUS);
                            }
                        },
                        None,
                    );
                }
                InternalKind::MassComponent { role, length, .. } => {
                    let l = *length as f32;
                    match role {
                        MassRole::Altimeter | MassRole::Battery | MassRole::Tracker => {
                            let (hw, hh) = (ro, ro * BOX_ASPECT);
                            put(&mut b, LAYER_INTERNAL, hh, &|s| s.cuboid(hw, hh, z0, z0 + l), Some((Section::Box { half_w: hw, half_h: hh }, z0, z0 + l)));
                        }
                        _ => put(&mut b, LAYER_INTERNAL, ro, &|s| s.tube(ro, 0.0, z0, z0 + l, INNER_SEGMENTS), Some((Section::Cylinder(ro), z0, z0 + l))),
                    }
                }
                InternalKind::EjectionCharge { .. } => {
                    // A short canister (its diameter already capped to the bore by `drawn_radii`) with a thin wire stub off its aft end.
                    let l = CHARGE_LENGTH as f32;
                    let stub = ro * 0.2;
                    put(
                        &mut b,
                        LAYER_INTERNAL,
                        ro,
                        &|s| {
                            s.tube(ro, 0.0, z0, z0 + l, INNER_SEGMENTS);
                            s.segment(Vec3::new(0.0, 0.0, z0 + l), Vec3::new(0.0, 0.0, z0 + l + stub), CORD_RADIUS);
                        },
                        Some((Section::Cylinder(ro), z0, z0 + l)),
                    );
                }
            }
        }

        // The loaded motors of the active configuration.
        for (m, &y) in loaded.iter().zip(&ys[placed.len()..]) {
            let Loaded { mount, parent_dz, owner, fore, aft, radius, .. } = *m;
            let state = state_of(mount);
            let explode = Vec3::new(0.0, y, parent_dz);
            b.inner.tag = Some(Tag { state, material: 0.0, system: 2.0, layer: LAYER_INTERNAL, explode, owner });
            b.caps.tag = Some(Tag { state, material: 0.0, system: 2.0, layer: LAYER_FILL, explode, owner });
            // The case sits a hair inside the bore, set back from both ends, so it shares no surface with the mount or its
            // rings.
            for &c in &m.centres {
                let from = b.inner.vertices.len();
                b.inner.tube(radius - INSET, 0.0, fore + END_SET, aft - END_SET, INNER_SEGMENTS);
                shift_across(&mut b.inner.vertices[from..], c);
            }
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

        let (n_inner, n_caps, n_outer) = (b.inner.vertices.len() as u32, b.caps.vertices.len() as u32, b.outer.vertices.len() as u32);
        let mut vertices = b.inner.vertices;
        vertices.extend(b.caps.vertices);
        vertices.extend(b.outer.vertices);
        let (mut min, mut max) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for v in &vertices {
            let p = Vec3::from(v.position);
            min = min.min(p);
            max = max.max(p);
        }
        if vertices.is_empty() {
            (min, max) = (Vec3::ZERO, Vec3::ZERO);
        }
        Mesh {
            id: NEXT_MESH_ID.fetch_add(1, Ordering::Relaxed),
            vertices,
            inner: 0..n_inner,
            caps: n_inner..n_inner + n_caps,
            outer: n_inner + n_caps..n_inner + n_caps + n_outer,
            min,
            max,
            parts: b.parts,
            leaders: b.leaders,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    /// A mesh of triangles made elsewhere (a part as it will be 3D printed): `inner` internal solids, `caps` the faces of a
    /// cutaway (drawn in Cutaway only) and `outer` the airframe and the radial parts, each a triangle list in the vertices'
    /// layers and states (see [`GpuVertex`]). It has no parts to pick and no leaders.
    pub fn custom(inner: Vec<GpuVertex>, caps: Vec<GpuVertex>, outer: Vec<GpuVertex>) -> Mesh {
        let (n_inner, n_caps, n_outer) = (inner.len() as u32, caps.len() as u32, outer.len() as u32);
        let mut vertices = inner;
        vertices.extend(caps);
        vertices.extend(outer);
        let (mut min, mut max) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for v in &vertices {
            min = min.min(Vec3::from(v.position));
            max = max.max(Vec3::from(v.position));
        }
        if vertices.is_empty() {
            (min, max) = (Vec3::ZERO, Vec3::ZERO);
        }
        Mesh {
            id: NEXT_MESH_ID.fetch_add(1, Ordering::Relaxed),
            vertices,
            inner: 0..n_inner,
            caps: n_inner..n_inner + n_caps,
            outer: n_inner + n_caps..n_inner + n_caps + n_outer,
            min,
            max,
            parts: Vec::new(),
            leaders: Vec::new(),
        }
    }

    /// World bounds of part `id`.
    pub fn part_bounds(&self, id: PartId) -> Option<&PartBox> {
        self.parts.iter().find(|p| p.id == id)
    }
}

/// The shader's system colour slot: 0 structure, 1 aero, 2 propulsion, 3 recovery, 4 avionics.
pub fn system_slot(system: System) -> f32 {
    match system {
        System::Structure => 0.0,
        System::Aero => 1.0,
        System::Propulsion => 2.0,
        System::Recovery => 3.0,
        System::Avionics => 4.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{Bulkhead, Face, Hardware, Hole, NoseShape, PartKind, RadialKind};
    use std::f32::consts::FRAC_PI_2;

    fn nose() -> PartKind {
        PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }
    }

    fn tube() -> PartKind {
        PartKind::BodyTube { length: 0.5, diameter: 0.1 }
    }

    fn shell(mesh: &Mesh) -> &[GpuVertex] {
        &mesh.vertices[mesh.outer.start as usize..mesh.outer.end as usize]
    }

    #[test]
    fn empty_rocket_is_an_empty_mesh() {
        assert!(Mesh::from_rocket(&Rocket::default(), Marks::default()).is_empty());
    }

    #[test]
    fn mesh_spans_the_rocket_and_the_ghost_shifts_later_parts() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        assert!((mesh.min.z - 0.0).abs() < 1e-6 && (mesh.max.z - 0.2).abs() < 1e-6);
        assert!((mesh.max.x - 0.05).abs() < 1e-6);
        assert!(mesh.vertices.iter().all(|v| v.state == NORMAL));

        // A tube ghosted at the aft node extends the rocket; ghosted at the fore node it shifts the nose aft instead.
        let aft = Mesh::from_rocket(&rocket, Marks { ghost: Some(Ghost { index: 1, kind: &tube(), carried: None }), ..Marks::default() });
        assert!((aft.max.z - 0.7).abs() < 1e-6);
        assert!(aft.vertices.iter().any(|v| v.state == GHOST));
        let all_ghost_start = Mesh::from_rocket(&rocket, Marks { ghost: Some(Ghost { index: 0, kind: &tube(), carried: None }), ..Marks::default() });
        let ghost_min = all_ghost_start.vertices.iter().filter(|v| v.state == GHOST).map(|v| v.position[2]).fold(f32::MAX, f32::min);
        let part_min = all_ghost_start.vertices.iter().filter(|v| v.state == NORMAL).map(|v| v.position[2]).fold(f32::MAX, f32::min);
        assert!(ghost_min.abs() < 1e-6 && (part_min - 0.5).abs() < 1e-6);
    }

    #[test]
    fn hovered_and_selected_parts_are_marked() {
        let mut rocket = Rocket::default();
        let nose_id = rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks { hovered: Some(tube_id), selected: Some(nose_id), ..Marks::default() });
        let states = |lo: f32, hi: f32| mesh.vertices.iter().filter(|v| (lo..hi).contains(&v.position[2])).map(|v| v.state).collect::<Vec<_>>();
        assert!(states(0.0, 0.19).iter().all(|&s| s == SELECTED));
        assert!(states(0.21, 0.7).iter().all(|&s| s == HOVERED));
        // Selected wins over hovered.
        let both = Mesh::from_rocket(&rocket, Marks { hovered: Some(nose_id), selected: Some(nose_id), ..Marks::default() });
        assert!(both.vertices.iter().any(|v| v.state == SELECTED) && both.vertices.iter().all(|v| v.state != HOVERED));
    }

    #[test]
    fn radial_parts_are_part_of_the_mesh_and_follow_a_ghost() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let bare = Mesh::from_rocket(&rocket, Marks::default());
        let fins = RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.08, sweep: 0.03, thickness: 0.003 };
        let id = rocket.attach_radial(tube_id, 0.4, 0.0, 4, fins.clone()).unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        // The fin vertices use the fin colour; the airframe's own vertices (shell material 0, bore material 2) are unchanged.
        assert_eq!(mesh.vertices.iter().filter(|v| v.material != 1.0).count(), bare.vertices.len());
        assert!(mesh.vertices.iter().any(|v| v.material == 1.0));
        // Fins reach `span` beyond the tube's 0.05 radius, at the up/down and sideways angles.
        assert!((mesh.max.y - 0.13).abs() < 1e-5 && (mesh.min.y + 0.13).abs() < 1e-5 && (mesh.max.x - 0.13).abs() < 1e-5);
        // Selecting the group marks only its vertices.
        let marked = Mesh::from_rocket(&rocket, Marks { selected: Some(id), ..Marks::default() });
        assert!(marked.vertices.iter().all(|v| (v.material == 1.0) == (v.state == SELECTED)));
        // A ghost axial part ahead of the tube pushes the fins aft with their parent.
        let shifted = Mesh::from_rocket(&rocket, Marks { ghost: Some(Ghost { index: 1, kind: &tube(), carried: None }), ..Marks::default() });
        assert!((shifted.max.z - (mesh.max.z + 0.5)).abs() < 1e-5);
        // A ghost radial part draws all its copies in the ghost state, without being in the rocket.
        let lug = RadialKind::LaunchLug { length: 0.05, diameter: 0.01 };
        let ghost = GhostRadial { kind: &lug, parent: tube_id, offset: 0.1, angle: 0.0, count: 3 };
        let with = Mesh::from_rocket(&rocket, Marks { ghost_radial: Some(ghost), ..Marks::default() });
        assert!(with.vertices.iter().filter(|v| v.state == GHOST).count() > 0 && rocket.radials().len() == 1);
    }

    #[test]
    fn elliptical_and_freeform_fins_are_meshed() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let elliptical = rocket.attach_radial(tube_id, 0.3, 0.0, 3, RadialKind::EllipticalFin { root_chord: 0.12, span: 0.07, thickness: 0.003 }).unwrap();
        let freeform = rocket
            .attach_radial(
                tube_id,
                0.1,
                0.0,
                2,
                RadialKind::FreeformFin { points: vec![(0.0, 0.0), (0.02, 0.06), (0.05, 0.03), (0.08, 0.06), (0.1, 0.0)], thickness: 0.003 },
            )
            .unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        for id in [elliptical, freeform] {
            let b = mesh.part_bounds(id).expect("meshed");
            assert!(b.max.y > 0.05 + 0.06 - 1e-3 || b.max.x > 0.1, "fin reaches out: {b:?}");
        }
        // The elliptical fin's tip is `span` out from the surface.
        let e = mesh.part_bounds(elliptical).unwrap();
        assert!((e.max.y - (0.05 + 0.07)).abs() < 1e-3);
    }

    #[test]
    fn internals_are_inside_the_shell_and_have_system_colours_and_caps() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let mount = rocket
            .attach_internal(tube_id, 0.3, InternalKind::InnerTube { outer_diameter: 0.038, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let chute = rocket
            .attach_internal(
                tube_id,
                0.02,
                InternalKind::Parachute {
                    diameter: 0.6,
                    cd: 0.8,
                    line_count: 6,
                    line_length: 0.5,
                    line_material: bowshock_model::MaterialId::BRAIDED_NYLON_3MM,
                    packed_length: 0.12,
                    packed_diameter: None,
                    deploy: Default::default(),
                },
            )
            .unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        assert!(mesh.inner.end > 0);
        let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
        assert!(inner.iter().any(|v| v.system == 2.0) && inner.iter().any(|v| v.system == 3.0));
        assert!(inner.iter().all(|v| Vec3::new(v.position[0], v.position[1], 0.0).length() <= 0.05 + 1e-6));
        // Propulsion caps are flat fills; the shell's wall caps are hatched.
        let caps = &mesh.vertices[mesh.caps.start as usize..mesh.caps.end as usize];
        assert!(caps.iter().any(|v| v.layer == LAYER_FILL && v.system == 2.0) && caps.iter().any(|v| v.layer == LAYER_CAP && v.system == 0.0));
        // The recovery gear sits in the exploded view's first row, the shell sections spread along the axis.
        assert!(mesh.part_bounds(chute).unwrap().explode.y < 0.0 && mesh.part_bounds(mount).unwrap().explode.y < 0.0);
        assert!(shell(&mesh).iter().any(|v| v.explode[2] != 0.0));
        assert_eq!(mesh.leaders.len(), 2);
    }

    #[test]
    fn an_ejection_charge_is_a_recovery_canister_inside_its_parents_bore() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let charge = rocket.attach_internal(tube_id, 0.1, InternalKind::EjectionCharge { setup: Default::default() }).unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        let b = mesh.part_bounds(charge).expect("meshed");
        assert!(b.max.y > 0.0 && b.max.y <= 0.0081 && b.max.y < 0.05, "{b:?}");
        let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
        assert!(inner.iter().any(|v| v.system == 3.0));
        assert!(inner.iter().all(|v| Vec3::new(v.position[0], v.position[1], 0.0).length() <= 0.05 + 1e-6));
    }

    #[test]
    fn a_coupler_is_skin_drawn_with_the_airframe() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let coupler = rocket.attach_internal(tube_id, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
        assert!(inner.iter().all(|v| v.layer != LAYER_SKIN), "not among the internal solids");
        let skin: Vec<&GpuVertex> = shell(&mesh).iter().filter(|v| v.layer == LAYER_SKIN).collect();
        assert!(!skin.is_empty(), "with the airframe's surfaces, see-through in X-ray");
        // Its wall, its bore (material 2) like a tube's, and edge lines at its ends; inside the tube's bore, at its stations.
        assert!(skin.iter().any(|v| v.material == 2.0) && skin.iter().any(|v| v.edge[0] < 1e-6));
        let r = skin.iter().map(|v| Vec3::new(v.position[0], v.position[1], 0.0).length()).fold(0.0f32, f32::max);
        assert!(r < 0.05 - MIN_WALL + 1e-6, "{r}");
        let (b, (fore, aft)) = (mesh.part_bounds(coupler).unwrap(), rocket.part_span(coupler).unwrap());
        assert!((f64::from(b.min.z) - fore).abs() < 1e-4 && (f64::from(b.max.z) - aft).abs() < 1e-4, "{b:?} vs {fore}..{aft}");
        // Its cut faces are hatched wall, like the shell's.
        let caps = &mesh.vertices[mesh.caps.start as usize..mesh.caps.end as usize];
        assert!(caps.iter().all(|v| v.layer == LAYER_CAP));
    }

    #[test]
    fn a_bay_coupler_adds_its_closure_discs_rods_and_hardware_and_is_bounded_with_them() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let coupler = rocket.attach_internal(tube_id, 0.1, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        let plain = Mesh::from_rocket(&rocket, Marks::default());
        let bore = rocket.resolved(coupler).unwrap().inner_diameter;
        assert!(rocket.set_bay(coupler, bowshock_model::Bay::default_for(bore)));
        let bay = Mesh::from_rocket(&rocket, Marks::default());
        // The coupler's own skin is untouched; the pieces are internal solids owned by the coupler.
        assert_eq!(shell(&bay).len(), shell(&plain).len());
        let inner = &bay.vertices[bay.inner.start as usize..bay.inner.end as usize];
        assert!(inner.len() > plain.inner.len(), "closures, rods and hardware are drawn");
        assert!(inner.iter().all(|v| v.layer == LAYER_INTERNAL));
        // Discs: the plug at the bore and the cap at the outer diameter, at both ends.
        let radius = |v: &GpuVertex| Vec3::new(v.position[0], v.position[1], 0.0).length();
        let (fore, aft) = rocket.part_span(coupler).unwrap();
        let (fore, aft) = (fore as f32, aft as f32);
        let at = |z: f32, r: f32| inner.iter().any(|v| (v.position[2] - z).abs() < 1e-4 && (radius(v) - r).abs() < 1e-4);
        let (plug, cap) = (bore as f32 / 2.0, rocket.resolved(coupler).unwrap().outer_diameter as f32 / 2.0 - 2.0 * INSET);
        assert!(at(fore + 0.00635, plug) && at(aft - 0.00635, plug), "plugs flush inside the ends");
        assert!(at(fore - 0.0032, cap) && at(aft + 0.0032, cap), "caps outside the ends");
        // Rods: two, on the circle at 0.6 of the bore radius, at angle 0 and pi, running past both caps.
        let rod_x = 0.6 * bore as f32 / 2.0;
        let rod: Vec<&GpuVertex> = inner.iter().filter(|v| (v.position[0].abs() - rod_x).abs() < 0.004 && v.position[1].abs() < 0.004).collect();
        assert!(rod.iter().any(|v| v.position[0] > 0.0) && rod.iter().any(|v| v.position[0] < 0.0), "a rod each side");
        assert!(rod.iter().any(|v| v.position[2] < fore - 0.0032) && rod.iter().any(|v| v.position[2] > aft + 0.0032), "past both caps");
        // The U-bolts stand outside the caps and are part of the coupler's bounds, which a plain coupler's are not.
        let b = bay.part_bounds(coupler).unwrap();
        assert!(b.min.z < fore - 0.0032 - 0.01 && b.max.z > aft + 0.0032 + 0.01, "{b:?}");
        let p = plain.part_bounds(coupler).unwrap();
        assert!((p.min.z - fore).abs() < 1e-4 && (p.max.z - aft).abs() < 1e-4);
        // The cutaway caps the discs.
        assert!(bay.caps.len() > plain.caps.len());
    }

    #[test]
    fn a_stepped_bulkhead_draws_its_cap_and_a_ring_its_hole_and_a_bolt_off_the_axis() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let coupler = rocket.attach_internal(tube_id, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.2, bay: None }).unwrap();
        rocket.move_internal(coupler, tube_id, 0.1).unwrap();
        let (_, c_aft) = rocket.part_span(coupler).unwrap();
        let disc = |hole, hardware| Bulkhead::new(0.006).with_hole(hole).with_hardware(hardware, Face::Aft);
        let t_station = rocket.part_station(tube_id).unwrap();
        let at = c_aft - 0.006 - t_station;
        // A solid disc in the coupler's aft end with an eyebolt: body, cap and bolt on the axis.
        let solid = rocket.attach_internal(tube_id, at, InternalKind::Bulkhead(disc(Hole::Solid, Hardware::Eyebolt))).unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
        let radius = |v: &GpuVertex| Vec3::new(v.position[0], v.position[1], 0.0).length();
        let c_aft = c_aft as f32;
        let cap_z = c_aft + 0.0032;
        assert!(inner.iter().any(|v| (v.position[2] - cap_z).abs() < 1e-4 && radius(v) > 0.04), "a cap against the outside of the coupler's end");
        let b = mesh.part_bounds(solid).unwrap();
        assert!(b.max.z > cap_z + 0.01, "the bolt stands past the cap and is bounded with the disc: {b:?}");
        assert!(inner.iter().filter(|v| v.position[2] > cap_z + 0.002).all(|v| v.position[0].abs() < 0.005), "on the axis");
        // The same as a ring: a hole through the disc and the cap, the bolt off to the side in the middle of the ring's width.
        let ring = Bulkhead::new(0.006).with_hole(Hole::Custom(0.03)).with_hardware(Hardware::Eyebolt, Face::Aft);
        assert!(rocket.set_internal_kind(solid, InternalKind::Bulkhead(ring)));
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
        let size = rocket.resolved(solid).unwrap();
        let lift = ((size.outer_diameter + 0.03) / 4.0) as f32;
        assert!(inner.iter().any(|v| (v.position[2] - cap_z).abs() < 1e-4 && (radius(v) - 0.015).abs() < 1e-4), "the hole runs through the cap");
        let bolt: Vec<&GpuVertex> = inner.iter().filter(|v| v.position[2] > cap_z + 0.002).collect();
        assert!(!bolt.is_empty() && bolt.iter().all(|v| (v.position[0] - lift).abs() < 0.02), "off the axis");
        // No cap and no bolt for a plain disc away from the coupler.
        let plain = rocket.attach_internal(tube_id, 0.4, InternalKind::Bulkhead(Bulkhead::new(0.006).with_hole(Hole::Solid))).unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        let b = mesh.part_bounds(plain).unwrap();
        let z = rocket.part_station(plain).unwrap() as f32;
        assert!((b.min.z - z).abs() < 1e-4 && (b.max.z - (z + 0.006)).abs() < 1e-4, "{b:?}");
    }

    #[test]
    fn a_cup_draws_its_sides_around_the_mount_and_its_bolt_through_the_disc_into_it() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let mount = InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.2, motor_mount: true, overhang: 0.0 };
        rocket.attach_internal(tube_id, 0.3, mount).unwrap();
        let t = 0.006_f32;
        let cup = rocket
            .attach_internal(tube_id, 0.3 - f64::from(t), InternalKind::Bulkhead(Bulkhead::new(f64::from(t)).with_hardware(Hardware::Eyebolt, Face::Aft)))
            .unwrap();
        let z = rocket.part_station(cup).unwrap() as f32;
        let wall = rocket.bulkhead_pieces(cup)[1];
        let radius = |v: &GpuVertex| Vec3::new(v.position[0], v.position[1], 0.0).length();
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
        // The sides run from the bore in to the mount's outer diameter, for a mount diameter's depth aft of the disc, and are bounded
        // with the disc: the eyebolt's eye is out the fore face, its shaft inside the mount.
        let inside = |v: &&GpuVertex| v.position[2] >= z + t && v.position[2] <= z + t + wall.length() as f32 + 1e-4;
        let sides: Vec<&GpuVertex> = inner.iter().filter(inside).filter(|v| radius(v) > 0.04).collect();
        assert!(!sides.is_empty() && sides.iter().all(|v| radius(v) < 0.05), "the sides' outer wall lies in the bore, aft of the disc");
        assert!(inner.iter().filter(inside).any(|v| radius(v) > 0.0268 && radius(v) < 0.0272), "against the mount's outer diameter");
        let b = mesh.part_bounds(cup).unwrap();
        assert!((b.max.z - (z + t + wall.length() as f32)).abs() < 1e-3, "the sides are part of the cup: {b:?}");
        let eye = rocket.bulkhead_pieces(cup)[2];
        assert!(b.min.z < z - 0.005 && eye.fore < 0.0, "the eye stands out of the fore face");
        let reach = (rocket.cup_intrusion(cup) as f32).max(0.001);
        let shaft = inner.iter().filter(|v| v.position[2] > z + t + 0.5 * reach && radius(v) < 0.01 && v.position[2] < z + t + reach + 1e-3);
        assert!(shaft.count() > 0, "the shaft reaches aft of the disc into the mount's bore");
        // Off, it is a plain disc again: nothing aft of it.
        let off = rocket.bulkhead(cup).unwrap().with_cup(bowshock_model::Cup::Off);
        assert!(rocket.set_internal_kind(cup, InternalKind::Bulkhead(off)));
        let plain = Mesh::from_rocket(&rocket, Marks::default());
        let loose = &plain.vertices[plain.inner.start as usize..plain.inner.end as usize];
        assert!(
            !loose.iter().filter(|v| v.position[2] > z + t + 0.001).any(|v| radius(v) > 0.04 && radius(v) < 0.05 && v.position[2] < z + t + 0.05),
            "no sides drawn"
        );
        assert!(mesh.caps.len() > plain.caps.len(), "the cutaway caps the sides");
    }

    #[test]
    fn the_loaded_motor_fills_its_mount_and_sticks_out_by_the_overhang() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let mount = rocket
            .attach_internal(
                tube_id,
                0.22,
                InternalKind::InnerTube { outer_diameter: 0.0545, thickness: 0.002, length: 0.28, motor_mount: true, overhang: 0.02 },
            )
            .unwrap();
        let db = MotorDb::bundled();
        let motor = db.find("H128W").expect("bundled");
        let config = rocket.active_config_id();
        rocket.set_motor(config, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
        let with = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() });
        let without = Mesh::from_rocket(&rocket, Marks::default());
        // Aft end: tube aft (0.2 + 0.22 + 0.28 = 0.70, flush with the airframe) plus the 20 mm overhang.
        assert!((with.max.z - 0.72).abs() < 1e-5 && (without.max.z - 0.70).abs() < 1e-5);
        let case = with.vertices.iter().filter(|v| v.system == 2.0 && v.layer == LAYER_INTERNAL).map(|v| v.position[2]).fold(f32::MAX, f32::min);
        assert!(case <= 0.72 - motor.length as f32 + 1e-5);
    }

    #[test]
    fn a_cluster_draws_a_tube_and_a_motor_at_each_of_its_centres() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1016 }).unwrap();
        let mount = rocket
            .attach_internal(tube_id, 0.2, InternalKind::InnerTube { outer_diameter: 0.041, thickness: 0.0015, length: 0.28, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let db = MotorDb::bundled();
        let config = rocket.active_config_id();
        rocket.set_motor(config, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
        let drawn = |r: &Rocket| Mesh::from_rocket(r, Marks { motors: Some(&db), ..Marks::default() });
        let one = drawn(&rocket);
        rocket.set_cluster(mount, Some(bowshock_model::MotorCluster::new(bowshock_model::ClusterLayout::Ring, 3)));
        let three = drawn(&rocket);
        // three tubes and three motors: three times the triangles of each (the airframe's are the same)
        let count = |m: &Mesh, system: f32| m.vertices.iter().filter(|v| v.system == system && v.layer == LAYER_INTERNAL).count();
        // (a mount is a propulsion part, the same colour slot as the motor in it)
        assert_eq!(count(&three, 2.0), 3 * count(&one, 2.0), "tubes and motors");

        // the part spans the cluster: a ring of three touching 41 mm tubes is 41 / sqrt(3) from the axis, plus a radius
        let b = three.part_bounds(mount).unwrap();
        let reach = 0.041 / 3.0_f32.sqrt() + 0.0205;
        assert!((b.max.y - reach).abs() < 1e-4, "{b:?}");
        // the other two sit half that distance below the axis
        assert!((b.min.y + (0.041 / 3.0_f32.sqrt() / 2.0 + 0.0205)).abs() < 1e-4, "{b:?}");
        assert!(b.max.x > 0.02 && b.min.x < -0.02, "the tubes lie across the axis: {b:?}");
        // a cluster is picked as the cylinder that holds it
        let part = rocket.internal(mount).unwrap();
        match internal_shape(&rocket, part).unwrap() {
            InternalShape::Tube { outer, bore, .. } => assert!((outer - reach).abs() < 1e-4 && bore == 0.0),
            other => panic!("{other:?}"),
        }
        // the cutaway caps each tube where its wall crosses the cut plane (the default cut's planes run along Y: unturned, two of the three tubes
        // only touch it); turned, every tube and motor is cut, more caps than the one tube and motor have
        let capped = |m: &Mesh| m.vertices[m.caps.start as usize..m.caps.end as usize].iter().filter(|v| v.system == 2.0).count();
        assert_eq!(capped(&one), 24, "one tube and one motor, a quad (two triangles) at each side of the cut");
        rocket.set_cluster(
            mount,
            Some(bowshock_model::MotorCluster { rotation: 0.4, ..bowshock_model::MotorCluster::new(bowshock_model::ClusterLayout::Ring, 3) }),
        );
        let turned = drawn(&rocket);
        assert!(capped(&turned) > capped(&three) && capped(&three) > 0, "{} {} {}", capped(&one), capped(&three), capped(&turned));
    }

    #[test]
    fn a_ring_on_a_clustered_tube_is_drawn_with_a_hole_at_each_tube() {
        use bowshock_model::{Bulkhead, ClusterLayout, MotorCluster};
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1016 }).unwrap();
        let mount = rocket
            .attach_internal(tube_id, 0.2, InternalKind::InnerTube { outer_diameter: 0.0185, thickness: 0.001, length: 0.28, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let ring = rocket.attach_internal(tube_id, 0.3, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        assert!(rocket.set_cluster(mount, Some(MotorCluster::new(ClusterLayout::Ring, 3))));
        let holes = rocket.ring_holes(ring);
        assert_eq!(holes.len(), 3);
        let mesh = Mesh::from_rocket(&rocket, Marks::default());
        let z = rocket.part_station(ring).unwrap() as f32;
        // The disc's faces: flat triangles in the ring's end planes; none lies over a hole, and the disc is not just the rim.
        let mut face_area = 0.0;
        for t in mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize].chunks(3) {
            let flat = t.iter().all(|v| v.normal[2].abs() > 0.99 && (v.position[2] - z).abs() < 1e-4);
            if !flat {
                continue;
            }
            let p = |i: usize| (t[i].position[0], t[i].position[1]);
            let c = ((p(0).0 + p(1).0 + p(2).0) / 3.0, (p(0).1 + p(1).1 + p(2).1) / 3.0);
            for &(x, y) in &holes {
                assert!((c.0 - x as f32).hypot(c.1 - y as f32) > 0.0088, "a face over the hole at ({x}, {y}): {c:?}");
            }
            face_area += ((p(1).0 - p(0).0) * (p(2).1 - p(0).1) - (p(2).0 - p(0).0) * (p(1).1 - p(0).1)).abs() / 2.0;
        }
        let od = rocket.resolved(ring).unwrap().outer_diameter as f32;
        let expected = std::f32::consts::PI * (od * od / 4.0 - 3.0 * 0.0185 * 0.0185 / 4.0);
        assert!((face_area - expected).abs() < expected * 0.05, "{face_area} vs {expected}");
    }

    #[test]
    fn a_motor_mount_sticking_out_of_its_tube_is_drawn_beyond_it() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.0762 }).unwrap();
        let mount = rocket
            .attach_internal(tube_id, 0.2, InternalKind::InnerTube { outer_diameter: 0.0545, thickness: 0.002, length: 0.28, motor_mount: true, overhang: 0.0 })
            .unwrap();
        let (fore, aft) = (rocket.stations()[1], rocket.stations()[2]);
        let inside = Mesh::from_rocket(&rocket, Marks::default());
        assert!((f64::from(inside.part_bounds(mount).unwrap().max.z) - (fore + 0.48)).abs() < 1e-5);
        // Out of the back by 40 mm: the part's bounds, and the mesh's, reach 40 mm behind the airframe.
        rocket.move_internal(mount, tube_id, 0.5 - 0.28 + 0.04).unwrap();
        let out = Mesh::from_rocket(&rocket, Marks::default());
        let b = out.part_bounds(mount).unwrap();
        assert!((f64::from(b.max.z) - (aft + 0.04)).abs() < 1e-5 && f64::from(out.max.z) > aft + 0.039, "{b:?} {:?}", out.max);
        // Up out of the front by 60 mm, into the section ahead (the nose cone's base).
        rocket.move_internal(mount, tube_id, -0.06).unwrap();
        let up = Mesh::from_rocket(&rocket, Marks::default());
        assert!((f64::from(up.part_bounds(mount).unwrap().min.z) - (fore - 0.06)).abs() < 1e-5);
    }

    /// The radius of the airframe's bore at station `z`: the narrowest of the body parts there (two meet at a joint).
    fn bore_at(rocket: &Rocket, z: f32) -> f32 {
        let (mut a, mut narrowest) = (0.0f32, f32::INFINITY);
        for p in rocket.parts() {
            let b = a + p.kind.length() as f32;
            if z >= a - 1e-6 && z <= b + 1e-6 {
                narrowest = narrowest.min(p.kind.radius_at(f64::from(z - a)) as f32 - p.thickness as f32);
            }
            a = b;
        }
        narrowest
    }

    /// `(z, radius)` of each vertex of `mesh`'s internal solids that stands through the airframe's skin.
    fn through_the_skin(rocket: &Rocket, mesh: &Mesh) -> Vec<(f32, f32)> {
        let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
        let length = rocket.length() as f32;
        inner
            .iter()
            .map(|v| (v.position[2], v.position[0].hypot(v.position[1])))
            .filter(|&(z, r)| (0.0..=length).contains(&z) && r > bore_at(rocket, z) + 1e-6)
            .collect()
    }

    /// The outer radius internal part `id` is drawn with.
    fn drawn_outer(rocket: &Rocket, id: PartId) -> f32 {
        match internal_shape(rocket, rocket.internal(id).unwrap()) {
            Some(InternalShape::Tube { outer, .. }) => outer,
            other => panic!("a tube, not {other:?}"),
        }
    }

    #[test]
    fn a_mount_hanging_into_a_narrower_body_part_is_held_inside_its_bore() {
        // A Ø0.1 tube, then a boattail down to Ø0.06; a mount as wide as the tube's bore.
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        rocket.insert(2, PartKind::Transition { length: 0.1, fore_diameter: 0.1, aft_diameter: 0.06 }).unwrap();
        let wide = rocket.inner_diameter_at(tube_id, 0.25).unwrap();
        let kind = InternalKind::InnerTube { outer_diameter: wide, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
        let mount = rocket.attach_internal(tube_id, 0.2, kind).unwrap();
        // Flush with the tube's aft end it fills the bore, a hair inside it.
        assert!(through_the_skin(&rocket, &Mesh::from_rocket(&rocket, Marks::default())).is_empty());
        assert!((drawn_outer(&rocket, mount) - (wide as f32 / 2.0 - INSET)).abs() < 1e-6);
        // 40 mm out of the back it is in the boattail, narrower there: held inside that neck, from end to end.
        rocket.move_internal(mount, tube_id, 0.24).unwrap();
        let neck = bore_at(&rocket, rocket.stations()[2] as f32 + 0.04);
        assert!(neck < wide as f32 / 2.0 - 0.003, "{neck}");
        assert_eq!(through_the_skin(&rocket, &Mesh::from_rocket(&rocket, Marks::default())), vec![]);
        assert!((drawn_outer(&rocket, mount) - (neck - INSET)).abs() < 1e-6, "{} {neck}", drawn_outer(&rocket, mount));
        // Back flush with the tube it only touches the boattail at a joint: it is the tube's.
        rocket.move_internal(mount, tube_id, 0.2).unwrap();
        assert!((drawn_outer(&rocket, mount) - (wide as f32 / 2.0 - INSET)).abs() < 1e-6);
    }

    #[test]
    fn a_mount_running_up_into_the_nose_cone_is_held_inside_it() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        let wide = rocket.inner_diameter_at(tube_id, 0.25).unwrap();
        let kind = InternalKind::InnerTube { outer_diameter: wide, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
        let mount = rocket.attach_internal(tube_id, 0.0, kind).unwrap();
        // 80 mm up out of the front, into the nose cone, whose bore narrows towards its tip.
        rocket.move_internal(mount, tube_id, -0.08).unwrap();
        let neck = bore_at(&rocket, rocket.stations()[1] as f32 - 0.08);
        assert!(neck < wide as f32 / 2.0 - 0.003, "{neck}");
        assert_eq!(through_the_skin(&rocket, &Mesh::from_rocket(&rocket, Marks::default())), vec![]);
        assert!((drawn_outer(&rocket, mount) - (neck - INSET)).abs() < 1e-6, "{} {neck}", drawn_outer(&rocket, mount));
    }

    #[test]
    fn a_mount_that_fits_every_body_part_it_reaches_is_drawn_as_wide_as_it_is() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        rocket.insert(2, PartKind::Transition { length: 0.1, fore_diameter: 0.1, aft_diameter: 0.06 }).unwrap();
        let kind = InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
        let mount = rocket.attach_internal(tube_id, 0.2, kind).unwrap();
        rocket.move_internal(mount, tube_id, 0.24).unwrap();
        assert!((drawn_outer(&rocket, mount) - 0.02).abs() < 1e-6);
    }

    #[test]
    fn the_loaded_motor_stays_inside_a_mount_held_in_a_neck() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        // A steep boattail: the neck 40 mm in is narrower than the H128W (Ø38) the mount holds.
        rocket.insert(2, PartKind::Transition { length: 0.05, fore_diameter: 0.1, aft_diameter: 0.03 }).unwrap();
        let kind = InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.002, length: 0.3, motor_mount: true, overhang: 0.0 };
        let mount = rocket.attach_internal(tube_id, 0.2, kind).unwrap();
        rocket.move_internal(mount, tube_id, 0.24).unwrap();
        let db = MotorDb::bundled();
        let config = rocket.active_config_id();
        rocket.set_motor(config, mount, Some(bowshock_model::MotorRef::new("H128W", "AeroTech"))).unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() });
        assert_eq!(through_the_skin(&rocket, &mesh), vec![]);
        // The mount's end faces are its ring; the case is every other vertex of the propulsion solids.
        let (z0, z1) = rocket.part_span(mount).map(|(a, b)| (a as f32, b as f32)).unwrap();
        let inner = &mesh.vertices[mesh.inner.start as usize..mesh.inner.end as usize];
        let radius = |v: &GpuVertex| v.position[0].hypot(v.position[1]);
        let at_end = |v: &&GpuVertex| (v.position[2] - z0).abs() < 1e-6 || (v.position[2] - z1).abs() < 1e-6;
        let wall_bore = inner.iter().filter(at_end).map(radius).fold(f32::MAX, f32::min);
        let case = inner.iter().filter(|v| !at_end(v)).map(radius).fold(0.0, f32::max);
        assert!(case > 0.0 && case < wall_bore, "case {case}, mount bore {wall_bore}");
    }

    #[test]
    fn the_cut_removes_a_wedge_and_caps_its_edges() {
        let cut = Cut::default();
        assert!(cut.removes(Vec2::new(-1.0, 0.0)) && !cut.removes(Vec2::new(1.0, 0.0)));
        let quarter = Cut { span: FRAC_PI_2, ..cut };
        assert!(quarter.removes(Vec2::new(-1.0, 0.2)) && !quarter.removes(Vec2::new(0.0, 1.0)));
        // Cap faces lie in the planes of the wedge's edges and face into the wedge.
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        rocket.insert(1, tube()).unwrap();
        let mesh = Mesh::from_rocket(&rocket, Marks { cut: quarter, ..Marks::default() });
        let caps = &mesh.vertices[mesh.caps.start as usize..mesh.caps.end as usize];
        assert!(!caps.is_empty());
        let [lo, hi] = quarter.edges();
        for v in caps {
            let a = v.position[1].atan2(v.position[0]);
            let on_edge =
                |edge: f32| (Vec2::new(a.cos(), a.sin()) - Vec2::new(edge.cos(), edge.sin())).length() < 1e-4 || (v.position[0].hypot(v.position[1])) < 1e-9;
            assert!(on_edge(lo) || on_edge(hi), "{:?}", v.position);
        }
    }

    fn item(id: PartId, motor: bool, z: (f32, f32), r_out: f32, r_in: f32) -> ExplodedItem {
        ExplodedItem { id, motor, parent: 100, z0: z.0, z1: z.1, r_out, r_in }
    }

    /// Whether the rectangles `(z0, z1, y0, y1)` overlap (touching is not overlapping).
    fn rects_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        const EPS: f32 = 1e-6;
        a.0 < b.1 - EPS && b.0 < a.1 - EPS && a.2 < b.3 - EPS && b.2 < a.3 - EPS
    }

    #[test]
    fn a_mount_its_rings_and_its_motor_come_out_in_three_bands() {
        let items = [
            item(1, false, (0.5, 0.8), 0.02, 0.019),
            item(2, false, (0.52, 0.525), 0.027, 0.02),
            item(3, false, (0.76, 0.765), 0.027, 0.02),
            item(1, true, (0.55, 0.8), 0.019, 0.0),
        ];
        let y = exploded_rows(&items, 0.05);
        // Both rings share the nearest sub-row; the tube is a band further out, the motor another.
        assert_eq!(y[1], y[2]);
        assert!(y[1] > y[0] && y[0] > y[3], "{y:?}");
        // The first row's top edge is 30 mm clear of the airframe; rows are separated by max(12 mm, rmax / 4).
        assert!((y[1] - -(0.05 + 0.03 + 0.027)).abs() < 1e-6);
        assert!((y[0] - -(0.05 + 0.03 + 0.054 + 0.0125 + 0.02)).abs() < 1e-6);
        let rect = |i: usize| (items[i].z0, items[i].z1, y[i] - items[i].r_out, y[i] + items[i].r_out);
        for i in 0..items.len() {
            for j in i + 1..items.len() {
                assert!(!rects_overlap(rect(i), rect(j)), "{i} and {j}");
            }
        }
    }

    #[test]
    fn chutes_end_to_end_share_a_sub_row_and_overlapping_ones_do_not() {
        let items = [item(1, false, (0.1, 0.2), 0.03, 0.0), item(2, false, (0.21, 0.3), 0.03, 0.0), item(3, false, (0.15, 0.25), 0.03, 0.0)];
        let y = exploded_rows(&items, 0.05);
        assert_eq!(y[0], y[1]);
        assert!(y[2] < y[0]);
    }

    /// Every exploded item's rectangle `(z0, z1, y0, y1)` in the fully exploded view, from the leaders.
    fn exploded_rects(mesh: &Mesh) -> Vec<(f32, f32, f32, f32)> {
        mesh.leaders
            .iter()
            .map(|l| {
                let z = l.origin.z + l.offset.z;
                (z - l.half_length, z + l.half_length, l.offset.y - l.radius, l.offset.y + l.radius)
            })
            .collect()
    }

    fn assert_separate_and_clear_of_the_airframe(rocket: &Rocket) {
        let db = MotorDb::bundled();
        let mesh = Mesh::from_rocket(rocket, Marks { motors: Some(&db), ..Marks::default() });
        let rmax = rocket.parts().iter().map(|p| p.kind.fore_diameter().max(p.kind.aft_diameter()) as f32 / 2.0).fold(0.0f32, f32::max);
        let rects = exploded_rects(&mesh);
        assert!(!rects.is_empty());
        for (i, a) in rects.iter().enumerate() {
            assert!(a.3 < -rmax, "item {i} reaches the airframe band: {a:?}");
            for (j, b) in rects.iter().enumerate().skip(i + 1) {
                assert!(!rects_overlap(*a, *b), "items {i} and {j} overlap: {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn the_example_rocket_explodes_into_separate_parts() {
        let rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        assert_separate_and_clear_of_the_airframe(&rocket);
    }

    #[test]
    fn a_coupler_with_a_bulkhead_and_a_streamer_inside_explodes_into_separate_parts() {
        let mut rocket = Rocket::default();
        rocket.insert(0, nose()).unwrap();
        let tube_id = rocket.insert(1, tube()).unwrap();
        rocket.attach_internal(tube_id, 0.1, InternalKind::Coupler { outer_diameter: Some(0.09), thickness: 0.002, length: 0.2, bay: None }).unwrap();
        rocket.attach_internal(tube_id, 0.15, InternalKind::Bulkhead(Bulkhead::new(0.005).with_outer(0.08).with_hole(Hole::Solid))).unwrap();
        let deploy = Default::default();
        rocket.attach_internal(tube_id, 0.12, InternalKind::Streamer { length: 0.3, width: 0.05, cd: 0.8, deploy }).unwrap();
        assert_separate_and_clear_of_the_airframe(&rocket);
    }

    #[test]
    fn the_layout_ignores_the_selection() {
        let rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        let db = MotorDb::bundled();
        let plain = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() });
        let id = rocket.internals().first().expect("the example has internal parts").id;
        let picked = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), selected: Some(id), hovered: Some(id), ..Marks::default() });
        let offsets = |m: &Mesh| m.leaders.iter().map(|l| l.offset).collect::<Vec<_>>();
        assert_eq!(offsets(&plain), offsets(&picked));
    }

    /// Picks up the airframe part of `rocket` carrying the most, as a drag does.
    fn pick_up(rocket: &Rocket) -> (Rocket, Origin, usize) {
        let id =
            rocket.parts().iter().max_by_key(|p| rocket.radials().iter().filter(|r| r.parent == p.id).count() + rocket.internals_of(p.id).count()).unwrap().id;
        let index = rocket.index_of(id).unwrap();
        let mut rest = rocket.clone();
        let (radials, internals) = (rest.take_radials(id), rest.take_internals(id));
        let part = rest.remove(id).unwrap();
        (rest, Origin { part, radials, internals }, index)
    }

    #[test]
    fn a_carried_ghost_is_the_part_landed_with_all_it_carries_in_every_layer() {
        let rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        let db = MotorDb::bundled();
        let whole = Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() });
        let (rest, origin, index) = pick_up(&rocket);
        assert!(!origin.radials.is_empty() && !origin.internals.is_empty(), "the example's busiest part carries fins and internals");
        let (kind, base) = (origin.part.kind.clone(), Some(&rocket));
        let ghost = Mesh::from_rocket(
            &rest,
            Marks { ghost: Some(Ghost { index, kind: &kind, carried: Some(Carried { origin: &origin, base }) }), motors: Some(&db), ..Marks::default() },
        );
        // Landed where it was: the same geometry as the whole rocket, the part and all it carries in the ghost state.
        assert_eq!(ghost.vertices.len(), whole.vertices.len());
        for layer in [LAYER_SHELL, LAYER_RADIAL, LAYER_INTERNAL] {
            let count = |m: &Mesh| m.vertices.iter().filter(|v| v.layer == layer).count();
            assert_eq!(count(&ghost), count(&whole), "layer {layer}");
        }
        assert!(ghost.vertices.iter().any(|v| v.layer == LAYER_RADIAL && v.state == GHOST));
        assert!(ghost.vertices.iter().any(|v| v.layer == LAYER_INTERNAL && v.state == GHOST));
        // Every internal item (and loaded motor) is laid out in the exploded view as in the whole rocket.
        assert_eq!(ghost.leaders.len(), whole.leaders.len());
    }

    #[test]
    fn a_carried_ghost_moves_with_its_node_and_a_free_one_with_its_position() {
        let rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        let (rest, origin, index) = pick_up(&rocket);
        let kind = origin.part.kind.clone();
        let carried = Carried { origin: &origin, base: None };
        let fin_z = |m: &Mesh, state: Option<f32>| {
            m.vertices.iter().filter(|v| v.layer == LAYER_RADIAL && state.is_none_or(|s| v.state == s)).map(|v| v.position[2]).fold(f32::MAX, f32::min)
        };
        let at = |node: usize| Mesh::from_rocket(&rest, Marks { ghost: Some(Ghost { index: node, kind: &kind, carried: Some(carried) }), ..Marks::default() });
        // At the node it came from the fins stand where they did; at a node that cannot take the part the ghost is the bare part.
        let whole = Mesh::from_rocket(&rocket, Marks::default());
        let here = at(index);
        assert!(fin_z(&here, Some(GHOST)) < f32::MAX && (fin_z(&here, None) - fin_z(&whole, None)).abs() < 1e-5, "the fins stand at the ghost's station");
        let refused = at(0);
        assert_eq!(fin_z(&refused, Some(GHOST)), f32::MAX, "a node the part cannot take shows no fins");
        // Free: the same part and fins, moved wholesale, and not listed as parts of the rocket.
        let bare = Mesh::from_rocket(&rest, Marks::default());
        let shift = Vec3::new(0.3, 0.2, 1.0);
        let free = Mesh::from_rocket(&rest, Marks { free: Some(Free { what: FreeKind::Axial(carried), at: shift }), ..Marks::default() });
        assert_eq!(free.parts.len(), bare.parts.len());
        let ghosted = |m: &Mesh| m.vertices.iter().filter(|v| v.state == GHOST).count();
        assert_eq!(ghosted(&bare), 0);
        assert!(free.vertices.iter().any(|v| v.state == GHOST && v.layer == LAYER_RADIAL));
        assert_eq!(free.vertices.len() - bare.vertices.len(), ghosted(&free));
        let free_min_z = free.vertices.iter().filter(|v| v.state == GHOST).map(|v| v.position[2]).fold(f32::MAX, f32::min);
        assert!(free_min_z >= shift.z - 1e-4);
    }

    #[test]
    fn a_held_radial_group_and_internal_part_are_ghosts_in_the_air_without_their_stand_in() {
        let rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        let bare = Mesh::from_rocket(&rocket, Marks::default());
        let ghosted = |m: &Mesh, layer: f32| m.vertices.iter().filter(|v| v.state == GHOST && v.layer == layer).count();
        let at = Vec3::new(0.2, 0.1, 0.5);
        let fins = RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.06, sweep: 0.04, thickness: 0.003 };
        let group = |count| {
            let what = FreeKind::Radial { kind: &fins, count, angle: 0.0, radius: 0.04 };
            Mesh::from_rocket(&rocket, Marks { free: Some(Free { what, at }), ..Marks::default() })
        };
        let three = group(3);
        // Only the copies are added (the tube they stand on is not drawn); more copies are more triangles; nothing is listed or bounded.
        assert!(ghosted(&three, LAYER_RADIAL) > 0 && three.vertices.len() - bare.vertices.len() == ghosted(&three, LAYER_RADIAL));
        assert_eq!(ghosted(&three, LAYER_SHELL), 0);
        assert_eq!(ghosted(&group(6), LAYER_RADIAL), 2 * ghosted(&three, LAYER_RADIAL));
        assert_eq!((three.parts.len(), three.min, three.max), (bare.parts.len(), bare.min, bare.max));
        // The group stands where it is held: its fore end at `at.z`.
        let fore = three.vertices.iter().filter(|v| v.state == GHOST).map(|v| v.position[2]).fold(f32::MAX, f32::min);
        assert!((fore - at.z).abs() < 0.02, "{fore}");

        let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
        let what = FreeKind::Internal { kind: &ring, bore: 0.06 };
        let held = Mesh::from_rocket(&rocket, Marks { free: Some(Free { what, at }), ..Marks::default() });
        let all_ghosts = held.vertices.iter().filter(|v| v.state == GHOST).count();
        assert!(ghosted(&held, LAYER_INTERNAL) > 0 && held.vertices.len() - bare.vertices.len() == all_ghosts);
        assert_eq!(ghosted(&held, LAYER_SHELL), 0);
        // Auto-sized for the bore it was asked for: a ring that fills the Ø60 bore, up to its wall.
        let widest =
            held.vertices.iter().filter(|v| v.state == GHOST).map(|v| (v.position[0] - at.x).abs().max((v.position[1] - at.y).abs())).fold(0.0f32, f32::max);
        assert!((widest - 0.03).abs() < 0.002, "{widest}");
    }

    #[test]
    fn a_free_stack_instance_draws_every_member_end_to_end() {
        let mut parts = Rocket::default();
        for length in [0.2, 0.3, 0.1] {
            parts.insert(parts.parts().len(), PartKind::BodyTube { length, diameter: 0.06 }).unwrap();
        }
        let def = bowshock_model::AssemblyDef::from_rocket(bowshock_model::AssemblyId::random(), 1, "three tubes", &parts).unwrap();
        let at = Vec3::new(0.0, 0.0, 1.0);
        let free = Mesh::from_rocket(&Rocket::default(), Marks { free: Some(Free { what: FreeKind::Instance(&def), at }), ..Marks::default() });
        let (lo, hi) =
            free.vertices.iter().filter(|v| v.state == GHOST).map(|v| v.position[2]).fold((f32::MAX, f32::MIN), |(lo, hi), z| (lo.min(z), hi.max(z)));
        assert!((lo - 1.0).abs() < 1e-3 && (hi - 1.6).abs() < 1e-3, "all three tubes (0.6 m) are drawn from the hold point: {lo}..{hi}");
        assert!(free.vertices.iter().all(|v| v.state == GHOST));
    }

    /// The cost of building the mesh once per cursor move while a part is held in the air, on the example rocket. Run with
    /// `cargo test --release -p bowshock free_ghost_cost -- --ignored --nocapture`.
    #[test]
    #[ignore = "a measurement, not a check"]
    fn free_ghost_cost_per_cursor_move() {
        let rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).unwrap();
        let db = MotorDb::bundled();
        let timed = |what: &dyn Fn(f32) -> Mesh| {
            let start = std::time::Instant::now();
            let mut vertices = 0;
            for i in 0..50 {
                vertices = what(i as f32 * 0.01).vertices.len();
            }
            (start.elapsed().as_secs_f64() * 1000.0 / 50.0, vertices)
        };
        let tube = PartKind::BodyTube { length: 0.3, diameter: 0.1 };
        let (rest, origin, _) = pick_up(&rocket);
        let origin_bin = held::bin_origin(&tube);
        let fins = RadialKind::FinSet { root_chord: 0.1, tip_chord: 0.05, span: 0.06, sweep: 0.04, thickness: 0.003 };
        let (without, v0) = timed(&|_| Mesh::from_rocket(&rocket, Marks { motors: Some(&db), ..Marks::default() }));
        let (axial, v1) = timed(&|x| {
            let what = FreeKind::Axial(Carried { origin: &origin_bin, base: None });
            Mesh::from_rocket(&rocket, Marks { motors: Some(&db), free: Some(Free { what, at: Vec3::new(x, 0.0, 0.0) }), ..Marks::default() })
        });
        let (picked, v2) = timed(&|x| {
            let what = FreeKind::Axial(Carried { origin: &origin, base: Some(&rocket) });
            Mesh::from_rocket(&rest, Marks { motors: Some(&db), free: Some(Free { what, at: Vec3::new(x, 0.0, 0.0) }), ..Marks::default() })
        });
        let (radial, v3) = timed(&|x| {
            let what = FreeKind::Radial { kind: &fins, count: 3, angle: 0.0, radius: 0.04 };
            Mesh::from_rocket(&rocket, Marks { motors: Some(&db), free: Some(Free { what, at: Vec3::new(x, 0.0, 0.0) }), ..Marks::default() })
        });
        println!("rocket alone: {without:.2} ms ({v0} vertices); bin tube held: {axial:.2} ms ({v1}); picked-up part held: {picked:.2} ms ({v2}); fins held: {radial:.2} ms ({v3})");
    }

    #[test]
    fn a_custom_mesh_keeps_its_three_ranges_and_bounds() {
        let v = |x: f32, y: f32| GpuVertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            explode: [0.0; 3],
            edge: super::super::solids::NO_EDGE,
            state: NORMAL,
            material: 0.0,
            system: 0.0,
            layer: 0.0,
            owner: 0.0,
        };
        let mesh = Mesh::custom(vec![v(0.0, 0.0); 3], vec![v(1.0, -2.0); 3], vec![v(5.0, 3.0); 6]);
        assert_eq!((mesh.inner.clone(), mesh.caps.clone(), mesh.outer.clone()), (0..3, 3..6, 6..12));
        assert_eq!((mesh.min, mesh.max), (Vec3::new(0.0, -2.0, 0.0), Vec3::new(5.0, 3.0, 0.0)));
        assert!(mesh.parts.is_empty() && mesh.leaders.is_empty());
        assert_ne!(mesh.id, Mesh::custom(Vec::new(), Vec::new(), Vec::new()).id);
        assert_eq!(Mesh::custom(Vec::new(), Vec::new(), Vec::new()).min, Vec3::ZERO);
    }
}
