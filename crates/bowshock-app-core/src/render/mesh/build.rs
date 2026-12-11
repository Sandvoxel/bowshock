//! Builds the mesh of a rocket: the axial shells, then the radial parts, pods, internal solids and loaded motors.

use bowshock_model::{PartId, PartKind, RadialKind, RadialPart, Rocket};
use glam::Vec3;

use super::builder::{Builder, Section};
use super::{build_internal, Ghost, Marks, Mesh, END_SET, INNER_SEGMENTS, INSET, MIN_WALL, SEGMENTS};
use crate::render::pods;
use crate::render::radial::{self, Placement};
use crate::render::scene::{GHOST, HOVERED, NORMAL, SELECTED};
use crate::render::solids::{Tag, LAYER_INTERNAL, LAYER_RADIAL, LAYER_SHELL};

/// An axial part of the stack as drawn: `(id, station, explode dz, owner)`, the owner being its index in the stack.
type Axial = (PartId, f64, f32, f32);

/// The look of each part under the marks: ghosted, selected, flashing, hovered or plain.
pub(super) struct Highlights<'a> {
    marks: &'a Marks<'a>,
    hovered: Vec<PartId>,
}

impl<'a> Highlights<'a> {
    fn new(rocket: &Rocket, marks: &'a Marks<'a>) -> Self {
        let hovered = match marks.hovered {
            Some(h) => match rocket.instance_of(h) {
                Some(instance) => rocket.members(instance.id),
                None => vec![h],
            },
            None => Vec::new(),
        };
        Highlights { marks, hovered }
    }

    pub fn state_of(&self, id: PartId) -> f32 {
        let marks = self.marks;
        if marks.ghosted.contains(&id) {
            return GHOST;
        }
        let selected = marks.selected == Some(id) || marks.also_selected.contains(&id);
        match marks.flash {
            // The flash: 4 + strength, or 6 + strength on a selected part (which keeps its full outline).
            Some((flashed, level, _)) if flashed == id => (if selected { 6.0 } else { 4.0 }) + level,
            _ if selected => SELECTED,
            _ if self.hovered.contains(&id) => HOVERED,
            _ => NORMAL,
        }
    }
}

impl Mesh {
    pub(super) fn build(rocket: &Rocket, marks: Marks) -> Mesh {
        let look = Highlights::new(rocket, &marks);
        let mut stack: Vec<(Option<PartId>, &PartKind, f32)> = rocket.parts().iter().map(|p| (Some(p.id), &p.kind, look.state_of(p.id))).collect();
        if let Some(Ghost { index, kind, .. }) = marks.ghost {
            stack.insert(index.min(stack.len()), (None, kind, GHOST));
        }
        let rmax = stack.iter().map(|(_, k, _)| k.fore_diameter().max(k.aft_diameter()) as f32 / 2.0).fold(0.0f32, f32::max);

        let mut b = Builder::new(marks.cut, marks.flash.map(|(id, _, lift)| (id, lift)).filter(|&(_, lift)| lift > 0.0));
        let axial = emit_axial(&mut b, rocket, &stack, rmax);
        let z_of = |id: PartId| axial.iter().find(|(a, ..)| *a == id).map(|&(_, z, dz, owner)| (z, dz, owner));

        for radial in rocket.radials() {
            emit_radial(&mut b, rocket, radial, look.state_of(radial.id), &z_of);
        }
        if let Some(g) = marks.ghost_radial {
            let offset = rocket.clamp_offset(g.parent, g.offset, g.kind).unwrap_or(0.0);
            emit_radial(&mut b, rocket, &RadialPart::new(PartId::MAX, g.kind.clone(), g.parent, offset, g.angle, g.count), GHOST, &z_of);
        }
        // Each copy of each pod is the pod's own mesh carried to its place (see `pods`).
        pods::append(&mut b.outer.vertices, &mut b.parts, rocket, &marks, &z_of);
        build_internal::emit(&mut b, rocket, &marks, rmax, &look, &z_of);

        Mesh::from_sinks(b)
    }
}

