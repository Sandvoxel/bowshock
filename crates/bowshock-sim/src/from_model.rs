//! Bridge from the rocket document ([`bowshock_model::Rocket`]) and the motor database ([`bowshock_motors::MotorDb`]) to the
//! simulation inputs of this crate ([`Vehicle`], [`RecoveryDevice`], [`SimInput`]), plus the live numbers the builder shows
//! (static balance, [`Balance`], and the health list, [`warnings`]).
//!
//! # Mapping
//!
//! * **Body.** Every axial part becomes a [`BodySegment`] at its station, with the roughness of its
//!   [`Finish`](bowshock_model::Finish). The sim knows five nose families (conical, tangent ogive, Von Karman, elliptical and
//!   the K = 0.5 parabola); a model nose of one of the first four maps straight across, and the rest (the model's K = 1
//!   parabola, power series, Haack series with `C != 0`) map to whichever of the five has the least RMS radius error over the
//!   profile for that length and diameter.
//! * **Fins.** A trapezoidal or elliptical fin set maps one to one. A freeform fin becomes the *equivalent trapezoid*: its root
//!   is the edge between the polygon's first and last points, its tip chord follows from the polygon's area and span
//!   (`A = (c_r + c_t) span / 2`; a polygon fuller than a triangle on its root gets its root chord shrunk instead, tip chord
//!   0) and its sweep from the polygon's chordwise centroid. So area, span and centroid carry over exactly and the Barrowman
//!   fin lift and CP stay close. Launch lugs and rail buttons become one [`Protuberance`] per copy.
//! * **Pods.** A pod set ([`RadialKind::Pod`], the strap-ons and radial tubes of a multi-body rocket) flies as parallel bodies
//!   (Barrowman 1967; Niskanen 2009, section 3.2: the normal force and drag of the components of a pod are added to the rocket's,
//!   all on the rocket's reference area): **each copy is a body of its own.** The aerodynamics of this crate are built around
//!   one axisymmetric stack, so the segments of every pod copy are put ahead of the core's in [`Vehicle::body`], each copy at
//!   the pod's station (`PodFrame::station`) plus the segment's local station and closed by a zero-size tube (the "separator")
//!   so its neighbours see no step in radius. Per copy that gives
//!   - Barrowman (1967) normal force and CP of the pod's nose and transitions, `CN_alpha = 2 (A_aft - A_fore) / A_ref` at the
//!     segment's own CP station, summed over the copies; a pod tube has none (its cross-flow body lift is the sim's usual
//!     `eta Cd_n A_plan sin^2 alpha` Jorgensen crossflow term);
//!   - skin friction on the pod's wetted area (the rocket's flat-plate `C_f`, one `C_f` for the whole rocket length applied to every
//!     component's wetted area, Niskanen 2009 section 3.4.2),
//!     nose pressure drag from the same tables as the core's nose, and the base drag of its own aft face (the core's base and
//!     motor-exhaust handling stay with the core's last segment, so nothing is counted twice);
//!   - the fins of pod parts as [`FinSet`]s with `body_radius` the radius of the pod part under them, at the pod's station plus
//!     their station in the pod, `count` = fins x pod copies (the Barrowman fin lift is linear in the number of fins);
//!     lugs and rail buttons on pod parts as one [`Protuberance`] per copy.
//!   - a pod that is **open** (only body tubes, nothing inside, see `PodBody::is_open_tube`) is not a body: air flows through it.
//!     It becomes a [`TubeFinSet`] (one per run of butted tubes, one tube per copy) with the tube fin aerodynamics of
//!     [`crate::tube_fins`]: ring-airfoil lift and Mach-dependent fin CP, outer-surface friction, the bore's pressure drop and the
//!     interstice drag, and no base drag, instead of the three items above. A pod with a nose, a transition or anything inside
//!     is a body, whatever its aft end.
//!
//!   The reference diameter stays the core's. Not modelled: the interference between a pod and the core or the other pods
//!   (wake, junction shock, the fin-body factor of the core fins) and the pod's off-axis moment arm; each pod's lift acts at its
//!   own CP. A pod flies with the stage of the core part it stands on, so it leaves with that stage and in
//!   [`Phase::UpperFrom`] the pods of lower stages are dropped; the flight's separation cuts the body list by station, so a pod
//!   that straddles a stage joint is cut there. A parachute in a pod is one per copy. A pod's **motor mount** is a strap-on
//!   booster (here a strap-on shares the ignition of
//!   the stage they stand on): it holds one motor per pod copy, and those motors are lit with, and fly with, the stage of the
//!   core part the pod stands on ([`Rocket::stage_of`]), on the stage's own ignition [`Timing`]. The sim carries one motor
//!   per stage, so the stage's own motor and the pod motors fly as one *equivalent* motor: the thrust curve is the pointwise
//!   sum (resampled on the union of the time points, zero after each motor's burnout), the masses are the sums, the CG is
//!   the loaded-mass-weighted mean of the motors' middles, the burn lasts as long as the longest, the length and diameter are
//!   the core motor's (a pod motor's exhaust is its pod's own base) and the ejection delay is the core motor's (the first pod
//!   motor's with no core motor). [`balance`] and the thrust-to-weight use the individual motors, each at its own mount.
//! * **Stages.** Model stages ([`Rocket::stages`], stage 1 the aft-most and first to fire) are the sim's `stages` in the same
//!   order (model stage `n` is sim stage `n - 1`). A stage's dry mass is every part (axial, radial, internal) whose
//!   [`Rocket::stage_of`] is that stage, combined with [`MassProps::combine`](bowshock_model::MassProps::combine); the whole
//!   of a part counts toward its stage even when a malformed stage boundary falls inside it (the app flags that, see
//!   [`warnings`]). The motor is the one the **active configuration** puts in the stage's mount; when several mounts of one stage hold a
//!   motor (separate tubes, not a cluster) only the *first* (fore-most) is flown and [`warnings`] says so.
//! * **Motor clusters.** A mount that is a cluster ([`MotorCluster`](bowshock_model::MotorCluster): `count` identical tubes in a pattern about
//!   the axis, each holding the slot's motor) flies all its motors as ONE equivalent motor, like the strap-on pods' (see above):
//!   - **thrust** is `N` times the motor's curve along the axis (every motor lit together; the per-motor ignition reliability of a real
//!     cluster, one motor failing to light, is not modelled), the loaded and propellant masses are `N` times the motor's and the CG is the motor's
//!     (they are side by side, at one station);
//!   - **inertia**: the motors are `N` cylinders of the motor's own length and diameter, each its own casing and burning propellant about its own
//!     axis, moved off the stage axis by the parallel-axis theorem: `m r^2` about the long axis and, averaged over the directions the
//!     offsets point in, `m r^2 / 2` about a transverse axis through the CG, with `r^2` the pattern's mean squared offset
//!     ([`StageMotor::lateral_r2`]; the same averaging the model uses for every off-axis part). For three or more tubes in a ring that average
//!     is exact; for a pair it is the mean over its turn.
//!   - **base and jet**: the airframe base is the body's, unchanged. The base-drag jet model ([`crate::aero::jet`]: Brazzel, Moore & Hymer) is
//!     for ONE central jet, and no multi-nozzle (cluster) correlation exists in its cited sources (Moore & Hymer: "more validation is
//!     needed ... combined effects of ..."; `docs/research/aero/lit-drag.md`), so the `N` nozzle exits are taken as one jet of their summed area
//!     (`N` times one exit; [`ThrustCurve::nozzle_exit_area`](crate::vehicle::ThrustCurve::nozzle_exit_area)), centred, with the total thrust.
//!     That is **an approximation**: the exit area removed from the base annulus is right, the jet's shape is not. The same total area is
//!     what the ambient-pressure term of the thrust acts on, which is exact (it is linear in area).
//!   - **overhang drag** of motors sticking out of the back of the tube is not modelled (internal parts have no aerodynamics, see below).
//! * **Internals reaching out of the airframe.** A motor mount (any inner tube) may stick out of the back of its body tube, or run
//!   up out of the front of it into the section ahead ([`Rocket::internal_offset`](bowshock_model::Rocket::internal_offset)). As in
//!   OpenRocket, internal components have no aerodynamics: the body, its length and its base (and the base drag, with the exhaust
//!   taking its share of it) are the airframe's, so they do not move with a mount, and a mount hanging out of the back is not a
//!   boat-tail or a longer body. What does follow it is everything built on stations: its mass and the motor's (the dry CG, [`balance`],
//!   the motor's [`StageMotor::mount_aft_station`]) and the staging (a separation joint lies at or aft of the upper stage's mount
//!   reach, [`Rocket::stages`]). A rocket with nothing outside its airframe builds exactly the vehicle it did.
//! * **Staging.** The configuration's stage events become [`Timing`]s: a stage's separation event is [`StageMass::separation`]
//!   and the ignition event of the stage its motor sits in is [`StageMotor::ignition`] (burnout, separation, time from
//!   launch, altitude, each with its delay; events the configuration does not set take the defaults of
//!   [`StageEvent::default_of`](bowshock_model::StageEvent::default_of)). The separation and the ignition are independent
//!   instants: with the default "ignites on separation, 0 s" the upper stage lights the moment the stage below lets go. The
//!   motor's ejection delay is the slot's delay, `None` for a plugged motor.
//! * **Ballast.** The active configuration's ballast (see [`Configuration::ballast`](bowshock_model::Configuration::ballast))
//!   is dry mass of the stage whose span holds its station, so [`balance`], the flight and the stability margin carry it.
//! * **Recovery.** A parachute or streamer deploys as the active configuration says
//!   ([`Rocket::active_deployment`]), which is the part's own value unless the configuration overrides it.
//! * **Phases.** [`Phase::UpperFrom`] flies the upper stack alone: lower stages, and the geometry aft of their joint, are
//!   dropped (with [`Vehicle::truncated`]), the first remaining motor ignites at launch, and recovery devices are re-indexed.
//!
//! References: Barrowman (1967); Niskanen (2009) thesis, sections 3.2 and 3.4.

use std::f64::consts::PI;
use std::fmt;

use bowshock_model as model;
use bowshock_model::{DeployEvent, EventKind, InternalKind, MotorMount, MotorRef, PartId, RadialKind, Rocket, Stage, StageIssue, StageTrigger};
use bowshock_motors::{Motor, MotorDb};

