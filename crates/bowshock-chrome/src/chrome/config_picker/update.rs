use super::*;

impl Picker {
    /// Handles a chooser message.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Outcome {
        let mut relist = false;
        let mut plan = true;
        match message {
            Message::Search(s) => {
                // The classes around the current motor are a starting point: a search names what the user wants.
                if self.classes_auto && !s.trim().is_empty() {
                    self.filter.classes.clear();
                }
                self.classes_auto = false;
                self.search = s;
                self.scroll.0 = 0.0;
                self.effects.push(Effect::ScrollTo(0.0));
                relist = true;
            }
            Message::Confirm => {
                if self.blocked(ctx).is_none() {
                    return self.confirm(ctx);
                }
            }
            Message::Class(c) => {
                self.classes_auto = false;
                self.click_class(c);
                relist = true;
            }
            Message::Size(size) => {
                self.size = size;
                self.rebuild(ctx);
                relist = true;
            }
            Message::Maker(maker) => {
                self.filter.maker = maker;
                relist = true;
            }
            Message::Kind(kind) => {
                self.filter.kind = kind;
                relist = true;
            }
            Message::Adjustable(on) => {
                self.filter.adjustable = on;
                relist = true;
            }
            Message::Discontinued(show) => {
                self.filter.hide_discontinued = !show;
                relist = true;
            }
            Message::ClearFilters => {
                self.filter = default_filter();
                self.classes_auto = false;
                self.size = SizeChoice::Fits;
                self.rebuild(ctx);
                relist = true;
            }
            Message::SortBy(sort) => {
                self.order = self.order.clicked(sort);
                self.order_chosen = true;
                relist = true;
            }
            Message::Tab(stage) => {
                self.stage = stage;
                self.filter.classes.clear();
                self.classes_auto = false;
                self.rebuild(ctx);
                self.size_for_current(ctx);
                self.narrow_to_current(ctx);
                relist = true;
                self.rebuild_curve(ctx);
                self.effects.push(Effect::ScrollTo(0.0));
                self.scroll.0 = 0.0;
            }
            Message::Select(motor) => self.select(ctx, motor),
            Message::Pin(motor) => {
                match self.pinned.iter().position(|&m| m == motor) {
                    Some(at) => {
                        self.pinned.remove(at);
                    }
                    None if self.pinned.len() < MAX_PINS => self.pinned.push(motor),
                    None => {}
                }
                self.rebuild_curve(ctx);
            }
            Message::BallastMass(mass) => {
                if let Some(config) = self.editing.as_ref().map(|e| e.config) {
                    ctx.doc.edit("Edit ballast", |r| {
                        // The first ballast goes in the nose, where it helps stability most.
                        let station = r.configuration(config).and_then(|c| c.ballast).map_or(0.1 * r.length(), |b| b.station);
                        let _ = r.set_ballast(config, Some(bowshock_model::Ballast { mass, station }));
                    });
                }
            }
            Message::BallastStation(station) => {
                if let Some(config) = self.editing.as_ref().map(|e| e.config) {
                    ctx.doc.edit("Move ballast", |r| {
                        if let Some(b) = r.configuration(config).and_then(|c| c.ballast) {
                            let _ = r.set_ballast(config, Some(bowshock_model::Ballast { station, ..b }));
                        }
                    });
                }
            }
            Message::Name(name) => self.name = name,
            Message::LoadFiles => self.effects.push(Effect::LoadFiles),
            Message::Cancel => return Outcome::Close,
            Message::Add => {
                if self.blocked(ctx).is_none() {
                    self.remember(ctx);
                    self.add(ctx);
                    return Outcome::Close;
                }
            }
            Message::Apply => {
                if self.blocked(ctx).is_none() {
                    self.remember(ctx);
                    self.apply(ctx, false);
                    return Outcome::Close;
                }
            }
            Message::SaveCopy => {
                if self.blocked(ctx).is_none() {
                    self.remember(ctx);
                    self.apply(ctx, true);
                    return Outcome::Close;
                }
            }
            Message::Key(key, modifiers, captured) => return self.key(ctx, &key, modifiers, captured),
            Message::Scrolled(offset, height) => self.scroll = (offset, height),
            Message::SearchOnline => {
                self.remote_query = self.search.trim().to_string();
                self.generation += 1;
                self.download_error = None;
                if self.remote_query.is_empty() {
                    self.remote = Remote::Idle;
                } else {
                    self.remote = Remote::Searching;
                    self.effects.push(Effect::Search(self.generation, self.remote_query.clone()));
                    // The online results sit under the local ones: bring them into view.
                    self.effects.push(Effect::ScrollTo(self.y_of(self.listed.len())));
                }
            }
            Message::Results(generation, result) => {
                if generation == self.generation {
                    self.remote = match result {
                        Ok(found) => Remote::Results(found),
                        Err(e) => Remote::Failed(failure(&e)),
                    };
                }
            }
            Message::Pick(i) => {
                let Remote::Results(found) = &self.remote else {
                    return Outcome::Stay;
                };
                let Some(remote) = found.get(i).cloned() else {
                    return Outcome::Stay;
                };
                if self.downloading.is_some() {
                    return Outcome::Stay;
                }
                self.download_error = None;
                match ctx.physics.motors().position(&remote.id()) {
                    // Downloaded before, or in the bundled catalogue and wanted as it is: the local copy is selected.
                    Some(index) if ctx.physics.motor_origin(index) == MotorOrigin::Downloaded => self.show_picked(ctx, index),
                    _ if remote.data_files == 0 => self.download_error = Some(format!("ThrustCurve has no thrust curve for {}", remote.designation)),
                    // New, or in the bundled catalogue: fetch ThrustCurve's current data, which then replaces the snapshot's copy.
                    _ => {
                        self.downloading = Some(remote.motor_id.clone());
                        self.effects.push(Effect::Download(Box::new(remote)));
                    }
                }
            }
            Message::Downloaded(motor_id, result) => {
                if self.downloading.as_deref() == Some(motor_id.as_str()) {
                    self.downloading = None;
                }
                match result {
                    Ok(motor) => {
                        let id = motor.id.clone();
                        let (index, note) = ctx.physics.add_downloaded(*motor);
                        if let Some(note) = note {
                            ctx.notify(note);
                        }
                        self.quick.forget(&id);
                        self.show_picked(ctx, index);
                    }
                    Err(e) => self.download_error = Some(failure(&e)),
                }
            }
            Message::Quick(answers) => {
                self.quick.store(answers);
            }
            Message::Plot(m) => {
                self.curve.1.update(m);
                plan = false;
            }
            Message::Swallow => plan = false,
        }
        if relist {
            self.relist(ctx);
        }
        if plan {
            self.plan(ctx);
        }
        Outcome::Stay
    }

    /// A key pressed while the chooser is up (`captured`: the search field took it).
    pub(super) fn key(&mut self, ctx: &mut Ctx, key: &keyboard::Key, modifiers: keyboard::Modifiers, captured: bool) -> Outcome {
        use keyboard::key::Named;
        if modifiers.command() || modifiers.alt() {
            return Outcome::Stay;
        }
        match key {
            keyboard::Key::Named(Named::ArrowDown) => self.step(ctx, 1),
            keyboard::Key::Named(Named::ArrowUp) => self.step(ctx, -1),
            keyboard::Key::Named(Named::PageDown) => self.step(ctx, 8),
            keyboard::Key::Named(Named::PageUp) => self.step(ctx, -8),
            keyboard::Key::Named(Named::Home) if !captured => self.step(ctx, -100_000),
            keyboard::Key::Named(Named::End) if !captured => self.step(ctx, 100_000),
            // Enter in the search field arrives as its own submit; anywhere else it is this.
            keyboard::Key::Named(Named::Enter) if !captured => return self.update(Message::Confirm, ctx),
            keyboard::Key::Character(c) if !captured && c.as_str().eq_ignore_ascii_case("p") => {
                if let Some(motor) = self.chosen_motor(ctx) {
                    return self.update(Message::Pin(motor), ctx);
                }
            }
            // Typing anywhere goes to the search field.
            keyboard::Key::Character(c) if !captured && !c.is_empty() => {
                let text = format!("{}{}", self.search, c.as_str());
                self.effects.push(Effect::FocusSearch);
                return self.update(Message::Search(text), ctx);
            }
            _ => return Outcome::Stay,
        }
        self.plan(ctx);
        Outcome::Stay
    }
}
