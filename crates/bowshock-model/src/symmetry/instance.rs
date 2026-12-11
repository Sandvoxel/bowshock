//! The effective values of one copy of a group and the per-copy queries on [`RadialPart`].

use super::RadialField;
use crate::geometry::{RadialKind, RadialPart};

/// The letter that labels copy `index` of a group (`A`, `B`, ... `Z`, then `AA`).
pub fn instance_letter(index: usize) -> String {
    let (n, letter) = (index / 26, char::from(b'A' + (index % 26) as u8));
    if n == 0 {
        letter.to_string()
    } else {
        format!("{}{letter}", char::from(b'A' + ((n - 1) % 26) as u8))
    }
}

/// What one copy of a radial group is: the geometry and cant it actually has, the group's values with the copy's overrides on top.
/// Rendering, picking, mass and physics read a copy's values only through this.
#[derive(Clone, Debug, PartialEq)]
pub struct InstanceParams {
    /// The copy's geometry.
    pub kind: RadialKind,
    /// The copy's cant, radians (0 for parts that cannot cant).
    pub cant: f64,
}

impl RadialPart {
    /// The values of copy `index` with its overrides applied. An index past the last copy gets the group's values.
    pub fn effective(&self, index: usize) -> InstanceParams {
        let mut params = InstanceParams { kind: self.kind.clone(), cant: self.cant };
        for o in self.overrides.iter().filter(|o| usize::from(o.index) == index) {
            o.field.write(&mut params.kind, &mut params.cant, o.value);
        }
        params
    }

    /// The group's own (shared) value of `field`, if the part has it.
    pub fn group_value(&self, field: RadialField) -> Option<f64> {
        field.read(&self.kind, self.cant)
    }

    /// The value of `field` for copy `index`: its override, else the group's.
    pub fn value(&self, index: usize, field: RadialField) -> Option<f64> {
        self.override_of(index, field).or_else(|| self.group_value(field))
    }

    /// Copy `index`'s own value of `field`, if it has been unlinked.
    pub fn override_of(&self, index: usize, field: RadialField) -> Option<f64> {
        self.overrides.iter().find(|o| usize::from(o.index) == index && o.field == field).map(|o| o.value)
    }

    /// Whether copy `index` has unlinked `field`.
    pub fn is_overridden(&self, index: usize, field: RadialField) -> bool {
        self.override_of(index, field).is_some()
    }

    /// Whether any copy has loosened any field.
    pub fn has_overrides(&self) -> bool {
        !self.overrides.is_empty()
    }

    /// The fields copy `index` has unlinked, in field order.
    pub fn overridden_fields(&self, index: usize) -> Vec<RadialField> {
        let mut fields: Vec<RadialField> = self.overrides.iter().filter(|o| usize::from(o.index) == index).map(|o| o.field).collect();
        fields.sort_unstable();
        fields
    }

    /// The copies with at least one override, in order.
    pub fn overridden_copies(&self) -> Vec<usize> {
        let mut copies: Vec<usize> = self.overrides.iter().map(|o| usize::from(o.index)).collect();
        copies.sort_unstable();
        copies.dedup();
        copies
    }

    /// The overrides as the Station Lanes list them on the group's bar: `B: cant`, `B: cant, height · C: sweep`.
    pub fn override_summary(&self) -> String {
        self.overridden_copies()
            .into_iter()
            .map(|i| {
                let names: Vec<&str> = self.overridden_fields(i).into_iter().map(RadialField::name).collect();
                format!("{}: {}", instance_letter(i), names.join(", "))
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }

    /// Stores explicit per-copy angles (one per copy, the first becomes `angle`); evenly spaced lists are stored as `None`.
    pub(crate) fn set_angles(&mut self, list: Vec<f64>) {
        let tau = std::f64::consts::TAU;
        let n = list.len().max(1);
        self.angle = list.first().copied().unwrap_or(self.angle).rem_euclid(tau);
        // Evenly spaced as a set (the order a rejoined copy was appended in does not matter).
        let mut rel: Vec<f64> = list.iter().map(|a| (a - self.angle).rem_euclid(tau)).collect();
        rel.sort_by(f64::total_cmp);
        let even = rel.iter().enumerate().all(|(i, a)| {
            let d = (a - tau * i as f64 / n as f64).abs();
            d < 1e-9 || tau - d < 1e-9
        });
        self.instance_angles = if even { None } else { Some(list) };
    }

    /// Drops overrides that name a copy that no longer exists or a field the kind does not have.
    pub(crate) fn prune_overrides(&mut self) {
        let (count, kind) = (self.count, &self.kind);
        self.overrides.retain(|o| o.index < count && o.field.applies_to(kind));
        self.overrides.sort_by_key(|o| (o.index, o.field));
    }
}
