//! What the mesh is built from and how a drag's ghost and a held part enter it.

use std::sync::Arc;

use bowshock_model::{AssemblyId, FragmentKind, InternalKind, ParkedId, PartId, PartKind, RadialKind};
use bowshock_ui::camera::Camera;
use iced::Point;

use super::{assembly, View};
use crate::build::parts_bin::items;
use crate::build::BuildRef;
use crate::drag;
use crate::viewport::pick::SurfaceTarget;
use bowshock_app_core::render::mesh::{Carried, Cut, Free, FreeKind, Ghost, GhostRadial, Marks, Mesh, ParkedMark};
use bowshock_app_core::render::scene::InsideView;
use bowshock_app_core::{Ctx, Selection};

/// What the mesh was last built from; it is rebuilt when this changes.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MeshKey {
    revision: u64,
    hovered: Option<PartId>,
    selected: Option<PartId>,
    also: Vec<PartId>,
    axial: Option<(Option<usize>, Option<(PartId, usize)>, Option<SurfaceTarget>, u8)>,
    internal: Option<crate::drag::InternalTarget>,
    /// The carried part held in the air (what, the cursor in viewport px and the camera it was placed through).
    free: Option<FreeKey>,
    radial: Option<(Option<SurfaceTarget>, u8)>,
    cut: Cut,
    flash: Option<(PartId, f32, f32)>,
    /// The parked ghosts drawn brighter: the one under the cursor and the selected one.
    lit: Vec<ParkedId>,
}

/// A carried part held in the air, as far as the mesh is concerned: what, where the cursor is and the camera it is placed through.
#[derive(Debug, Clone, PartialEq)]
struct FreeKey {
    what: FreeWhat,
    /// The cursor in viewport px, rounded.
    cursor: (i32, i32),
    camera: Camera,
}

/// What is held in the air.
#[derive(Debug, Clone, PartialEq)]
enum FreeWhat {
    /// An axial part, where it is held (metres behind its fore face) and whether it was picked up off the rocket.
    Axial(PartKind, f64, bool),
    /// An assembly instance (a new one or a picked-up one) and, for a stack, where it is held (metres behind its first part's fore face).
    Instance(AssemblyId, f64),
    /// A radial group and its copies.
    Radial(RadialKind, u8),
    /// An internal part.
    Internal(InternalKind),
}