use crate::aero::Aero;
use crate::atmosphere::Atmosphere;
use crate::flight::{Deploy, Descent, DescentJoint, DescentSection, Launch, RecoveryDevice, SimInput};
use crate::vehicle::{
    BodyKind, BodySegment, FinCrossSection, FinPlanform, FinSet, Label, Labels, MassProps, NoseShape, Protuberance, StageMass, StageMotor, ThrustCurve, Timing,
    Trigger, TubeFinSet, Vehicle,
};
use crate::G0;

/// Thrust-to-weight ratio at liftoff below which the rocket is flagged (the NAR safety-code rule of thumb is 5:1).
pub const MIN_THRUST_TO_WEIGHT: f64 = 5.0;
/// How much larger than a mount's bore a motor may be before it is flagged (m).
pub const FIT_TOL: f64 = 0.5e-3;
/// How deep a coupler must go into each tube it joins, in body diameters, before the joint is flagged.
pub const COUPLER_DEPTH: f64 = 1.0;
/// Launch lug wall: a tenth of its diameter, at most a millimetre (the same wall the model's mass uses).
const LUG_WALL_MAX: f64 = 0.001;

/// Which part of the stack flies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Phase {
    /// The whole rocket from the pad.
    #[default]
    Full,
    /// Only the stack from model stage `k` upward (`Stage::index`, from 1) flies, as if lit on the pad. `UpperFrom(1)` (and
    /// `UpperFrom(0)`) is the same as [`Phase::Full`].
    UpperFrom(usize),
}

impl Phase {
    /// The first model stage index (from 1) that flies.
    pub fn first_stage(self) -> usize {
        match self {
            Phase::Full => 1,
            Phase::UpperFrom(k) => k.max(1),
        }
    }
}

/// Why the model could not be turned into a simulation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeError {
    /// The rocket has no airframe parts.
    EmptyRocket,
    /// The phase names a stage the rocket does not have (its index from 1).
    NoSuchStage(usize),
    /// The active configuration names a motor that is not in the database (its designation).
    UnknownMotor(String),
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BridgeError::EmptyRocket => f.write_str("the rocket has no parts"),
            BridgeError::NoSuchStage(n) => write!(f, "the rocket has no stage {n}"),
            BridgeError::UnknownMotor(d) => write!(f, "motor {d} is not in the motor database"),
        }
    }
}

impl std::error::Error for BridgeError {}

// ---- vehicle ------------------------------------------------------------------------------------------------------------

/// Maps a model nose shape to the nearest of the sim's five (see the module docs). `length` is the length of the sharp profile.
fn nose_shape(shape: model::NoseShape, length: f64, diameter: f64) -> NoseShape {
    match shape {
        model::NoseShape::Conical => return NoseShape::Conical,
        model::NoseShape::TangentOgive => return NoseShape::TangentOgive,
        model::NoseShape::VonKarman => return NoseShape::VonKarman,
        model::NoseShape::Elliptical => return NoseShape::Elliptical,
        _ => {}
    }
    if length <= 0.0 || diameter <= 0.0 {
        return NoseShape::Conical;
    }
    const SAMPLES: usize = 32;
    let model_nose = model::PartKind::NoseCone { shape, length, diameter, tip_radius: 0.0 };
    let error = |candidate: NoseShape| -> f64 {
        let seg = BodySegment {
            station: 0.0,
            length,
            fore_radius: 0.0,
            aft_radius: diameter / 2.0,
            kind: BodyKind::Nose(candidate),
            tip_radius: 0.0,
            roughness: 0.0,
            aft_bore_radius: 0.0,
        };
        (1..SAMPLES)
            .map(|i| {
                let x = length * i as f64 / SAMPLES as f64;
                (seg.radius_at(x) - model_nose.radius_at(x)).powi(2)
            })
            .sum::<f64>()
    };
    [NoseShape::Conical, NoseShape::TangentOgive, NoseShape::VonKarman, NoseShape::Elliptical, NoseShape::Parabolic]
        .into_iter()
        .min_by(|a, b| error(*a).total_cmp(&error(*b)))
        .unwrap_or(NoseShape::Conical)
}

fn body_segment(part: &model::Part, station: f64) -> BodySegment {
    // A blunted nose is the sharp nose of its family with the tip sphere on it: the family is matched on the sharp profile (the
    // nose's length with the cut-off added back), and the segment keeps the length as built.
    let blunt = part.kind.nose_blunt();
    let kind = match part.kind {
        model::PartKind::NoseCone { shape, length, diameter, .. } => BodyKind::Nose(nose_shape(shape, blunt.map_or(length, |b| b.sharp_length), diameter)),
        model::PartKind::BodyTube { .. } => BodyKind::Tube,
        model::PartKind::Transition { .. } => BodyKind::Transition,
    };
    BodySegment {
        station,
        length: part.kind.length(),
        fore_radius: part.kind.fore_diameter() / 2.0,
        aft_radius: part.kind.aft_diameter() / 2.0,
        kind,
        tip_radius: blunt.map_or(0.0, |b| b.tip_radius),
        roughness: part.finish.roughness(),
        aft_bore_radius: part.aft_bore_radius().unwrap_or(0.0),
    }
}

fn cross_section(section: model::FinSection) -> FinCrossSection {
    match section {
        model::FinSection::Square => FinCrossSection::Square,
        model::FinSection::Rounded => FinCrossSection::Rounded,
        model::FinSection::Airfoil => FinCrossSection::Airfoil,
        model::FinSection::DoubleWedge => FinCrossSection::DoubleWedge,
        model::FinSection::Hexagonal(f) => FinCrossSection::Hexagonal(model::FinSection::clamp_wedge_fraction(f)),
        model::FinSection::Biconvex => FinCrossSection::Biconvex,
    }
}

/// The trapezoid with the same area, span and chordwise centroid as a freeform fin, as
/// `(root leading edge offset, root chord, tip chord, span, sweep)` with the offset along the group's `z` axis. `None` for a
/// degenerate polygon (no area, no span or no root).
fn equivalent_trapezoid(kind: &RadialKind) -> Option<(f64, f64, f64, f64, f64)> {
    let RadialKind::FreeformFin { points, .. } = kind else {
        return None;
    };
    let (first, last) = (points.first()?, points.last()?);
    let (area, span, (centroid_z, _)) = (kind.fin_area()?, kind.fin_span()?, kind.fin_centroid()?);
    let root_le = first.0.min(last.0);
    let mut root = (last.0 - first.0).abs();
    if area <= 0.0 || span <= 0.0 || root <= 0.0 {
        return None;
    }
    let mut tip = 2.0 * area / span - root;
    if tip < 0.0 {
        tip = 0.0;
        root = 2.0 * area / span;
    }
    // A trapezoid with its leading edge square to the root (sweep 0): centroid by splitting into a `tip` x `span` rectangle and
    // the triangle (signed) that makes up the rest of the root. Sweeping by `s` shears it, moving the centroid by
    // `s * (centroid height / span)`.
    let z0 = (tip * span * tip / 2.0 + (root - tip) * span / 2.0 * (2.0 * tip + root) / 3.0) / area;
    let centroid_h = span * (root + 2.0 * tip) / (3.0 * (root + tip));
    let sweep = (centroid_z - root_le - z0) * span / centroid_h;
    Some((root_le, root, tip, span, sweep))
}

/// Adds radial group `r` as fin sets and protuberances. Copies with the same effective values (the group's with the copy's own
/// overrides on top) fly as one set, so a group with a canted fin B becomes a set of two and a set of one. A group on a pod
/// stands on every one of the pod's copies, at the angles `pod_angles` (`[0.0]` on the core), so each set counts that many
/// times the fins, each at the pod's angle plus its own.
///
/// Pushes a label per fin set and protuberance: the group's drag override is shared out over its sets in proportion to their
/// fin counts, and equally over its lugs and buttons. `whole` is the label of a pod whose own override replaces the drag of
/// everything on it (see [`pod_whole_label`]).
fn add_radial(
    rocket: &Rocket,
    r: &model::RadialPart,
    pod_angles: &[f64],
    whole: Option<&Label>,
    fins: &mut Vec<FinSet>,
    prots: &mut Vec<Protuberance>,
    labels: &mut Labels,
) {
    let (Some(station), Some(base)) = (rocket.radial_station(r), rocket.radial_base_radius(r)) else {
        return;
    };
    let (fins0, prots0) = (fins.len(), prots.len());
    let own = r.angles();
    for (params, copies) in copy_sets(r) {
        let (own, copies) = (&own, &copies);
        let angles: Vec<f64> = pod_angles.iter().flat_map(|&pod| copies.iter().map(move |&i| pod + own.get(i).copied().unwrap_or(0.0))).collect();
        let place = Placement { station, base, angles, parent: r.parent, bodies: pod_angles.len().max(1) as u32 };
        add_copies(r, &params, place, fins, prots);
    }
    let label = |share: f64| match whole {
        Some(w) => w.clone(),
        None => Label { name: r.display_name(), part: Some(r.id), cd_override: r.cd_override.map(|c| c * share) },
    };
    let total_fins: u32 = fins[fins0..].iter().map(|f| f.count).sum();
    for f in &fins[fins0..] {
        labels.fin_sets.push(label(f64::from(f.count) / f64::from(total_fins.max(1))));
    }
    let lugs = prots.len() - prots0;
    for _ in 0..lugs {
        labels.protuberances.push(label(1.0 / lugs as f64));
    }
}

/// The label every component of `pod` carries when the pod's own drag override replaces theirs: the pod's name and id with a
/// drag of 0 (the override itself goes on the pod's first component). `None` without a pod override.
fn pod_whole_label(pod: &model::RadialPart) -> Option<Label> {
    pod.cd_override.map(|_| Label { name: pod.display_name(), part: Some(pod.id), cd_override: Some(0.0) })
}

/// The label of an axial part's body segment, with `share` of its drag override.
fn part_label(p: &model::Part, share: f64) -> Label {
    Label { name: p.display_name(), part: Some(p.id), cd_override: p.cd_override.map(|c| c * share) }
}

/// Where a set of copies stands: `station` on a surface of radius `base` of body `parent`, one copy at each of `angles`
/// (rad), spread over `bodies` identical bodies (pod copies).
struct Placement {
    station: f64,
    base: f64,
    angles: Vec<f64>,
    parent: model::PartId,
    bodies: u32,
}

