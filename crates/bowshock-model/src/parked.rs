//! Parked sections: parts taken off the stack and set aside as ghosts beside the rocket, so a stack can be rearranged without losing
//! anything. A parked section is a self-contained group (an axial part with everything it carries, or a lone radial group on a stand-in
//! host) kept as an [`AssemblyDef`] of its own: it is no part of the rocket, takes no part in mass, stability, flights or exports, and
//! comes back by being placed like an assembly whose parts land as ordinary parts. Saved with the document (format 1.3).

use serde::{Deserialize, Serialize};

use std::collections::BTreeMap;

use crate::assembly::{AssemblyDef, AssemblyError, AssemblyId, Fit, Placement};
use crate::geometry::{Part, PartKind, RadialPart};
use crate::internal::InternalPart;
use crate::{FragmentKind, PartId, PodBody, Rocket};

/// Stable identifier of a parked section within a [`Rocket`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ParkedId(pub u32);

/// What the document kept beside the parts of a parked section (each configuration's motor slots and recovery timing, notes, sourcing, the
/// formulas inside the group, recovery choices), set aside with it and bound again to the parts when they come back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ParkedSettings(pub(crate) Vec<(PartId, crate::rocket::copy::Waiting)>);

impl ParkedSettings {
    /// Whether nothing is kept.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Where a section is set down: the station of its fore face and, when it was dropped somewhere, where its axis stands (`[x, y]` in
/// the rocket's world frame; `None` puts it beside the rocket).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkAt {
    pub station: f64,
    pub side: Option<[f64; 2]>,
}

/// Body diameters between the rocket's surface and a ghost put down with no drop point.
pub const GHOST_GAP: f64 = 2.0;

/// A section set aside beside the rocket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parked {
    /// Its id.
    pub id: ParkedId,
    /// What it is made of (its name is the section's).
    pub def: AssemblyDef,
    /// Station (metres from the fore end of the rocket) of the fore face of its ghost: where it was dropped.
    pub station: f64,
    /// Where the ghost's axis stands, `[x, y]` in the rocket's world frame (the rocket's own axis is the origin): where it was dropped,
    /// moved only as far as keeps it clear of the rocket and of the other ghosts.
    #[serde(default)]
    pub side: [f64; 2],
    /// The settings the document kept beside its parts, by the parts' ids in `def`.
    #[serde(default, skip_serializing_if = "ParkedSettings::is_empty")]
    pub settings: ParkedSettings,
    /// A saved assembly: it comes back as an instance of its definition, not as plain parts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub assembly: bool,
}

impl Parked {
    /// The section's name.
    pub fn name(&self) -> &str {
        &self.def.name
    }

    /// How many parts (airframe, radial and internal) it holds.
    pub fn part_count(&self) -> usize {
        let f = &self.def.fragment;
        f.parts().len() + f.radials().len() + f.internals().len()
    }

    /// How wide the section stands: its widest airframe diameter (the host's for a group of radial parts), metres.
    pub fn width(&self) -> f64 {
        let f = &self.def.fragment;
        let parts = f.parts().iter().map(|p| p.kind.fore_diameter().max(p.kind.aft_diameter())).fold(0.0, f64::max);
        if parts > 0.0 {
            parts
        } else {
            f.host().map_or(0.1, |h| h.outer_diameter)
        }
    }

    /// Metres the section spans along the axis.
    pub fn length(&self) -> f64 {
        let f = &self.def.fragment;
        if f.kind() == FragmentKind::Stack {
            f.parts().iter().map(|p| p.kind.length()).sum()
        } else {
            f.extent()
        }
    }
}

impl Rocket {
    /// The parked sections, oldest first.
    pub fn parked(&self) -> &[Parked] {
        &self.parked
    }

    /// Parked section `id`.
    pub fn parked_section(&self, id: ParkedId) -> Option<&Parked> {
        self.parked.iter().find(|p| p.id == id)
    }

    /// Parks `def` with its ghost at `at`. Returns its id.
    pub fn park(&mut self, def: AssemblyDef, at: ParkAt) -> ParkedId {
        self.park_with(def, ParkedSettings::default(), at, false)
    }

