//! Handling the screen's messages and keys, and the flight list's own operations (compare ticks, one flight per configuration).

use iced::{keyboard, Point, Task};

use bowshock_app_core::flight::{FlightId, MotorChoice, Spec};
use bowshock_app_core::selection_set::PickMode;
use bowshock_app_core::{Action, Ctx, Mode as AppMode, Request};
use bowshock_model::PlotView as SavedView;
use bowshock_ui::widgets::ground_track::GroundMessage;
use bowshock_ui::widgets::plot::PlotMessage;

use super::flight::Flight;
use super::picker::{self, Mode, Picker};
use super::plot_edit::repaired;
use super::replay_link::replayed;
use super::run::STOPPED;
use super::view::VIEW_NAME_ID;
use super::{forecast, left, sites, CentreView, Edit, ForecastRow, Message, SaveSite, SitePick, State, MAX_COMPARED};

impl State {
    /// Handles one of the screen's messages.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            // A flight that cannot fly says why in the centre (and in the run toast away from this screen), once.
            Message::Run => {
                let ids = self.edit_ids();
                let task = self.launch_all(ids, ctx);
                self.rebuild();
                return task;
            }
            Message::RunAll => {
                let ids = self.flights.iter().map(|f| f.id).collect();
                let task = self.launch_all(ids, ctx);
                self.rebuild();
                return task;
            }
            Message::Done(done) => {
                let (input, ticket) = (done.input.clone(), done.ticket);
                if let Some((id, outcome)) = self.finished(*done) {
                    let flown = outcome.is_ok();
                    ctx.finish_run_line(id, outcome);
                    // The uncertainty study starts once the flight itself is on screen, so it never delays a result.
                    if flown {
                        return self.start_band(id, ticket, input);
                    }
                }
            }
            Message::Band(done) => self.band_finished(done),
            Message::Click(id) => {
                self.pick(id, PickMode::from_modifiers(self.modifiers.unwrap_or(ctx.env.drive_modifiers)));
                self.rebuild();
            }
            Message::Modifiers(modifiers) => self.modifiers = Some(modifiers),
            Message::SelectAll => {
                let order = self.flight_ids();
                self.selection.select_all(&order);
            }
            Message::Tick(id) => self.tick_flight(id, ctx),
            Message::AddFlight => {
                let spec = self.selected_flight().spec.clone();
                let id = self.next_id;
                self.next_id += 1;
                self.flights.push(Flight::new(id, format!("Flight {}", self.flights.len() + 1), spec));
                self.select_only(id);
                self.commit(ctx, "Add flight", None);
            }
            Message::RemoveFlight => {
                let ids = self.edit_ids();
                if ids.len() < self.flights.len() {
                    self.flights.retain(|f| !ids.contains(&f.id));
                    let first = self.flights[0].id;
                    self.select_only(first);
                    self.commit(ctx, if ids.len() > 1 { "Remove flights" } else { "Remove flight" }, None);
                } else if self.flights.len() == 1 {
                    ctx.notify("The last flight cannot be removed");
                } else {
                    ctx.notify("At least one flight must stay");
                }
            }
            Message::PerConfiguration => return self.per_configuration(ctx),
            // Dispersion is Analyze's: the ground track links there.
            Message::OpenDispersion => {
                return Task::batch([
                    Task::done(Action::Request(Request::Mode(AppMode::Analyze))),
                    Task::done(Action::Request(Request::ShowAnalysis(bowshock_app_core::aero::Analysis::Dispersion))),
                ]);
            }
            Message::OpenDelay => {
                let Some(mount) = bowshock_app_core::flight::first_mount_of(ctx.doc.rocket()) else { return Task::none() };
                return Task::batch([
                    Task::done(Action::Request(Request::ChromeSelectIssue(Some(mount.id), None))),
                    Task::done(Action::Request(Request::InspectorRevealMotor)),
                ]);
            }
            Message::GoBuild => return Task::done(Action::Request(Request::Mode(AppMode::Build))),
            Message::Edit(edit) => {
                // One undo step per field and selection: scrubbing the wind is one step, changing the motor afterwards another.
                // With several flights selected the edit sets the field on every one of them.
                let ids = self.edit_ids();
                let (label, key) = match ids.as_slice() {
                    [id] if edit.named() => (edit.title(), format!("flight:{id}:{}", edit.label())),
                    [id] => ("Edit flight".to_string(), format!("flight:{id}:{}", edit.label())),
                    _ => {
                        let joined: Vec<String> = ids.iter().map(ToString::to_string).collect();
                        (format!("Set {} on {} flights", edit.label(), ids.len()), format!("flights:{}:{}", joined.join(","), edit.label()))
                    }
                };
                self.edit(edit, &ids);
                self.commit(ctx, &label, Some(&key));
            }
            Message::Plot(PlotMessage::Panel(panel, action, chip)) => return self.panel_action(panel, action, chip, ctx),
            Message::Plot(m) => {
                self.plot.update(m);
                self.replay_follows_crosshair();
            }
            Message::Replay(m) => {
                let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
                if let Some(t) = self.replay.update(m, &flights, reference) {
                    self.plot.set_hover(Some(t));
                }
            }
            Message::Layout(edit) => self.edit_layout(edit, ctx),
            Message::PickerQuery(query) => {
                if let Some(picker) = &mut self.picker {
                    picker.query = query;
                }
            }
            Message::ClosePicker => self.picker = None,
            Message::KeepPicker => {}
            Message::Dropped(on) => {
                self.dropped = on;
                self.rebuild();
            }
            Message::WindTable(open) => self.wind_open = open,
            Message::SiteMenu(open) => {
                self.site_menu = open.then(String::new);
                self.site_rename = None;
                self.site_notice = None;
                if open {
                    // A hand edit of the file shows up the next time the picker opens.
                    ctx.user_sites.reload();
                    return iced::widget::operation::focus(left::SITE_SEARCH_ID);
                }
            }
            Message::SiteQuery(query) => {
                if let Some(q) = &mut self.site_menu {
                    *q = query;
                }
            }
            Message::PickSite(pick) => {
                self.site_menu = None;
                self.site_rename = None;
                let copy = match pick {
                    SitePick::BuiltIn(i) => sites::sites().get(i).map(sites::LaunchSite::copy),
                    SitePick::User(i) => ctx.user_sites.sites().get(i).map(bowshock_app_core::user_sites::UserSite::copy),
                    SitePick::Rocket(copy) => Some(copy),
                };
                if let Some(copy) = copy {
                    return self.update(Message::Edit(Edit::Site(copy)), ctx);
                }
            }
            Message::SaveSiteOpen(place) => {
                // A site the rocket carries is saved under its own name at once; only a refusal (the name is taken) asks again.
                let named = !place.name.is_empty();
                self.site_save = Some(SaveSite { name: place.name.clone(), place, error: None });
                if named {
                    return self.update(Message::SaveSiteCommit, ctx);
                }
                return iced::widget::operation::focus(left::SITE_SAVE_ID);
            }
            Message::SaveSiteName(name) => {
                if let Some(save) = &mut self.site_save {
                    save.name = name;
                    save.error = None;
                }
            }
            Message::SaveSiteCancel => self.site_save = None,
            Message::SaveSiteCommit => {
                let Some(save) = self.site_save.take() else { return Task::none() };
                let site =
                    bowshock_app_core::user_sites::UserSite { name: save.name.clone(), ..bowshock_app_core::user_sites::UserSite::from_copy(&save.place) };
                // A name that is one of the user's replaces that site's place.
                match ctx.user_sites.save(site) {
                    Ok(()) => {
                        let saved = ctx.user_sites.find(&save.name).and_then(|i| ctx.user_sites.sites().get(i));
                        if let Some(copy) = saved.map(bowshock_app_core::user_sites::UserSite::copy) {
                            return self.update(Message::Edit(Edit::Named(copy)), ctx);
                        }
                    }
                    Err(e) => self.site_save = Some(SaveSite { error: Some(e.to_string()), ..save }),
                }
            }
            Message::SiteUpdate(place) => {
                let site = bowshock_app_core::user_sites::UserSite::from_copy(&place);
                match ctx.user_sites.save(site) {
                    Ok(()) => {
                        let saved = ctx.user_sites.find(&place.name).and_then(|i| ctx.user_sites.sites().get(i));
                        if let Some(copy) = saved.map(bowshock_app_core::user_sites::UserSite::copy) {
                            return self.update(Message::Edit(Edit::Named(copy)), ctx);
                        }
                    }
                    Err(e) => self.site_notice = Some(e.to_string()),
                }
            }
            Message::SiteRename(i) => {
                self.site_notice = None;
                self.site_rename = ctx.user_sites.sites().get(i).map(|s| (i, s.name.clone()));
                return iced::widget::operation::focus(left::SITE_RENAME_ID);
            }
            Message::SiteRenameInput(text) => {
                if let Some((_, buffer)) = &mut self.site_rename {
                    *buffer = text;
                }
            }
            Message::SiteRenameCancel => self.site_rename = None,
            Message::SiteRenameCommit => {
                if let Some((i, name)) = self.site_rename.take() {
                    match ctx.user_sites.rename(i, &name) {
                        Ok(()) => self.site_notice = None,
                        Err(e) => {
                            self.site_notice = Some(e.to_string());
                            self.site_rename = Some((i, name));
                        }
                    }
                }
            }
            Message::SiteDelete(i) => {
                self.site_rename = None;
                self.site_notice = ctx.user_sites.remove(i).err().map(|e| e.to_string());
            }
            Message::WindLevel(i) => self.wind_level = i,
            Message::CoordInput(lon, text) => {
                self.coord_editing = Some((lon, self.primary()));
                self.coord_text[usize::from(lon)] = text;
            }
            Message::CoordCommit => {
                if let Some((lon, _)) = self.coord_editing.take() {
                    let text = self.coord_text[usize::from(lon)].trim();
                    let value = if text.is_empty() { Some(None) } else { text.parse::<f64>().ok().filter(|v| v.is_finite()).map(Some) };
                    if let Some(value) = value {
                        let edit = if lon { Edit::Longitude(value) } else { Edit::Latitude(value) };
                        return self.update(Message::Edit(edit), ctx);
                    }
                }
            }
            Message::Ignore => {}
            Message::ForecastOpen(open) => {
                self.forecast = open.then(|| ForecastRow { time: forecast::next_local_hour(), temperature: true, busy: false, error: None });
            }
            Message::ForecastTime(time) => {
                if let Some(row) = &mut self.forecast {
                    row.time = time;
                }
            }
            Message::ForecastTemperature(on) => {
                if let Some(row) = &mut self.forecast {
                    row.temperature = on;
                }
            }
            Message::ForecastFetch => return self.fetch_forecast(),
            Message::ForecastDone(result) => {
                let Some(row) = &mut self.forecast else { return Task::none() };
                row.busy = false;
                match result {
                    Ok(f) => {
                        let temperature = row.temperature.then_some(f.temperature_k).flatten();
                        self.forecast = None;
                        let edit = Edit::Forecast { speed: f.ground.speed, from: f.ground.from, levels: f.levels, temperature, source: f.source };
                        return self.update(Message::Edit(edit), ctx);
                    }
                    Err(e) => row.error = Some(e),
                }
            }
            Message::Ground(GroundMessage::Region(region)) => self.imagery.set_map_region(region),
            Message::Backdrop(backdrop) => self.backdrop = backdrop,
            Message::Terrain(site, key, outcome) => self.terrains.arrived(site, key, outcome),
            Message::TerrainBuilt(site, terrain) => self.terrains.built(site, terrain),
            Message::SiteFromTerrain => {
                let base = self.selected_flight().spec.location.and_then(|s| self.terrains.of(s)).map(|t| t.base());
                if let Some(base) = base {
                    return self.update(Message::Edit(Edit::SiteAltitude(base.round())), ctx);
                }
            }
            Message::Imagery(serial, key, outcome) => self.imagery.arrived(serial, key, outcome),
            Message::Ground(GroundMessage::Hover(t)) => {
                self.plot.set_hover(t);
                self.replay_follows_crosshair();
            }
            Message::View(view) => {
                if view != CentreView::ThreeD {
                    self.replay.pause();
                }
                self.view = view;
                self.sync_replay(ctx);
            }
            Message::ConditionsOpen(open) => self.conditions_open = open,
            Message::SummaryOpen(open) => self.summary_open = open,
            Message::Section(m) => self.results.update(m),
            Message::Disclose(key) => self.disclosed.toggle(key),
            Message::PickX => {
                self.picker = Some(Picker { panel: 0, mode: Mode::X, at: Point::new(8.0, 8.0), query: String::new() });
                return iced::widget::operation::focus(picker::SEARCH_ID);
            }
            Message::ApplyView(i) => {
                if let Some(view) = ctx.doc.rocket().plot_views().get(i) {
                    let next = repaired(&view.layout);
                    self.picker = None;
                    self.commit_layout(next, "Apply plot view", ctx);
                }
            }
            Message::StartSaveView => {
                self.naming_view = Some(String::new());
                return iced::widget::operation::focus(VIEW_NAME_ID);
            }
            Message::ViewName(name) => {
                if let Some(buffer) = &mut self.naming_view {
                    *buffer = name;
                }
            }
            Message::CancelSaveView => self.naming_view = None,
            Message::CommitSaveView => {
                let name = self.naming_view.take().map(|n| n.trim().to_string()).unwrap_or_default();
                if !name.is_empty() {
                    let mut views = ctx.doc.rocket().plot_views().to_vec();
                    let view = SavedView { name, layout: self.stored_layout.clone() };
                    match views.iter_mut().find(|v| v.name == view.name) {
                        Some(existing) => *existing = view,
                        None => views.push(view),
                    }
                    self.commit_views(views, "Save plot view", ctx);
                }
            }
            Message::DeleteView(i) => {
                let mut views = ctx.doc.rocket().plot_views().to_vec();
                if i < views.len() {
                    views.remove(i);
                    self.commit_views(views, "Delete plot view", ctx);
                }
            }
            Message::Ground(GroundMessage::Select(i)) => {
                // The landing of a dropped stage selects the flight it was dropped from.
                let flight = self.shown.ground.tracks.get(i).and_then(|t| t.dropped.as_ref()).map_or(i, |d| d.of);
                if let Some(id) = self.shown.ids.get(flight).copied() {
                    self.select_only(id);
                    self.rebuild();
                }
            }
            Message::Seek(t) => {
                self.plot.set_hover(Some(t));
                self.replay_follows_crosshair();
            }
            Message::StartRename(id) => {
                if let Some(flight) = self.flight(id) {
                    self.renaming = Some((id, flight.name.clone()));
                    self.select_only(id);
                    self.rebuild();
                    return iced::widget::operation::focus(left::RENAME_ID).chain(iced::widget::operation::text_input::select_all(left::RENAME_ID));
                }
            }
            Message::RenameInput(text) => {
                if let Some((_, buffer)) = &mut self.renaming {
                    *buffer = text;
                }
            }
            Message::CancelRename => self.renaming = None,
            Message::CommitRename => {
                if let Some((id, name)) = self.renaming.take() {
                    let name = name.trim().to_string();
                    if let Some(flight) = self.flights.iter_mut().find(|f| f.id == id).filter(|f| !name.is_empty() && f.name != name) {
                        flight.name = name;
                        self.commit(ctx, "Rename flight", None);
                    }
                }
            }
        }
        Task::none()
    }

    /// Ticks or unticks `id`. A fifth tick is refused; the colour slot stays with the flight until it is unticked.
    fn tick_flight(&mut self, id: FlightId, ctx: &mut Ctx) {
        let used: Vec<u8> = self.flights.iter().filter_map(|f| f.slot).collect();
        let free = (1..=MAX_COMPARED as u8).find(|s| !used.contains(s));
        let Some(flight) = self.flights.iter_mut().find(|f| f.id == id) else { return };
        match (flight.slot, free) {
            (Some(_), _) => flight.slot = None,
            (None, Some(slot)) => flight.slot = Some(slot),
            (None, None) => {
                ctx.notify(format!("Compare up to {MAX_COMPARED} flights: untick one first"));
                return;
            }
        }
        self.rebuild();
    }

    /// One flight per configuration of the document that has none yet, then ticks the first four configurations' flights and
    /// runs them: the quickest way to compare motors.
    fn per_configuration(&mut self, ctx: &mut Ctx) -> Task<Action<Message>> {
        let rocket = ctx.doc.rocket();
        let configs: Vec<(u64, String)> = rocket.configurations().iter().filter_map(|c| Some((c.id, rocket.configuration_name(c.id)?))).collect();
        if configs.len() < 2 {
            ctx.notify("The rocket has only one configuration");
            return Task::none();
        }
        let base = Spec { motor: MotorChoice::Active, ..self.selected_flight().spec.clone() };
        let mut chosen = Vec::new();
        for (config, name) in configs {
            let existing = self.flights.iter().find(|f| f.spec.motor == MotorChoice::Config(config)).map(|f| f.id);
            let id = existing.unwrap_or_else(|| {
                let id = self.next_id;
                self.next_id += 1;
                self.flights.push(Flight::new(id, name, Spec { motor: MotorChoice::Config(config), delay: None, ..base.clone() }));
                id
            });
            chosen.push(id);
        }
        chosen.truncate(MAX_COMPARED);
        for f in &mut self.flights {
            f.slot = None;
        }
        for (i, id) in chosen.iter().enumerate() {
            if let Some(f) = self.flights.iter_mut().find(|f| f.id == *id) {
                f.slot = Some(i as u8 + 1);
            }
        }
        self.select_only(chosen[0]);
        self.commit(ctx, "Add flights", None);
        let task = self.launch_all(chosen, ctx);
        self.rebuild();
        task
    }

    /// The shortcut `key` maps to on this screen, if any. Only called for keys no widget handled. `F5` and `Esc` are global; the
    /// plots take `Enter` and `Esc` themselves while the cursor is over them, and `Enter` zooms to the band from anywhere else.
    pub fn on_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, _ctx: &Ctx) -> Option<Message> {
        if self.naming_view.is_some() && matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
            return Some(Message::CancelSaveView);
        }
        if self.renaming.is_some() && matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
            return Some(Message::CancelRename);
        }
        if matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
            if self.site_rename.is_some() {
                return Some(Message::SiteRenameCancel);
            }
            if self.site_save.is_some() {
                return Some(Message::SaveSiteCancel);
            }
        }
        // Cmd/Ctrl+A selects every flight (a focused text field takes the key first, so this is only reached from the list).
        if let keyboard::Key::Character(c) = key {
            if modifiers.command() && !modifiers.shift() && c.eq_ignore_ascii_case("a") {
                return Some(Message::SelectAll);
            }
        }
        if let Some(m) = self.replay_key(key, modifiers) {
            return Some(Message::Replay(m));
        }
        let enter = matches!(key, keyboard::Key::Named(keyboard::key::Named::Enter));
        (enter && modifiers.is_empty() && self.plot.can_zoom_in()).then_some(Message::Plot(PlotMessage::ZoomIn))
    }

    /// Starts fetching the forecast for the selected flight's location and the typed hour (see [`forecast::fetch`]).
    fn fetch_forecast(&mut self) -> Task<Action<Message>> {
        let spec = self.selected_flight().spec.clone();
        let Some(row) = &mut self.forecast else { return Task::none() };
        let Some(at) = spec.location else {
            row.error = Some("Set the launch latitude and longitude first".to_string());
            return Task::none();
        };
        row.busy = true;
        row.error = None;
        let (time, altitude) = (row.time.clone(), spec.site_altitude);
        bowshock_app_core::worker::perform(
            move || forecast::fetch(at.latitude, at.longitude, altitude, &time),
            |result| Action::Own(Message::ForecastDone(result.ok_or_else(|| STOPPED.to_string()).and_then(|r| r))),
        )
    }
}