/// The copies of group `r` that fly as one set: those with the same effective values, in order of first appearance.
fn copy_sets(r: &model::RadialPart) -> Vec<(model::InstanceParams, Vec<usize>)> {
    let mut sets: Vec<(model::InstanceParams, Vec<usize>)> = Vec::new();
    for index in 0..usize::from(r.count.max(1)) {
        let params = r.effective(index);
        match sets.iter_mut().find(|(known, _)| *known == params) {
            Some((_, copies)) => copies.push(index),
            None => sets.push((params, vec![index])),
        }
    }
    sets
}

/// Which copies of which fin group each entry of [`vehicle`]'s `fin_sets` is, in the same order: `(group id, copy indices)`.
/// Lets a caller give a fin set its own material or report on it by part (every copy with its overrides applied).
///
/// The fin groups of the core come first, then those of the pods (see [`vehicle`]).
pub fn fin_set_sources(rocket: &Rocket) -> Vec<(model::PartId, Vec<usize>)> {
    let mut out = Vec::new();
    let pod_radials = rocket.pods().filter_map(|p| p.kind.pod_body()).flat_map(|b| b.radials());
    for r in rocket.radials().iter().chain(pod_radials) {
        if rocket.radial_station(r).is_none() || rocket.radial_base_radius(r).is_none() {
            continue;
        }
        for (params, copies) in copy_sets(r) {
            let flies = match &params.kind {
                RadialKind::FinSet { .. } | RadialKind::EllipticalFin { .. } => true,
                RadialKind::FreeformFin { .. } => equivalent_trapezoid(&params.kind).is_some(),
                _ => false,
            };
            if flies {
                out.push((r.id, copies));
            }
        }
    }
    out
}

/// The copies of the radial part `r` with the values `params`, standing where `place` says.
fn add_copies(r: &model::RadialPart, params: &model::InstanceParams, place: Placement, fins: &mut Vec<FinSet>, prots: &mut Vec<Protuberance>) {
    let Placement { station, base, angles, parent, bodies } = place;
    let count = angles.len() as u32;
    let fin = |station: f64, root_chord: f64, tip_chord: f64, span: f64, sweep: f64, thickness: f64, planform: FinPlanform| FinSet {
        count,
        station,
        body_radius: base,
        root_chord,
        tip_chord,
        span,
        sweep,
        thickness,
        cross_section: cross_section(r.cross_section),
        cant: params.cant,
        roughness: r.finish.roughness(),
        planform,
        mid_chord_cos: None,
        root_extent: None,
        angles: angles.clone(),
        parent,
        bodies,
    };
    match &params.kind {
        RadialKind::FinSet { root_chord, tip_chord, span, sweep, thickness } => {
            fins.push(fin(station, *root_chord, *tip_chord, *span, *sweep, *thickness, FinPlanform::Trapezoidal));
        }
        RadialKind::EllipticalFin { root_chord, span, thickness } => {
            fins.push(fin(station, *root_chord, 0.0, *span, 0.0, *thickness, FinPlanform::Elliptical));
        }
        RadialKind::FreeformFin { thickness, points } => {
            if let Some((le, root, tip, span, sweep)) = equivalent_trapezoid(&params.kind) {
                let mut f = fin(station + le, root, tip, span, sweep, *thickness, FinPlanform::Trapezoidal);
                f.mid_chord_cos = mean_mid_chord_cos(points);
                if let (Some(a), Some(b)) = (points.first(), points.last()) {
                    f.root_extent = Some((station + a.0.min(b.0), station + a.0.max(b.0)));
                }
                fins.push(f);
            }
        }
        RadialKind::LaunchLug { length, diameter } => {
            let wall = (diameter / 10.0).min(LUG_WALL_MAX);
            let lug = Protuberance::LaunchLug { station, length: *length, outer_diameter: *diameter, inner_diameter: (diameter - 2.0 * wall).max(0.0) };
            prots.extend(std::iter::repeat_n(lug, count as usize));
        }
        RadialKind::RailButton { height, diameter } => {
            let button = Protuberance::RailButton { station: station + diameter / 2.0, height: *height, diameter: *diameter };
            prots.extend(std::iter::repeat_n(button, count as usize));
        }
        // A pod is flown through its parts, not as a radial part (see `vehicle`).
        RadialKind::Pod { .. } => {}
    }
}

/// Span-averaged cosine of the local mid-chord sweep of a free-form fin outline (`(axial, span)` points from the root
/// leading edge round to the root trailing edge): the outline is cut into spanwise strips, the mid-chord point of each
/// strip edge found on the leading- and trailing-edge chains, and the cosine of each strip's mid-chord slope averaged
/// (the strip treatment of arbitrary fins of Niskanen 2009, §3.2.2). `None` for an outline without span or root.
fn mean_mid_chord_cos(points: &[(f64, f64)]) -> Option<f64> {
    const STRIPS: usize = 100;
    let span = points.iter().map(|p| p.1).fold(0.0, f64::max);
    let top = points.iter().position(|p| p.1 >= span)?;
    if span <= 0.0 || points.len() < 3 || top == 0 || top == points.len() - 1 {
        return None;
    }
    let top_last = points.iter().rposition(|p| p.1 >= span)?;
    let leading: Vec<(f64, f64)> = points[..=top].to_vec();
    let trailing: Vec<(f64, f64)> = points[top_last..].iter().rev().copied().collect();
    // Axial position where a chain (rising in span) first reaches span `y`.
    let at = |chain: &[(f64, f64)], y: f64| -> f64 {
        for w in chain.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            if y <= y1.max(y0) && y >= y0.min(y1) {
                return if (y1 - y0).abs() < 1e-15 { x1 } else { x0 + (x1 - x0) * (y - y0) / (y1 - y0) };
            }
        }
        chain.last().map_or(0.0, |p| p.0)
    };
    let mid = |y: f64| 0.5 * (at(&leading, y) + at(&trailing, y));
    let dy = span / STRIPS as f64;
    let sum: f64 = (0..STRIPS).map(|i| dy / (mid((i + 1) as f64 * dy) - mid(i as f64 * dy)).hypot(dy)).sum();
    Some(sum / STRIPS as f64)
}

/// The motor `reference` names in `motors`: the exact curve by id when the reference has one the database knows, else by
/// designation and manufacturer (see [`MotorDb::resolve`]).
pub fn find_motor<'a>(motors: &'a MotorDb, reference: &MotorRef) -> Option<&'a Motor> {
    motors.resolve(&reference.id, &reference.designation, &reference.manufacturer)
}

/// Index in `motors` of [`find_motor`]'s motor.
pub fn find_motor_index(motors: &MotorDb, reference: &MotorRef) -> Option<usize> {
    motors.resolve_position(&reference.id, &reference.designation, &reference.manufacturer)
}

/// The document's reference to `motor`: its designation, manufacturer and id, so the same curve is found again even when
/// another motor shares its designation.
pub fn motor_ref(motor: &Motor) -> MotorRef {
    MotorRef::new(motor.designation.clone(), motor.manufacturer.clone()).with_id(motor.id.clone())
}

/// The copy of `motor` a document carries (see [`model::Carried`]): everything a flight needs, nothing of where it came from.
pub fn motor_copy(m: &Motor) -> model::MotorCopy {
    model::MotorCopy {
        id: m.id.clone(),
        designation: m.designation.clone(),
        manufacturer: m.manufacturer.clone(),
        common_name: m.common_name.clone(),
        diameter: m.diameter,
        length: m.length,
        delays: m.delays.clone(),
        propellant_mass: m.propellant_mass,
        total_mass: m.total_mass,
        points: m.points.clone(),
        approximated: m.approximated,
        listed_impulse: m.thrustcurve.as_ref().map_or(0.0, |i| i.listed_impulse),
    }
}

/// The motor a carried copy describes: no comments or offers, and of the ThrustCurve metadata only the certified impulse the curve is flown at
/// (so the copy flies as the original did).
pub fn motor_from_copy(c: &model::MotorCopy) -> Motor {
    Motor {
        id: c.id.clone(),
        thrustcurve: (c.listed_impulse > 0.0).then(|| bowshock_motors::ThrustCurveInfo { listed_impulse: c.listed_impulse, ..Default::default() }),
        designation: c.designation.clone(),
        manufacturer: c.manufacturer.clone(),
        common_name: c.common_name.clone(),
        diameter: c.diameter,
        length: c.length,
        delays: c.delays.clone(),
        propellant_mass: c.propellant_mass,
        total_mass: c.total_mass,
        points: c.points.clone(),
        approximated: c.approximated,
        comments: Vec::new(),
        offers: Vec::new(),
    }
}

#[cfg(test)]
mod motor_copy_tests {
    use super::*;

    #[test]
    fn motor_copy_round_trips_the_curve_and_masses() {
        let m = bowshock_motors::parse_eng("H128W 29 194 14 0.09408 0.2016 AT\n0.024 102.4\n0.5 180\n1.29 0\n").unwrap().remove(0);
        let back = motor_from_copy(&motor_copy(&m));
        assert_eq!(back.id, m.id);
        assert_eq!(back.points, m.points);
        assert_eq!((back.propellant_mass, back.total_mass, back.diameter, back.length), (m.propellant_mass, m.total_mass, m.diameter, m.length));
        assert_eq!(back.delays, m.delays);
        assert_eq!(back.content_hash(), m.content_hash());
    }

    /// A catalogue motor's copy flies the certified impulse, as the motor does: the J570W file holds 1033.8 N·s and the motor is certified at 973.1.
    #[test]
    fn a_copy_of_a_listed_motor_flies_the_certified_impulse() {
        let db = MotorDb::bundled();
        let m = db.find("J570W").unwrap();
        let back = motor_from_copy(&motor_copy(m));
        assert!((m.certified_scale() - 0.9413).abs() < 1e-4 && back.certified_scale() == m.certified_scale());
        assert_eq!(back.flown_points(), m.flown_points());
        assert!((back.total_impulse() - 973.1).abs() < 1e-3);
        // and the flight's curve is the motor's own figures: what the motor picker shows is what flies
        let curve = thrust_curve(m);
        assert!((curve.total_impulse() - m.total_impulse()).abs() < 1e-9 && (curve.thrust(0.5) - m.thrust(0.5)).abs() < 1e-9);
        assert_eq!(curve.points, thrust_curve(&back).points);
    }
}