impl View {
    /// Rebuilds the mesh if the document, selection, hover, cutaway or a drag ghost changed since it was built.
    pub(super) fn rebuild_mesh(&mut self, ctx: BuildRef<'_>) {
        let selected = ctx.selection.part();
        let also: Vec<PartId> = ctx.selected_parts().into_iter().skip(1).collect();
        let flash = ctx.flash_levels();
        // A carried part that is over no target is held in the air at the cursor (see [`View::free_marks`]).
        let free = self.free_key(ctx);
        let lit = self.lit_ghosts(ctx);
        let key = MeshKey {
            revision: ctx.doc.revision(),
            hovered: self.hover.part(),
            selected,
            also: also.clone(),
            axial: ctx.drag.axial.as_ref().map(|d| (d.snap, d.pod_snap, d.surface, d.count)),
            internal: ctx.drag.internal.as_ref().and_then(|d| d.target),
            free: free.clone(),
            radial: ctx.drag.radial.as_ref().map(|d| (d.target, d.count)),
            cut: self.cut,
            flash,
            lit: lit.clone(),
        };
        if self.mesh_key.as_ref() == Some(&key) {
            return;
        }
        let rocket = ctx.doc.rocket();
        // What a part picked up from the rocket brings with it: its ghost shows that too, wherever the ghost is.
        let instance = ctx.drag.instance.is_some();
        let carried = ctx.drag.axial.as_ref().filter(|_| !instance).and_then(|d| Some(Carried { origin: d.origin.as_ref()?, base: ctx.doc.drag_base() }));
        let bin_origin = ctx.drag.axial.as_ref().filter(|d| d.origin.is_none() && !instance).map(|d| {
            if d.name == items::BAY_NAME {
                bay_origin(&d.kind)
            } else {
                bowshock_app_core::render::held::bin_origin(&d.kind)
            }
        });
        let free = free.as_ref().and_then(|key| self.free_marks(ctx, key, bin_origin.as_ref()));
        // An assembly instance over a target, or an avionics bay from the bin over a node, is the whole rocket as it would be once
        // dropped; the single-part ghosts below are for a single part.
        let bay = ctx.drag.axial.as_ref().is_some_and(|d| d.origin.is_none() && d.name == items::BAY_NAME && d.snap.is_some());
        let whole = instance || bay;
        let landed = if whole { drag::landed(ctx) } else { None };
        let members: Vec<PartId> = landed.as_ref().map_or_else(Vec::new, |l| {
            let ids = rocket.ids();
            let new = |id: &PartId| !ids.contains(id);
            let parts = l.parts().iter().map(|p| p.id);
            parts.chain(l.radials().iter().map(|r| r.id)).chain(l.internals().iter().map(|i| i.id)).filter(new).collect()
        });
        let axial = ctx.drag.axial.as_ref().filter(|_| !whole);
        let ghost = axial.and_then(|d| d.snap.map(|node| (node, rocket.matched(node, &d.kind))));
        let ghost_pod = axial.and_then(|d| d.pod_snap.map(|(pod, node)| (pod, node, rocket.matched_in_pod(pod, node, &d.kind))));
        // A part dragged over a tube's side stands there as a pod of its own: the ghost is that pod.
        let axial_pod = axial.and_then(|d| Some((RadialKind::Pod { gap: 0.0, body: assembly::body_of(d) }, d.surface?, d.count)));
        let ghost_radial = ctx
            .drag
            .radial
            .as_ref()
            .filter(|_| !instance)
            .and_then(|d| {
                let t = d.target?;
                Some(GhostRadial { kind: &d.kind, parent: t.parent, offset: t.offset, angle: t.angle, count: d.count })
            })
            .or_else(|| axial_pod.as_ref().map(|(kind, t, count)| GhostRadial { kind, parent: t.parent, offset: t.offset, angle: t.angle, count: *count }));
        // Parked sections stand where they were let go (`Parked::side`, `Parked::station`).
        let parked: Vec<ParkedMark> = rocket
            .parked()
            .iter()
            .map(|p| ParkedMark {
                id: p.id,
                def: &p.def,
                lit: lit.contains(&p.id),
                at: glam::Vec3::new(p.side[0] as f32, p.side[1] as f32, (p.station - p.def.fragment.origin()) as f32),
            })
            .collect();
        let marks = Marks {
            parked: &parked,
            ghost: ghost.as_ref().map(|(node, kind)| Ghost { index: *node, kind, carried }),
            ghost_radial,
            ghost_pod: ghost_pod.as_ref().map(|(pod, node, kind)| (*pod, Ghost { index: *node, kind, carried: carried.map(|c| Carried { base: None, ..c }) })),
            free,
            ghosted: &members,
            hovered: self.hover.part(),
            selected,
            also_selected: &also,
            motors: Some(ctx.physics.motors()),
            cut: self.cut,
            flash,
        };
        self.mesh = Arc::new(Mesh::from_rocket(landed.as_ref().unwrap_or(rocket), marks));
        self.mesh_key = Some(key);
    }

    /// The parked ghosts to draw brighter: the selected one, and the one under the cursor while nothing is in hand.
    fn lit_ghosts(&self, ctx: BuildRef<'_>) -> Vec<ParkedId> {
        let mut lit = Vec::new();
        if let Selection::Parked(id) = ctx.selection {
            lit.push(id);
        }
        let hover = self.local_cursor(ctx.core).filter(|_| !ctx.drag.in_hand() && self.inside != InsideView::Exploded);
        lit.extend(hover.and_then(|at| super::markers::ghost_under(&self.mesh.parked, &self.camera, self.size, at)));
        lit
    }

    /// The mesh on show (for the tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    /// The cursor in the viewport's own px, if it is over the viewport.
    pub(super) fn local_cursor(&self, ctx: &Ctx) -> Option<Point> {
        let at = ctx.cursor?;
        let local = Point::new(at.x - self.origin.x, at.y - self.origin.y);
        ((0.0..=self.size.width).contains(&local.x) && (0.0..=self.size.height).contains(&local.y)).then_some(local)
    }

