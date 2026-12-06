//! A primary item plus the others selected with it: the multi-select model shared by the parts ([`Ctx`]'s selection, below) and the
//! flights (`simulate`). For the parts (design/components/Inspector: *Multi-select shows only the fields the selected parts share*):
//!
//! `Ctx::selection` stays one value (`Selection::Part(primary)`); the parts selected *with* it live in a [`MultiSet`], tied to that
//! primary: a plain `ctx.selection = ..` anywhere in the app (which every area does) that names another thing silently drops the
//! extras, so only the two places that build a multi-selection ([`Ctx::toggle_part`], [`Ctx::select_parts`]) need to know.
//!
//! Shift-click and Cmd/Ctrl-click in the viewport and in Station Lanes toggle a part in or out of the selection; a plain click
//! selects one part; Esc or a click on empty space clears. With several parts selected the viewport draws no handles (they edit
//! one part's dimension, and the kit has no multi-handle gesture), the inspector edits the shared fields, Delete removes every
//! part, and the status strip sums their mass.

use bowshock_model::{PartId, Rocket};
use iced::keyboard;

use crate::ctx::{Ctx, Selection};

/// How a click changes a selection (the kit's multi-select conventions): a plain click selects one, Cmd/Ctrl-click toggles,
/// Shift-click selects the range from the last click, and Shift with Cmd/Ctrl adds that range to what is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickMode {
    Only,
    Toggle,
    Range,
    AddRange,
}

impl PickMode {
    /// What a click does with `modifiers` held.
    pub fn from_modifiers(modifiers: keyboard::Modifiers) -> Self {
        match (modifiers.shift(), modifiers.command() || modifiers.control()) {
            (true, true) => PickMode::AddRange,
            (true, false) => PickMode::Range,
            (false, true) => PickMode::Toggle,
            (false, false) => PickMode::Only,
        }
    }
}

/// The selected items: a primary, the others selected with it in the order they were added, and where a range starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiSet<Id: Copy + Eq> {
    primary: Option<Id>,
    extras: Vec<Id>,
    /// Where a Shift-click range starts: the last item clicked.
    anchor: Option<Id>,
}

impl<Id: Copy + Eq> Default for MultiSet<Id> {
    fn default() -> Self {
        Self { primary: None, extras: Vec::new(), anchor: None }
    }
}

impl<Id: Copy + Eq> MultiSet<Id> {
    /// A selection of just `id`.
    pub fn with_primary(id: Id) -> Self {
        Self { primary: Some(id), extras: Vec::new(), anchor: Some(id) }
    }

    pub fn primary(&self) -> Option<Id> {
        self.primary
    }

    /// Selects nothing.
    pub fn clear(&mut self) {
        self.only(None);
    }

    /// Selects exactly `id`.
    pub fn only(&mut self, id: Option<Id>) {
        self.primary = id;
        self.extras.clear();
        self.anchor = id;
    }

    /// Toggles `id`. Removing the primary promotes the oldest remaining item; removing the last one empties the set only if
    /// `allow_empty`. Adding keeps the primary when `allow_empty` (parts), else the new item becomes the primary (flights).
    /// Returns the primary.
    pub fn toggle(&mut self, id: Id, allow_empty: bool) -> Option<Id> {
        if self.primary == Some(id) {
            if self.extras.is_empty() {
                if allow_empty {
                    self.only(None);
                }
            } else {
                let next = self.extras.remove(0);
                self.primary = Some(next);
                self.anchor = Some(next);
            }
        } else if let Some(pos) = self.extras.iter().position(|x| *x == id) {
            self.extras.remove(pos);
        } else if allow_empty {
            if self.primary.is_none() {
                self.primary = Some(id);
                self.anchor = Some(id);
            } else {
                self.extras.push(id);
            }
        } else {
            if let Some(prev) = self.primary {
                self.extras.push(prev);
            }
            self.primary = Some(id);
            self.anchor = Some(id);
        }
        self.primary
    }

    /// Selects the range from the anchor to `target` in `ordered_universe` (added to the selection if `additive`); `target`
    /// becomes the primary and the anchor stays.
    pub fn range(&mut self, target: Id, ordered_universe: &[Id], additive: bool) {
        let at = |id: Id| ordered_universe.iter().position(|x| *x == id);
        let (Some(from), Some(to)) = (self.anchor.or(self.primary).and_then(at), at(target)) else { return };
        let mut all = if additive { self.ids_insertion_order() } else { Vec::new() };
        for item in &ordered_universe[from.min(to)..=from.max(to)] {
            if !all.contains(item) {
                all.push(*item);
            }
        }
        self.primary = Some(target);
        self.extras = all.into_iter().filter(|x| *x != target).collect();
    }