fn thrust_curve(m: &Motor) -> ThrustCurve {
    // The file's shape at the certified total impulse, from zero thrust at ignition (`Motor::flown_points`).
    let points = m.flown_points();
    ThrustCurve { points, propellant_mass: m.propellant_mass, total_mass: m.total_mass, length: m.length, diameter: m.diameter, nozzle_diameter: None }
}

/// The sim's [`Timing`] of the model's staging event of `kind` of `stage` in `config`. A separation that waits for a separation
/// (which the model refuses, but a hand-edited document could say) waits for the burnout instead.
fn timing(config: &model::Configuration, stage: usize, kind: EventKind) -> Timing {
    let e = config.event(stage, kind);
    let trigger = match e.trigger {
        StageTrigger::Burnout => Trigger::Burnout,
        StageTrigger::Separation if kind == EventKind::Ignition => Trigger::Separation,
        StageTrigger::Separation => Trigger::Burnout,
        StageTrigger::TimeFromLaunch => Trigger::Launch,
        StageTrigger::Altitude(h) => Trigger::Altitude(h),
    };
    Timing::new(trigger, e.delay.max(0.0))
}

/// One motor the active configuration flies with a stage: `copies` of `motor` (the tubes of a cluster, the copies of a strap-on pod's mount, or
/// both multiplied) in `mount`, the ejection delay of its slot (`None` for a plugged motor).
struct Flown<'a> {
    motor: &'a Motor,
    mount: &'a MotorMount,
    copies: u32,
    delay: Option<f64>,
}

impl Flown<'_> {
    /// Station of the motor's middle (one copy), from the tip.
    fn cg_station(&self) -> f64 {
        self.mount.motor_aft_station - 0.5 * self.motor.length
    }
}

/// The motor slots of `stage` that hold a motor, in flight order: the first core mount (fore to aft) that holds one, then every
/// pod mount whose pod stands on the stage (`Rocket::stage_of`), each with its pod's copy count. The core's first, so a stage's
/// ejection delay is the core motor's, or the first pod motor's without one.
fn loaded_slots<'a>(
    rocket: &Rocket,
    config: &'a model::Configuration,
    mounts: &'a [MotorMount],
    stage: &Stage,
) -> Vec<(&'a MotorMount, &'a MotorRef, Option<f64>)> {
    let held = |id: PartId| -> Option<(&'a MotorMount, &'a MotorRef, Option<f64>)> {
        let (slot, mount) = (config.slot(id)?, mounts.iter().find(|m| m.id == id)?);
        Some((mount, slot.motor.as_ref()?, slot.delay.is_finite().then_some(slot.delay.max(0.0))))
    };
    let core = stage.mounts.iter().find_map(|id| held(*id).filter(|(m, ..)| m.pod.is_none()));
    let pods = mounts.iter().filter(|m| m.pod.is_some() && rocket.stage_of(m.id) == Some(stage.index)).filter_map(|m| held(m.id));
    core.into_iter().chain(pods).collect()
}

/// [`loaded_slots`] with the motors looked up in `motors`.
fn flown_motors<'a>(
    rocket: &Rocket,
    config: &'a model::Configuration,
    motors: &'a MotorDb,
    mounts: &'a [MotorMount],
    stage: &Stage,
) -> Result<Vec<Flown<'a>>, BridgeError> {
    loaded_slots(rocket, config, mounts, stage)
        .into_iter()
        .map(|(mount, reference, delay)| {
            let motor = find_motor(motors, reference).ok_or_else(|| BridgeError::UnknownMotor(reference.designation.clone()))?;
            Ok(Flown { motor, mount, copies: mount.motors(), delay })
        })
        .collect()
}

/// The motor of `stage`: its core motor and the motors of the strap-on pods standing on it as ONE equivalent [`StageMotor`]
/// (the sim carries one motor per stage), lit with the stage's own ignition.
///
/// With a lone core motor it is that motor. Otherwise the thrust is the pointwise sum of every motor's thrust (each pod mount's
/// motor counted once per pod copy; linear resampling on the union of the curves' time points, zero after a motor's burnout), so
/// the burn lasts as long as the longest; the loaded and propellant masses are the sums; the CG is the loaded-mass-weighted mean
/// of the motors' middles (carried by the `mount_aft_station` of the equivalent motor, as the sim only reads that and the
/// length); length and diameter are the core motor's (the exhaust of a pod motor is a pod's own base, which the pod body
/// carries), or, with no core motor, the first pod motor's length and a diameter of 0 (no exhaust takes from the core's base).
/// The propellant is spent in proportion to the summed impulse. The ejection delay is the first motor's (the core's).
fn merged_motor(parts: &[Flown], ignition: Timing) -> Option<StageMotor> {
    let first = parts.first()?;
    let ejection_delay = first.delay;
    if let [one] = parts {
        if one.copies == 1 {
            return Some(StageMotor {
                curve: thrust_curve(one.motor),
                mount_aft_station: one.mount.motor_aft_station,
                ignition,
                ejection_delay,
                tilt_lockout: None,
                lateral_r2: 0.0,
            });
        }
    }
    let curves: Vec<(ThrustCurve, f64)> = parts.iter().map(|p| (thrust_curve(p.motor), f64::from(p.copies))).collect();
    let mut times: Vec<f64> = curves.iter().flat_map(|(c, _)| c.points.iter().map(|p| p.0)).collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    let points: Vec<(f64, f64)> = times.iter().map(|&t| (t, curves.iter().map(|(c, n)| n * c.thrust(t)).sum())).collect();
    let total_mass: f64 = curves.iter().map(|(c, n)| n * c.total_mass).sum();
    let propellant_mass: f64 = curves.iter().map(|(c, n)| n * c.propellant_mass).sum();
    let cg = if total_mass > 0.0 {
        parts.iter().map(|p| f64::from(p.copies) * p.motor.total_mass * p.cg_station()).sum::<f64>() / total_mass
    } else {
        first.cg_station()
    };
    // A cluster's tubes are off the axis: the motors' mean squared distance from it, weighted by mass (every motor loses its propellant in
    // proportion, so the weights do not change in the burn). The motors of a pod are a pod's own and are taken on the axis.
    let lateral_r2 = if total_mass > 0.0 {
        parts.iter().map(|p| f64::from(p.copies) * p.motor.total_mass * p.mount.spread_squared()).sum::<f64>() / total_mass
    } else {
        0.0
    };
    let length = first.motor.length;
    let diameter = if first.mount.pod.is_none() { first.motor.diameter } else { 0.0 };
    // A cluster's nozzles are all one jet to the base model: the exit area is the sum of the nozzles' (see `crate::aero::jet`), given as
    // the diameter of the circle of that area. A lone core motor keeps the estimate from the thrust and case.
    let nozzle_diameter = (first.mount.pod.is_none() && first.mount.cluster.is_some()).then(|| {
        let area = f64::from(first.mount.tubes()) * curves[0].0.nozzle_exit_area();
        2.0 * (area / PI).sqrt()
    });
    Some(StageMotor {
        curve: ThrustCurve { points, propellant_mass, total_mass, length, diameter, nozzle_diameter },
        mount_aft_station: cg + 0.5 * length,
        ignition,
        ejection_delay,
        tilt_lockout: None,
        lateral_r2,
    })
}

/// The motor the active configuration flies with `stage` (see [`merged_motor`]).
fn stage_motor(
    rocket: &Rocket,
    config: &model::Configuration,
    motors: &MotorDb,
    stage: &Stage,
    mounts: &[MotorMount],
    first_flown: bool,
) -> Result<Option<StageMotor>, BridgeError> {
    let parts = flown_motors(rocket, config, motors, mounts, stage)?;
    // The stack that flies from the pad lights its first motor at launch, whatever the stage's event says.
    let ignition = if first_flown && stage.index > 1 { Timing::LAUNCH } else { timing(config, stage.index, EventKind::Ignition) };
    let tilt_lockout = config.event(stage.index, EventKind::Ignition).tilt_lockout;
    Ok(merged_motor(&parts, ignition).map(|m| StageMotor { tilt_lockout, ..m }))
}

fn sim_mass(m: model::MassProps) -> MassProps {
    MassProps { mass: m.mass, cg: m.cg, i_long: m.i_long, i_rot: m.i_rot }
}

/// Builds the simulation [`Vehicle`] of `rocket` flying `phase` with the active configuration's motors.
///
/// Errors: [`BridgeError::EmptyRocket`] without parts, [`BridgeError::NoSuchStage`] when the phase names a missing stage,
/// [`BridgeError::UnknownMotor`] when a configured motor is not in `motors`.
pub fn vehicle(rocket: &Rocket, motors: &MotorDb, phase: Phase) -> Result<Vehicle, BridgeError> {
    if rocket.parts().is_empty() {
        return Err(BridgeError::EmptyRocket);
    }
    let stages = rocket.stages();
    let first = phase.first_stage();
    if first > stages.len() {
        return Err(BridgeError::NoSuchStage(first));
    }

    let stations = rocket.stations();
    let body: Vec<BodySegment> = rocket.parts().iter().zip(&stations).map(|(p, &z)| body_segment(p, z)).collect();
    let mut labels = Labels { body: rocket.parts().iter().map(|p| part_label(p, 1.0)).collect(), ..Labels::default() };
    let (mut fin_sets, mut protuberances) = (Vec::new(), Vec::new());
    for r in rocket.radials() {
        add_radial(rocket, r, &[0.0], None, &mut fin_sets, &mut protuberances, &mut labels);
    }

    let (config, mounts) = (rocket.active_configuration(), rocket.motor_mounts());
    let mut owned: Vec<(usize, model::MassProps)> = rocket.component_masses().into_iter().filter_map(|(id, m)| Some((stage_of_any(rocket, id)?, m))).collect();
    if let Some(b) = config.ballast {
        // The stage whose span holds the ballast's station (the nearest end otherwise).
        let holder = stages.iter().find(|s| b.station >= s.fore_station && b.station <= s.aft_station).or_else(|| stages.last());
        owned.extend(holder.map(|s| (s.index, model::MassProps::point(b.mass, b.station))));
    }
    let mut sim_stages = Vec::new();
    for stage in stages.iter().filter(|s| s.index >= first) {
        let mut dry = sim_mass(model::MassProps::combine(owned.iter().filter(|(s, _)| *s == stage.index).map(|(_, m)| *m)));
        if dry.mass <= 0.0 {
            dry.cg = 0.5 * (stage.fore_station + stage.aft_station);
        }
        sim_stages.push(StageMass {
            dry,
            fore_station: stage.fore_station,
            aft_station: stage.aft_station,
            motor: stage_motor(rocket, config, motors, stage, &mounts, stage.index == first)?,
            separation: timing(config, stage.index, EventKind::Separation),
        });
    }

    let mut v = Vehicle { reference_diameter: 0.0, body, fin_sets, tube_fins: Vec::new(), protuberances, stages: sim_stages, labels };
    if first > 1 {
        v = v.truncated(stages[first - 1].aft_station);
    }
    // The reference is the core's: the pods are off-axis bodies referred to it.
    v.reference_diameter = 2.0 * v.body.iter().map(|b| b.fore_radius.max(b.aft_radius)).fold(0.0, f64::max);
    add_pods(rocket, first, &mut v);
    Ok(v)
}