    /// What is held in the air, if anything, for the mesh key: an axial, radial or internal part carried over no target, while the
    /// cursor is over the viewport.
    fn free_key(&self, ctx: BuildRef<'_>) -> Option<FreeKey> {
        let cursor = self.local_cursor(ctx.core)?;
        let what = if let Some(carry) = &ctx.drag.instance {
            let (axial, radial, internal) = (ctx.drag.axial.as_ref(), ctx.drag.radial.as_ref(), ctx.drag.internal.as_ref());
            let open = match (axial, radial, internal) {
                (Some(d), ..) => d.snap.is_none() && d.pod_snap.is_none() && d.surface.is_none(),
                (None, Some(d), _) => d.target.is_none(),
                (None, None, Some(d)) => d.target.is_none(),
                _ => false,
            };
            if !open {
                return None;
            }
            FreeWhat::Instance(carry.assembly.clone(), axial.map_or(0.0, |d| d.hold))
        } else if let Some(d) = ctx.drag.axial.as_ref().filter(|d| d.snap.is_none() && d.pod_snap.is_none() && d.surface.is_none()) {
            FreeWhat::Axial(d.kind.clone(), d.hold, d.origin.is_some())
        } else if let Some(d) = ctx.drag.radial.as_ref().filter(|d| d.target.is_none()) {
            FreeWhat::Radial(d.kind.clone(), d.count)
        } else {
            FreeWhat::Internal(ctx.drag.internal.as_ref().filter(|d| d.target.is_none())?.kind.clone())
        };
        Some(FreeKey { what, cursor: (cursor.x.round() as i32, cursor.y.round() as i32), camera: self.camera })
    }

    /// The part held in the air: placed by [`assembly::free_pose`] with the hold point under the cursor. Axial: itself (`bin` stands in
    /// for one from the bin); radial: `count` copies on the most plausible body; internal: itself, sized for the plausible bore.
    fn free_marks<'a>(&self, ctx: BuildRef<'a>, key: &FreeKey, bin: Option<&'a bowshock_app_core::render::held::Origin>) -> Option<Free<'a>> {
        let cursor = Point::new(key.cursor.0 as f32, key.cursor.1 as f32);
        let rocket = ctx.core.doc.rocket();
        let selected = ctx.selection.part();
        match &key.what {
            FreeWhat::Axial(..) => {
                let d = ctx.drag.axial.as_ref()?;
                let origin = d.origin.as_ref().or(bin)?;
                let pose = assembly::free_pose(&self.camera, self.size, cursor, d.kind.length(), d.hold)?;
                Some(Free { what: FreeKind::Axial(Carried { origin, base: ctx.core.doc.drag_base() }), at: pose.fore })
            }
            FreeWhat::Instance(identity, hold) => {
                let def = rocket.assembly(identity)?;
                let length = assembly::instance_length(def);
                let hold = if def.kind() == FragmentKind::Stack { *hold } else { length / 2.0 };
                let pose = assembly::free_pose(&self.camera, self.size, cursor, length, hold)?;
                Some(Free { what: FreeKind::Instance(def), at: pose.fore })
            }
            FreeWhat::Radial(..) => {
                let d = ctx.drag.radial.as_ref()?;
                let extent = d.kind.extent();
                let pose = assembly::free_pose(&self.camera, self.size, cursor, extent, extent / 2.0)?;
                let angle = d.origin.as_ref().map_or(0.0, |o| o.angle);
                let radius = assembly::plausible_radius(rocket, selected);
                Some(Free { what: FreeKind::Radial { kind: &d.kind, count: d.count, angle, radius }, at: pose.fore })
            }
            FreeWhat::Internal(..) => {
                let d = ctx.drag.internal.as_ref()?;
                let extent = d.kind.extent();
                let pose = assembly::free_pose(&self.camera, self.size, cursor, extent, extent / 2.0)?;
                Some(Free { what: FreeKind::Internal { kind: &d.kind, bore: assembly::plausible_bore(rocket, selected) }, at: pose.fore })
            }
        }
    }
}

/// What the avionics bay tile holds in the air: the switch band `kind` with its bay coupler, as the drop makes it
/// ([`items::make_avionics_bay`]), placeholder ids.
pub(crate) fn bay_origin(kind: &PartKind) -> bowshock_app_core::render::held::Origin {
    let mut rocket = bowshock_model::Rocket::default();
    let Ok(band) = rocket.insert(0, kind.clone()) else { return bowshock_app_core::render::held::bin_origin(kind) };
    items::make_avionics_bay(&mut rocket, band);
    let part = rocket.part(band).cloned().unwrap_or_else(|| bowshock_model::Part::new(band, kind.clone()));
    bowshock_app_core::render::held::Origin { part, radials: Vec::new(), internals: rocket.internals().to_vec() }
}
