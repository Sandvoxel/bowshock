//! The lanes' data: the rocket turned into bars in stations (metres from the tip), sub-rows, stage marks and the mass profile.
//! Pure (no widgets, no pixels), so the packing and the numbers are unit-tested.

mod describe;
#[cfg(test)]
mod pod_tests;
#[cfg(test)]
mod tests;
mod types;

pub use describe::describe;
pub(crate) use describe::remaining_copies;
use types::pod_label;
pub use types::{Bar, BarKey, Edit, Group, Harness, Inputs, JointMark, Lane, Marks, OtherCg, PodMark, Scene, Sep, MASS_BIN, THIN};

use bowshock_model::{InternalKind, PartClass, PartId, PartKind, RadialKind, RadialPart, Rocket, System};
use bowshock_sim::from_model::find_motor;

use bowshock_ui::ui;
use bowshock_ui::units::Quantity;

/// Two stations closer than this (m) are the same.
const EPS: f64 = 1e-6;
/// Spans overlapping by less than this (m) only touch.
const TOUCH: f64 = 5e-4;

/// How the container is called in the drag tag.
fn container_word(kind: &PartKind) -> &'static str {
    match kind {
        PartKind::NoseCone { .. } => "nose",
        PartKind::BodyTube { .. } => "tube",
        PartKind::Transition { .. } => "transition",
    }
}

/// Whether an internal kind is a flat disc (rings, bulkheads, blocks): two of them at one station are a mistake.
fn is_disc(kind: &InternalKind) -> bool {
    matches!(kind, InternalKind::Bulkhead(_))
}

/// Whether an internal kind has a length to drag.
fn internal_resizable(kind: &InternalKind) -> bool {
    !is_disc(kind) && !matches!(kind, InternalKind::EjectionCharge { .. })
}

/// The group of each assembly instance: its members' bars, from the first station to the last.
fn groups(rocket: &Rocket, bars: &[Bar]) -> Vec<Group> {
    rocket
        .instances()
        .iter()
        .filter_map(|inst| {
            let members = rocket.members(inst.id);
            let spans: Vec<(f64, f64)> =
                bars.iter().filter(|b| !b.alt && !b.shoulder && matches!(b.key, BarKey::Part(id) if members.contains(&id))).map(|b| (b.start, b.end)).collect();
            if spans.is_empty() {
                return None;
            }
            let start = spans.iter().map(|s| s.0).fold(f64::INFINITY, f64::min);
            let end = spans.iter().map(|s| s.1).fold(f64::NEG_INFINITY, f64::max);
            let def = rocket.assembly(&inst.assembly)?;
            Some(Group {
                instance: inst.id,
                name: def.name.clone(),
                copies: rocket.instances_of(&inst.assembly).count(),
                kind: def.kind(),
                members,
                start,
                end,
            })
        })
        .collect()
}

