//! What a held part is made of: the part picked up for moving with what it carries ([`Origin`]), the stand-in rockets a held
//! radial or internal part is built on, and how it lands. The viewport's drag overlay and carry state work from these, and the
//! mesh draws the ghost from them, so what is drawn is what drops.

use bowshock_model::{AssemblyDef, InternalKind, InternalPart, Part, PartId, PartKind, PodBody, RadialPart, Rocket};

/// A part of the rocket picked up for moving: it is out of the rocket while dragged, and goes back as it was if the drag is
/// cancelled or ends with no snap target.
#[derive(Debug, Clone)]
pub struct Origin {
    /// The part exactly as it was (material, finish, overrides), before any diameter matching.
    pub part: Part,
    /// The radial parts it carries: taken off while it is dragged, put back on it where it lands.
    pub radials: Vec<RadialPart>,
    /// The internal parts it carries, likewise.
    pub internals: Vec<InternalPart>,
}

/// The origin of a part that came from the parts bin, for drawing it as a held part: the part alone, placeholder id 0, carrying
/// nothing.
pub fn bin_origin(kind: &PartKind) -> Origin {
    Origin { part: Part::new(0, kind.clone()), radials: Vec::new(), internals: Vec::new() }
}

/// A bare tube of `radius` and `length` as a rocket of its own: what a held radial group is built on.
pub fn stand_in_tube(radius: f64, length: f64) -> Option<(Rocket, PartId)> {
    let mut rocket = Rocket::default();
    let id = rocket.insert(0, PartKind::BodyTube { length: length.max(0.01), diameter: (2.0 * radius).max(0.005) }).ok()?;
    Some((rocket, id))
}

/// A tube whose bore is `bore` wide with the internal part `kind` in it at its fore end: what a held internal part is built on.
pub fn stand_in_internal(kind: &InternalKind, bore: f64) -> Option<(Rocket, PartId)> {
    let length = kind.extent().max(0.01);
    let bore = bore.max(0.005);
    // The tube's wall is its default one: widen the tube by twice the wall so the bore is the one asked for.
    let wall = (bore - Part::new(0, PartKind::BodyTube { length, diameter: bore }).inner_diameter_at(length / 2.0)) / 2.0;
    let (mut rocket, tube) = stand_in_tube((bore + 2.0 * wall) / 2.0, length)?;
    let id = rocket.attach_internal(tube, 0.0, kind.clone()).ok()?;
    Some((rocket, id))
}

/// Every id of an assembly's members (parts, radial parts, internal parts, as the definition numbers them): what the in-air ghost of
/// an instance draws in the ghost state.
pub fn instance_ids(def: &AssemblyDef) -> Vec<PartId> {
    let frag = &def.fragment;
    frag.parts().iter().map(|p| p.id).chain(frag.radials().iter().map(|r| r.id)).chain(frag.internals().iter().map(|i| i.id)).collect()
}

/// Every id of the part picked up and of what it carries (its radial and internal parts): what the ghost draws in the ghost state.
pub fn carried_ids(origin: &Origin) -> Vec<PartId> {
    std::iter::once(origin.part.id).chain(origin.radials.iter().map(|r| r.id)).chain(origin.internals.iter().map(|i| i.id)).collect()
}

/// Puts back what removing and re-adding a part dropped from the configurations: every motor slot of `from` whose mount exists
/// again in `rocket` but has lost its slot, and every recovery deployment of a device that exists again.
pub fn restore_motors(rocket: &mut Rocket, from: &Rocket) {
    for config in from.configurations() {
        for slot in &config.motors {
            let present = rocket.configuration(config.id).is_some_and(|c| c.slot(slot.mount).is_some());
            if !present && rocket.internal(slot.mount).is_some() {
                let _ = rocket.set_motor(config.id, slot.mount, slot.motor.clone());
                let _ = rocket.set_motor_delay(config.id, slot.mount, slot.delay);
            }
        }
        for timing in &config.recovery {
            if rocket.configuration(config.id).is_some_and(|c| c.deployment(timing.part).is_none()) {
                let _ = rocket.set_deployment(config.id, timing.part, timing.deploy);
            }
        }
    }
}

/// Lands the part picked up (`origin`, of `kind`) on attach node `node` of `rocket` with what it carried: its radial and internal
/// parts, offsets limited to the matched part by the model, and its motors (from `base`, the rocket as it was before the drag).
/// The matched kind. A drop and the ghost both use this, so the ghost shows exactly what the drop makes.
pub fn land_carried(rocket: &mut Rocket, node: usize, kind: &PartKind, origin: &Origin, base: Option<&Rocket>) -> Option<PartKind> {
    let matched = rocket.matched(node, kind);
    rocket.restore(node, Part { kind: matched.clone(), ..origin.part.clone() }).ok()?;
    rocket.restore_radials(origin.radials.clone());
    rocket.restore_internals(origin.internals.clone());
    if let Some(base) = base {
        restore_motors(rocket, base);
    }
    Some(matched)
}

/// The picked-up part with what it carries as a rocket of its own (the part alone in the stack, its motors in the active
/// configuration if `base` loaded them), for the ghost pulled free of the rocket.
pub fn free_rocket(origin: &Origin, base: Option<&Rocket>) -> Rocket {
    let mut rocket = PodBody::single(origin.part.clone(), origin.radials.clone(), origin.internals.clone()).to_rocket();
    if let Some(base) = base {
        let config = rocket.active_configuration().id;
        for slot in &base.active_configuration().motors {
            if origin.internals.iter().any(|i| i.id == slot.mount) {
                let _ = rocket.set_motor(config, slot.mount, slot.motor.clone());
            }
        }
    }
    rocket
}
