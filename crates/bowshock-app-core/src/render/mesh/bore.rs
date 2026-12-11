//! How internal parts are drawn: the radii they fill inside the airframe's bores, their extents, tube centres and pickable shapes.

use bowshock_model::{InternalKind, InternalPart, MassRole, Part, Rocket, CHARGE_LENGTH};

use super::{BOX_ASPECT, CORD_RADIUS, CORD_SWING, INSET, MIN_WALL};
use crate::render::solids::GpuVertex;

/// The radii `(outer, inner)` internal part `part` of `rocket` is drawn with: its resolved ones, held a hair inside the bore
/// it sits in (see [`parent_bore_radius`]). `None` if it is not an internal part of `rocket`.
pub(super) fn drawn_radii(rocket: &Rocket, part: &InternalPart) -> Option<(f32, f32)> {
    let res = rocket.resolved(part.id)?;
    let (od, id_) = (res.outer_diameter as f32, res.inner_diameter as f32);
    // Drawn a hair inside the parent's bore as it is drawn: a part as wide as the bore (a body tube that is its own motor mount,
    // a coupler) would share the shell's surface and flicker against it.
    let ro = (od / 2.0).min(parent_bore_radius(rocket, part));
    Some((ro, (id_ / 2.0).min(ro)))
}

/// Where the tubes of internal part `part` stand across the rocket's axis, `(x, y)` in metres: the middle for a lone tube, the centres of a cluster's
/// pattern otherwise ([`MotorCluster::offsets`](bowshock_model::MotorCluster::offsets)).
pub(super) fn tube_centres(rocket: &Rocket, part: &InternalPart) -> Vec<(f32, f32)> {
    match (part.cluster_of(), rocket.resolved(part.id)) {
        (Some(c), Some(res)) => c.offsets(res.outer_diameter).into_iter().map(|(x, y)| (x as f32, y as f32)).collect(),
        _ => vec![(0.0, 0.0)],
    }
}

/// Moves vertices `by` across the axis.
pub(super) fn shift_across(vertices: &mut [GpuVertex], by: (f32, f32)) {
    for v in vertices {
        v.position[0] += by.0;
        v.position[1] += by.1;
    }
}

/// The radius of the bore (metres) of airframe part `p` at `z` from its fore face: its outer radius less the wall as drawn.
fn bore_radius(p: &Part, z: f64) -> f32 {
    p.kind.radius_at(z) as f32 - (p.thickness as f32).max(MIN_WALL)
}

/// The radius internal part `part` may fill: the bore of the part it sits in, held a hair inside; an inner tube also stays inside
/// the narrowest bore along it ([`narrowest_bore_along`]), so a mount reaching into a boattail or nose cone does not pierce the skin.
pub(super) fn parent_bore_radius(rocket: &Rocket, part: &InternalPart) -> f32 {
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
pub(super) fn drawn_extent(kind: &InternalKind, ro: f32, ri: f32) -> (f32, f32, f32) {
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