impl Scene {
    /// Turns the document into bars. Marks and the other configurations' CGs are left for the caller to fill.
    pub fn build(inputs: &Inputs) -> Scene {
        let Inputs { rocket, stages, phase, motors, units, compare } = *inputs;
        let len = |m: f64| ui::bare(m, Quantity::Length, units);
        let length = rocket.length();
        let first = phase.first_stage();
        let dropped_from = if stages.len() > 1 && first > 1 { stages.iter().find(|s| s.index == first).map(|s| s.aft_station) } else { None };
        let dropped = |start: f64| dropped_from.is_some_and(|from| start >= from - EPS);
        // A pod, and everything in it, goes with the stage of the core part the pod stands on (it may overhang that stage's joint).
        let dropped_in = |id: PartId, start: f64, in_pod: bool| {
            if in_pod && dropped_from.is_some() {
                rocket.stage_of(id).is_some_and(|s| s < first)
            } else {
                dropped(start)
            }
        };
        let stations = rocket.stations();
        let mut bars: Vec<Bar> = Vec::new();

        // Airframe.
        let pod_mark = |pod: &RadialPart| PodMark { id: pod.id, label: pod_label(pod), count: pod.count };
        let parts_in_pods = rocket.pods().flat_map(|pod| {
            let mark = pod_mark(pod);
            pod.kind.pod_body().into_iter().flat_map(|b| b.parts()).filter_map(move |p| {
                let (start, end) = rocket.part_span(p.id)?;
                Some((p, start, end, Some(mark.clone())))
            })
        });
        let core_parts = rocket.parts().iter().enumerate().map(|(i, p)| (p, stations[i], stations[i + 1], None));
        for (part, start, end, pod) in core_parts.chain(parts_in_pods) {
            let dim = match part.kind {
                PartKind::BodyTube { diameter, .. } => format!("{} · Ø{}", len(end - start), len(diameter)),
                _ => len(end - start),
            };
            bars.push(Bar {
                key: BarKey::Part(part.id),
                system: part.kind.system(),
                start,
                end,
                name: part.display_name(),
                dim,
                sub: 0,
                overrides: String::new(),
                dropped: dropped_in(part.id, start, pod.is_some()),
                count: 1,
                class: Some(PartClass::Axial),
                parent: None,
                container: None,
                container_word: "",
                thin: false,
                warn: false,
                dashed: false,
                alt: false,
                fin: false,
                shoulder: false,
                pod: pod.clone(),
                pod_set: false,
                edit: Edit { movable: true, resize_aft: true, resize_fore: false },
            });
            // A shoulder inside the neighbouring tube: a short dashed block of the part's own bar, in the lane's structure row.
            for aft in [false, true] {
                let Some(s) = rocket.shoulder(part.id, aft).filter(|s| s.is_some()) else { continue };
                let (from, to) = if aft { (end, end + s.length) } else { (start - s.length, start) };
                bars.push(Bar {
                    key: BarKey::Part(part.id),
                    system: part.kind.system(),
                    start: from,
                    end: to,
                    name: "Shoulder".to_string(),
                    dim: len(s.length),
                    sub: 0,
                    overrides: String::new(),
                    dropped: dropped_in(part.id, start, pod.is_some()),
                    count: 1,
                    class: Some(PartClass::Axial),
                    parent: None,
                    container: None,
                    container_word: "",
                    thin: true,
                    warn: false,
                    dashed: true,
                    alt: false,
                    fin: false,
                    shoulder: true,
                    pod: pod.clone(),
                    pod_set: false,
                    edit: Edit::default(),
                });
            }
        }

        // Radial groups.
        let radials_in_pods = rocket.pods().flat_map(|pod| {
            let mark = pod_mark(pod);
            pod.kind.pod_body().into_iter().flat_map(|b| b.radials()).map(move |r| (r, Some(mark.clone())))
        });
        for (radial, pod) in rocket.radials().iter().map(|r| (r, None)).chain(radials_in_pods) {
            let Some(start) = rocket.radial_station(radial) else { continue };
            let end = start + radial.kind.extent();
            let parent = rocket.part(radial.parent);
            let base = radial.name.clone().unwrap_or_else(|| match &radial.kind {
                k if k.is_fin() => "Fins".to_string(),
                RadialKind::LaunchLug { .. } => "Lug".to_string(),
                RadialKind::Pod { .. } => "Pod".to_string(),
                _ => "Rail".to_string(),
            });
            let name = if radial.count > 1 { format!("{base} ×{}{}", radial.count, remaining_copies(radial)) } else { base };
            bars.push(Bar {
                key: BarKey::Part(radial.id),
                system: radial.kind.system(),
                start,
                end,
                name,
                dim: String::new(),
                sub: 0,
                overrides: radial.override_summary(),
                dropped: dropped_in(radial.id, start, pod.is_some() || radial.kind.is_pod()),
                count: radial.count,
                class: Some(PartClass::Radial),
                parent: Some(radial.parent),
                container: rocket.part_span(radial.parent),
                container_word: parent.map_or("", |p| container_word(&p.kind)),
                thin: end - start <= THIN || matches!(radial.kind, RadialKind::RailButton { .. }),
                warn: false,
                dashed: false,
                alt: false,
                fin: radial.kind.is_fin(),
                shoulder: false,
                pod,
                pod_set: radial.kind.is_pod(),
                edit: Edit {
                    movable: true,
                    resize_aft: matches!(radial.kind, RadialKind::FinSet { .. } | RadialKind::EllipticalFin { .. } | RadialKind::LaunchLug { .. }),
                    resize_fore: false,
                },
            });
        }

        // Internal parts.
        let internals_in_pods = rocket.pods().flat_map(|pod| {
            let mark = pod_mark(pod);
            pod.kind.pod_body().into_iter().flat_map(|b| b.internals()).map(move |p| (p, Some(mark.clone())))
        });
        for (part, pod) in rocket.internals().iter().map(|p| (p, None)).chain(internals_in_pods) {
            let Some(start) = rocket.part_station(part.id) else { continue };
            let extent = part.kind.extent();
            let end = start + extent;
            let parent = rocket.part(part.parent);
            let thin = extent <= THIN || is_disc(&part.kind);
            let name = match (&part.name, &part.kind) {
                (Some(n), _) => n.clone(),
                (None, InternalKind::Parachute { .. }) => "Chute".to_string(),
                (None, InternalKind::ShockCord { .. }) => "Cord".to_string(),
                (None, k) => rocket.internal_kind_label(part.id).unwrap_or_else(|| k.name()).to_string(),
            };
            let dim = match part.kind {
                InternalKind::InnerTube { outer_diameter, .. } => format!("Ø{}", len(outer_diameter)),
                InternalKind::Coupler { length, .. } => len(length),
                InternalKind::Parachute { diameter, .. } => len(diameter),
                InternalKind::Streamer { length, .. } => len(length),
                _ => String::new(),
            };
            bars.push(Bar {
                key: BarKey::Part(part.id),
                system: part.kind.system(),
                start,
                end,
                name,
                dim,
                sub: 0,
                overrides: String::new(),
                dropped: dropped_in(part.id, start, pod.is_some()),
                count: 1,
                class: Some(PartClass::Internal),
                parent: Some(part.parent),
                container: rocket.part_span(part.parent),
                container_word: parent.map_or("", |p| container_word(&p.kind)),
                thin,
                warn: false,
                dashed: matches!(part.kind, InternalKind::ShockCord { .. }),
                alt: false,
                fin: false,
                shoulder: false,
                pod,
                pod_set: false,
                edit: Edit { movable: true, resize_aft: internal_resizable(&part.kind), resize_fore: internal_resizable(&part.kind) },
            });
        }

        // Motors: the current configuration's, and with `compare` the others'.
        let mounts = rocket.motor_mounts();
        let active = rocket.active_config_id();
        for config in rocket.configurations() {
            if config.id != active && !compare {
                continue;
            }
            for mount in &mounts {
                let slot = config.slot(mount.id);
                let Some(motor) = slot.and_then(|s| s.motor.as_ref()).and_then(|m| find_motor(motors, m)) else {
                    continue;
                };
                let (end, start) = (mount.motor_aft_station, mount.motor_aft_station - motor.length);
                // A pod's mount holds one motor per copy of the pod, a cluster one per tube: one bar, `×N`, in the pod's bracket.
                let fitted = slot.and_then(|s| s.fitted_label()).unwrap_or_else(|| motor.designation.clone());
                let name = if mount.motors() > 1 { format!("{fitted} ×{}", mount.motors()) } else { fitted };
                bars.push(Bar {
                    key: BarKey::Motor { mount: mount.id, config: config.id },
                    system: System::Propulsion,
                    start,
                    end,
                    name,
                    dim: len(motor.length),
                    sub: 0,
                    overrides: String::new(),
                    dropped: dropped_in(mount.id, start, mount.pod.is_some()),
                    count: u8::try_from(mount.motors()).unwrap_or(u8::MAX),
                    class: None,
                    parent: None,
                    container: Some((mount.fore_station, mount.aft_station)),
                    container_word: "mount",
                    thin: false,
                    warn: false,
                    dashed: config.id != active,
                    alt: config.id != active,
                    fin: false,
                    shoulder: false,
                    pod: mount.pod.and_then(|id| rocket.pods().find(|p| p.id == id)).map(pod_mark),
                    pod_set: false,
                    edit: Edit::default(),
                });
            }
        }

        mark_overlaps(rocket, &mut bars);
        let lanes = pack(&mut bars);
        let harness = harnesses(&bars);

        let seps = if stages.len() > 1 {
            stages
                .iter()
                .filter_map(|s| {
                    let sep = s.separation?;
                    let above = stages.iter().find(|u| u.index == s.index + 1)?;
                    Some(Sep { stage: s.index, station: sep.station, upper: above.name.clone(), lower: s.name.clone(), lower_dropped: s.index < first })
                })
                .collect()
        } else {
            Vec::new()
        };

        let joints = {
            let plan = rocket.recovery_plan();
            plan.joints
                .iter()
                .map(|j| {
                    let (when, by) = super::super::recovery::joint_words(&plan, j, units);
                    JointMark {
                        aft: j.joint.between.1,
                        select: j.opened_by.first().copied().unwrap_or(j.joint.between.1),
                        station: j.joint.station,
                        tethered: j.tethered,
                        when,
                        by,
                    }
                })
                .collect()
        };
        let mass = mass_profile(rocket, &bars, length);
        // The lanes reach as far aft as anything does: a pod (or its motor) may stand past the core's tail.
        let reach = bars.iter().filter(|b| !b.alt).map(|b| b.end).fold(length, f64::max);
        let groups = groups(rocket, &bars);
        Scene { length: reach, lanes, bars, groups, harness, seps, joints, dropped_from, marks: None, was: None, mass, other_cgs: Vec::new() }
    }

