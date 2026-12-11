use super::formulas::{backup_mass, charge_mass, charge_pressure, separation_energy};
use super::setup::{leak_area, ChargeRole, ChargeSetup, SizeBy};
use super::{Compartment, Ejection, DEFAULT_PRESSURE, HOLDER_MASS, MIN_SIZED_PRESSURE, MIN_STROKE, SEPARATION_EFFICIENCY};
use crate::internal::{InternalKind, InternalPart};
use crate::recovery::RecoveryJoint;
use crate::rocket::Rocket;
use crate::PartId;

impl Rocket {
    /// The ejection charge parts, in part order.
    pub fn charge_parts(&self) -> Vec<PartId> {
        self.internals.iter().filter(|p| matches!(p.kind, InternalKind::EjectionCharge { .. })).map(|p| p.id).collect()
    }

    /// The settings of ejection charge part `id`.
    pub fn charge_setup(&self, id: PartId) -> Option<&ChargeSetup> {
        match &self.internal(id)?.kind {
            InternalKind::EjectionCharge { setup } => Some(setup),
            _ => None,
        }
    }

    /// Replaces the settings of ejection charge part `id` (sanitized). Returns whether anything changed; a part that is no
    /// charge changes nothing.
    pub fn set_charge_setup(&mut self, id: PartId, setup: ChargeSetup) -> bool {
        let setup = setup.sanitized();
        if self.charge_setup(id).is_none_or(|s| *s == setup) {
            return false;
        }
        self.set_internal_kind(id, InternalKind::EjectionCharge { setup })
    }

    /// The joints a charge can fire: the eligible ends of the tube it is in.
    pub fn charge_joint_options(&self, id: PartId) -> Vec<RecoveryJoint> {
        let Some(part) = self.internal(id).filter(|p| matches!(p.kind, InternalKind::EjectionCharge { .. })) else { return Vec::new() };
        self.recovery_joints().into_iter().filter(|j| j.eligible() && (j.between.0 == part.parent || j.between.1 == part.parent)).collect()
    }

    /// The joint charge `id` fires when the user chose none: the one a recovery device packed in its tube opens, else the end
    /// of the tube at an avionics bay, else the nearer end (the rule a device without a choice follows).
    pub fn charge_auto_joint(&self, id: PartId) -> Option<RecoveryJoint> {
        let part = self.internal(id).filter(|p| matches!(p.kind, InternalKind::EjectionCharge { .. }))?;
        self.index_of(part.parent)?;
        let (joints, bays) = (self.recovery_joints(), self.avionics_bays());
        let adjacent = |k: usize| joints[k].eligible() && (joints[k].between.0 == part.parent || joints[k].between.1 == part.parent);
        let opened = self
            .devices_found()
            .iter()
            .filter(|d| d.part.parent == part.parent)
            .find_map(|d| self.device_open_index(d.part, &joints, &bays).0.filter(|&k| adjacent(k)));
        opened.or_else(|| self.default_joint(part, &joints, &bays).filter(|&k| adjacent(k))).map(|k| joints[k])
    }

    /// The joint charge `id` fires: the user's choice when it is one of its tube's ends, else [`charge_auto_joint`](Self::charge_auto_joint).
    pub fn charge_joint(&self, id: PartId) -> Option<RecoveryJoint> {
        let chosen = self.charge_setup(id)?.joint;
        chosen.and_then(|aft| self.charge_joint_options(id).into_iter().find(|j| j.between.1 == aft)).or_else(|| self.charge_auto_joint(id))
    }

    /// The charge parts that fire the joint just fore of airframe part `aft`, in part order.
    pub fn charges_at(&self, aft: PartId) -> Vec<PartId> {
        self.charge_parts().into_iter().filter(|&c| self.charge_joint(c).is_some_and(|j| j.between.1 == aft)).collect()
    }

    /// The charge of the joint whose settings count for it: its first primary, else its first charge.
    fn lead_charge(&self, aft: PartId) -> Option<PartId> {
        let at = self.charges_at(aft);
        at.iter().copied().find(|&c| self.charge_setup(c).is_some_and(|s| s.role == ChargeRole::Primary)).or_else(|| at.first().copied())
    }