    /// Parks `def`, with `settings` kept for its parts; a saved `assembly` comes back as an instance of it, else as plain parts.
    pub fn park_def(&mut self, def: AssemblyDef, settings: ParkedSettings, at: ParkAt, assembly: bool) -> ParkedId {
        self.park_with(def, settings, at, assembly)
    }

    /// Parks a copy of `section` (fresh identity, the same settings) at `at`: a second ghost.
    pub fn park_copy(&mut self, section: &Parked, at: ParkAt) -> ParkedId {
        let def = AssemblyDef { identity: AssemblyId::random(), ..section.def.clone() };
        self.park_with(def, section.settings.clone(), at, section.assembly)
    }

    fn park_with(&mut self, def: AssemblyDef, settings: ParkedSettings, at: ParkAt, assembly: bool) -> ParkedId {
        let id = ParkedId(self.next_parked);
        self.next_parked += 1;
        self.set_down(Parked { id, def, station: at.station, side: [0.0; 2], settings, assembly }, at.side)
    }

    /// Parks `section` again (a ghost that was picked up and let go elsewhere) under its own id at `at`.
    pub fn park_again(&mut self, section: Parked, at: ParkAt) -> ParkedId {
        let id = section.id;
        self.set_down(Parked { station: at.station, ..section }, at.side);
        id
    }

    /// Adds `section` with its ghost's axis at `side` (by default beside the rocket, clear of its surface by [`GHOST_GAP`] diameters),
    /// pushed outwards until it clears the rocket and the other ghosts.
    fn set_down(&mut self, mut section: Parked, side: Option<[f64; 2]>) -> ParkedId {
        let body = self.reference_diameter().filter(|d| *d > 0.0).unwrap_or_else(|| section.width().max(0.1));
        let (radius, width) = (body / 2.0, section.width());
        let margin = 0.25 * body;
        let wanted = side.unwrap_or([0.0, -(radius + GHOST_GAP * body + width / 2.0)]);
        let reach = wanted[0].hypot(wanted[1]);
        let dir = if reach > 1e-9 { [wanted[0] / reach, wanted[1] / reach] } else { [0.0, -1.0] };
        let (from, to) = (section.station, section.station + section.length());
        let over_rocket = self.length() > 0.0 && from < self.length() && to > 0.0;
        let mut r = reach;
        if over_rocket {
            r = r.max(radius + width / 2.0 + margin);
        }
        for _ in 0..32 {
            let at = [dir[0] * r, dir[1] * r];
            let crowd = self.parked.iter().filter(|o| o.id != section.id && o.station < to && from < o.station + o.length()).find_map(|o| {
                let clear = (width + o.width()) / 2.0 + margin;
                let distance = (at[0] - o.side[0]).hypot(at[1] - o.side[1]);
                (distance < clear).then_some(clear - distance)
            });
            match crowd {
                Some(by) => r += by.max(0.01),
                None => break,
            }
        }
        section.side = [dir[0] * r, dir[1] * r];
        let id = section.id;
        self.parked.retain(|p| p.id != id);
        self.parked.push(section);
        self.parked.sort_by(|a, b| a.station.total_cmp(&b.station).then(a.id.cmp(&b.id)));
        id
    }

    /// Parks an axial part with the radial and internal parts that stand on and in it (ids as they were), its ghost at `at`.
    /// What the document keeps beside them is read from `from`, the rocket as it was with them in it (this one, when `None`).
    /// `None` when they do not make a section.
    pub fn park_stack(&mut self, part: Part, radials: Vec<RadialPart>, internals: Vec<InternalPart>, at: ParkAt, from: Option<&Rocket>) -> Option<ParkedId> {
        let name = part.display_name();
        let scratch = PodBody::single(part, radials, internals).to_rocket();
        let def = AssemblyDef::from_rocket(AssemblyId::random(), 1, &name, &scratch).ok()?;
        let settings = self.settings_for(&def.fragment.ids(), from);
        Some(self.park_with(def, settings, at, false))
    }