    /// The bar `key` stands for.
    pub fn bar(&self, key: BarKey) -> Option<&Bar> {
        self.bars.iter().find(|b| b.key == key)
    }

    /// The bar of part `id`.
    pub fn part_bar(&self, id: PartId) -> Option<&Bar> {
        self.bar(BarKey::Part(id))
    }

    /// Makes sure the lane of `system` is on show (a carried part's lane, even if it has no parts yet).
    pub fn ensure_lane(&mut self, system: System) {
        if self.lanes.iter().all(|l| l.system != system) {
            self.lanes.push(Lane { system, subs: 1 });
            self.lanes.sort_by_key(|l| l.system);
        }
    }

    /// Station of every part face: what Shift snaps to.
    pub fn faces(&self, except: Option<BarKey>) -> Vec<f64> {
        let mut faces: Vec<f64> = self.bars.iter().filter(|b| Some(b.key) != except && !b.alt && !b.shoulder).flat_map(|b| [b.start, b.end]).collect();
        faces.sort_by(f64::total_cmp);
        faces.dedup_by(|a, b| (*a - *b).abs() < EPS);
        faces
    }
}

/// Flags the discs that sit at one station inside one tube.
fn mark_overlaps(rocket: &Rocket, bars: &mut [Bar]) {
    let discs: Vec<usize> = bars
        .iter()
        .enumerate()
        .filter(|(_, b)| matches!(b.key, BarKey::Part(id) if rocket.internal(id).is_some_and(|p| is_disc(&p.kind))))
        .map(|(i, _)| i)
        .collect();
    for (n, &a) in discs.iter().enumerate() {
        for &b in &discs[n + 1..] {
            let (x, y) = (&bars[a], &bars[b]);
            let overlap = x.end.min(y.end) - x.start.max(y.start);
            if x.parent == y.parent && overlap > TOUCH.min(0.5 * x.extent().min(y.extent())) {
                bars[a].warn = true;
                bars[b].warn = true;
            }
        }
    }
}

