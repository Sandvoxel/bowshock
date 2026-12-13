use super::*;
use bowshock_model::MotorSlot;
use bowshock_motors::MotorDb;

fn motor_changed(slot: Option<&MotorSlot>, choice: Choice, db: &MotorDb) -> bool {
    slot.and_then(|s| s.motor.as_ref()).and_then(|m| from_model::find_motor_index(db, m)) != Some(choice.motor)
}

impl Picker {
    pub(super) fn search_blocked(&self) -> Option<&'static str> {
        (!self.search.trim().is_empty() && !self.chosen_motor().is_some_and(|motor| self.eligible_visible(motor)))
            .then_some("Pick a search result or clear the search")
    }

    /// An existing slot is left alone, even if its imported motor would not qualify as a new assignment.
    pub fn blocked(&self, ctx: &Ctx) -> Option<&'static str> {
        if self.editing.is_none() && self.choices.is_empty() {
            return Some("Pick a motor");
        }
        let Some(source) = ctx.doc.rocket().configuration(self.config) else { return Some("That configuration no longer exists") };
        let db = ctx.physics.motors();
        let tolerance = ctx.effective_checks().fit_tolerance();
        let mut dirty = self.editing.as_ref().is_some_and(|e| self.renamed(e) || e.ballast != source.ballast);
        for mount in &self.mounts {
            let Some(&choice) = self.choices.get(&mount.id) else { continue };
            let slot = source.slot(mount.id);
            if self.editing.is_some() && !motor_changed(slot, choice, db) {
                dirty |= slot.is_some_and(|s| s.delay != choice.delay);
            } else {
                let motor = &db.motors[choice.motor];
                if let Some(problem) = Fit::of(mount, motor.diameter, motor.length, tolerance).problem() {
                    return Some(problem);
                }
                dirty = true;
            }
        }
        self.search_blocked().or_else(|| (!dirty).then_some("Nothing changed"))
    }

    /// Uses the draft: adds a configuration, applies it to the edited one, or saves it as a copy.
    pub(super) fn commit(&mut self, ctx: &mut Ctx, copy: bool) -> Outcome {
        if self.blocked(ctx).is_some() {
            return Outcome::Stay;
        }
        self.remember(ctx);
        if self.editing.is_some() {
            self.apply(ctx, copy);
        } else {
            self.add(ctx);
        }
        Outcome::Close
    }

    /// Adds the configuration and makes it current: a copy of the source without its ballast, with mounts that have no pick
    /// keeping the copy's motor. Named `name` when typed, else after its motors.
    fn add(&self, ctx: &mut Ctx) {
        let motors = &ctx.physics.motors().motors;
        let name = self.name.trim();
        ctx.doc.edit("Add configuration", |r| {
            let Some(id) = r.duplicate_configuration(self.config) else {
                return;
            };
            r.rename_configuration(id, name);
            let _ = r.set_ballast(id, None);
            for (&mount, choice) in &self.choices {
                let motor = &motors[choice.motor];
                let _ = r.set_motor(id, mount, Some(from_model::motor_ref(motor)));
                let _ = r.set_motor_delay(id, mount, choice.delay);
                let _ = r.set_motor_shipped(id, mount, motor.shipped_delay());
            }
            r.select_configuration(id);
        });
    }

    fn renamed(&self, editing: &Editing) -> bool {
        self.name != editing.original && self.name.trim() != editing.original
    }

    /// Writes the draft as one undo step. The edited configuration, or its duplicate, becomes current.
    fn apply(&self, ctx: &mut Ctx, copy: bool) {
        let Some(editing) = &self.editing else { return };
        let db = ctx.physics.motors();
        let (config, name) = (self.config, self.name.trim());
        ctx.doc.edit(if copy { "Duplicate configuration" } else { "Edit configuration" }, |r| {
            let id = if copy {
                let Some(id) = r.duplicate_configuration(config) else { return };
                id
            } else {
                config
            };
            if self.renamed(editing) {
                r.rename_configuration(id, name);
            }
            for (&mount, &choice) in &self.choices {
                let slot = r.configuration(id).and_then(|c| c.slot(mount));
                let swap = motor_changed(slot, choice, db);
                if !swap && slot.is_some_and(|s| s.delay == choice.delay) {
                    continue;
                }
                if swap {
                    let motor = &db.motors[choice.motor];
                    let _ = r.set_motor(id, mount, Some(from_model::motor_ref(motor)));
                    let _ = r.set_motor_shipped(id, mount, motor.shipped_delay());
                }
                let _ = r.set_motor_delay(id, mount, choice.delay);
            }
            let _ = r.set_ballast(id, editing.ballast);
            r.select_configuration(id);
        });
    }

    /// The pins, for the detail pane.
    pub(super) fn is_pinned(&self, motor: usize) -> bool {
        self.pinned.contains(&motor)
    }
}