    /// The settings kept beside `ids`: those of the parts in `from` (this rocket when `None`), and those set aside for copies of them
    /// that are in hand (used up here).
    fn settings_for(&mut self, ids: &[PartId], from: Option<&Rocket>) -> ParkedSettings {
        let mut settings = from.unwrap_or(self).settings_of(ids);
        for id in ids {
            if let Some(waiting) = self.copies.remove(id) {
                settings.retain(|(old, _)| old != id);
                settings.push((*id, waiting));
            }
        }
        ParkedSettings(settings)
    }

    /// Parks a radial group taken off `host` (the body part it stood on, for the stand-in tube that sizes it on the way back), its ghost
    /// at `at`. `None` when they do not make a section.
    pub fn park_radial(&mut self, mut radial: RadialPart, host: &Part, at: ParkAt, from: Option<&Rocket>) -> Option<ParkedId> {
        let name = radial.display_name();
        let original = radial.clone();
        let (mut scratch, tube) = stand_in(host, 0.0)?;
        radial.parent = tube;
        scratch.restore_radials(vec![radial]);
        let def = AssemblyDef::from_rocket(AssemblyId::random(), 1, &name, &scratch).ok()?;
        let mut ids = vec![original.id];
        ids.extend(original.kind.pod_body().into_iter().flat_map(|b| b.ids()));
        let settings = self.settings_for(&ids, from);
        Some(self.park_with(def, settings, at, false))
    }

    /// Parks a new group of `count` radial parts of `kind` (from the parts bin) on a stand-in copy of `host`.
    pub fn park_new_radial(&mut self, kind: crate::RadialKind, count: u8, host: &Part, at: ParkAt) -> Option<ParkedId> {
        let name = kind.name();
        let (mut scratch, tube) = stand_in(host, kind.extent() * 2.0)?;
        scratch.attach_radial(tube, 0.0, 0.0, count, kind).ok()?;
        let def = AssemblyDef::from_rocket(AssemblyId::random(), 1, name, &scratch).ok()?;
        Some(self.park_with(def, ParkedSettings::default(), at, false))
    }

    /// Parks a new internal part of `kind` (from the parts bin) on a stand-in copy of `host`.
    pub fn park_new_internal(&mut self, kind: crate::InternalKind, host: &Part, at: ParkAt) -> Option<ParkedId> {
        let name = kind.name();
        let (mut scratch, tube) = stand_in(host, kind.extent() * 2.0)?;
        scratch.attach_internal(tube, 0.0, kind).ok()?;
        let def = AssemblyDef::from_rocket(AssemblyId::random(), 1, name, &scratch).ok()?;
        Some(self.park_with(def, ParkedSettings::default(), at, false))
    }

    /// Takes parked section `id` out of the list (it was placed, or is in hand). `None` if there is no such section.
    pub fn take_parked(&mut self, id: ParkedId) -> Option<Parked> {
        let at = self.parked.iter().position(|p| p.id == id)?;
        Some(self.parked.remove(at))
    }

    /// Deletes parked section `id`; whether there was one.
    pub fn delete_parked(&mut self, id: ParkedId) -> bool {
        self.take_parked(id).is_some()
    }

    /// Puts the parts of `def` into the rocket at `at` as ordinary parts (no instance, no definition kept), binding `settings` to them.
    /// Returns the ids of what was added and how it fit. Nothing changes on failure.
    pub fn place_loose(&mut self, def: &AssemblyDef, settings: &ParkedSettings, at: Placement) -> Result<(Vec<PartId>, Fit), AssemblyError> {
        let mut work = self.clone();
        work.add_assembly(def.clone())?;
        let out = work.land_loose(&def.identity, settings, at)?;
        *self = work;
        Ok(out)
    }

    /// [`place_loose`](Self::place_loose) for a definition the rocket already holds, which it drops again: the way a carried preset or
    /// parked section lands.
    pub fn land_loose(&mut self, identity: &AssemblyId, settings: &ParkedSettings, at: Placement) -> Result<(Vec<PartId>, Fit), AssemblyError> {
        let mut work = self.clone();
        let placed = work.place(identity, at)?;
        let map: BTreeMap<PartId, PartId> = work.instance(placed.instance).map(|i| i.members.clone()).unwrap_or_default();
        let members = work.detach(placed.instance)?;
        work.remove_assembly(identity)?;
        work.bind_settings(&settings.0, &map);
        *self = work;
        Ok((members, placed.fit))
    }