/// The stage (index from 1) of part `id`, a part of a pod included: it flies with the stage of the core part its pod stands on.
fn stage_of_any(rocket: &Rocket, id: PartId) -> Option<usize> {
    match rocket.pod_of(id) {
        Some(pod) => rocket.stage_of(pod.parent),
        None => rocket.stage_of(id),
    }
}

/// A zero-size tube between two bodies of the vehicle's body list. The aerodynamics treat consecutive segments as one stack
/// (a step up in radius is a forward face, a step down a base), so it makes the neighbours on each side end in a point of
/// radius 0: the aft end of a pod has its own base and the first segment after it has no forward face. It adds no area, lift
/// or drag.
fn separator(station: f64) -> BodySegment {
    BodySegment { station, length: 0.0, fore_radius: 0.0, aft_radius: 0.0, kind: BodyKind::Tube, tip_radius: 0.0, roughness: 0.0, aft_bore_radius: 0.0 }
}

/// Adds the pods that fly in the phase starting at model stage `first` (those standing on a part of that stage or above) to
/// `v`: every copy of a pod is a body of its own (its segments at the pod's station plus their local station, closed by a
/// [`separator`]), ahead of the core's in `v.body`; the fins of its parts and its lugs and buttons are fin sets and
/// protuberances counted once per copy. See the module docs.
///
/// Labels follow the components: a pod part's drag override is shared equally over the pod's copies; a pod's own override
/// goes whole on its first component and zeroes the rest (see [`pod_whole_label`]).
fn add_pods(rocket: &Rocket, first: usize, v: &mut Vehicle) {
    let mut bodies: Vec<BodySegment> = Vec::new();
    let mut body_labels: Vec<Label> = Vec::new();
    for pod in rocket.pods() {
        if rocket.stage_of(pod.parent).is_some_and(|s| s < first) {
            continue;
        }
        let (Some(frame), Some(sub), Some(content)) = (rocket.pod_frame(pod), rocket.pod_rocket(pod.id), pod.kind.pod_body()) else {
            continue;
        };
        let whole = pod_whole_label(pod);
        let pod_label = || whole.clone().unwrap_or_else(|| Label { name: pod.display_name(), part: Some(pod.id), ..Label::default() });
        let starts = (body_labels.len(), v.labels.tube_fins.len(), v.labels.fin_sets.len(), v.labels.protuberances.len());
        let copies = u32::from(pod.count.max(1));
        if content.is_open_tube() {
            let RadialKind::Pod { gap, .. } = pod.kind else { continue };
            let body_radius = rocket.radial_base_radius(pod).unwrap_or(0.0);
            let before = v.tube_fins.len();
            tube_fin_sets(&sub, frame.station, copies, body_radius, gap, &mut v.tube_fins);
            v.labels.tube_fins.extend((before..v.tube_fins.len()).map(|_| pod_label()));
        } else {
            let segments: Vec<BodySegment> = sub.parts().iter().zip(sub.stations()).map(|(p, z)| body_segment(p, frame.station + z)).collect();
            if !segments.is_empty() {
                let share = 1.0 / f64::from(copies);
                for _ in 0..copies {
                    bodies.extend(segments.iter().cloned());
                    bodies.push(separator(frame.station));
                    body_labels.extend(sub.parts().iter().map(|p| whole.clone().unwrap_or_else(|| part_label(p, share))));
                    body_labels.push(pod_label());
                }
            }
        }
        for r in content.radials() {
            add_radial(rocket, r, &frame.angles, whole.as_ref(), &mut v.fin_sets, &mut v.protuberances, &mut v.labels);
        }
        // The pod's own override goes on its first component.
        if let Some(c) = pod.cd_override {
            let first_label = body_labels
                .get_mut(starts.0)
                .or(v.labels.tube_fins.get_mut(starts.1))
                .or(v.labels.fin_sets.get_mut(starts.2))
                .or(v.labels.protuberances.get_mut(starts.3));
            if let Some(l) = first_label {
                l.cd_override = Some(c);
            }
        }
    }
    bodies.append(&mut v.body);
    v.body = bodies;
    body_labels.append(&mut v.labels.body);
    v.labels.body = body_labels;
}

/// The tube fin sets of an open pod (see [`model::PodBody::is_open_tube`]), `copies` tubes each: one set per run of butted
/// tubes of the same outer diameter (a run is one longer tube), at `station` plus the run's station in the pod, standing against
/// a body of radius `body_radius` with `gap` between. The wall and finish are those of the run's first tube.
fn tube_fin_sets(pod: &Rocket, station: f64, copies: u32, body_radius: f64, gap: f64, out: &mut Vec<TubeFinSet>) {
    let stations = pod.stations();
    let end = *stations.last().unwrap_or(&0.0);
    let mut runs: Vec<(f64, &model::Part)> = Vec::new(); // (fore station in the pod, first part)
    let mut last_diameter = f64::NAN;
    for (part, &z) in pod.parts().iter().zip(&stations) {
        let diameter = part.kind.aft_diameter();
        if runs.is_empty() || (diameter - last_diameter).abs() > 1e-6 {
            runs.push((z, part));
        }
        last_diameter = diameter;
    }
    for (i, &(z, part)) in runs.iter().enumerate() {
        let aft = runs.get(i + 1).map_or(end, |next| next.0);
        let outer = part.kind.aft_diameter() / 2.0;
        out.push(TubeFinSet {
            count: copies,
            station: station + z,
            length: aft - z,
            outer_radius: outer,
            inner_radius: (outer - part.thickness).max(0.0),
            body_radius,
            gap,
            roughness: part.finish.roughness(),
        });
    }
}

// ---- recovery -----------------------------------------------------------------------------------------------------------

/// The recovery devices (parachutes and streamers) that fly in `phase`, with stage indices as in [`vehicle`] for the same
/// phase (sim stage 0 is the first stage that flies), deploying as the active configuration says. A parachute's `cd_area` is
/// `cd * pi d^2 / 4`, a streamer's `cd * length * width`; the name is the part's display name. Empty for a phase the rocket
/// does not have. (A joint that separates with no canopy is not a device here: see [`descent`].)
pub fn recovery(rocket: &Rocket, phase: Phase) -> Vec<RecoveryDevice> {
    devices(rocket, phase).into_iter().map(|(_, d)| d).collect()
}

/// The devices of [`recovery`] with the model part each is (`None` for one in a pod).
fn devices(rocket: &Rocket, phase: Phase) -> Vec<(Option<PartId>, RecoveryDevice)> {
    let first = phase.first_stage();
    // A device in a pod is one per pod copy.
    let in_pods = rocket.pods().flat_map(|pod| {
        let copies = f64::from(pod.count.max(1));
        pod.kind.pod_body().into_iter().flat_map(|b| b.internals()).map(move |p| (p, copies, true))
    });
    rocket
        .internals()
        .iter()
        .map(|p| (p, 1.0, false))
        .chain(in_pods)
        .filter_map(|(p, copies, in_pod)| {
            let cd_area = copies
                * match p.kind {
                    InternalKind::Parachute { diameter, cd, .. } => cd * PI * diameter * diameter / 4.0,
                    InternalKind::Streamer { length, width, cd, .. } => cd * length * width,
                    _ => return None,
                };
            let deployment = rocket.active_deployment(p.id)?;
            let stage = stage_of_any(rocket, p.id)?;
            let deploy = deploy_of(deployment.event);
            (stage >= first).then(|| {
                ((!in_pod).then_some(p.id), RecoveryDevice { name: p.display_name(), stage: stage - first, cd_area, deploy, delay: deployment.delay.max(0.0) })
            })
        })
        .collect()
}

fn deploy_of(event: DeployEvent) -> Deploy {
    match event {
        DeployEvent::Apogee => Deploy::Apogee,
        DeployEvent::Altitude(h) => Deploy::Altitude(h),
        DeployEvent::Ejection => Deploy::Ejection,
        DeployEvent::TimeFromLaunch => Deploy::Launch,
        DeployEvent::SpeedBelow(v) => Deploy::SpeedBelow(v),
        DeployEvent::TiltAbove(a) => Deploy::TiltAbove(a),
    }
}