/// Emits the shell, bore, end faces and shoulders of every part of `stack` along the axis; returns where each real part stands.
fn emit_axial(b: &mut Builder, rocket: &Rocket, stack: &[(Option<PartId>, &PartKind, f32)], rmax: f32) -> Vec<Axial> {
    let n = stack.len();
    // Exploded view: sections spread along the axis, centred on the middle of the stack.
    let gap = (rmax * 0.7).max(0.02);
    let dz = |i: usize| (i as f32 - (n as f32 - 1.0) / 2.0) * gap;

    let mut axial: Vec<Axial> = Vec::new();
    let mut z = 0.0f64;
    for (i, (id, kind, state)) in stack.iter().enumerate() {
        let explode = Vec3::new(0.0, 0.0, dz(i));
        let z0 = z as f32;
        let z1 = z0 + kind.length() as f32;
        let owner = i as f32;
        let tag = Tag { state: *state, material: 0.0, system: 0.0, layer: LAYER_SHELL, explode, owner };
        b.outer.tag = Some(tag);
        b.caps.tag = Some(tag);
        let start = b.marks();
        let profile: Vec<(f32, f32)> = kind.profile().iter().map(|&(pz, r)| (z0 + pz as f32, r as f32)).collect();
        // The wall as built (a ghost has the default wall of its stock), at least `MIN_WALL` or an imported tube with no
        // thickness would have its bore in its skin; hollow unless the wall reaches the axis.
        let wall = (id.and_then(|id| rocket.part(id)).map_or_else(|| kind.default_material().material().default_wall, |p| p.thickness) as f32).max(MIN_WALL);
        let inner: Vec<f32> = profile.iter().map(|&(_, r)| (r - wall).max(0.0)).collect();
        b.outer.revolve(&profile, SEGMENTS, Some((z0, z1)));
        if inner.iter().any(|&r| r > 0.0) {
            // The bore: the inner surface faces the axis (material 2 marks it for the shader).
            let bore: Vec<(f32, f32)> = profile.iter().zip(&inner).map(|(&(z, _), &r)| (z, r)).rev().collect();
            b.outer.tag = Some(Tag { material: 2.0, ..tag });
            b.outer.revolve(&bore, SEGMENTS, None);
            b.outer.tag = Some(tag);
        }
        // End faces are annuli of the real wall (discs for solid parts), set a hair inside so stacked faces and whatever sits
        // flush with an end (rings, mount, motor) never share a plane.
        let (first, last) = (profile[0], profile[profile.len() - 1]);
        if first.1 > 0.0 {
            b.outer.annulus(inner[0], first.1, z0 + END_SET, false, SEGMENTS, None);
        }
        if last.1 > 0.0 {
            b.outer.annulus(inner[inner.len() - 1], last.1, z1 - END_SET, true, SEGMENTS, None);
        }
        if let Some(id) = id {
            if rocket.part(*id).is_some() {
                b.cap_shell(&profile, &inner, *state);
                emit_shoulders(b, rocket, *id, (z0, z1), tag);
            }
            axial.push((*id, z, explode.z, owner));
        }
        b.bound(*id, start, explode);
        z += kind.length();
    }
    axial
}

/// Shoulders of part `id` (`z0` to `z1`): tubes of its material reaching into the neighbouring airframe, seen with the shell cut
/// away or see-through. `tag` is the part's shell tag.
fn emit_shoulders(b: &mut Builder, rocket: &Rocket, id: PartId, (z0, z1): (f32, f32), tag: Tag) {
    for aft in [false, true] {
        let (Some(s), Some(d)) = (rocket.shoulder(id, aft).filter(|s| s.is_some()), rocket.shoulder_diameter(id, aft)) else {
            continue;
        };
        let (ro, len) = (d as f32 / 2.0, s.length as f32);
        let ri = (ro - s.thickness as f32).max(0.0);
        // Set a hair inside the tube it enters, whose bore is now drawn.
        let ro = ro - INSET;
        let (za, zb) = if aft { (z1, z1 + len) } else { (z0 - len, z0) };
        b.inner.tag = Some(Tag { layer: LAYER_INTERNAL, ..tag });
        b.inner.tube(ro, ri, za, zb, INNER_SEGMENTS);
        b.cap_section(Section::Tube { outer: ro, inner: ri }, za, zb, 0.0, tag.state);
    }
}

/// Emits every copy of radial part `radial` on its parent, in `state`.
fn emit_radial(b: &mut Builder, rocket: &Rocket, radial: &RadialPart, state: f32, z_of: &dyn Fn(PartId) -> Option<(f64, f32, f32)>) {
    let (Some((parent_z, parent_dz, owner)), Some(base)) = (z_of(radial.parent), rocket.radial_base_radius(radial)) else {
        return;
    };
    let pull = if radial.kind.is_fin() { radial.kind.fin_span().unwrap_or(0.04) as f32 * 0.6 } else { 0.03 };
    for (index, angle) in radial.angles().into_iter().enumerate() {
        // Each copy stands as it is: the group's values with its own overrides (a canted fin B) on top.
        let own = radial.effective(index);
        let (u, _) = radial::dirs(angle as f32);
        let explode = Vec3::Z * parent_dz + u * pull;
        b.outer.tag = Some(Tag { state, material: 1.0, system: 1.0, layer: LAYER_RADIAL, explode, owner });
        let at = Placement { z0: (parent_z + radial.offset) as f32, base: base as f32, angle: angle as f32, cant: own.cant as f32 };
        let start = b.marks();
        match &own.kind {
            RadialKind::EllipticalFin { thickness, .. } | RadialKind::FreeformFin { thickness, .. } => {
                let outline: Vec<(f32, f32)> = own.kind.planform().unwrap_or_default().iter().map(|&(pz, h)| (pz as f32, h as f32)).collect();
                b.outer.plate(&outline, at.z0, at.base, at.angle, at.cant, *thickness as f32);
            }
            kind => {
                let mut tmp = Vec::new();
                radial::emit(&mut tmp, kind, at, state);
                b.outer.adopt(&tmp);
            }
        }
        // A through-the-wall tab: the root plate carried on down through the wall (hidden by the shell in Solid; the cutaway and
        // X-ray show it reaching the mount).
        if let (Some(tab), Some(thickness)) = (radial.tab.filter(|_| own.kind.is_fin()), own.kind.thickness()) {
            let (fore, aft) = (tab.position as f32, (tab.position + tab.length) as f32);
            let depth = (tab.height as f32).min(at.base);
            b.outer.plate(&[(fore, 0.0), (aft, 0.0), (aft, -depth), (fore, -depth)], at.z0, at.base, at.angle, at.cant, thickness as f32);
        }
        if radial.fillet_radius > 0.0 && own.kind.is_fin() {
            b.outer.fillet(
                at.z0,
                own.kind.extent() as f32,
                at.base,
                at.angle,
                at.cant,
                own.kind.thickness().unwrap_or(0.0) as f32,
                radial.fillet_radius as f32,
                radial.fillet_shape == bowshock_model::FilletShape::Curved,
            );
        }
        b.bound(Some(radial.id), start, explode);
    }
}