    /// Where parked section `id` goes when it is put at the end of the rocket: the end of the stack for a stack section, else on the
    /// last body tube, flush aft. `None` if the rocket has nowhere to take it.
    pub fn unpark_end(&self, id: ParkedId) -> Option<Placement> {
        let def = &self.parked_section(id)?.def;
        match def.kind() {
            FragmentKind::Stack => Some(Placement::Stack { pod: None, index: self.parts.len() }),
            _ => {
                let host = self.parts.iter().rev().find(|p| matches!(p.kind, PartKind::BodyTube { .. }))?;
                let offset = (host.kind.length() - def.fragment.extent()).max(0.0);
                Some(Placement::Surface { host: host.id, offset, angle: 0.0 })
            }
        }
    }

    /// Puts parked section `id` at the end of the rocket ([`unpark_end`](Self::unpark_end)) as ordinary parts. Returns the ids added;
    /// `None` and no change when it cannot go there.
    pub fn unpark(&mut self, id: ParkedId) -> Option<Vec<PartId>> {
        let at = self.unpark_end(id)?;
        let mut work = self.clone();
        let parked = work.take_parked(id)?;
        let (added, _) = work.place_loose(&parked.def, &parked.settings, at).ok()?;
        *self = work;
        Some(added)
    }
}