    /// Selects every item of `ordered_universe`, keeping the primary when it is among them.
    pub fn select_all(&mut self, ordered_universe: &[Id]) {
        self.primary = self.primary.filter(|p| ordered_universe.contains(p)).or_else(|| ordered_universe.first().copied());
        self.anchor = self.primary;
        let primary = self.primary;
        self.extras = ordered_universe.iter().copied().filter(|x| Some(*x) != primary).collect();
    }

    /// Selects exactly `ids` (the first is the primary); an empty list selects nothing.
    pub fn set_exact(&mut self, ids: &[Id]) {
        self.only(ids.first().copied());
        for id in ids.iter().skip(1) {
            if Some(*id) != self.primary && !self.extras.contains(id) {
                self.extras.push(*id);
            }
        }
    }

    /// Drops the items for which `exists` is false; a vanished primary is replaced by the oldest remaining item.
    pub fn retain(&mut self, exists: impl Fn(Id) -> bool) {
        self.extras.retain(|x| exists(*x));
        if self.primary.is_some_and(|p| !exists(p)) {
            self.primary = if self.extras.is_empty() { None } else { Some(self.extras.remove(0)) };
        }
        if self.anchor.is_some_and(|a| !exists(a)) {
            self.anchor = self.primary;
        }
    }

    /// Voids the extras when the primary was changed from outside (`current` is what is selected now).
    pub fn sync_external_primary(&mut self, current: Option<Id>) {
        if current != self.primary {
            self.only(current);
        }
    }

    /// The primary, then the others in the order they were added.
    pub fn ids_insertion_order(&self) -> Vec<Id> {
        self.primary.into_iter().chain(self.extras.iter().copied()).collect()
    }

    /// The selected items of `universe`, in its order.
    pub fn ids_in_order(&self, universe: &[Id]) -> Vec<Id> {
        universe.iter().copied().filter(|id| self.contains(*id)).collect()
    }

    /// Whether more than one item is selected.
    pub fn is_multi(&self) -> bool {
        self.primary.is_some() && !self.extras.is_empty()
    }

    pub fn contains(&self, id: Id) -> bool {
        self.primary == Some(id) || self.extras.contains(&id)
    }
}

/// Drops the extras that no longer exist in `rocket`, and all of them if `selection` is not their primary.
pub fn validate(multi: &mut MultiSet<PartId>, selection: Selection, rocket: &Rocket) {
    multi.sync_external_primary(selection.part());
    let primary = multi.primary();
    multi.retain(|id| Some(id) == primary || rocket.kind_of(id).is_some());
}

/// Toggles `id` in the selection `(selection, multi)`: added when absent, removed when present (the oldest remaining part
/// becomes the primary when the primary goes). A selection of something else (nothing, a separation) starts a new one.
fn toggle(selection: Selection, multi: &mut MultiSet<PartId>, id: PartId) -> Selection {
    let Selection::Part(primary) = selection else {
        multi.only(Some(id));
        return Selection::Part(id);
    };
    multi.sync_external_primary(Some(primary));
    multi.toggle(id, true).map_or(Selection::None, Selection::Part)
}

impl Ctx {
    /// The multi-selection, void when `selection` was written directly to something else.
    fn live_multi(&self) -> Option<&MultiSet<PartId>> {
        (self.multi.primary() == self.selection.part()).then_some(&self.multi)
    }

    /// Every selected part: the primary first, then the others in the order they were added. Empty unless parts are selected.
    pub fn selected_parts(&self) -> Vec<PartId> {
        match (self.selection, self.live_multi()) {
            (Selection::Part(_), Some(multi)) => multi.ids_insertion_order(),
            (Selection::Part(p), None) => vec![p],
            _ => Vec::new(),
        }
    }

    /// Whether more than one part is selected.
    pub fn is_multi(&self) -> bool {
        self.live_multi().is_some_and(MultiSet::is_multi)
    }

