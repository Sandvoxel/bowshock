//! The model mesh: everything the viewport draws of a [`Rocket`] as one triangle list in three draw ranges. Vertices carry their
//! part's system, layer and exploded offset, so view modes are decided in the shader; only the [`Cut`] changes the geometry.

mod bore;
mod build;
mod build_internal;
mod builder;
mod discs;
mod exploded;
#[cfg(test)]
mod tests;

use std::f32::consts::PI;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

use bowshock_model::{AssemblyDef, InternalKind, ParkedId, PartId, PartKind, RadialKind, Rocket, System};
use bowshock_motors::MotorDb;
use glam::Vec3;

use super::held::{self, Origin};
use super::scene::{GHOST, GHOST_LIT};
use super::solids::GpuVertex;
use builder::Builder;

pub use bore::{cup_wall_shape, internal_shape, InternalShape};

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

/// The part of the cutaway that is removed: a wedge about the axis, `span` wide, centred on direction `centre` in the XY plane
/// (an angle from +X towards +Y). The default is the left half, which faces the home view and the side-on profile.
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
    pub fn removes(self, xy: glam::Vec2) -> bool {
        use glam::Vec2;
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
    /// Parked sections drawn as ghosts beside the rocket (see [`ParkedMark`]); never part of the rocket, listed in [`Mesh::parked`].
    pub parked: &'a [ParkedMark<'a>],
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

/// A parked section drawn as a ghost: its parts with the fore face on the axis at `at`.
#[derive(Debug, Clone, Copy)]
pub struct ParkedMark<'a> {
    pub id: ParkedId,
    pub def: &'a AssemblyDef,
    /// World position of the section's fore face on its own axis.
    pub at: Vec3,
    /// Under the cursor or selected: drawn more opaque.
    pub lit: bool,
}

/// World bounds of a parked section's ghost.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParkedBox {
    pub id: ParkedId,
    pub min: Vec3,
    pub max: Vec3,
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
    /// The parked sections drawn beside the rocket (their ghosts are in the vertices, outside `min`/`max` and `parts`).
    pub parked: Vec<ParkedBox>,
}

static NEXT_MESH_ID: AtomicU64 = AtomicU64::new(1);

impl Mesh {
    /// The rocket as a mesh, each part at its station (world z, metres). A ghost that carries what it was picked up with is that
    /// part landed as a drop would land it, all in the ghost state; one pulled free is its own small rocket at the cursor.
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
                mesh.append(part, free.at, GHOST);
            }
        }
        for parked in marks.parked {
            if let Some(part) = Mesh::free_part(&FreeKind::Instance(parked.def), marks.motors, marks.cut) {
                let (mut min, mut max) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
                for v in part.vertices.iter().filter(|v| v.state == GHOST) {
                    let p = Vec3::from(v.position) + parked.at;
                    min = min.min(p);
                    max = max.max(p);
                }
                if min.x <= max.x {
                    mesh.parked.push(ParkedBox { id: parked.id, min, max });
                }
                mesh.append(part, parked.at, if parked.lit { GHOST_LIT } else { GHOST });
            }
        }
        mesh
    }

    /// A held part as a mesh of its own at the origin (its fore end on the axis at `z = 0`): only the ghost-state part and what it
    /// carries, without the stand-in tube. `None` when the stand-in cannot be made.
    fn free_part(what: &FreeKind, motors: Option<&MotorDb>, cut: Cut) -> Option<Mesh> {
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
    fn append(&mut self, other: Mesh, shift: Vec3, state: f32) {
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
                v.state = state;
                v
            }));
            ranges.push(start..vertices.len() as u32);
        }
        self.vertices = vertices;
        let mut ranges = ranges.into_iter();
        (self.inner, self.caps, self.outer) = (ranges.next().unwrap_or(0..0), ranges.next().unwrap_or(0..0), ranges.next().unwrap_or(0..0));
    }

    pub fn is_empty(&self) -> bool {
        self.vertices.is_empty()
    }

    /// A mesh of triangles made elsewhere (a part as it will be 3D printed): `inner` internal solids, `caps` cutaway faces and `outer`
    /// the airframe and radial parts, in the vertices' layers and states (see [`GpuVertex`]). It has no parts to pick and no leaders.
    pub fn custom(inner: Vec<GpuVertex>, caps: Vec<GpuVertex>, outer: Vec<GpuVertex>) -> Mesh {
        Mesh::assemble(inner, caps, outer, Vec::new(), Vec::new())
    }

    fn from_sinks(b: Builder) -> Mesh {
        Mesh::assemble(b.inner.vertices, b.caps.vertices, b.outer.vertices, b.parts, b.leaders)
    }

    fn assemble(inner: Vec<GpuVertex>, caps: Vec<GpuVertex>, outer: Vec<GpuVertex>, parts: Vec<PartBox>, leaders: Vec<Leader>) -> Mesh {
        let (n_inner, n_caps, n_outer) = (inner.len() as u32, caps.len() as u32, outer.len() as u32);
        let mut vertices = inner;
        vertices.extend(caps);
        vertices.extend(outer);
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
            parts,
            leaders,
            parked: Vec::new(),
        }
    }

    /// World bounds of part `id`.
    pub fn part_bounds(&self, id: PartId) -> Option<&PartBox> {
        self.parts.iter().find(|p| p.id == id)
    }
}

/// The shader's system colour slot: 0 structure, 1 aero, 2 propulsion, 3 recovery, 4 avionics.
fn system_slot(system: System) -> f32 {
    match system {
        System::Structure => 0.0,
        System::Aero => 1.0,
        System::Propulsion => 2.0,
        System::Recovery => 3.0,
        System::Avionics => 4.0,
    }
}
