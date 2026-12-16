use super::*;

impl Picker {
    /// Handles a chooser message.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Outcome {
        let mut relist = false;
        let mut plan = true;
        match message {
            Message::UseMotor(motor) => {
                if self.eligible_visible(motor) {
                    self.select(ctx, motor);
                    if self.commit(ctx, false) == Outcome::Close {
                        return Outcome::Close;
                    }
                }
            }
            Message::Confirm | Message::Add | Message::Apply => return self.commit(ctx, false),
            Message::SaveCopy if self.editing.is_some() => return self.commit(ctx, true),
            Message::SaveCopy => return Outcome::Stay,
            Message::Cancel => return Outcome::Close,
            Message::Key(key, modifiers, captured) => return self.key(ctx, &key, modifiers, captured),
            Message::Search(_)
            | Message::Class(_)
            | Message::Size(_)
            | Message::Maker(_)
            | Message::Kind(_)
            | Message::Adjustable(_)
            | Message::Discontinued(_)
            | Message::ClearFilters
            | Message::SortBy(_) => {
                self.update_filter(message, ctx);
                relist = true;
            }
            Message::Mount(id) => {
                if !self.switch_mount(ctx, id) {
                    return Outcome::Stay;
                }
            }
            Message::Select(motor) => self.select(ctx, motor),
            Message::Pin(motor) => self.toggle_pin(ctx, motor),
            Message::BallastMass(mass) => self.set_ballast_mass(ctx, mass),
            Message::BallastStation(station) => self.set_ballast_station(ctx, station),
            Message::Name(name) => self.name = name,
            Message::LoadFiles => self.effects.push(Effect::LoadFiles),
            Message::Scrolled(offset, height) => self.scroll = (offset, height),
            Message::SearchOnline => self.search_online(),
            Message::Results(generation, result) => self.handle_results(generation, result),
            Message::Pick(i) => {
                if !self.pick_remote(ctx, i) {
                    return Outcome::Stay;
                }
            }
            Message::Downloaded(target, result) => match self.handle_downloaded(ctx, target, result) {
                Some(changed) => relist = changed,
                None => return Outcome::Stay,
            },
            Message::Quick(answers) => self.quick.store(answers),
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

    fn update_filter(&mut self, message: Message, ctx: &Ctx) {
        match message {
            Message::Search(s) => {
                // The classes around the current motor are a starting point: a search names what the user wants.
                if self.classes_auto && !s.trim().is_empty() {
                    self.filter.classes.clear();
                }
                self.classes_auto = false;
                if s.trim() != self.search.trim() {
                    self.clear_online();
                }
                self.search = s;
                self.scroll.0 = 0.0;
                self.effects.push(Effect::ScrollTo(0.0));
            }
            Message::Class(c) => {
                self.classes_auto = false;
                self.click_class(c);
            }
            Message::Size(size) => {
                self.size = size;
                self.rebuild_makers(ctx);
            }
            Message::Maker(maker) => self.filter.maker = maker,
            Message::Kind(kind) => self.filter.kind = kind,
            Message::Adjustable(on) => self.filter.adjustable = on,
            Message::Discontinued(show) => self.filter.hide_discontinued = !show,
            Message::ClearFilters => {
                self.filter = default_filter();
                self.classes_auto = false;
                self.size = SizeChoice::Fits;
                self.rebuild_makers(ctx);
            }
            Message::SortBy(sort) => {
                self.order = self.order.clicked(sort);
                self.order_chosen = true;
            }
            _ => unreachable!("non-filter message routed to update_filter"),
        }
    }

    fn switch_mount(&mut self, ctx: &Ctx, id: PartId) -> bool {
        let Some(index) = self.mounts.iter().position(|m| m.id == id) else { return false };
        if self.mount_index == index {
            return false;
        }
        self.mount_index = index;
        self.clear_online();
        self.size = SizeChoice::Fits;
        self.filter.classes.clear();
        self.classes_auto = false;
        self.rebuild(ctx);
        self.size_for_current(ctx);
        if self.search.trim().is_empty() {
            self.narrow_to_current(ctx);
        }
        self.relist(ctx);
        self.rebuild_curve(ctx);
        self.effects.push(Effect::ScrollTo(0.0));
        self.scroll.0 = 0.0;
        self.reveal_chosen();
        true
    }

    fn toggle_pin(&mut self, ctx: &Ctx, motor: usize) {
        match self.pinned.iter().position(|&m| m == motor) {
            Some(at) => {
                self.pinned.remove(at);
            }
            None if self.pinned.len() < MAX_PINS => self.pinned.push(motor),
            None => {}
        }
        self.rebuild_curve(ctx);
    }

    fn set_ballast_mass(&mut self, ctx: &Ctx, mass: f64) {
        if let Some(editing) = &mut self.editing {
            editing.ballast = (mass.is_finite() && mass > 0.0).then(|| {
                let station = editing.ballast.map_or_else(|| 0.1 * ctx.doc.rocket().length(), |b| b.station);
                Ballast { mass, station }
            });
        }
    }

    fn set_ballast_station(&mut self, ctx: &Ctx, station: f64) {
        if let Some(ballast) = self.editing.as_mut().and_then(|e| e.ballast.as_mut()) {
            ballast.station = if station.is_finite() { station.clamp(0.0, ctx.doc.rocket().length()) } else { 0.0 };
        }
    }

    fn search_online(&mut self) {
        self.clear_online();
        self.remote_query = self.search.trim().to_string();
        if !self.remote_query.is_empty() {
            let generation = next_generation();
            self.search_generation = Some(generation);
            self.remote = Remote::Searching;
            self.effects.push(Effect::Search(generation, self.remote_query.clone()));
            // The online results sit under the local ones: bring them into view.
            self.effects.push(Effect::ScrollTo(self.y_of(self.listed.len())));
        }
    }

    fn handle_results(&mut self, generation: u64, result: Result<Vec<RemoteMotor>, TcError>) {
        if Some(generation) == self.search_generation {
            self.remote = match result {
                Ok(found) => Remote::Results(found),
                Err(e) => Remote::Failed(failure(&e)),
            };
        }
    }

    fn pick_remote(&mut self, ctx: &Ctx, i: usize) -> bool {
        let Remote::Results(found) = &self.remote else {
            return false;
        };
        let Some(remote) = found.get(i).cloned() else {
            return false;
        };
        if !self.online_asked() || self.downloading.is_some() {
            return false;
        }
        self.download_error = None;
        let known = ctx.physics.motors().position(&remote.id());
        if let Some(problem) = self.remote_problem(ctx, &remote, known) {
            self.download_error = Some(problem.into());
            return false;
        }
        match known {
            // Downloaded before, or in the bundled catalogue and wanted as it is: the local copy is selected.
            Some(index) if ctx.physics.motor_origin(index) == MotorOrigin::Downloaded => self.show_picked(ctx, index),
            _ if remote.data_files == 0 => self.download_error = Some(format!("ThrustCurve has no thrust curve for {}", remote.designation)),
            // New, or in the bundled catalogue: fetch ThrustCurve's current data, which then replaces the snapshot's copy.
            _ => {
                let target = DownloadTarget { generation: next_generation(), mount: self.mount().id };
                self.downloading = Some((target, remote.motor_id.clone()));
                self.effects.push(Effect::Download(target, Box::new(remote)));
            }
        }
        true
    }

    fn handle_downloaded(&mut self, ctx: &mut Ctx, target: DownloadTarget, result: Result<Box<Motor>, TcError>) -> Option<bool> {
        let current = self.downloading.as_ref().is_some_and(|(pending, _)| *pending == target) && self.mount().id == target.mount;
        if current {
            self.downloading = None;
        }
        match result {
            Ok(motor) => {
                let index = cache_downloaded(ctx, &mut self.quick, *motor);
                self.rebuild(ctx);
                let problem = self.problems[index];
                if current && problem.is_none() {
                    self.show_picked(ctx, index);
                    Some(false)
                } else {
                    if current {
                        self.download_error = problem.map(str::to_owned);
                    }
                    self.rebuild_curve(ctx);
                    Some(true)
                }
            }
            Err(e) if current => {
                self.download_error = Some(failure(&e));
                Some(false)
            }
            Err(_) => None,
        }
    }

    pub(super) fn eligible_visible(&self, motor: usize) -> bool {
        self.problems.get(motor).is_some_and(Option::is_none) && self.listed.iter().take(MAX_ROWS).any(|&m| m == motor)
    }

    pub(super) fn clear_online(&mut self) {
        self.remote = Remote::Idle;
        self.remote_query.clear();
        self.search_generation = None;
        self.downloading = None;
        self.download_error = None;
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
                if let Some(motor) = self.chosen_motor() {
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

fn cache_downloaded(ctx: &mut Ctx, quick: &mut quick::Cache, motor: Motor) -> usize {
    quick.forget(&motor.id);
    let (index, note) = ctx.physics.add_downloaded(motor);
    if let Some(note) = note {
        ctx.notify(note);
    }
    index
}

impl Session {
    pub(in crate::chrome) fn cache_downloaded(&mut self, ctx: &mut Ctx, motor: Motor) {
        cache_downloaded(ctx, &mut self.cache, motor);
    }
}