    /// Shift-click / Cmd/Ctrl-click on part `id`: adds it to the selection, or removes it if it is already selected. A member of an
    /// assembly instance stands for the whole instance: all its members go in or out together.
    pub fn toggle_part(&mut self, id: PartId) {
        self.peek = None;
        let group = self.unit_of(id);
        let selected = self.selected_parts();
        let on = group.iter().any(|g| selected.contains(g));
        for g in group {
            if self.selected_parts().contains(&g) == on {
                self.selection = toggle(self.selection, &mut self.multi, g);
            }
        }
        self.symmetry.instance = None;
    }

    /// A plain click: selects exactly `id` (nothing for `None`), dropping every other selected part. A member of an assembly
    /// instance selects the whole instance (`id` the primary); the stand-in host of an assembly document is never selected.
    pub fn select_one(&mut self, id: Option<PartId>) {
        self.peek = None;
        let id = id.filter(|&id| self.doc.rocket().stand_in() != Some(id));
        match id {
            Some(id) if self.doc.rocket().is_member(id) => {
                let group = self.unit_of(id);
                self.multi.set_exact(&group);
                self.selection = Selection::Part(id);
            }
            _ => {
                self.multi.clear();
                self.selection = id.map_or(Selection::None, Selection::Part);
            }
        }
    }

    /// What a click on `id` selects: the members of its instance with `id` first, or `id` alone.
    fn unit_of(&self, id: PartId) -> Vec<PartId> {
        let rocket = self.doc.rocket();
        match rocket.instance_of(id) {
            Some(instance) => {
                let mut members = rocket.members(instance.id);
                members.retain(|&m| m != id);
                members.insert(0, id);
                members
            }
            None => vec![id],
        }
    }

    /// The instance the selection is exactly (all its members and nothing else), if it is one. A member opened on its own
    /// ([`Ctx::peeked`]) is a part, not the instance.
    pub fn selected_instance(&self) -> Option<bowshock_model::InstanceId> {
        if self.peeked().is_some() {
            return None;
        }
        let parts = self.selected_parts();
        let rocket = self.doc.rocket();
        let instance = rocket.instance_of(*parts.first()?)?.id;
        let members = rocket.members(instance);
        (members.len() == parts.len() && parts.iter().all(|p| members.contains(p))).then_some(instance)
    }

    /// Opens member `id` on its own: it alone is selected and the inspector shows it read-only.
    pub fn peek_one(&mut self, id: PartId) {
        self.multi.clear();
        self.selection = Selection::Part(id);
        self.peek = Some(id);
    }

    /// The member opened on its own, while it is the whole selection.
    pub fn peeked(&self) -> Option<PartId> {
        self.peek.filter(|&p| self.selection == Selection::Part(p) && !self.is_multi())
    }

    /// Selects exactly `parts` (the first is the primary); an empty list selects nothing.
    #[cfg(any(test, feature = "test-support"))]
    pub fn select_parts(&mut self, parts: &[PartId]) {
        self.peek = None;
        self.multi.set_exact(parts);
        self.selection = parts.first().map_or(Selection::None, |p| Selection::Part(*p));
    }

    /// Esc: a multi-selection is cleared. Returns whether it was one.
    pub fn clear_multi(&mut self) -> bool {
        let multi = self.is_multi();
        if multi {
            self.selection = Selection::None;
            self.multi.clear();
        }
        multi
    }

    /// Whether part `id` is a member of an assembly instance: its edits are refused (see the module docs of `app::assembly`).
    pub fn is_member(&self, id: PartId) -> bool {
        self.doc.rocket().is_member(id) || self.doc.rocket().stand_in() == Some(id)
    }

    /// Whether any selected part is a member.
    pub fn selection_has_member(&self) -> bool {
        self.selected_parts().iter().any(|&id| self.is_member(id))
    }
}

/// Edit > Group applies: parts are selected, none of them is a member already, and nothing is being dragged.
pub fn can_group(ctx: &Ctx) -> bool {
    let parts = ctx.selected_parts();
    ctx.mode == crate::Mode::Build
        && ctx.assembly_doc.is_none()
        && !ctx.in_hand
        && !ctx.doc.dragging()
        && !parts.is_empty()
        && !ctx.selection_has_member()
}