/// `skip_serializing_if` for the id counter.
pub(crate) fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A rocket of one tube like `host` (at least `length` long) marked as the stand-in host of a lone group.
fn stand_in(host: &Part, length: f64) -> Option<(Rocket, PartId)> {
    let mut scratch = Rocket::default();
    let tube = scratch.insert(0, PartKind::BodyTube { length: host.kind.length().max(length).max(0.1), diameter: host.kind.fore_diameter() }).ok()?;
    scratch.set_thickness(tube, host.thickness);
    scratch.stand_in = Some(tube);
    Some((scratch, tube))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FormatVersion, InternalKind, NoseShape, FORMAT_BASE};

    /// A nose, a tube with a bulkhead and three fins, and a fin-can tube behind it; returns the rocket and the fin can's id.
    fn rig() -> (Rocket, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        let can = r.insert(2, PartKind::BodyTube { length: 0.3, diameter: 0.1 }).unwrap();
        r.attach_radial(can, 0.1, 0.0, 3, crate::RadialKind::FinSet { root_chord: 0.12, tip_chord: 0.05, span: 0.07, sweep: 0.06, thickness: 0.003 }).unwrap();
        r.attach_internal(can, 0.0, InternalKind::InnerTube { outer_diameter: 0.04, thickness: 0.002, length: 0.2, motor_mount: true, overhang: 0.0 }).unwrap();
        (r, can)
    }

    fn park_can(r: &mut Rocket, can: PartId) -> ParkedId {
        let station = r.part_station(can).unwrap();
        let radials = r.take_radials(can);
        let internals = r.take_internals(can);
        let part = r.remove(can).unwrap();
        let from = r.clone();
        r.park_stack(part, radials, internals, ParkAt { station, side: None }, Some(&from)).unwrap()
    }

    #[test]
    fn parked_sections_round_trip_in_a_1_3_file_and_an_older_file_has_none() {
        let (mut r, can) = rig();
        assert_eq!(r.requires(), FORMAT_BASE);
        assert!(Rocket::from_bytes(&r.to_bytes()).unwrap().parked().is_empty());
        let id = park_can(&mut r, can);
        assert_eq!(r.requires(), FormatVersion { major: 1, minor: 3 });
        let bytes = r.to_bytes();
        let back = Rocket::from_bytes(&bytes).unwrap();
        assert_eq!(back, r);
        let section = back.parked_section(id).unwrap();
        assert_eq!((section.part_count(), section.station), (3, 0.7));
        assert_eq!(back.to_bytes(), bytes);
    }

    #[test]
    fn parked_parts_weigh_nothing_and_do_not_lengthen_the_rocket() {
        let (mut r, can) = rig();
        let mut without = r.clone();
        let mass = r.dry_mass().mass;
        park_can(&mut r, can);
        without.take_radials(can);
        without.take_internals(can);
        without.remove(can);
        assert!(r.dry_mass().mass < mass);
        assert_eq!((r.dry_mass().mass, r.length(), r.parts().len()), (without.dry_mass().mass, without.length(), without.parts().len()));
        assert_eq!((r.radials().len(), r.internals().len()), (0, 0));
    }

    #[test]
    fn a_ghost_stays_where_it_was_dropped_and_is_nudged_only_off_the_rocket_and_other_ghosts() {
        let (mut r, can) = rig();
        let (radius, body) = (0.05, 0.1);
        let tube = r.parts()[1].id;
        let bare = |r: &mut Rocket, id: PartId, side: Option<[f64; 2]>| {
            let station = r.part_station(id).unwrap();
            let from = r.clone();
            let part = r.remove(id).unwrap();
            r.park_stack(part, Vec::new(), Vec::new(), ParkAt { station, side }, Some(&from)).unwrap()
        };
        // Dropped clear of the rocket: exactly there.
        let free = park_can(&mut r, can);
        let _ = free;
        let tube_ghost = bare(&mut r, tube, Some([0.0, -0.6]));
        assert_eq!(r.parked_section(tube_ghost).unwrap().side, [0.0, -0.6]);
        // Dropped over the stack: pushed out along the same direction until it clears the surface.
        let mut r = rig().0;
        let (a, b) = (r.parts()[1].id, r.parts()[2].id);
        let over = bare(&mut r, a, Some([0.0, 0.02]));
        let side = r.parked_section(over).unwrap().side;
        assert!(side[0] == 0.0 && side[1] > radius + body / 2.0, "{side:?}");
        // Dropped on another ghost: pushed clear of it, outwards.
        let on_top = bare(&mut r, b, Some(side));
        let (p, q) = (r.parked_section(over).unwrap().side, r.parked_section(on_top).unwrap().side);
        assert!((p[0] - q[0]).hypot(p[1] - q[1]) >= body, "{p:?} {q:?}");
        // The default is beside the rocket, two body diameters clear of its surface.
        let mut r = rig().0;
        let id = bare(&mut r, a, None);
        let side = r.parked_section(id).unwrap().side;
        assert!(side[0] == 0.0 && (-side[1] - 0.1 / 2.0 - body / 2.0 - GHOST_GAP * body).abs() < 1e-9, "{side:?}");
    }

    #[test]
    fn ghost_positions_are_saved_and_a_moved_ghost_keeps_its_id() {
        let (mut r, can) = rig();
        let tube = r.parts()[1].id;
        let station = |r: &Rocket, id| r.part_station(id).unwrap();
        let spots = [ParkAt { station: station(&r, can), side: Some([0.0, -0.7]) }, ParkAt { station: station(&r, tube), side: Some([0.3, 0.9]) }];
        let mut ids = Vec::new();
        for (id, at) in [can, tube].into_iter().zip(spots) {
            let from = r.clone();
            let radials = r.take_radials(id);
            let internals = r.take_internals(id);
            let part = r.remove(id).unwrap();
            ids.push(r.park_stack(part, radials, internals, at, Some(&from)).unwrap());
        }
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back, r);
        assert_eq!(back.parked_section(ids[0]).unwrap().side, [0.0, -0.7]);
        assert_eq!(back.parked_section(ids[1]).unwrap().side, [0.3, 0.9]);
        let mut moved = back.clone();
        let section = moved.take_parked(ids[0]).unwrap();
        assert_eq!(moved.park_again(section, ParkAt { station: 0.1, side: Some([-0.5, -0.5]) }), ids[0]);
        assert_eq!(moved.parked_section(ids[0]).unwrap().side, [-0.5, -0.5]);
        assert_eq!(moved.parked().len(), 2);
    }

    #[test]
    fn unparking_puts_the_parts_back_at_the_end() {
        let (mut r, can) = rig();
        let first = park_can(&mut r, can);
        let added = r.unpark(first).unwrap();
        assert_eq!(added.len(), 3);
        assert_eq!((r.parts().len(), r.radials().len(), r.internals().len(), r.assemblies().len(), r.instances().len()), (3, 1, 1, 0, 0));
        assert!(r.parked().is_empty());
    }
}
