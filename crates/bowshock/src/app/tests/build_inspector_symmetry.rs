//! The inspector's symmetry bar and its edits against a real app.

use bowshock_model::{Dim, PartId, RadialField, Rocket, Winner};

use crate::app::{App, Message as AppMessage, Selection};
use bowshock_build::build::inspector::edit::Field;
use bowshock_build::build::inspector::{Message, State};

/// The example rocket (three fins A, B, C) with the fins selected and an inspector state of its own.
struct Fx {
    app: App,
    state: State,
    fins: PartId,
}

impl Fx {
    fn new() -> Fx {
        let mut app = App::with_example();
        let fins = app.ctx().doc.rocket().radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap();
        app.ctx_mut().selection = Selection::Part(fins);
        Fx { app, state: State::new(), fins }
    }

    fn send(&mut self, message: Message) {
        let _ = self.state.update(message, &mut self.app.build_ctx());
        self.app.sync();
    }

    fn rocket(&self) -> &Rocket {
        self.app.ctx().doc.rocket()
    }

    /// Selects copy `index` (A is 0) the way the header letter does.
    fn copy(&mut self, index: usize) {
        self.app.ctx_mut().symmetry.instance = Some((self.fins, index));
    }

    fn cant(&self, index: usize) -> f64 {
        self.rocket().radial(self.fins).unwrap().effective(index).cant
    }

    /// Views of every part build with the state as it is (a panic here is a bug in a field or the bar).
    fn views(&mut self) {
        let _ = self.state.view(self.app.ctx());
    }
}

const CANT: Field = Field::Dim(Dim::Cant);

#[test]
fn a_right_clicked_field_is_unlinked_for_the_clicked_copy_only_and_relinks() {
    let mut fx = Fx::new();
    fx.copy(1);
    fx.send(Message::FieldMenu(CANT));
    assert_eq!(fx.state.field_menu, Some((fx.fins, 1, CANT)));
    fx.views();
    fx.send(Message::Unlink(CANT));
    assert_eq!(fx.state.field_menu, None);
    assert!(fx.rocket().radial(fx.fins).unwrap().is_overridden(1, RadialField::Cant));
    // Editing the field now edits copy B alone, in one scrubbed undo step.
    for cant in [0.01, 0.02, 0.035] {
        fx.send(Message::Edit(CANT, cant, true));
    }
    fx.send(Message::Edit(CANT, 0.035, false));
    assert_eq!((fx.cant(0), fx.cant(1), fx.cant(2)), (0.0, 0.035, 0.0));
    assert_eq!(fx.rocket().radial(fx.fins).unwrap().cant, 0.0);
    // Copy A's field is still the group's: it moves A and C but not the unlinked B.
    fx.copy(0);
    fx.send(Message::Edit(CANT, 0.02, false));
    assert_eq!((fx.cant(0), fx.cant(1), fx.cant(2)), (0.02, 0.035, 0.02));
    fx.views();
    // Each step undoes alone: the group edit, then the scrub, then the unlink.
    let _ = fx.app.update(AppMessage::Undo);
    assert_eq!(fx.cant(0), 0.0);
    let _ = fx.app.update(AppMessage::Undo);
    assert_eq!(fx.cant(1), 0.0);
    assert!(fx.rocket().radial(fx.fins).unwrap().is_overridden(1, RadialField::Cant));
    let _ = fx.app.update(AppMessage::Undo);
    assert!(!fx.rocket().radial(fx.fins).unwrap().has_overrides());
    let _ = fx.app.update(AppMessage::Redo);
    let _ = fx.app.update(AppMessage::Redo);
    let _ = fx.app.update(AppMessage::Redo);
    assert_eq!((fx.cant(0), fx.cant(1)), (0.02, 0.035));
    // Relink field and Relink (all of the copy's fields) both put it back, each one step.
    fx.copy(1);
    fx.send(Message::Relink(CANT));
    assert_eq!(fx.cant(1), 0.02);
    let _ = fx.app.update(AppMessage::Undo);
    assert_eq!(fx.cant(1), 0.035);
    fx.send(Message::RelinkAll);
    assert!(!fx.rocket().radial(fx.fins).unwrap().has_overrides());
}

#[test]
fn the_unlink_menu_closes_on_anything_else_and_a_single_fin_has_nothing_to_unlink() {
    let mut fx = Fx::new();
    fx.send(Message::FieldMenu(CANT));
    assert!(fx.state.field_menu.is_some());
    fx.send(Message::FieldMenu(CANT));
    assert!(fx.state.field_menu.is_none(), "a second right-click closes it");
    fx.send(Message::FieldMenu(CANT));
    fx.send(Message::NextInstance);
    assert!(fx.state.field_menu.is_none());
    // A free fin has no group: unlinking does nothing.
    fx.send(Message::Detach);
    let free = fx.app.ctx().selection.part().unwrap();
    assert_ne!(free, fx.fins);
    fx.send(Message::Unlink(CANT));
    assert!(!fx.rocket().radial(free).unwrap().has_overrides());
}