/// The recovery devices of `phase` and how the airframe comes apart under them ([`Descent`]): the devices of [`recovery`], then
/// one device of no drag for every joint that separates at an event with no canopy, and the plan of
/// [`Rocket::recovery_plan`] cut into the sections of the flown stages. The plan never lets a section or a joint cross a stage
/// separation, so the upper stack flies the sections of the stages still on it and each dropped stage comes apart under its
/// own devices (see [`Descent`]). The descent is `None` for a rocket with no device.
///
/// A section's drag area is OpenRocket's tumble drag (`0.56` on the body profile, `1.42` on the fin planform, all copies of
/// a fin set, see [`bowshock_model::TUMBLE_CD_BODY`]) and its end-on area that of its widest cross-section. Each stage's motor
/// mount's section carries its burnt-out motor; the dry masses of a stage's sections add up to the stage's.
pub fn descent(rocket: &Rocket, vehicle: &Vehicle, phase: Phase) -> (Vec<RecoveryDevice>, Option<Descent>) {
    let mut entries = devices(rocket, phase);
    if entries.is_empty() {
        return (entries.into_iter().map(|(_, d)| d).collect(), None);
    }
    let plan = rocket.recovery_plan();
    let first = phase.first_stage();
    // The flown stages' sections are the fore-most ones (stages are numbered from the aft end).
    let flown = plan.sections.iter().take_while(|s| s.stage >= first).count();
    if flown == 0 {
        return (entries.into_iter().map(|(_, d)| d).collect(), None);
    }
    let local = |s: usize| (s < flown).then_some(s);
    // A joint that separates at its own event (an ejection charge, no canopy) is a device that drags nothing.
    let mut joints: Vec<DescentJoint> = Vec::new();
    for oj in plan.joints.iter().filter(|oj| oj.aft_section < flown) {
        let mut opened_by: Vec<usize> = oj.opened_by.iter().filter_map(|id| entries.iter().position(|(p, _)| *p == Some(*id))).collect();
        if let Some(event) = oj.separation {
            let stage = plan.sections[oj.fore_section].stage - first;
            opened_by.push(entries.len());
            entries.push((None, RecoveryDevice { name: "Separation".to_string(), stage, cd_area: 0.0, deploy: deploy_of(event), delay: 0.0 }));
        }
        joints.push(DescentJoint { fore: oj.fore_section, opened_by, tethered: oj.tethered });
    }
    let sections: Vec<DescentSection> = plan.sections[..flown]
        .iter()
        .map(|s| DescentSection { name: s.name.clone(), stage: s.stage - first, mass: s.mass.mass, tumble_cda: s.tumble_cda(), frontal_area: s.frontal_area() })
        .collect();
    // By stage: the section holding the motor mount's aft end (the stage's aft-most section when it flies no motor).
    let motor_sections: Vec<usize> = vehicle
        .stages
        .iter()
        .enumerate()
        .map(|(k, st)| {
            let mount_aft = st.motor.as_ref().map_or(st.aft_station, |m| m.mount_aft_station);
            let mine = |s: &&DescentSection| s.stage == k;
            let last = sections.iter().rposition(|s| mine(&s)).unwrap_or(0);
            plan.sections[..flown].iter().zip(&sections).rposition(|(p, s)| mine(&s) && p.fore_station < mount_aft - 1e-6).unwrap_or(last)
        })
        .collect();
    // A device not in the plan (in a pod) hangs from its stage's motor section.
    let hangs = entries
        .iter()
        .map(|(id, d)| id.and_then(|id| plan.device(id)).and_then(|p| local(p.hangs_from)).or_else(|| motor_sections.get(d.stage).copied()))
        .collect();
    let desc = Descent { sections, joints, hangs, motor_sections };
    (entries.into_iter().map(|(_, d)| d).collect(), Some(desc))
}

/// The whole simulation input for `phase`: [`vehicle`], [`recovery`] with its [`descent`], and `launch`, with the default step
/// and time limit.
pub fn sim_input(rocket: &Rocket, motors: &MotorDb, phase: Phase, launch: Launch) -> Result<SimInput, BridgeError> {
    let vehicle = vehicle(rocket, motors, phase)?;
    let (recovery, descent) = descent(rocket, &vehicle, phase);
    Ok(SimInput { descent, ..SimInput::new(vehicle, launch, recovery) })
}

// ---- balance ------------------------------------------------------------------------------------------------------------

/// Static mass, CG and CP of the vehicle: what the status strip shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Balance {
    /// Total mass, kg (dry parts plus motors, see [`balance`]).
    pub mass: f64,
    /// Length of the flown stack, m.
    pub length: f64,
    /// Reference diameter (largest body diameter), m.
    pub reference_diameter: f64,
    /// Centre of gravity, station from the nose tip, m.
    pub cg: f64,
    /// Centre of pressure, station from the nose tip, m.
    pub cp: f64,
    /// Static margin `(cp - cg) / reference diameter`, calibers (positive is stable). `cp` is at `mach` in standard sea-level air (the Reynolds number
    /// only enters the viscous crossflow lift, at `alpha != 0`).
    pub margin_cal: f64,
    /// Normal-force slope `CN_alpha` (per radian, on the reference area).
    pub cn_alpha: f64,
    /// Mass of the motors included in `mass` and `cg`, kg.
    pub motor_mass: f64,
}

/// Balance of the vehicle that flies `phase`: the dry mass of its stages combined with their motors, and the Barrowman CP at
/// `mach` (the builder uses 0.3) and angle of attack `alpha` (rad).
///
/// With `with_motor` the motors are the loaded ones (liftoff); without it they are the empty casings
/// (`total_mass - propellant_mass`, burnout). Every flown stage's motor counts, each at the middle of its length behind its
/// mount's aft end; so do the motors of the strap-on pods standing on a flown stage, one per pod copy, each at the middle of
/// its own pod mount's motor.
pub fn balance(rocket: &Rocket, motors: &MotorDb, phase: Phase, mach: f64, alpha: f64, with_motor: bool) -> Result<Balance, BridgeError> {
    let v = vehicle(rocket, motors, phase)?;
    let mut items: Vec<(f64, f64)> = v.stages.iter().map(|s| (s.dry.mass, s.dry.cg)).collect();
    let (config, mounts) = (rocket.active_configuration(), rocket.motor_mounts());
    let mut motor_items: Vec<(f64, f64)> = Vec::new();
    for stage in rocket.stages().iter().filter(|s| s.index >= phase.first_stage()) {
        for p in flown_motors(rocket, config, motors, &mounts, stage)? {
            let mass = if with_motor { p.motor.total_mass } else { p.motor.total_mass - p.motor.propellant_mass };
            motor_items.push((f64::from(p.copies) * mass, p.cg_station()));
        }
    }
    items.extend(&motor_items);
    let mass: f64 = items.iter().map(|i| i.0).sum();
    let cg = if mass > 0.0 { items.iter().map(|i| i.0 * i.1).sum::<f64>() / mass } else { 0.0 };
    // The builder's readout has no flight condition: the Reynolds number is that of standard sea-level air at `mach` (it only enters at `alpha != 0`).
    let air = Atmosphere::standard().at_agl(0.0);
    let stability = Aero::new(&v).stability(mach, mach * air.speed_of_sound / air.kinematic_viscosity(), alpha);
    let d = v.reference_diameter;
    Ok(Balance {
        mass,
        length: v.length(),
        reference_diameter: d,
        cg,
        cp: stability.cp,
        margin_cal: if d > 0.0 { (stability.cp - cg) / d } else { 0.0 },
        cn_alpha: stability.cn_alpha,
        motor_mass: motor_items.iter().map(|i| i.0).sum(),
    })
}

// ---- warnings -----------------------------------------------------------------------------------------------------------

/// How serious a [`Warning`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Level {
    /// Fine (a reading in range).
    Ok,
    /// Worth a look.
    Warn,
    /// Wrong: it will not fly or will not separate.
    Err,
}

/// A check of the health list that can be switched off: the producer of a [`Warning`]. Locked checks (no parts, no motor, a motor the
/// database does not know: the rocket cannot fly) have none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Check {
    /// Unstable, marginal or over-stable, against the document's bands.
    Stability,
    /// The first part is not a nose cone.
    NoNose,
    /// The airframe has no motor mount.
    NoMotorMount,
    /// A stage that holds no motor in a configuration that has one.
    StageEmpty,
    /// Several motors in one stage; only the first flies.
    Cluster,
    /// A motor wider or longer than its mount (within [`Limits::fit_tol`]).
    MotorFit,
    /// A coupler that does not go far enough into a tube (within [`Limits::coupler_depth`]).
    CouplerDepth,
    /// No joint behind the upper motor of a staged rocket.
    NoJoint,
    /// No parachute or streamer.
    NoRecovery,
    /// A device that deploys on ejection in a stage with no ejection charge.
    EjectionCharge,
    /// An avionics bay with an open end facing the compartment of an ejection charge.
    BayOpenEnd,
    /// How the airframe comes apart (loose parts, shock cord).
    RecoveryPlan,
    /// A through-the-wall fin tab that does not fit.
    FinTab,
    /// Thrust-to-weight below [`Limits::min_thrust_to_weight`].
    ThrustToWeight,
    /// A fin set whose flutter margin is below the minimum. Not judged by [`warnings_with`]: the app raises it from the flight and
    /// tags the line, so the line can be traced to its check.
    Flutter,
    /// An ejection delay too far from the optimum. Raised by the app from the flight, like [`Check::Flutter`].
    EjectionDelay,
}

/// Which checks of [`warnings_with`] run and the thresholds they judge by.
#[derive(Clone, Debug, PartialEq)]
pub struct Limits {
    /// Checks that are switched off.
    pub off: Vec<Check>,
    /// How much larger than a mount a motor may be (m).
    pub fit_tol: f64,
    /// Minimum coupler depth into each tube it joins, in body diameters.
    pub coupler_depth: f64,
    /// Minimum liftoff thrust-to-weight.
    pub min_thrust_to_weight: f64,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { off: Vec::new(), fit_tol: FIT_TOL, coupler_depth: COUPLER_DEPTH, min_thrust_to_weight: MIN_THRUST_TO_WEIGHT }
    }
}

impl Limits {
    /// Whether `check` runs.
    pub fn on(&self, check: Check) -> bool {
        !self.off.contains(&check)
    }
}

/// One line of the rocket's health list.
#[derive(Clone, Debug, PartialEq)]
pub struct Warning {
    /// How serious it is.
    pub level: Level,
    /// What is wrong and by how much, in plain engineering English ("Stability 0.74 cal, below 1.0 minimum").
    pub message: String,
    /// The part to select when the line is clicked.
    pub part: Option<PartId>,
    /// The dimension of that part to scroll to and focus in the inspector, when one field is the fix.
    pub field: Option<model::Dim>,
    /// The check that raised it; `None` for a locked one or one the app raises itself.
    pub check: Option<Check>,
}

impl Warning {
    fn new(level: Level, message: impl Into<String>, part: Option<PartId>) -> Warning {
        Warning { level, message: message.into(), part, field: None, check: None }
    }

    /// The same warning raised by `check`.
    fn of(mut self, check: Check) -> Warning {
        self.check = Some(check);
        self
    }

    /// The same warning pointing at `dim` of its part.
    fn at(mut self, dim: model::Dim) -> Warning {
        self.field = Some(dim);
        self
    }

    /// [`at`](Self::at) when `part` exists.
    fn at_if(self, part: Option<PartId>, dim: model::Dim) -> Warning {
        if part.is_some() {
            self.at(dim)
        } else {
            self
        }
    }
}