/// Greedy interval packing per lane. Regular parts take the first sub-row they fit in; short parts sit over whatever
/// they overlap (the row of the first regular bar under them) or in the first row they fit. Returns the lanes with parts.
fn pack(bars: &mut [Bar]) -> Vec<Lane> {
    let mut lanes = Vec::new();
    for system in System::ALL {
        let mut idx: Vec<usize> = (0..bars.len()).filter(|&i| bars[i].system == system).collect();
        if idx.is_empty() {
            continue;
        }
        // Current parts before the other configurations' motors; the core before the pod sets, those before the parts inside
        // them (so a pod never pushes the core's own bars down a row); then fore to aft, longer first.
        idx.sort_by(|&a, &b| {
            let (x, y) = (&bars[a], &bars[b]);
            x.alt.cmp(&y.alt).then(x.tier().cmp(&y.tier())).then(x.start.total_cmp(&y.start)).then(y.end.total_cmp(&x.end))
        });
        let mut rows: Vec<f64> = Vec::new();
        let mut placed: Vec<(usize, usize)> = Vec::new(); // (bar, row) of the regular bars
        let (short, regular): (Vec<usize>, Vec<usize>) = idx.iter().copied().partition(|&i| bars[i].thin);
        for i in regular {
            let start = bars[i].start;
            // Another configuration's motor sits in its mount's sub-row of the current one, so comparing never changes the panel's height.
            if let (true, BarKey::Motor { mount, .. }) = (bars[i].alt, bars[i].key) {
                let twin = placed.iter().find(|&&(j, _)| !bars[j].alt && matches!(bars[j].key, BarKey::Motor { mount: m, .. } if m == mount));
                if let Some(&(_, row)) = twin {
                    bars[i].sub = row;
                    placed.push((i, row));
                    continue;
                }
            }
            let row = rows.iter().position(|&end| end <= start + EPS).unwrap_or_else(|| {
                rows.push(f64::NEG_INFINITY);
                rows.len() - 1
            });
            rows[row] = bars[i].end;
            bars[i].sub = row;
            placed.push((i, row));
        }
        for i in short {
            let (s, e) = (bars[i].start, bars[i].end);
            let under = placed.iter().find(|&&(j, _)| bars[j].start < e - EPS && bars[j].end > s + EPS).map(|&(_, r)| r);
            let row = under.unwrap_or_else(|| {
                // Free of everything regular: the first row that has no regular bar over the block.
                (0..rows.len().max(1)).find(|&r| !placed.iter().any(|&(j, jr)| jr == r && bars[j].start < e && bars[j].end > s)).unwrap_or(0)
            });
            bars[i].sub = row;
            if rows.is_empty() {
                rows.push(e);
            }
        }
        lanes.push(Lane { system, subs: rows.len().max(1) });
    }
    lanes
}