#[test]
fn changing_the_count_with_overrides_asks_first() {
    let mut fx = Fx::new();
    fx.copy(2);
    fx.send(Message::Unlink(Field::Dim(Dim::Span)));
    fx.views();
    fx.send(Message::Count(4));
    // Nothing changed yet: the bar asks.
    assert_eq!(fx.rocket().radial(fx.fins).unwrap().count, 3);
    assert_eq!(fx.state.confirm_count, Some((fx.fins, 4)));
    fx.views();
    fx.send(Message::CancelCount);
    assert_eq!((fx.state.confirm_count, fx.rocket().radial(fx.fins).unwrap().count), (None, 3));
    assert!(fx.rocket().radial(fx.fins).unwrap().has_overrides());
    fx.send(Message::Count(4));
    fx.send(Message::ConfirmCount);
    let group = fx.rocket().radial(fx.fins).unwrap();
    assert_eq!((group.count, group.has_overrides()), (4, false));
    // The same count again is not a change: no question. And a group with no overrides never asks.
    fx.send(Message::Count(4));
    assert_eq!(fx.state.confirm_count, None);
    fx.send(Message::Count(3));
    assert_eq!((fx.state.confirm_count, fx.rocket().radial(fx.fins).unwrap().count), (None, 3));
    // The count change is one undo step.
    let _ = fx.app.update(AppMessage::Undo);
    assert_eq!(fx.rocket().radial(fx.fins).unwrap().count, 4);
}

#[test]
fn detach_keeps_the_effective_values_and_the_rest_stay_linked() {
    let mut fx = Fx::new();
    fx.copy(1);
    fx.send(Message::Unlink(CANT));
    fx.send(Message::Edit(CANT, 0.03, false));
    fx.send(Message::Detach);
    let free = fx.app.ctx().selection.part().unwrap();
    let r = fx.rocket();
    assert_eq!((r.radial(free).unwrap().cant, r.radial(free).unwrap().count), (0.03, 1));
    let group = r.radial(fx.fins).unwrap();
    assert_eq!((group.count, group.has_overrides()), (2, false));
    // The bar of the free fin offers to rejoin; with the only candidate the choice opens straight away.
    fx.views();
    fx.send(Message::RejoinStart);
    assert_eq!(fx.app.ctx().symmetry.rejoin.map(|j| (j.part, j.group)), Some((free, fx.fins)));
    fx.views();
    // The part's settings win: the group takes its cant and is three fins again; one undo step splits it back.
    fx.send(Message::RejoinChoose(Winner::Part));
    let r = fx.rocket();
    assert!(r.radial(free).is_none());
    assert_eq!((r.radial(fx.fins).unwrap().count, r.radial(fx.fins).unwrap().cant), (3, 0.03));
    assert_eq!(fx.app.ctx().selection, Selection::Part(fx.fins));
    assert_eq!(fx.app.ctx().symmetry.rejoin, None);
    let _ = fx.app.update(AppMessage::Undo);
    assert_eq!(fx.rocket().radial(free).unwrap().count, 1);
    assert_eq!(fx.rocket().radial(fx.fins).unwrap().count, 2);
}

#[test]
fn rejoin_can_be_cancelled_or_the_group_can_win() {
    let mut fx = Fx::new();
    fx.send(Message::Detach);
    let free = fx.app.ctx().selection.part().unwrap();
    fx.send(Message::RejoinStart);
    fx.send(Message::RejoinCancel);
    assert_eq!(fx.app.ctx().symmetry.rejoin, None);
    // Dropping on a group's bar in the lanes sets the same pending choice.
    fx.app.ctx_mut().symmetry.rejoin = Some(bowshock_app_core::symmetry::Rejoin { part: free, group: fx.fins });
    fx.views();
    fx.send(Message::RejoinChoose(Winner::Group));
    assert_eq!((fx.rocket().radial(fx.fins).unwrap().count, fx.rocket().radial(free).is_none()), (3, true));
    // Rejoining something that is not a free fin of the same family is refused and leaves no choice pending.
    fx.send(Message::RejoinChoose(Winner::Group));
    assert_eq!(fx.app.ctx().symmetry.rejoin, None);
}

#[test]
fn a_pending_rejoin_is_forgotten_when_its_parts_go_away() {
    let mut fx = Fx::new();
    fx.send(Message::Detach);
    let free = fx.app.ctx().selection.part().unwrap();
    fx.send(Message::RejoinStart);
    assert!(fx.app.ctx().symmetry.rejoin.is_some());
    // Undo the detach: the free part is gone, so the pending rejoin is dropped by the app's housekeeping.
    let _ = fx.app.update(AppMessage::Undo);
    assert!(fx.rocket().radial(free).is_none());
    assert_eq!(fx.app.ctx().symmetry.rejoin, None);
}

#[test]
fn every_symmetry_state_builds_a_view() {
    let mut fx = Fx::new();
    fx.views();
    fx.copy(1);
    fx.send(Message::Unlink(CANT));
    fx.send(Message::Unlink(Field::Dim(Dim::Span)));
    fx.send(Message::Unlink(Field::Dim(Dim::TipChord)));
    fx.send(Message::FieldMenu(Field::Dim(Dim::Sweep)));
    fx.views();
    fx.send(Message::Count(2));
    fx.views();
    fx.send(Message::SplitAll);
    let ids: Vec<PartId> = fx.rocket().radials().iter().map(|r| r.id).collect();
    for id in ids {
        fx.app.ctx_mut().selection = Selection::Part(id);
        fx.views();
    }
}