/// Edit > Ungroup applies: a whole instance is selected.
pub fn can_ungroup(ctx: &Ctx) -> bool {
    ctx.mode == crate::Mode::Build && !ctx.in_hand && !ctx.doc.dragging() && ctx.selected_instance().is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_adds_and_removes() {
        let mut multi = MultiSet::default();
        let s = toggle(Selection::None, &mut multi, 1);
        assert_eq!(s, Selection::Part(1));
        let s = toggle(s, &mut multi, 2);
        let s = toggle(s, &mut multi, 3);
        assert_eq!((s, multi.ids_insertion_order()), (Selection::Part(1), vec![1, 2, 3]));
        // Removing a secondary part keeps the primary; removing the primary promotes the next.
        let s = toggle(s, &mut multi, 2);
        assert_eq!((s, multi.ids_insertion_order()), (Selection::Part(1), vec![1, 3]));
        let s = toggle(s, &mut multi, 1);
        assert_eq!((s, multi.ids_insertion_order()), (Selection::Part(3), vec![3]));
        let s = toggle(s, &mut multi, 3);
        assert_eq!(s, Selection::None);
        // A separation selection is replaced, not extended.
        assert_eq!(toggle(Selection::Separation(2), &mut multi, 4), Selection::Part(4));
    }

    #[test]
    fn modifiers_pick_a_mode() {
        assert_eq!(PickMode::from_modifiers(keyboard::Modifiers::empty()), PickMode::Only);
        assert_eq!(PickMode::from_modifiers(keyboard::Modifiers::SHIFT), PickMode::Range);
        assert_eq!(PickMode::from_modifiers(keyboard::Modifiers::CTRL), PickMode::Toggle);
        assert_eq!(PickMode::from_modifiers(keyboard::Modifiers::SHIFT | keyboard::Modifiers::CTRL), PickMode::AddRange);
    }

    #[test]
    fn toggling_parts_keeps_the_primary_and_may_empty() {
        let mut s = MultiSet::default();
        assert_eq!(s.toggle(1, true), Some(1));
        s.toggle(2, true);
        s.toggle(3, true);
        assert_eq!(s.ids_insertion_order(), vec![1, 2, 3]);
        s.toggle(2, true);
        assert_eq!(s.ids_insertion_order(), vec![1, 3]);
        assert_eq!(s.toggle(1, true), Some(3));
        assert!(!s.is_multi());
        assert_eq!(s.toggle(3, true), None);
    }

    #[test]
    fn toggling_flights_moves_the_primary_and_never_empties() {
        let mut s = MultiSet::with_primary(1);
        assert_eq!(s.toggle(1, false), Some(1));
        s.toggle(2, false);
        assert_eq!((s.primary(), s.ids_insertion_order()), (Some(2), vec![2, 1]));
        assert_eq!(s.toggle(2, false), Some(1));
        assert_eq!(s.toggle(1, false), Some(1));
        assert!(!s.is_multi());
    }

    #[test]
    fn ranges_run_from_the_anchor_and_keep_it() {
        let universe = [1, 2, 3, 4, 5];
        let mut s = MultiSet::with_primary(2);
        s.range(4, &universe, false);
        assert_eq!((s.primary(), s.ids_in_order(&universe)), (Some(4), vec![2, 3, 4]));
        s.range(5, &universe, false);
        assert_eq!(s.ids_in_order(&universe), vec![2, 3, 4, 5], "the anchor stays");
        let mut s = MultiSet::with_primary(1);
        s.toggle(4, true);
        s.range(3, &universe, true);
        assert_eq!(s.ids_in_order(&universe), vec![1, 2, 3, 4]);
        s.range(9, &universe, true);
        assert_eq!(s.primary(), Some(3), "a target outside the universe changes nothing");
    }

    #[test]
    fn retain_promotes_and_select_all_covers() {
        let mut s = MultiSet::default();
        s.set_exact(&[1, 2, 3]);
        s.retain(|id| id != 1);
        assert_eq!((s.primary(), s.ids_insertion_order()), (Some(2), vec![2, 3]));
        s.retain(|_| false);
        assert_eq!(s.primary(), None);
        s.select_all(&[7, 8, 9]);
        assert_eq!((s.primary(), s.ids_insertion_order()), (Some(7), vec![7, 8, 9]));
        assert!(s.contains(9));
    }

    #[test]
    fn a_foreign_primary_voids_the_extras() {
        let mut s = MultiSet::default();
        s.set_exact(&[1, 2]);
        s.sync_external_primary(Some(1));
        assert!(s.is_multi());
        s.sync_external_primary(Some(5));
        assert_eq!((s.primary(), s.is_multi()), (Some(5), false));
    }
}
