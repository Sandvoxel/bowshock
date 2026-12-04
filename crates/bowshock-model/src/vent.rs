//! Vent holes in a body tube or coupler: the static ports an altimeter reads the outside pressure through, and what lets a sealed bay
//! follow the ambient pressure as the rocket climbs (a bay with none keeps the ground pressure and pushes against the joint at its
//! end, see `bowshock_sim::joint_load`). Stored per part (see [`Vent`]) and worked out against the part's volume ([`VentReport`]).
//!
//! # Sizing rule
//!
//! V. Knowles, *Altimeter Port Sizing* (vernk.com/AltimeterPortSizing.htm, read 2026-12): a static port of a 1/4 inch hole per 100
//! cubic inches of bay, `A = V A_ref / V_ref` with `A_ref = pi (0.25 in / 2)^2` and `V_ref = 100 in^3`, spread over at least three
//! equally spaced holes so that cross winds and an unstable flight do not push air in through one of them: `N` holes of diameter
//! `d = sqrt(4 A / (pi N))`. A bay whose holes add up to that area or more counts as vented here.

use serde::{Deserialize, Serialize};

use crate::internal::InternalKind;
use crate::rocket::Rocket;
use crate::PartId;

/// The area of the reference port, a 1/4 inch hole (m^2 per 100 in^3), as a rate per cubic metre.
pub const VENT_AREA_PER_VOLUME: f64 = 0.25 * 0.25 * std::f64::consts::FRAC_PI_4 / (100.0 * 0.0254);
/// The fewest holes the rule recommends (they are spaced equally around the tube).
pub const VENT_MIN_COUNT: u8 = 3;
/// The most holes a part can be given.
pub const VENT_MAX_COUNT: u8 = 12;

/// The vent holes the user put in a tube or coupler.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vent {
    /// How many, equally spaced around the tube.
    pub count: u8,
    /// The diameter of each, m; `None` takes the size the rule gives for `count` holes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diameter: Option<f64>,
}

impl Default for Vent {
    fn default() -> Self {
        Vent { count: VENT_MIN_COUNT, diameter: None }
    }
}

impl Vent {
    /// The vent with its numbers in range: `1..=`[`VENT_MAX_COUNT`] holes of a positive, finite diameter (anything else is the
    /// rule's).
    pub fn sanitized(mut self) -> Self {
        self.count = self.count.clamp(1, VENT_MAX_COUNT);
        self.diameter = self.diameter.filter(|d| d.is_finite() && *d > 0.0);
        self
    }
}

/// A part's vent holes worked out against its volume (see the [module](self)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VentReport {
    /// The vent the user stored; `None` for a part with no holes.
    pub stored: Option<Vent>,
    /// The inner diameter of the bay, m.
    pub inner_diameter: f64,
    /// The length of the bay, m.
    pub length: f64,
    /// The volume of the bay, m^3.
    pub volume: f64,
    /// The total hole area the rule asks for, m^2.
    pub rule_area: f64,
    /// The holes in use: the stored ones, else [`VENT_MIN_COUNT`] (what the suggestion is for).
    pub count: u8,
    /// The diameter of each hole in use, m: the stored one, else the rule's for [`count`](Self::count).
    pub diameter: f64,
    /// The diameter the rule gives for [`count`](Self::count) holes, m.
    pub suggested_diameter: f64,
    /// Whether the bay is vented: it has holes and their total area reaches [`rule_area`](Self::rule_area).
    pub vented: bool,
}

impl VentReport {
    /// The total area of the holes the part has (zero with none), m^2.
    pub fn area(&self) -> f64 {
        if self.stored.is_some() {
            f64::from(self.count) * std::f64::consts::FRAC_PI_4 * self.diameter * self.diameter
        } else {
            0.0
        }
    }
}

/// The diameter (m) each of `count` holes needs for the total `area` (m^2): `sqrt(4 A / (pi N))`.
pub fn hole_diameter(area: f64, count: u8) -> f64 {
    (4.0 * area.max(0.0) / (std::f64::consts::PI * f64::from(count.max(1)))).sqrt()
}

impl Rocket {
    /// The vent holes stored for body tube or coupler `id`.
    pub fn vent(&self, id: PartId) -> Option<Vent> {
        self.recovery.vents.get(&id).copied()
    }

    /// Whether `id` can have vent holes: a body tube, or a coupler.
    pub fn can_vent(&self, id: PartId) -> bool {
        self.vent_bay(id).is_some()
    }

    /// Stores the vent holes of body tube or coupler `id` (sanitized), or removes them (`None`). Returns whether anything changed;
    /// any other part changes nothing.
    pub fn set_vent(&mut self, id: PartId, vent: Option<Vent>) -> bool {
        if self.vent_bay(id).is_none() {
            return false;
        }
        let vent = vent.map(Vent::sanitized);
        match vent {
            Some(v) if self.recovery.vents.get(&id) == Some(&v) => false,
            Some(v) => {
                self.recovery.vents.insert(id, v);
                true
            }
            None => self.recovery.vents.remove(&id).is_some(),
        }
    }

