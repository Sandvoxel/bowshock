//! Carrying an internal part along the rocket: where it lands for the cursor's place on the axis.
//!
//! The part keeps its station relative to where it was grabbed (`fore + cursor - grab`), so it follows the cursor like a part
//! held by the point under the press. Whichever body part the cursor is over is the part's parent: dragging past the end of one
//! body part carries the internal part into the next (the nearest end part beyond the ends of the rocket). The offset is
//! always from the new parent's fore face, limited so the part lies wholly within it (a coupler or a motor mount may hang out
//! past either end, see `Rocket::internal_offset`); a body part whose bore the part does not
//! fit refuses it ([`Landing::fits`] is false) and the part stays where it last was.

use crate::build::parts_bin::items::end_landing;
use bowshock_model::{InternalKind, PartId, Rocket};

/// An internal part being carried by a press on it.
#[derive(Debug, Clone)]
pub struct Carry {
    /// The part.
    pub id: PartId,
    /// Its geometry, for the fit test.
    pub kind: InternalKind,
    /// The station on the axis under the cursor when it was grabbed.
    grab: f64,
    /// The station of the part's fore edge when it was grabbed.
    fore: f64,
}

/// Where the carried part would be for the cursor's place on the axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Landing {
    /// The body part under the cursor.
    pub parent: PartId,
    /// Distance from its fore face to the carried part's fore edge (already limited to lie within it).
    pub offset: f64,
    /// Whether the carried part fits the bore there.
    pub fits: bool,
}

impl Carry {
    /// Picks internal part `id` of `rocket` up at station `grab` of the axis; `None` if it is not an internal part of the core.
    pub fn new(rocket: &Rocket, id: PartId, grab: f64) -> Option<Carry> {
        let part = rocket.internals().iter().find(|p| p.id == id)?;
        Some(Carry { id, kind: part.kind.clone(), grab, fore: rocket.part_station(id)? })
    }

    /// Where the part lands with the cursor at station `z` of the axis, its fore edge snapped to a multiple of `step` metres
    /// (any if `None`). `None` when the rocket has no body parts.
    pub fn landing(&self, rocket: &Rocket, z: f64, step: Option<f64>) -> Option<Landing> {
        let stations = rocket.stations();
        let index = stations.get(..stations.len().checked_sub(1)?)?.iter().rposition(|&s| s <= z).unwrap_or(0);
        let parent = rocket.parts().get(index)?.id;
        let mut fore = self.fore + (z - self.grab);
        if let Some(step) = step.filter(|s| *s > 0.0) {
            fore = (fore / step).round() * step;
        }
        let offset = rocket.internal_offset(parent, fore - stations[index], &self.kind)?;
        Some(Landing { parent, offset, fits: rocket.internal_fits(&self.kind, parent, offset) })
    }
}

impl Carry {
    /// Shift held: a motor mount whose fore edge is within `tolerance` metres of going flush with either end of the tube it lands in
    /// goes there, before anything else; otherwise a coupler near one of its snap points in that tube (straddling either end 50/50,
    /// or centred on it) goes there. Anything else is left as it is.
    pub fn snap_shift(&self, rocket: &Rocket, landing: Landing, tolerance: f64) -> Landing {
        let nearest =
            |snaps: Vec<f64>| snaps.into_iter().map(|s| (s, (s - landing.offset).abs())).filter(|(_, d)| *d <= tolerance).min_by(|a, b| a.1.total_cmp(&b.1));
        let best = nearest(rocket.mount_flush(landing.parent, &self.kind))
            .or_else(|| nearest(rocket.coupler_snaps(landing.parent, &self.kind)))
            .or_else(|| nearest(rocket.cup_snaps(landing.parent, &self.kind)));
        match best {
            Some((offset, _)) => Landing { offset, fits: rocket.internal_fits(&self.kind, landing.parent, offset), ..landing },
            None => landing,
        }
    }
}