    /// Charge part `id` worked out: its joint's compartment, the pins and sizing of the joint's primary charge, and its own
    /// charge. `None` for a part that is no charge, or one whose tube has no bore or no joint to fire.
    pub fn charge(&self, id: PartId) -> Option<Ejection> {
        let part = self.internal(id)?;
        let setup = self.charge_setup(id)?;
        let joint = self.charge_joint(id)?;
        let compartment = self.compartment_on(&joint, joint.between.0 == part.parent)?;
        let lead = self.lead_charge(joint.between.1).filter(|&l| l != id && setup.role == ChargeRole::Backup).and_then(|l| self.charge_setup(l));
        Some(self.work_out(Some(id), joint, compartment, setup, lead))
    }

    /// The calculator's suggestion for the joint just fore of airframe part `aft` with no charge part: the default setup in the
    /// compartment on the side its device is packed in. `None` for a joint that does not exist or has no compartment.
    pub fn suggested_ejection(&self, aft: PartId) -> Option<Ejection> {
        let joint = self.recovery_joints().into_iter().find(|j| j.between.1 == aft && j.eligible())?;
        let compartment = self.ejection_compartment(aft)?;
        Some(self.work_out(None, joint, compartment, &ChargeSetup::default(), None))
    }

    /// The ejection of the joint just fore of airframe part `aft`: its lead charge part's (the first primary), else the
    /// calculator's suggestion. `None` when the joint has no compartment.
    pub fn joint_ejection(&self, aft: PartId) -> Option<Ejection> {
        self.lead_charge(aft).and_then(|c| self.charge(c)).or_else(|| self.suggested_ejection(aft))
    }

    /// The numbers of a charge with `setup` in `compartment` of `joint`; `lead` is the primary whose pins and sizing a backup
    /// follows.
    fn work_out(&self, part: Option<PartId>, joint: RecoveryJoint, compartment: Compartment, setup: &ChargeSetup, lead: Option<&ChargeSetup>) -> Ejection {
        let rules = lead.unwrap_or(setup);
        let area = std::f64::consts::FRAC_PI_4 * compartment.inner_diameter * compartment.inner_diameter;
        let volume = area * compartment.free_length;
        let (pins, pin) = (rules.pins, rules.pin);
        let fit = rules.fit;
        let friction = rules.friction.unwrap_or_else(|| fit.friction());
        let required = f64::from(pins) * pin.upper() + friction;
        let holds = f64::from(pins) * pin.lower() + friction;
        let sized_pressure = match rules.size_by {
            SizeBy::Pressure => rules.pressure.unwrap_or(DEFAULT_PRESSURE),
            SizeBy::Force => (required * rules.margin / area.max(1e-12)).max(MIN_SIZED_PRESSURE),
        };
        let sized = charge_mass(sized_pressure, volume);
        let recommended = match setup.role {
            ChargeRole::Primary => sized,
            ChargeRole::Backup => backup_mass(lead.map_or(sized, |l| l.charge.unwrap_or(sized))),
        };
        let charge = setup.charge.unwrap_or(recommended);
        let pressure = charge_pressure(charge, volume);
        let force = pressure * area;
        let work = separation_energy(pressure, volume, area, compartment.stroke.max(MIN_STROKE), f64::from(pins) * pin.upper(), friction);
        Ejection {
            part,
            role: setup.role,
            joint,
            compartment,
            volume,
            area,
            vented: self.is_vented(compartment.part),
            fit,
            friction,
            friction_stored: rules.friction.is_some(),
            leak_area: leak_area(compartment.inner_diameter, fit),
            pins,
            pin,
            size_by: rules.size_by,
            sized_pressure,
            sized_margin: rules.margin,
            sized,
            recommended,
            stored: setup.charge.is_some(),
            charge,
            pressure,
            force,
            required,
            holds,
            margin: force / required,
            energy: SEPARATION_EFFICIENCY * work,
        }
    }

    /// The mass of an ejection charge part: its powder and the holder.
    pub(crate) fn charge_part_mass(&self, part: &InternalPart) -> f64 {
        HOLDER_MASS + self.charge(part.id).map_or(0.0, |e| e.charge)
    }
}