    /// The bay of body tube or coupler `id`: its inner diameter and length (m); `None` for any other part or a bore of nothing.
    fn vent_bay(&self, id: PartId) -> Option<(f64, f64)> {
        let (inner, length) = match self.internal(id) {
            Some(p) if matches!(p.kind, InternalKind::Coupler { .. }) => (self.resolved(id)?.inner_diameter, p.kind.extent()),
            Some(_) => return None,
            None => {
                let p = self.parts.iter().find(|p| p.id == id).filter(|p| matches!(p.kind, crate::PartKind::BodyTube { .. }))?;
                (p.inner_diameter_at(0.0), p.kind.length())
            }
        };
        (inner > 0.0 && length > 0.0).then_some((inner, length))
    }

    /// The vent holes of body tube or coupler `id` against its volume and the rule; `None` for any other part.
    pub fn vent_report(&self, id: PartId) -> Option<VentReport> {
        let (inner_diameter, length) = self.vent_bay(id)?;
        let volume = std::f64::consts::FRAC_PI_4 * inner_diameter * inner_diameter * length;
        let rule_area = VENT_AREA_PER_VOLUME * volume;
        let stored = self.vent(id);
        let count = stored.map_or(VENT_MIN_COUNT, |v| v.count);
        let suggested_diameter = hole_diameter(rule_area, count);
        let diameter = stored.and_then(|v| v.diameter).unwrap_or(suggested_diameter);
        let mut report = VentReport { stored, inner_diameter, length, volume, rule_area, count, diameter, suggested_diameter, vented: false };
        report.vented = report.area() >= rule_area * (1.0 - 1e-9) && stored.is_some();
        Some(report)
    }

    /// Whether the bay of body tube `id` is vented (it has holes that add up to the rule's area); `false` for a part with no
    /// bay.
    pub fn is_vented(&self, id: PartId) -> bool {
        self.vent_report(id).is_some_and(|v| v.vented)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::PartKind;

    fn tube() -> (Rocket, PartId) {
        let mut r = Rocket::default();
        // 3.9 in inside diameter by 8 in: the example on the page (about 95.6 in^3).
        let d = 3.9 * 0.0254 + 2.0 * 0.0016;
        let id = r.insert(0, PartKind::BodyTube { length: 8.0 * 0.0254, diameter: d }).unwrap();
        r.set_thickness(id, 0.0016);
        (r, id)
    }

    #[test]
    fn the_rule_is_a_quarter_inch_hole_per_hundred_cubic_inches() {
        let v = 100.0 * 0.0254_f64.powi(3);
        let area = VENT_AREA_PER_VOLUME * v;
        assert!((hole_diameter(area, 1) / 0.0254 - 0.25).abs() < 1e-9);
        // Four holes need half the diameter of one (Vern K's lower chart: 1/8 inch for the 3.9 inch bay is 4 x 1/8 > one 1/4).
        assert!((hole_diameter(area, 4) - hole_diameter(area, 1) / 2.0).abs() < 1e-12);
    }

    #[test]
    fn three_holes_of_the_page_example_are_five_thirty_seconds() {
        let (r, id) = tube();
        let report = r.vent_report(id).unwrap();
        assert_eq!(report.count, 3);
        // The page rounds the 3 hole size of this bay up to a drill: 5/32 inch.
        assert!(report.suggested_diameter / 0.0254 < 5.0 / 32.0 && report.suggested_diameter / 0.0254 > 0.13, "{}", report.suggested_diameter / 0.0254);
        assert!(!report.vented && report.area() == 0.0, "no holes stored");
    }

    #[test]
    fn a_stored_vent_counts_only_when_it_reaches_the_rule() {
        let (mut r, id) = tube();
        assert!(r.set_vent(id, Some(Vent::default())));
        assert!(r.is_vented(id), "auto size is the rule's");
        assert!(!r.set_vent(id, Some(Vent::default())), "the same vent changes nothing");
        assert!(r.set_vent(id, Some(Vent { count: 3, diameter: Some(0.002) })));
        assert!(!r.is_vented(id), "three 2 mm holes are too small for 96 cubic inches");
        assert!(r.set_vent(id, Some(Vent { count: 12, diameter: Some(0.006) })));
        assert!(r.is_vented(id));
        assert!(r.set_vent(id, None) && r.vent(id).is_none());
        assert!(!r.set_vent(9999, Some(Vent::default())), "no such part");
    }

    #[test]
    fn vents_round_trip_and_go_with_their_part() {
        let (mut r, id) = tube();
        r.set_vent(id, Some(Vent { count: 4, diameter: Some(0.004) }));
        let back = Rocket::from_bytes(&r.to_bytes()).unwrap();
        assert_eq!(back.vent(id), Some(Vent { count: 4, diameter: Some(0.004) }));
        r.remove(id);
        assert!(r.recovery.vents.is_empty());
        // Only tubes and couplers take holes.
        let mut r = Rocket::default();
        let nose = r.insert(0, PartKind::NoseCone { shape: crate::geometry::NoseShape::Conical, length: 0.2, diameter: 0.05, tip_radius: 0.0 }).unwrap();
        assert!(!r.set_vent(nose, Some(Vent::default())) && !r.can_vent(nose));
    }
}