/// `x` with `decimals` places and a typographic minus (U+2212) for negatives.
fn signed(x: f64, decimals: usize) -> String {
    format!("{x:.decimals$}").replace('-', "\u{2212}")
}

fn mm(x: f64) -> String {
    format!("{:.1} mm", x * 1000.0)
}

/// Liftoff thrust-to-weight of the whole stack: the average thrust of every motor lit at launch (a pod mount's motor once per
/// pod copy, each over its own burn) over the loaded weight.
fn thrust_to_weight(rocket: &Rocket, motors: &MotorDb) -> Option<f64> {
    let v = vehicle(rocket, motors, Phase::Full).ok()?;
    let mass: f64 = v.stages.iter().map(|s| s.dry.mass + s.motor.as_ref().map_or(0.0, |m| m.curve.total_mass)).sum();
    let (config, mounts) = (rocket.active_configuration(), rocket.motor_mounts());
    let mut thrust = 0.0;
    // `vehicle` has one sim stage per model stage in the same order.
    for (stage, sim) in rocket.stages().iter().zip(&v.stages) {
        if !sim.motor.as_ref().is_some_and(|m| m.ignition.trigger == Trigger::Launch && m.ignition.delay <= 0.0) {
            continue;
        }
        let parts = flown_motors(rocket, config, motors, &mounts, stage).ok()?;
        thrust += parts.iter().filter(|p| p.motor.burn_time() > 0.0).map(|p| f64::from(p.copies) * p.motor.average_thrust()).sum::<f64>();
    }
    (thrust > 0.0 && mass > 0.0).then_some(thrust / (mass * G0))
}

/// A coupler holds two sections together only if it goes at least one body diameter into each tube it joins: its own tube, and the
/// section next to it that it sticks out into. One warning per short side. A tube it runs through end to end (a switch band) is not
/// judged: the coupler is glued to it as a spacer.
fn coupler_warnings(rocket: &Rocket, limits: &Limits) -> Vec<Warning> {
    let mut out = Vec::new();
    let parts = rocket.parts();
    for coupler in rocket.internals().iter().filter(|p| matches!(p.kind, model::InternalKind::Coupler { .. })) {
        // A coupler inside a nose cone's shoulder is held by the shoulder: it joins nothing.
        if rocket.shoulder_housing(coupler.id).is_some() {
            continue;
        }
        let Some(index) = rocket.index_of(coupler.parent) else { continue };
        let tube = &parts[index];
        let (length, extent) = (tube.kind.length(), coupler.kind.extent());
        let (fore, aft) = (coupler.offset, coupler.offset + extent);
        // How far it is in its own tube, and how far it sticks out of each end (into the neighbour there, if there is one).
        let mut sides = vec![(aft.min(length) - fore.max(0.0), tube)];
        if fore < 0.0 {
            if let Some(prev) = index.checked_sub(1).and_then(|i| parts.get(i)) {
                sides.push(((-fore).min(prev.kind.length()), prev));
            }
        }
        if aft > length {
            if let Some(next) = parts.get(index + 1) {
                sides.push(((aft - length).min(next.kind.length()), next));
            }
        }
        for (depth, part) in sides {
            // A tube the coupler runs right through, end to end, is glued to it (a switch band on an av-bay coupler): the coupler is
            // its spacer, not a joint, so how far it goes in is not a question there.
            if depth + FIT_TOL >= part.kind.length() {
                continue;
            }
            let diameter = part.kind.fore_diameter().max(part.kind.aft_diameter());
            if diameter > 0.0 && depth + FIT_TOL < diameter * limits.coupler_depth {
                let name = part.name.clone().unwrap_or_else(|| part.kind.name().to_lowercase());
                let rule =
                    if (limits.coupler_depth - 1.0).abs() < 1e-9 { "one diameter".to_string() } else { format!("{:.2} diameters", limits.coupler_depth) };
                out.push(
                    Warning::new(
                        Level::Warn,
                        format!("Coupler short · {} into {name} (min {:.1}, {rule})", mm(depth.max(0.0)), diameter * limits.coupler_depth * 1000.0),
                        Some(coupler.id),
                    )
                    .of(Check::CouplerDepth)
                    .at(model::Dim::Length),
                );
            }
        }
    }
    out
}

/// The health list of the rocket's active configuration, worst first within each topic: stability (judged from `balance`,
/// normally the liftoff balance of the phase on show), missing nose, motors (none, unknown, wider or longer than the mount,
/// clusters of which only the first flies, stages left empty), staging (no joint behind the upper motor), recovery (none, or
/// waiting on an ejection charge the motor does not have) and thrust-to-weight.
///
/// Lines of level [`Level::Ok`] are readings in range, kept so the list is never empty for a sound rocket.
pub fn warnings(rocket: &Rocket, motors: &MotorDb, balance: &Balance) -> Vec<Warning> {
    warnings_with(rocket, motors, balance, &Limits::default())
}

/// [`warnings`] with some checks switched off and the thresholds of `limits`.
pub fn warnings_with(rocket: &Rocket, motors: &MotorDb, balance: &Balance, limits: &Limits) -> Vec<Warning> {
    let mut out = Vec::new();
    if rocket.parts().is_empty() {
        out.push(Warning::new(Level::Err, "Rocket has no parts", None));
        return out;
    }

    // Stability, against the document's thresholds. An unstable or marginal rocket points at the first fin set's span, the
    // quickest way to move the CP back.
    if limits.on(Check::Stability) && balance.reference_diameter > 0.0 {
        let m = balance.margin_cal;
        let bands = rocket.stability_bands();
        let (min, max) = (bands.stable, bands.over);
        let fins = rocket.radials().iter().find(|r| matches!(r.kind, RadialKind::FinSet { .. })).map(|r| r.id);
        out.push(
            if m < bands.marginal {
                Warning::new(Level::Err, format!("Unstable · {} cal (min {min:.1})", signed(m, 2)), fins).at_if(fins, model::Dim::Span)
            } else if m < bands.stable {
                Warning::new(Level::Warn, format!("Marginal · {m:.2} cal (min {min:.1})"), fins).at_if(fins, model::Dim::Span)
            } else if m > bands.over {
                Warning::new(Level::Warn, format!("Over-stable · {m:.1} cal (max {max:.1})"), None)
            } else {
                Warning::new(Level::Ok, format!("Stable · {m:.2} cal (min {min:.1})"), None)
            }
            .of(Check::Stability),
        );
    }
    // Barrowman (1967) gives a tube no normal force of its own, so the blunt front face's lift is missing and the CP
    // comes out further aft than it is: the margin is optimistic.
    if limits.on(Check::NoNose) && !matches!(rocket.parts().first().map(|p| &p.kind), Some(model::PartKind::NoseCone { .. })) {
        out.push(Warning::new(Level::Warn, "No nose cone · blunt front, margin optimistic", None).of(Check::NoNose));
    }

    // Motors.
    let (config, mounts, stages) = (rocket.active_configuration(), rocket.motor_mounts(), rocket.stages());
    if limits.on(Check::NoMotorMount) && mounts.is_empty() {
        out.push(Warning::new(Level::Warn, "No motor mount in the airframe", None).of(Check::NoMotorMount));
    }
    if config.motors.iter().all(|s| s.motor.is_none()) {
        out.push(Warning::new(Level::Warn, "No motor in the current configuration", None));
    } else {
        for stage in &stages {
            let loaded: Vec<&MotorMount> = stage
                .mounts
                .iter()
                .filter(|id| config.slot(**id).is_some_and(|s| s.motor.is_some()))
                .filter_map(|id| mounts.iter().find(|m| m.id == *id))
                .collect();
            if loaded.is_empty() {
                if let Some(&mount) = stage.mounts.first().filter(|_| limits.on(Check::StageEmpty)) {
                    out.push(Warning::new(Level::Warn, format!("No motor in {}", stage.name), Some(mount)).of(Check::StageEmpty));
                }
            } else if loaded.len() > 1 && limits.on(Check::Cluster) {
                out.push(
                    Warning::new(Level::Warn, format!("{}: {} motors in a cluster, only the first is simulated", stage.name, loaded.len()), Some(loaded[0].id))
                        .of(Check::Cluster),
                );
            }
        }
    }
    for slot in &config.motors {
        let (Some(reference), Some(mount)) = (&slot.motor, mounts.iter().find(|m| m.id == slot.mount)) else {
            continue;
        };
        let Some(motor) = find_motor(motors, reference) else {
            out.push(Warning::new(Level::Err, format!("Motor {} is not in the motor database", reference.designation), Some(mount.id)));
            continue;
        };
        if limits.on(Check::MotorFit) && motor.diameter > mount.inner_diameter + limits.fit_tol {
            out.push(
                Warning::new(Level::Err, format!("Motor too wide · {} (bore {:.1})", mm(motor.diameter), mount.inner_diameter * 1000.0), Some(mount.id))
                    .of(Check::MotorFit)
                    .at(model::Dim::InnerDiameter),
            );
        }
        if limits.on(Check::MotorFit) && motor.length > mount.room() + limits.fit_tol {
            out.push(
                Warning::new(Level::Warn, format!("Motor too long · {} (mount {:.1})", mm(motor.length), mount.room().max(0.0) * 1000.0), Some(mount.id))
                    .of(Check::MotorFit)
                    .at(model::Dim::Length),
            );
        }
    }
    // A cluster's tubes must all fit inside the airframe's bore where they stand.
    for mount in mounts.iter().filter(|m| m.cluster.is_some() && limits.on(Check::MotorFit)) {
        let bore = rocket.inner_diameter_at(mount.parent, rocket.internal(mount.id).map_or(0.0, |p| p.offset + 0.5 * mount.length)).unwrap_or(0.0);
        let across = 2.0 * mount.reach();
        if bore > 0.0 && across > bore + limits.fit_tol {
            let label = mount.cluster.map_or_else(String::new, |c| c.label().to_lowercase());
            out.push(
                Warning::new(
                    Level::Err,
                    format!("Cluster does not fit · {label} is {:.1} across (airframe bore {:.1})", across * 1000.0, bore * 1000.0),
                    Some(mount.id),
                )
                .of(Check::MotorFit),
            );
        }
    }

    if limits.on(Check::CouplerDepth) {
        out.extend(coupler_warnings(rocket, limits));
    }

    // Staging.
    for (_, issue) in rocket.stage_issues().into_iter().filter(|_| limits.on(Check::NoJoint)) {
        let StageIssue::NoJoint { tube, station } = issue;
        let name = rocket.part(tube).map_or_else(|| "tube".to_string(), |p| p.display_name());
        out.push(Warning::new(Level::Err, format!("No joint aft of the upper motor: split {name} at {}", mm(station)), Some(tube)).of(Check::NoJoint));
    }

    // Recovery.
    let pod_internals = rocket.pods().filter_map(|pod| pod.kind.pod_body()).flat_map(|b| b.internals());
    let devices: Vec<&model::InternalPart> =
        rocket.internals().iter().chain(pod_internals).filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. })).collect();
    if devices.is_empty() && limits.on(Check::NoRecovery) {
        out.push(Warning::new(Level::Warn, "No recovery device", None).of(Check::NoRecovery));
    }
    for p in devices.into_iter().filter(|_| limits.on(Check::EjectionCharge)) {
        if rocket.active_deployment(p.id).map(|d| d.event) != Some(DeployEvent::Ejection) {
            continue;
        }
        // The stage's ejection charge is its core motor's; with no core motor, the first pod motor's.
        let ejects = stage_of_any(rocket, p.id).and_then(|s| stages.iter().find(|st| st.index == s)).is_some_and(|st| {
            st.mounts.iter().filter_map(|id| config.slot(*id)).any(|slot| slot.motor.is_some() && !slot.is_plugged())
                || loaded_slots(rocket, config, &mounts, st).first().is_some_and(|(m, _, delay)| m.pod.is_some() && delay.is_some())
        });
        if !ejects {
            out.push(
                Warning::new(Level::Warn, format!("{} deploys on ejection but its stage has no ejection charge", p.display_name()), Some(p.id))
                    .of(Check::EjectionCharge),
            );
        }
    }

    // An open bay end takes the charge's gas into the electronics.
    if limits.on(Check::BayOpenEnd) {
        for open in rocket.open_bay_ends_at_charges() {
            let name = |id| rocket.internal(id).map_or_else(|| "Avionics bay".to_string(), |p| p.display_name());
            let end = if open.end == model::Face::Fore { "fore" } else { "aft" };
            out.push(
                Warning::new(
                    Level::Warn,
                    format!("{} has an open {end} end facing {}: ejection gas would go into the bay", name(open.bay), name(open.charge)),
                    Some(open.bay),
                )
                .of(Check::BayOpenEnd),
            );
        }
    }

    // How the airframe comes apart (see `Rocket::recovery_plan`).
    for issue in rocket.recovery_issues().into_iter().filter(|_| limits.on(Check::RecoveryPlan)) {
        out.push(Warning::new(Level::Warn, issue.describe(rocket), Some(issue.part())).of(Check::RecoveryPlan));
    }

    // Through-the-wall fin tabs.
    for id in rocket.ids().into_iter().filter(|_| limits.on(Check::FinTab)) {
        let Some(fin) = rocket.radial(id).filter(|r| r.tab.is_some()) else {
            continue;
        };
        for issue in rocket.fin_tab_issues(id) {
            out.push(Warning::new(Level::Warn, format!("{} · {}", fin.display_name(), issue.message()), Some(id)).of(Check::FinTab));
        }
    }

    // Thrust to weight.
    if let Some(twr) = limits.on(Check::ThrustToWeight).then(|| thrust_to_weight(rocket, motors)).flatten() {
        if twr < limits.min_thrust_to_weight {
            let min = limits.min_thrust_to_weight;
            out.push(Warning::new(Level::Warn, format!("Thrust/weight · {twr:.1} (min {min:.1})"), None).of(Check::ThrustToWeight));
        }
    }
    out
}