/// A dotted harness line from each shock cord back to the recovery gear in its tube.
fn harnesses(bars: &[Bar]) -> Vec<Harness> {
    let mut lines = Vec::new();
    for cord in bars.iter().filter(|b| b.dashed && !b.alt && b.system == System::Recovery) {
        let tied: Vec<&Bar> = bars.iter().filter(|b| b.key != cord.key && b.system == System::Recovery && b.parent == cord.parent && !b.alt).collect();
        let Some(far) = tied.iter().map(|b| b.start).reduce(f64::min) else { continue };
        let fore = cord.container.map_or(far, |(f, _)| f);
        lines.push(Harness { from: (far - 0.10).max(fore).min(cord.start), to: cord.start, sub: cord.sub });
    }
    lines
}

/// Mass per [`MASS_BIN`]: each part's mass spread evenly over its span, and the current configuration's motors.
fn mass_profile(rocket: &Rocket, bars: &[Bar], length: f64) -> Vec<f32> {
    let n = (length / MASS_BIN).ceil().max(1.0) as usize;
    let mut bins = vec![0.0f64; n];
    let mut spread = |mass: f64, start: f64, end: f64| {
        let span = (end - start).max(0.0);
        if span < EPS {
            let i = ((start / MASS_BIN).floor().max(0.0) as usize).min(n - 1);
            bins[i] += mass;
            return;
        }
        let first = ((start / MASS_BIN).floor().max(0.0) as usize).min(n - 1);
        let last = ((end / MASS_BIN).ceil().max(1.0) as usize).min(n);
        for (i, bin) in bins.iter_mut().enumerate().take(last).skip(first) {
            let overlap = end.min((i + 1) as f64 * MASS_BIN) - start.max(i as f64 * MASS_BIN);
            if overlap > 0.0 {
                *bin += mass * overlap / span;
            }
        }
    };
    for (id, props) in rocket.component_masses() {
        let Some(bar) = bars.iter().find(|b| b.key == BarKey::Part(id)) else { continue };
        if !bar.dropped {
            spread(props.mass, bar.start, bar.end);
        }
    }
    bins.iter().map(|&m| m as f32).collect()
}
