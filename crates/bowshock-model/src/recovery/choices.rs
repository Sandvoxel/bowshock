use std::collections::{BTreeMap, BTreeSet};

use super::{JointChoice, RecoveryJoint};
use crate::internal::{DeployEvent, InternalKind};
use crate::rocket::Rocket;
use crate::PartId;

impl Rocket {
    /// What the user chose `device` to open.
    pub fn device_joint_choice(&self, device: PartId) -> JointChoice {
        match self.recovery.opens.get(&device) {
            None => JointChoice::Auto,
            Some(None) => JointChoice::Closed,
            Some(&Some(aft)) if self.valid_joint_index(&self.recovery_joints(), aft).is_some() => JointChoice::Joint(aft),
            Some(_) => JointChoice::Auto,
        }
    }

    /// The joint the default rule gives parachute or streamer `device`, whatever the user chose; `None` when there is none (or
    /// `device` is not one).
    pub fn device_default_joint(&self, device: PartId) -> Option<RecoveryJoint> {
        let joints = self.recovery_joints();
        let found = self.device_found(device)?;
        self.default_joint(found.part, &joints, &self.avionics_bays()).map(|k| joints[k])
    }

    /// Chooses the joint `device` opens; the default rule's joint stores nothing. Returns whether anything changed (no change for
    /// a part that is no device or a joint that does not exist or lies inside an assembly).
    pub fn set_device_joint(&mut self, device: PartId, choice: JointChoice) -> bool {
        let joints = self.recovery_joints();
        let Some(found) = self.device_found(device) else { return false };
        let default = self.default_joint(found.part, &joints, &self.avionics_bays());
        let wanted = match choice {
            JointChoice::Auto => None,
            JointChoice::Closed => Some(None),
            JointChoice::Joint(aft) => match self.valid_joint_index(&joints, aft) {
                Some(k) if Some(k) == default => None,
                Some(_) => Some(Some(aft)),
                None => return false,
            },
        };
        store(&mut self.recovery.opens, device, wanted)
    }

    /// Whether the sections an opened joint (named by its aft part) separates stay tied: `Some` stores the choice, `None` returns
    /// to the default (a cord ties it). Returns whether anything changed.
    pub fn set_joint_tethered(&mut self, aft: PartId, tethered: Option<bool>) -> bool {
        let plan = self.recovery_plan();
        let Some(j) = plan.joint_by_aft(aft) else { return false };
        let derived = !j.cords.is_empty();
        store(&mut self.recovery.tethered, aft, tethered.filter(|&t| t != derived))
    }

    /// Chooses the section device `device` hangs from by naming any airframe part in it; `None` returns to the section its
    /// parent is in. Returns whether anything changed.
    pub fn set_device_hangs_from(&mut self, device: PartId, anchor: Option<PartId>) -> bool {
        let Some(found) = self.device_found(device) else { return false };
        let wanted = match anchor {
            None => None,
            Some(a) if self.index_of(a).is_none() => return false,
            Some(a) => {
                let plan = self.recovery_plan();
                (plan.section_of(a) != plan.section_of(found.part.parent)).then_some(a)
            }
        };
        store(&mut self.recovery.hangs_from, device, wanted)
    }

    /// Makes the joint just fore of `aft` separate at `event` with no canopy (an ejection charge alone), or not (`None`). The joint
    /// must exist outside an assembly; a coupled joint is allowed. Returns whether anything changed.
    pub fn set_joint_separation(&mut self, aft: PartId, event: Option<DeployEvent>) -> bool {
        if event.is_some() && self.valid_joint_index(&self.recovery_joints(), aft).is_none() {
            return false;
        }
        store(&mut self.recovery.separations, aft, event)
    }

    /// The event the joint just fore of `aft` separates at with no canopy, if the user set one.
    pub fn joint_separation(&self, aft: PartId) -> Option<DeployEvent> {
        self.recovery.separations.get(&aft).copied().filter(|_| self.valid_joint_index(&self.recovery_joints(), aft).is_some())
    }

    /// Drops the recovery choices of parts that are gone (a removed device or joint part). Choices that merely do not fit
    /// right now are kept and ignored.
    pub(crate) fn prune_recovery(&mut self) {
        if self.recovery.is_empty() {
            return;
        }
        let axial: BTreeSet<PartId> = self.parts.iter().map(|p| p.id).collect();
        let devices: BTreeSet<PartId> =
            self.internals.iter().filter(|p| matches!(p.kind, InternalKind::Parachute { .. } | InternalKind::Streamer { .. })).map(|p| p.id).collect();
        let c = &mut self.recovery;
        c.opens.retain(|d, aft| devices.contains(d) && aft.is_none_or(|a| axial.contains(&a)));
        c.hangs_from.retain(|d, a| devices.contains(d) && axial.contains(a));
        c.tethered.retain(|a, _| axial.contains(a));
        c.separations.retain(|a, _| axial.contains(a));
        c.vents.retain(|id, _| axial.contains(id) || self.internals.iter().any(|p| p.id == *id && p.kind.is_coupler()));
    }
}

/// Sets or clears `key`; whether the map changed.
fn store<V: PartialEq>(map: &mut BTreeMap<PartId, V>, key: PartId, value: Option<V>) -> bool {
    match value {
        Some(v) if map.get(&key) == Some(&v) => false,
        Some(v) => {
            map.insert(key, v);
            true
        }
        None => map.remove(&key).is_some(),
    }
}