#[cfg(test)]
mod coupler_tests {
    use super::*;
    use bowshock_model::{InternalKind, NoseShape, PartKind};

    fn couplers(length: f64, at: f64) -> Vec<String> {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let id = r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length, bay: None }).unwrap();
        r.move_internal(id, upper, at).unwrap();
        coupler_warnings(&r, &Limits::default()).into_iter().map(|w| w.message).collect()
    }

    #[test]
    fn a_coupler_must_go_one_diameter_into_each_tube_it_joins() {
        // 0.2 m straddling the joint: 100 mm into each Ø100 tube, fine.
        assert!(couplers(0.2, 0.4).is_empty());
        // 0.1 m straddling: 50 mm into each, short on both sides.
        assert_eq!(couplers(0.1, 0.45).len(), 2);
        // 0.2 m with only 40 mm in the upper tube: short there, fine in the lower one.
        let w = couplers(0.2, 0.46);
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].starts_with("Coupler short · 40.0 mm into body tube"), "{w:?}");
    }

    #[test]
    fn a_switch_band_the_coupler_runs_through_is_not_judged() {
        // Upper tube, a 25 mm switch band, lower tube (all Ø100); a 0.325 m coupler centred on the band: 150 mm into each tube.
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let band = r.insert(2, PartKind::BodyTube { length: 0.025, diameter: 0.1 }).unwrap();
        r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let id = r.attach_internal(band, 0.0, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.325, bay: None }).unwrap();
        r.move_internal(id, band, -0.15).unwrap();
        assert!(
            coupler_warnings(&r, &Limits::default()).is_empty(),
            "{:?}",
            coupler_warnings(&r, &Limits::default()).iter().map(|w| &w.message).collect::<Vec<_>>()
        );
        // Only 50 mm into the upper tube: that side is still short.
        r.move_internal(id, band, -0.05).unwrap();
        let w: Vec<String> = coupler_warnings(&r, &Limits::default()).into_iter().map(|w| w.message).collect();
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("50.0 mm"), "{w:?}");
    }

    /// The limits switch a check off and move its threshold: a coupler 50 mm deep in a Ø100 tube is short by default, fine when the
    /// minimum depth is half a diameter and not raised at all when the check is off.
    #[test]
    fn limits_switch_a_check_off_and_move_its_threshold() {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        r.insert(2, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let id = r.attach_internal(upper, 0.4, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
        r.move_internal(id, upper, 0.45).unwrap();
        assert_eq!(coupler_warnings(&r, &Limits::default()).len(), 2);
        let half = Limits { coupler_depth: 0.4, ..Limits::default() };
        assert!(coupler_warnings(&r, &half).is_empty(), "50 mm is 0.5 diameters");
        let tight = Limits { coupler_depth: 1.5, ..Limits::default() };
        let w = coupler_warnings(&r, &tight);
        assert!(w[0].message.contains("1.50 diameters") && w[0].message.contains("min 150.0"), "{w:?}");
        let balance = Balance { mass: 1.0, length: 1.0, reference_diameter: 0.1, cg: 0.5, cp: 0.6, margin_cal: 1.0, cn_alpha: 2.0, motor_mass: 0.0 };
        let db = MotorDb::default();
        let has = |limits: &Limits, text: &str| warnings_with(&r, &db, &balance, limits).iter().any(|w| w.message.contains(text));
        assert!(has(&Limits::default(), "Coupler short") && has(&Limits::default(), "No recovery device"));
        let off = Limits { off: vec![Check::CouplerDepth, Check::NoRecovery], ..Limits::default() };
        assert!(!has(&off, "Coupler short") && !has(&off, "No recovery device"));
        assert!(has(&off, "No motor in the current configuration"), "a check without a switch is always raised");
        assert!(warnings_with(&r, &db, &balance, &off).iter().all(|w| w.check.is_none_or(|c| off.on(c))));
    }

    /// A Ø100 rocket: nose, upper tube, a 25 mm switch band with a bay coupler through it (its fore end open or closed), lower tube; a
    /// charge in the upper tube firing the joint at the band. Returns the rocket, the bay and the charge.
    fn bay_with_a_charge(fore_open: bool) -> (Rocket, PartId, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let upper = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let band = r.insert(2, PartKind::BodyTube { length: 0.025, diameter: 0.1 }).unwrap();
        r.insert(3, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let mut bay = model::Bay::default_for(0.096);
        bay.fore.closed = !fore_open;
        let kind = InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.325, bay: Some(Box::new(bay)) };
        let id = r.attach_internal(band, 0.0, kind).unwrap();
        r.move_internal(id, band, -0.15).unwrap();
        let setup = model::ChargeSetup { joint: Some(band), ..Default::default() };
        let charge = r.attach_internal(upper, 0.3, InternalKind::EjectionCharge { setup }).unwrap();
        (r, id, charge)
    }

    #[test]
    fn an_open_bay_end_facing_an_ejection_charge_is_a_warning() {
        let balance = Balance { mass: 1.0, length: 1.0, reference_diameter: 0.1, cg: 0.5, cp: 0.6, margin_cal: 1.0, cn_alpha: 2.0, motor_mass: 0.0 };
        let db = MotorDb::default();
        let open = |r: &Rocket, limits: &Limits| -> Vec<Warning> {
            warnings_with(r, &db, &balance, limits).into_iter().filter(|w| w.check == Some(Check::BayOpenEnd)).collect()
        };
        let (r, bay, charge) = bay_with_a_charge(true);
        let found = open(&r, &Limits::default());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].level, found[0].part), (Level::Warn, Some(bay)));
        let (bay_name, charge_name) = (r.internal(bay).unwrap().display_name(), r.internal(charge).unwrap().display_name());
        assert_eq!(found[0].message, format!("{bay_name} has an open fore end facing {charge_name}: ejection gas would go into the bay"));
        // The check can be switched off; a closed end is fine.
        assert!(open(&r, &Limits { off: vec![Check::BayOpenEnd], ..Limits::default() }).is_empty());
        assert!(open(&bay_with_a_charge(false).0, &Limits::default()).is_empty());
    }

    #[test]
    fn a_coupler_inside_a_nose_shoulder_is_not_judged_for_depth() {
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let id = r.attach_internal(tube, 0.0, InternalKind::Coupler { outer_diameter: Some(0.09), thickness: 0.0016, length: 0.08, bay: None }).unwrap();
        r.move_internal(id, tube, -0.05).unwrap();
        assert_eq!(coupler_warnings(&r, &Limits::default()).len(), 2, "short on both sides without a shoulder");
        r.set_dim(nose, model::Dim::ShoulderLength, 0.04).unwrap();
        assert!(coupler_warnings(&r, &Limits::default()).is_empty());
    }
}
