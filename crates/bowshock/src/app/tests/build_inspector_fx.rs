//! The fixture of the inspector tests: an app with the example and an inspector state of its own.

use bowshock_model::{InternalPart, PartId, Rocket};

use crate::app::{App, Message as AppMessage, Selection};
use bowshock_build::build::inspector::{Message, State};

/// An app with the example loaded and an inspector state of its own (the app's is private to it).
pub(super) struct Fx {
    pub(super) app: App,
    pub(super) state: State,
}

impl Fx {
    pub(super) fn new() -> Fx {
        Fx { app: App::with_example(), state: State::new() }
    }

    pub(super) fn send(&mut self, message: Message) {
        let _ = self.state.update(message, &mut self.app.build_ctx());
        self.app.sync();
    }

    pub(super) fn undo(&mut self) {
        let _ = self.app.update(AppMessage::Undo);
    }

    pub(super) fn redo(&mut self) {
        let _ = self.app.update(AppMessage::Redo);
    }

    pub(super) fn rocket(&self) -> &Rocket {
        self.app.ctx().doc.rocket()
    }

    pub(super) fn select(&mut self, id: PartId) {
        self.app.ctx_mut().selection = Selection::Part(id);
    }

    pub(super) fn fins(&self) -> PartId {
        self.rocket().radials().iter().find(|r| r.kind.is_fin()).map(|r| r.id).unwrap()
    }

    pub(super) fn internal(&self, f: impl Fn(&InternalPart) -> bool) -> PartId {
        self.rocket().internals().iter().find(|p| f(p)).map(|p| p.id).unwrap()
    }
}
