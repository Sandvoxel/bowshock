//! Catalogue filtering, listing, selection, thrust-curve building and quick-flight planning for [`Picker`].

use super::*;

impl Picker {
    /// Narrows the table to the class of the motor now in the mount and its neighbours (a new configuration is usually a step
    /// up or down), so the list opens short and around the current choice. With no motor in the mount it shows all.
    pub(super) fn narrow_to_current(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        let Some(choice) = self.chosen() else {
            return;
        };
        let class = motor_search::class_of(&motors[choice.motor]);
        let near = [(class as u8).saturating_sub(1) as char, class, (class as u8 + 1) as char];
        self.filter.classes = near.into_iter().filter(|c| ('A'..='O').contains(c) && self.present_class(ctx, *c)).collect();
        self.classes_auto = !self.filter.classes.is_empty();
    }

    /// Whether the catalogue has a motor of class `c` for the selected mount, before filtering.
    fn present_class(&self, ctx: &Ctx, c: char) -> bool {
        let motors = &ctx.physics.motors().motors;
        self.candidates().any(|i| motor_search::class_of(&motors[i]) == c)
    }

    pub(super) fn remote_problem(&self, ctx: &Ctx, motor: &RemoteMotor, known: Option<usize>) -> Option<&'static str> {
        let (diameter, length) = known.filter(|&i| ctx.physics.motor_origin(i) == MotorOrigin::Downloaded).map_or((motor.diameter, motor.length), |i| {
            let motor = &ctx.physics.motors().motors[i];
            (motor.diameter, motor.length)
        });
        Fit::of(&self.mount(), diameter, length, ctx.effective_checks().fit_tolerance()).problem()
    }

    /// Lists by `+ Adapter` when the current pick sits in an adapter, so the table shows it.
    pub(super) fn size_for_current(&mut self, ctx: &Ctx) {
        let needs = self.chosen_motor().is_some_and(|m| self.adapters.get(m).copied().flatten().is_some());
        if needs && self.size == SizeChoice::Fits {
            self.size = SizeChoice::Adapter;
            self.rebuild_makers(ctx);
        }
    }

    /// Recomputes how each motor fits the selected mount, and the makers that can be listed.
    pub(super) fn rebuild(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        let mount = self.mount();
        let tolerance = ctx.effective_checks().fit_tolerance();
        self.problems.clear();
        self.adapters.clear();
        self.problems.reserve(motors.len());
        self.adapters.reserve(motors.len());
        for motor in motors {
            let fit = Fit::of(&mount, motor.diameter, motor.length, tolerance);
            self.problems.push(fit.problem());
            self.adapters.push(match fit {
                Fit::Adapter(a, b) => Some((a, b)),
                _ => None,
            });
        }
        self.rebuild_makers(ctx);
    }

    pub(super) fn rebuild_makers(&mut self, ctx: &Ctx) {
        let makers = motor_search::makers(&ctx.physics.motors().motors, self.candidates());
        self.makers = makers;
    }

    /// The motors that pass the size choice, as candidates for a search.
    fn candidates(&self) -> impl Iterator<Item = usize> + '_ {
        self.problems
            .iter()
            .enumerate()
            .filter(|(i, problem)| self.size == SizeChoice::Any || (problem.is_none() && (self.size == SizeChoice::Adapter || self.adapters[*i].is_none())))
            .map(|(i, _)| i)
    }

    /// Recomputes the listed motors for the text, filters, size and order.
    pub(super) fn relist(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        let query = Query::parse(&self.search);
        let group = |m: usize| tier(self.problems[m]);
        let mut found = motor_search::search(motors, self.candidates(), &query, &self.filter, self.order, group);
        // How many discontinued motors the filter holds back, and which classes the other filters leave motors in.
        self.hidden = if self.filter.hide_discontinued {
            let all = Filter { hide_discontinued: false, ..self.filter.clone() };
            motor_search::search(motors, self.candidates(), &query, &all, self.order, group).len() - found.len()
        } else {
            0
        };
        // What a text that finds nothing would find among the motors of other sizes.
        self.elsewhere = if found.is_empty() && self.size != SizeChoice::Any {
            let every = (0..motors.len()).filter(|&m| self.problems.get(m).is_some());
            motor_search::search(motors, every, &query, &self.filter, self.order, group).len()
        } else {
            0
        };
        let without_classes = Filter { classes: Vec::new(), ..self.filter.clone() };
        let mut present = [false; 15];
        for m in self.candidates() {
            let class = motor_search::class_of(&motors[m]);
            if without_classes.admits(&motors[m]) && ('A'..='O').contains(&class) {
                present[class as usize - 'A' as usize] = true;
            }
        }
        self.present = present;
        // With nothing typed and no order asked for, the motors used lately lead.
        self.n_recent = 0;
        if query.is_empty() && !self.order_chosen && !self.recent.is_empty() {
            let listed: HashSet<usize> = found.iter().copied().collect();
            let recent: Vec<usize> = self.recent.iter().filter_map(|id| ctx.physics.motors().position(id)).filter(|m| listed.contains(m)).collect();
            found.retain(|m| !recent.contains(m));
            self.n_recent = recent.len();
            found.splice(0..0, recent);
        }
        self.listed = found;
    }

    /// Whether the table offers to search ThrustCurve.org: a text that finds few motors here.
    pub fn offers_online(&self) -> bool {
        self.search.trim().chars().count() >= 2 && self.listed.len() < FEW_LOCAL
    }

    /// Whether the live search was asked for the text now typed (its results, or its progress, are on show).
    pub fn online_asked(&self) -> bool {
        self.remote != Remote::Idle && self.remote_query == self.search.trim()
    }

    /// The Y of the top of the table row of listed motor `position`, px.
    pub(super) fn y_of(&self, position: usize) -> f32 {
        let headings = if self.n_recent == 0 {
            0.0
        } else if position < self.n_recent {
            HEAD_H
        } else {
            2.0 * HEAD_H
        };
        headings + position as f32 * ROW_H
    }

    /// Asks the table to scroll so listed row `position` (and the heading above it, when it is the first of its group) shows.
    fn reveal(&mut self, position: usize) {
        let (offset, height) = self.scroll;
        let row = self.y_of(position);
        let first_of_group = self.n_recent > 0 && (position == 0 || position == self.n_recent);
        let top = if first_of_group { row - HEAD_H } else { row };
        let target = if top < offset {
            top.max(0.0)
        } else if row + ROW_H > offset + height {
            row + ROW_H - height
        } else {
            return;
        };
        self.scroll.0 = target;
        self.effects.push(Effect::ScrollTo(target));
    }

    /// Scrolls to the picked motor (when the table opens around it).
    pub(super) fn reveal_chosen(&mut self) {
        if let Some(position) = self.chosen_motor().and_then(|m| self.listed.iter().take(MAX_ROWS).position(|&x| x == m)) {
            self.reveal(position);
        }
    }

    /// Selects `motor` for the current mount. Picking the motor already chosen keeps its delay (and plug).
    pub fn select(&mut self, ctx: &Ctx, motor: usize) {
        self.downloading = None;
        let id = self.mount().id;
        if self.choices.get(&id).is_none_or(|c| c.motor != motor) {
            let delay = ctx.physics.motors().motors[motor].delays.first().copied().unwrap_or(f64::INFINITY);
            self.choices.insert(id, Choice { motor, delay });
        }
        self.rebuild_curve(ctx);
    }

    /// Moves the highlighted row by `delta` rows (the first or last listed one when nothing is highlighted yet).
    pub(super) fn step(&mut self, ctx: &Ctx, delta: isize) {
        let shown = self.listed.len().min(MAX_ROWS);
        if shown == 0 {
            return;
        }
        let current = self.chosen_motor().and_then(|m| self.listed[..shown].iter().position(|&x| x == m));
        let next = match current {
            Some(i) => (i as isize + delta).clamp(0, shown as isize - 1) as usize,
            None if delta > 0 => 0,
            None => shown - 1,
        };
        self.select(ctx, self.listed[next]);
        self.reveal(next);
    }

    /// Shows motor `index` picked from the online results: the table is searched for its designation, and the motor is selected.
    pub(super) fn show_picked(&mut self, ctx: &Ctx, index: usize) {
        let designation = &ctx.physics.motors().motors[index].designation;
        if designation != &self.remote_query {
            self.clear_online();
        }
        self.search.clone_from(designation);
        self.filter = default_filter();
        self.classes_auto = false;
        self.order_chosen = false;
        self.select(ctx, index);
        self.size_for_current(ctx);
        self.relist(ctx);
        self.effects.push(Effect::ScrollTo(0.0));
        self.scroll.0 = 0.0;
    }

    /// A click on class `c` of the range selector: it starts a selection, a second class extends it to a range, and a click on
    /// a range or on the one class again starts over (or clears it).
    pub(super) fn click_class(&mut self, c: char) {
        self.filter.classes = match self.filter.classes.as_slice() {
            [] => vec![c],
            [only] if *only == c => Vec::new(),
            [only] => {
                let (lo, hi) = (only.min(&c), only.max(&c));
                (*lo..=*hi).collect()
            }
            _ => vec![c],
        };
    }

    /// The motors in the detail's columns: the picked one, then the pinned ones.
    pub fn shown(&self) -> Vec<usize> {
        let mut shown: Vec<usize> = self.chosen_motor().into_iter().collect();
        for &m in &self.pinned {
            if !shown.contains(&m) {
                shown.push(m);
            }
        }
        shown
    }

    /// The colour of the detail's column `i` of `of` columns: the accent for a lone motor, a chart colour otherwise.
    pub(super) fn column_color(i: usize, of: usize) -> SeriesColor {
        if of <= 1 {
            SeriesColor::Accent
        } else {
            SeriesColor::Series(i as u8 + 1)
        }
    }

    /// Rebuilds the thrust curve plot for the detail's motors.
    pub(super) fn rebuild_curve(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        let shown = self.shown();
        let force = Quantity::Force.unit_for(ctx.settings.units);
        let mut panel = Panel::new("THRUST", force.symbol).zero_based();
        for (i, &m) in shown.iter().enumerate() {
            let motor = &motors[m];
            // the curve as it flies: the file at the certified impulse
            let points: Vec<(f64, f64)> = motor.flown_points().into_iter().map(|(t, f)| (t, force.from_si(f))).collect();
            let color = Self::column_color(i, shown.len());
            panel = panel.with(Series::new(motor.designation.clone(), points).color(color));
        }
        let group = PlotGroup::new(Axis::time()).panel(panel);
        self.curve.1.set_full(group.x_extent());
        self.curve.0 = group;
    }

    /// The quick-flight key of motor `motor` for this mount, or `None` when it does not fit.
    pub fn quick_key(&self, ctx: &Ctx, motor: usize) -> Option<quick::Key> {
        if self.problems.get(motor)?.is_some() {
            return None;
        }
        let mount = self.mount().id;
        let motors = &ctx.physics.motors().motors;
        let others = self.choices.iter().filter(|(&id, _)| id != mount).map(|(&id, c)| (id, motors[c.motor].id.as_str(), c.delay));
        let ballast = self.editing.as_ref().and_then(|e| e.ballast).map(|b| (b.mass.to_bits(), b.station.to_bits()));
        Some(quick::Key { revision: ctx.doc.revision(), config: self.config, mount, motor: motors[motor].id.clone(), others: quick::digest(others), ballast })
    }

    /// What the rocket does with motor `motor`: `None` while it is not known, `Some(None)` when it cannot fly with it.
    pub fn quick_of(&self, ctx: &Ctx, motor: usize) -> Option<Option<quick::Quick>> {
        self.quick.get(&self.quick_key(ctx, motor)?)
    }

    /// Asks for the quick flights the screen needs: the picked and pinned motors, then the rows on screen and a few beyond, as
    /// batches for worker threads.
    pub(super) fn plan(&mut self, ctx: &Ctx) {
        let mount = self.mount();
        let shown_rows = self.listed.len().min(MAX_ROWS);
        let (offset, height) = self.scroll;
        let on_screen: Vec<usize> = (0..shown_rows)
            .filter(|&p| self.y_of(p) + ROW_H >= offset - QUICK_AHEAD as f32 * ROW_H && self.y_of(p) <= offset + height + QUICK_AHEAD as f32 * ROW_H)
            .map(|p| self.listed[p])
            .collect();
        let mut wanted: Vec<usize> = self.shown();
        wanted.extend(on_screen);
        let mut seen = HashSet::new();
        let mut missing: Vec<(quick::Key, usize)> = Vec::new();
        for m in wanted {
            if !seen.insert(m) {
                continue;
            }
            if let Some(key) = self.quick_key(ctx, m) {
                if !self.quick.knows(&key) {
                    missing.push((key, m));
                }
            }
        }
        if missing.is_empty() {
            return;
        }
        let room = QUICK_PENDING.saturating_sub(self.quick.pending());
        missing.truncate(room);
        if missing.is_empty() {
            return;
        }
        let motors = ctx.physics.motors();
        let mut rocket = ctx.doc.rocket().clone();
        let config = self.config;
        rocket.select_configuration(config);
        let _ = rocket.set_ballast(config, self.editing.as_ref().and_then(|e| e.ballast));
        for (&id, c) in self.choices.iter().filter(|(&id, _)| id != mount.id) {
            let _ = rocket.set_motor(config, id, Some(from_model::motor_ref(&motors.motors[c.motor])));
            let _ = rocket.set_motor_delay(config, id, c.delay);
        }
        let mut others = bowshock_motors::MotorDb::default();
        for slot in rocket.active_configuration().motors.iter().filter(|s| s.mount != mount.id) {
            if let Some(motor) = slot.motor.as_ref().and_then(|r| from_model::find_motor(motors, r)) {
                others.upsert(motor.clone());
            }
        }
        let launch = launch_of(&Self::flight_spec(ctx));
        self.quick.start(missing.iter().map(|(k, _)| k.clone()));
        for chunk in missing.chunks(QUICK_BATCH) {
            let jobs = chunk.iter().map(|(key, m)| quick::Job { key: key.clone(), motor: motors.motors[*m].clone() }).collect();
            self.effects.push(Effect::Quick(Box::new(quick::Batch {
                rocket: rocket.clone(),
                mount: mount.id,
                others: others.clone(),
                launch: launch.clone(),
                jobs,
            })));
        }
    }

    /// The conditions the quick flights fly in: the Simulate screen's selected flight, else the first stored one.
    fn flight_spec(ctx: &Ctx) -> Spec {
        let rocket = ctx.doc.rocket();
        let def = ctx.selected_flight.and_then(|id| rocket.flights().iter().find(|d| d.id == id)).or_else(|| rocket.flights().first());
        def.map(Spec::of).unwrap_or_default()
    }

    /// Records the picks as the motors used lately.
    pub(super) fn remember(&mut self, ctx: &Ctx) {
        let motors = &ctx.physics.motors().motors;
        for c in self.choices.values() {
            let id = motors[c.motor].id.clone();
            self.recent.retain(|r| *r != id);
            self.recent.insert(0, id);
        }
        self.recent.truncate(MAX_RECENT);
    }
}
