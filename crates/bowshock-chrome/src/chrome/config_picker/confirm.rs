use super::*;

impl Picker {
    /// Why *Use motor* / *Apply* cannot be pressed right now, if it cannot. A motor that does not fit its mount can be picked
    /// (the table lists other sizes, dimmed) but not used; a slot that is not being changed is left as it is.
    pub fn blocked(&self, ctx: &Ctx) -> Option<&'static str> {
        if self.mount(ctx).is_none() {
            return Some("No motor mount");
        }
        if self.editing.is_none() && self.choices.is_empty() {
            return Some("Pick a motor");
        }
        let changed: Vec<PartId> = match &self.editing {
            Some(_) => self.changes(ctx).into_iter().filter(|c| c.swap.is_some()).map(|c| c.mount).collect(),
            None => self.choices.keys().copied().collect(),
        };
        let mounts = ctx.doc.rocket().motor_mounts();
        let motors = &ctx.physics.motors().motors;
        let misfit = changed.iter().any(|id| {
            let (mount, choice) = (mounts.iter().find(|m| m.id == *id), self.choices.get(id));
            mount.zip(choice).is_some_and(|(m, c)| {
                matches!(
                    super::Fit::of(m, motors[c.motor].diameter, motors[c.motor].length, ctx.effective_checks().fit_tolerance()),
                    super::Fit::Wide | super::Fit::Long
                )
            })
        });
        if misfit {
            Some("That motor does not fit the mount")
        } else if self.editing.is_some() && !self.is_dirty(ctx) {
            Some("Nothing changed")
        } else {
            None
        }
    }

    /// Uses the picks: adds the configuration or applies them to the edited one.
    pub(super) fn confirm(&mut self, ctx: &mut Ctx) -> Outcome {
        self.remember(ctx);
        if self.editing.is_some() {
            self.apply(ctx, false);
        } else {
            self.add(ctx);
        }
        Outcome::Close
    }

    /// Adds the configuration and makes it current: a copy of the active one without its ballast, with stages that have no pick
    /// keeping the copy's motor. Named `name` when typed, else after its motors.
    pub(super) fn add(&self, ctx: &mut Ctx) {
        let motors: Vec<(PartId, MotorRef, f64, Option<f64>)> = self
            .choices
            .iter()
            .map(|(&mount, c)| {
                let motor = &ctx.physics.motors().motors[c.motor];
                (mount, from_model::motor_ref(motor), c.delay, motor.shipped_delay())
            })
            .collect();
        let name = self.name.trim().to_string();
        ctx.doc.edit("Add configuration", |r| {
            let Some(id) = r.duplicate_configuration(r.active_config_id()) else {
                return;
            };
            r.rename_configuration(id, &name);
            let _ = r.set_ballast(id, None);
            for (mount, motor, delay, shipped) in motors {
                let _ = r.set_motor(id, mount, Some(motor));
                let _ = r.set_motor_delay(id, mount, delay);
                let _ = r.set_motor_shipped(id, mount, shipped);
            }
            r.select_configuration(id);
        });
    }

    /// What applying the picks would change in the edited configuration: the slots whose motor or delay differ from what it
    /// has. A pick equal to the slot is left out, so its supplied delay and drilling are untouched.
    pub(super) fn changes(&self, ctx: &Ctx) -> Vec<SlotChange> {
        let Some(editing) = &self.editing else { return Vec::new() };
        let Some(config) = ctx.doc.rocket().configuration(editing.config) else { return Vec::new() };
        let db = ctx.physics.motors();
        self.choices
            .iter()
            .filter_map(|(&mount, c)| {
                let motor = &db.motors[c.motor];
                let slot = config.slot(mount);
                let same = slot.and_then(|s| s.motor.as_ref()).and_then(|m| from_model::find_motor_index(db, m)) == Some(c.motor);
                if same && slot.is_some_and(|s| s.delay == c.delay) {
                    return None;
                }
                Some(SlotChange { mount, swap: (!same).then(|| (from_model::motor_ref(motor), motor.shipped_delay())), delay: c.delay })
            })
            .collect()
    }

    /// Whether applying would change anything: a slot, or the name.
    pub(super) fn is_dirty(&self, ctx: &Ctx) -> bool {
        self.editing.as_ref().is_some_and(|e| self.name.trim() != e.original) || !self.changes(ctx).is_empty()
    }

    /// Writes the picks and the name to the edited configuration as one undo step, keeping its id and every untouched slot, timing
    /// and ballast. With `copy` they go to a duplicate (`<name> copy` unless renamed) that becomes current.
    pub(super) fn apply(&self, ctx: &mut Ctx, copy: bool) {
        let Some(editing) = &self.editing else { return };
        let changes = self.changes(ctx);
        let (config, name, original) = (editing.config, self.name.trim().to_string(), editing.original.clone());
        ctx.doc.edit(if copy { "Duplicate configuration" } else { "Edit configuration" }, |r| {
            let id = if copy {
                let Some(id) = r.duplicate_configuration(config) else { return };
                id
            } else {
                config
            };
            if name != original {
                r.rename_configuration(id, name);
            }
            for change in changes {
                if let Some((motor, shipped)) = change.swap {
                    let _ = r.set_motor(id, change.mount, Some(motor));
                    let _ = r.set_motor_shipped(id, change.mount, shipped);
                }
                let _ = r.set_motor_delay(id, change.mount, change.delay);
            }
            if copy {
                r.select_configuration(id);
            }
        });
    }

    /// The pins, for the detail pane.
    pub(super) fn is_pinned(&self, motor: usize) -> bool {
        self.pinned.contains(&motor)
    }
}