/// Where a new internal part of `kind` (dragged in from the parts bin) lands with the cursor at station `z` of the axis: in the
/// body part under the cursor, centred on the cursor, its fore edge snapped to a multiple of `step` metres (any if `None`); a bulkhead
/// near the end of a coupler goes flush inside it instead, and one near the fore end of a motor mount caps it as a cup (see
/// [`end_landing`]).
pub fn centred_landing(rocket: &Rocket, kind: &InternalKind, z: f64, step: Option<f64>) -> Option<Landing> {
    // A bulkhead near the end of a coupler lands flush inside it, one near a motor mount's fore end on it.
    if let Some((parent, offset)) = end_landing(rocket, kind, z) {
        return Some(Landing { parent, offset, fits: rocket.internal_fits(kind, parent, offset) });
    }
    let stations = rocket.stations();
    let index = stations.get(..stations.len().checked_sub(1)?)?.iter().rposition(|&s| s <= z).unwrap_or(0);
    let parent = rocket.parts().get(index)?.id;
    let mut fore = z - kind.extent() / 2.0;
    if let Some(step) = step.filter(|s| *s > 0.0) {
        fore = (fore / step).round() * step;
    }
    let offset = rocket.new_internal_offset(parent, fore - stations[index], kind)?;
    Some(Landing { parent, offset, fits: rocket.internal_fits(kind, parent, offset) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::Bulkhead;
    use bowshock_model::{NoseShape, Part, PartKind};

    /// Nose (0 to 0.3), a Ø0.1 tube (to 0.8) and a Ø0.05 tube (to 1.1), with a Ø0.07 motor mount at the fore end of the first
    /// tube.
    fn rocket() -> (Rocket, [PartId; 3], PartId) {
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.3, diameter: 0.1, tip_radius: 0.0 }).unwrap();
        let wide = r.insert(1, PartKind::BodyTube { length: 0.5, diameter: 0.1 }).unwrap();
        r.restore(2, Part::new(60, PartKind::BodyTube { length: 0.3, diameter: 0.05 })).unwrap();
        let mount = r
            .attach_internal(wide, 0.0, InternalKind::InnerTube { outer_diameter: 0.07, thickness: 0.001, length: 0.2, motor_mount: true, overhang: 0.0 })
            .unwrap();
        (r, [nose, wide, 60], mount)
    }

    #[test]
    fn the_part_keeps_its_place_under_the_grab_and_follows_the_cursor() {
        let (r, [_, wide, _], mount) = rocket();
        // Grabbed 0.1 along the part (station 0.4), carried 0.15 aft: still in the same tube, 0.15 further back.
        let carry = Carry::new(&r, mount, 0.4).unwrap();
        let landing = carry.landing(&r, 0.55, None).unwrap();
        assert_eq!(landing.parent, wide);
        assert!((landing.offset - 0.15).abs() < 1e-12 && landing.fits);
        // A motor mount carried on may hang out of the tube (0.5 long, 0.2 part): the part's aft end is then behind the tube's.
        let out = carry.landing(&r, 0.75, None).unwrap();
        assert!((out.offset - 0.35).abs() < 1e-12 && out.fits);
        // Held by its aft end and carried to the tube's front, it runs up out of it; it never leaves more than 90 % out.
        let by_the_tail = Carry::new(&r, mount, 0.5).unwrap();
        assert!((by_the_tail.landing(&r, 0.31, None).unwrap().offset + 0.18).abs() < 1e-12);
        assert!((carry.landing(&r, 0.79, None).unwrap().offset - 0.39).abs() < 1e-12);
        // Snapped to a 10 mm grid.
        assert!((carry.landing(&r, 0.537, Some(0.01)).unwrap().offset - 0.14).abs() < 1e-9);
    }

    #[test]
    fn shift_snaps_a_coupler_across_an_end_or_to_the_tubes_centre() {
        let (mut r, [_, wide, _], _) = rocket();
        // A coupler with Shift snaps to straddle an end or to the tube's centre when near one.
        let coupler = r.attach_internal(wide, 0.2, InternalKind::Coupler { outer_diameter: None, thickness: 0.002, length: 0.1, bay: None }).unwrap();
        let carry = Carry::new(&r, coupler, 0.5).unwrap();
        let near_centre = Landing { parent: wide, offset: 0.21, fits: true };
        assert!((carry.snap_shift(&r, near_centre, 0.02).offset - 0.2).abs() < 1e-9);
        let near_aft = Landing { parent: wide, offset: 0.44, fits: true };
        assert!((carry.snap_shift(&r, near_aft, 0.02).offset - 0.45).abs() < 1e-9);
        let far = Landing { parent: wide, offset: 0.1, fits: true };
        assert_eq!(carry.snap_shift(&r, far, 0.02).offset, 0.1);
    }

    #[test]
    fn shift_sets_a_motor_mount_flush_with_either_end_of_its_tube() {
        let (r, [_, wide, _], mount) = rocket();
        // The 0.2 mount in the 0.5 tube: fore flush is offset 0, aft flush 0.3 (also when it was hanging out).
        let carry = Carry::new(&r, mount, 0.4).unwrap();
        let near_fore = Landing { parent: wide, offset: 0.012, fits: true };
        assert!(carry.snap_shift(&r, near_fore, 0.02).offset.abs() < 1e-12);
        let near_aft = Landing { parent: wide, offset: 0.285, fits: true };
        assert!((carry.snap_shift(&r, near_aft, 0.02).offset - 0.3).abs() < 1e-12);
        let hanging_out = Landing { parent: wide, offset: 0.31, fits: true };
        assert!((carry.snap_shift(&r, hanging_out, 0.02).offset - 0.3).abs() < 1e-12);
        // Out of reach it stays.
        let far = Landing { parent: wide, offset: 0.15, fits: true };
        assert_eq!(carry.snap_shift(&r, far, 0.02).offset, 0.15);
    }

    #[test]
    fn shift_sets_a_bulkhead_on_a_motor_mounts_fore_end_as_a_cup() {
        let (mut r, [_, wide, _], mount) = rocket();
        // Move the mount aft so there is room ahead of it: its fore end is at offset 0.2.
        r.move_internal(mount, wide, 0.2).unwrap();
        let disc = r.attach_internal(wide, 0.05, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        let carry = Carry::new(&r, disc, 0.4).unwrap();
        // The disc's aft face on the mount's fore end: its fore edge a thickness ahead of it.
        let near = Landing { parent: wide, offset: 0.2, fits: true };
        let snapped = carry.snap_shift(&r, near, 0.02);
        assert!((snapped.offset - 0.194).abs() < 1e-9, "{}", snapped.offset);
        assert!(r.move_internal(disc, wide, snapped.offset).is_ok() && r.bulkhead_cup(disc).is_some_and(|c| c.mount == mount));
        let far = Landing { parent: wide, offset: 0.05, fits: true };
        assert_eq!(carry.snap_shift(&r, far, 0.02).offset, 0.05);
    }

    #[test]
    fn past_the_end_of_its_parent_the_part_goes_into_the_next_body_part_if_it_fits() {
        let (r, [nose, _, narrow], mount) = rocket();
        let carry = Carry::new(&r, mount, 0.4).unwrap();
        // Into the nose cone: the cursor is on it, and the Ø0.07 tube does not fit near the tip.
        let fore = carry.landing(&r, 0.1, None).unwrap();
        assert_eq!((fore.parent, fore.fits), (nose, false));
        assert!(fore.offset.abs() < 1e-12, "{}", fore.offset);
        // Into the Ø0.05 tube: over it, but too wide for the bore.
        let aft = carry.landing(&r, 0.95, None).unwrap();
        assert_eq!((aft.parent, aft.fits), (narrow, false));
        // Beyond the aft end it is still the last body part; before the fore end the first.
        assert_eq!(carry.landing(&r, 3.0, None).unwrap().parent, narrow);
        assert_eq!(carry.landing(&r, -1.0, None).unwrap().parent, nose);
    }

    #[test]
    fn a_part_from_the_bin_lands_centred_on_the_cursor_in_the_body_part_under_it() {
        let (r, [_, wide, narrow], mount) = rocket();
        let ring = InternalKind::Bulkhead(Bulkhead::new(0.006));
        let l = centred_landing(&r, &ring, 0.5, None).unwrap();
        assert_eq!((l.parent, l.fits), (wide, true));
        assert!((l.offset - 0.197).abs() < 1e-9, "{}", l.offset);
        // The Ø0.07 mount fits the Ø0.1 tube but not the Ø0.05 one.
        let kind = r.internal(mount).unwrap().kind.clone();
        assert!(centred_landing(&r, &kind, 0.5, None).unwrap().fits);
        assert_eq!(centred_landing(&r, &kind, 0.95, None).map(|l| (l.parent, l.fits)), Some((narrow, false)));
    }

    #[test]
    fn only_core_internal_parts_can_be_carried() {
        let (r, [nose, ..], mount) = rocket();
        assert!(Carry::new(&r, mount, 0.0).is_some() && Carry::new(&r, nose, 0.0).is_none() && Carry::new(&r, 999, 0.0).is_none());
    }
}
