//! Handling the screen's messages and keys, and the flight list's own operations (compare ticks, one flight per configuration).

use std::sync::atomic::{AtomicU64, Ordering};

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
use super::run::STOPPED;
use super::view::VIEW_NAME_ID;
use super::{
    forecast, left, sites, CentreView, CheckTarget, Edit, ForecastRequest, ForecastRow, ForecastSite, Message, OpenCheck, SaveSite, SitePick, State,
    MAX_COMPARED,
};

static NEXT_FORECAST: AtomicU64 = AtomicU64::new(1);

impl State {
    /// Handles one of the screen's messages.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        // A flight menu's command, or a click on another row, closes the menu.
        if matches!(message, Message::StartRename(_) | Message::RemoveFlight | Message::DuplicateFlight | Message::Click(_)) {
            self.flight_menu = None;
        }
        match message {
            Message::Run
            | Message::RunAll
            | Message::Done(_)
            | Message::Band(_)
            | Message::Click(_)
            | Message::Modifiers(_)
            | Message::SelectAll
            | Message::Tick(_)
            | Message::RestoreComparison
            | Message::AddFlight
            | Message::DuplicateFlight
            | Message::BindConfiguration(_)
            | Message::RemoveFlight
            | Message::PerConfiguration
            | Message::FlightMenu(_)
            | Message::StartRename(_)
            | Message::RenameInput(_)
            | Message::CancelRename
            | Message::CommitRename => self.update_flight_list(message, ctx),
            Message::SiteMenu(_)
            | Message::SiteQuery(_)
            | Message::PickSite(_)
            | Message::SaveSiteOpen(_)
            | Message::SaveSiteName(_)
            | Message::SaveSiteCancel
            | Message::SaveSiteCommit
            | Message::SiteUpdate(_)
            | Message::SiteRename(_)
            | Message::SiteRenameInput(_)
            | Message::SiteRenameCancel
            | Message::SiteRenameCommit
            | Message::SiteDelete(_) => self.update_sites(message, ctx),
            Message::Edit(_)
            | Message::WindTable(_)
            | Message::WindLevel(_)
            | Message::CoordInput(_, _)
            | Message::CoordCommit
            | Message::MeasuredInput(_)
            | Message::MeasuredCommit
            | Message::ForecastOpen(_)
            | Message::ForecastTime(_)
            | Message::ForecastTemperature(_)
            | Message::ForecastFetch
            | Message::ForecastDone(_, _)
            | Message::SiteFromTerrain => self.update_conditions(message, ctx),
            Message::Plot(_)
            | Message::Layout(_)
            | Message::PickerQuery(_)
            | Message::ClosePicker
            | Message::KeepPicker
            | Message::Dropped(_)
            | Message::PickX
            | Message::ApplyView(_)
            | Message::StartSaveView
            | Message::ViewName(_)
            | Message::CancelSaveView
            | Message::CommitSaveView
            | Message::DeleteView(_)
            | Message::Seek(_)
            | Message::SeekBranch(_, _) => self.update_plot_layout(message, ctx),
            message => self.update_view(message, ctx),
        }
    }

    /// Flight list selection, CRUD, renaming, and simulation run lifecycle.
    fn update_flight_list(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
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
            Message::Done(done) => return self.accept_done(*done, ctx),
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
            Message::Tick(id) => {
                self.open_check = None;
                self.tick_flight(id, ctx);
            }
            Message::RestoreComparison => {
                self.open_check = None;
                self.solo_run = false;
                self.rebuild();
            }
            Message::AddFlight | Message::DuplicateFlight => {
                let selected = self.selected_flight();
                let (name, spec, label) = if matches!(message, Message::DuplicateFlight) {
                    (format!("Copy of {}", selected.name), selected.spec.clone(), "Duplicate flight")
                } else {
                    let motor = MotorChoice::Config(ctx.doc.rocket().active_config_id());
                    let spec = Spec { motor, delay: None, ..selected.spec.clone() };
                    (format!("Flight {}", self.flights.len() + 1), spec, "Add flight")
                };
                let id = self.next_id;
                self.next_id += 1;
                self.flights.push(Flight::new(id, name, spec));
                self.select_only(id);
                self.commit(ctx, label, None);
            }
            Message::BindConfiguration(motor) => {
                let ids = self.edit_ids();
                for f in self.flights.iter_mut().filter(|f| ids.contains(&f.id) && f.spec.motor != motor) {
                    f.spec.motor = motor.clone();
                    f.spec.delay = None;
                }
                self.commit(ctx, "Set flight configuration", None);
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
            Message::FlightMenu(id) => {
                // A right-click on a flight outside the selection acts on that flight alone, as in a file list.
                if let Some(id) = id.filter(|id| !self.edit_ids().contains(id)) {
                    self.select_only(id);
                    self.rebuild();
                }
                self.flight_menu = id;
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
            _ => {}
        }
        Task::none()
    }

    /// Launch-site picker, saving, updating, renaming and deletion.
    fn update_sites(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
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
                // A site the rocket carries is saved under its own name at once; only a refusal asks again.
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
            _ => {}
        }
        Task::none()
    }

    /// Records (or clears) the apogee flight `id` really reached. A flight that follows the active configuration is pinned to the
    /// configuration active now, so a later change of configuration cannot corrupt the record; its result stays current.
    fn record_measured(&mut self, id: FlightId, value: Option<f64>, ctx: &mut Ctx) {
        let active = ctx.doc.rocket().active_config_id();
        let Some(flight) = self.flights.iter_mut().find(|f| f.id == id) else { return };
        flight.measured = value;
        if value.is_some() && flight.spec.motor == MotorChoice::Active {
            flight.spec.motor = MotorChoice::Config(active);
            if let Some(run) = flight.run.as_mut().filter(|r| r.spec.motor == MotorChoice::Active) {
                run.spec.motor = MotorChoice::Config(active);
            }
        }
        self.commit(ctx, "Set measured apogee", Some(&format!("flight:{id}:measured")));
    }

    /// Flight spec edits, wind table, coordinates, and weather forecasts.
    fn update_conditions(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Edit(edit) => {
                // One undo step per field and selection; with several flights selected the edit applies to all of them.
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
            Message::WindTable(open) => self.wind_open = open,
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
            Message::MeasuredInput(text) => {
                self.measured_editing = Some(self.primary());
                self.measured_text = text;
            }
            Message::MeasuredCommit => {
                if let Some(id) = self.measured_editing.take() {
                    let text = self.measured_text.trim();
                    let unit = bowshock_ui::units::Quantity::Altitude.unit_for(ctx.units);
                    let value = if text.is_empty() {
                        Some(None)
                    } else {
                        text.parse::<f64>().ok().map(|v| unit.to_si(v)).filter(|v| v.is_finite() && *v > 0.0).map(Some)
                    };
                    if let Some(value) = value {
                        self.record_measured(id, value, ctx);
                    }
                    self.refresh_measured();
                }
            }
            Message::ForecastOpen(open) => {
                self.forecast = open.then(|| ForecastRow { time: forecast::next_local_hour(), temperature: true, pending: None, error: None });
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
            Message::ForecastDone(serial, result) => self.finish_forecast(serial, result, ctx),
            Message::SiteFromTerrain => {
                let base = self.selected_flight().spec.location.and_then(|s| self.terrains.of(s)).map(|t| t.base());
                if let Some(base) = base {
                    return self.update(Message::Edit(Edit::SiteAltitude(base.round())), ctx);
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// Plot interaction, layout/picker edits, saved views, and timeline cursor seeking.
    fn update_plot_layout(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
            Message::Plot(PlotMessage::Panel(panel, action, chip)) => return self.panel_action(panel, action, chip, ctx),
            Message::Plot(PlotMessage::Hover(x)) => self.plot_hover(x),
            Message::Plot(m) => self.plot.update(m),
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
            Message::Seek(t) => self.seek_cursor(t, None, ctx),
            Message::SeekBranch(t, branch) => self.seek_cursor(t, Some(branch), ctx),
            _ => {}
        }
        Task::none()
    }

    /// Screen navigation, ground track / terrain / imagery, 3D replay, and panel chrome.
    fn update_view(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        match message {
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
            Message::OpenChecks => {
                self.open_check = None;
                return Task::done(Action::Request(Request::PrefsOpen(bowshock_app_core::menu::PrefsSection::Checks)));
            }
            Message::ToggleCheckPopover(target) => {
                self.open_check = if self.open_check == target { None } else { target };
            }
            Message::SetCheckOn(id, on) => {
                if id.overridden(ctx.doc.rocket()) {
                    ctx.set_check_stance(id, if on { bowshock_app_core::checks::Stance::On } else { bowshock_app_core::checks::Stance::Off });
                } else {
                    let mut checks = ctx.checks.clone();
                    checks.set_on(id, on);
                    ctx.set_checks(checks);
                }
                let effective = ctx.effective_checks();
                if !effective.on(id) && self.open_check.is_some_and(|open| matches_check(open, id, &effective)) {
                    self.open_check = None;
                }
            }
            Message::SetCheckValue(id, value) => {
                if id.overridden(ctx.doc.rocket()) {
                    ctx.set_check_threshold(id, Some(value));
                } else {
                    let mut checks = ctx.checks.clone();
                    checks.set_value(id, value);
                    ctx.set_checks(checks);
                }
            }
            Message::ResetCheck(id) => {
                if id.overridden(ctx.doc.rocket()) {
                    ctx.override_check(id, None);
                } else {
                    let mut checks = ctx.checks.clone();
                    checks.reset(id);
                    ctx.set_checks(checks);
                }
                let effective = ctx.effective_checks();
                if !effective.on(id) && self.open_check.is_some_and(|open| matches_check(open, id, &effective)) {
                    self.open_check = None;
                }
            }
            Message::OpenPart(id) => return Task::done(Action::Request(Request::ChromeSelectIssue(Some(id), None))),
            Message::GoBuild => return Task::done(Action::Request(Request::Mode(AppMode::Build))),
            Message::Replay(m) => self.update_replay(m, ctx),
            Message::Fold(key) => self.folded.toggle(key),
            Message::Ground(GroundMessage::Region(region)) => self.imagery.set_map_region(region),
            Message::Ground(GroundMessage::Hover(t)) => self.set_cursor_time(t, None),
            Message::Ground(GroundMessage::Select(i)) => {
                // The landing of a dropped stage selects the flight it was dropped from.
                let flight = self.shown.ground.tracks.get(i).and_then(|t| t.dropped.as_ref()).map_or(i, |d| d.of);
                if let Some(id) = self.shown.ids.get(flight).copied() {
                    self.select_only(id);
                    self.rebuild();
                }
            }
            Message::Backdrop(backdrop) => self.backdrop = backdrop,
            Message::Terrain(site, key, outcome) => self.terrains.arrived(site, key, outcome),
            Message::TerrainBuilt(site, terrain) => self.terrains.built(site, terrain),
            Message::Imagery(serial, key, outcome) => self.imagery.arrived(serial, key, outcome),
            Message::View(view) => {
                if view != CentreView::ThreeD {
                    self.replay.pause();
                }
                self.view = view;
                self.sync_replay(ctx);
            }
            Message::FlightsOpen(open) => self.flights_open = open,
            Message::CompactFlights(flights) => {
                self.compact_summary = !flights;
                if flights {
                    self.flights_open = true;
                } else {
                    self.summary_open = true;
                }
            }
            Message::SummaryOpen(open) => {
                if !open {
                    self.open_check = None;
                }
                self.summary_open = open;
            }
            Message::Section(m) => {
                self.open_check = None;
                self.results.update(m);
            }
            Message::Ignore => {}
            _ => {}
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
        self.solo_run = false;
        self.rebuild();
    }

    /// Runs one flight per configuration, creating missing scenarios and leaving comparison ticks alone.
    fn per_configuration(&mut self, ctx: &mut Ctx) -> Task<Action<Message>> {
        if let Some(reason) = ctx.run_blocked() {
            ctx.notify(reason);
            return Task::none();
        }
        let rocket = ctx.doc.rocket();
        let configs: Vec<(u64, String)> = rocket.configurations().iter().filter_map(|c| Some((c.id, rocket.configuration_name(c.id)?))).collect();
        if configs.len() < 2 {
            ctx.notify("The rocket has only one configuration");
            return Task::none();
        }
        let base = self.selected_flight().spec.clone();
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
        let count = chosen.len();
        self.commit(ctx, "Add flights", None);
        let task = self.launch_all(chosen, ctx);
        ctx.notify(format!("Run includes all {count} configurations · comparison unchanged"));
        self.rebuild();
        task
    }

    /// The shortcut `key` maps to on this screen, if any. Only called for keys no widget handled. `F5` and `Esc` are global; the
    /// plots take `Enter` and `Esc` themselves while the cursor is over them, and `Enter` zooms to the band from anywhere else.
    pub fn on_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, ctx: &Ctx) -> Option<Message> {
        if self.naming_view.is_some() && matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
            return Some(Message::CancelSaveView);
        }
        if self.renaming.is_some() && matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
            return Some(Message::CancelRename);
        }
        if self.open_check.is_some() && matches!(key, keyboard::Key::Named(keyboard::key::Named::Escape)) {
            return Some(Message::ToggleCheckPopover(None));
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
        if let Some(m) = self.replay_key(key, modifiers, ctx) {
            return Some(Message::Replay(m));
        }
        let enter = matches!(key, keyboard::Key::Named(keyboard::key::Named::Enter));
        (enter && modifiers.is_empty() && self.plot.can_zoom_in()).then_some(Message::Plot(PlotMessage::ZoomIn))
    }

    /// Starts fetching for the original flight selection, site and launch hour.
    fn fetch_forecast(&mut self) -> Task<Action<Message>> {
        let ids = self.edit_ids();
        let site = ForecastSite::of(&self.selected_flight().spec);
        let common_site = site.as_ref().is_some_and(|site| ids.iter().filter_map(|id| self.flight(*id)).all(|f| site.matches(&f.spec)));
        let Some(row) = &mut self.forecast else { return Task::none() };
        if row.pending.is_some() {
            return Task::none();
        }
        let Some(site) = site else {
            row.error = Some("Set the launch latitude and longitude first".to_string());
            return Task::none();
        };
        if !common_site {
            row.error = Some("Select flights at the same launch site, or fetch for one flight at a time".to_string());
            return Task::none();
        }
        let serial = NEXT_FORECAST.fetch_add(1, Ordering::Relaxed);
        let (location, altitude, time) = (site.location, site.altitude, row.time.clone());
        row.pending = Some(ForecastRequest { serial, original_count: ids.len(), ids, site, temperature: row.temperature });
        row.error = None;
        Task::perform(
            async move { bowshock_app_core::worker::offload(move || forecast::fetch(location.latitude, location.longitude, altitude, &time)).await },
            move |result| Action::Own(Message::ForecastDone(serial, result.ok_or_else(|| STOPPED.to_string()).and_then(|r| r))),
        )
    }

    fn finish_forecast(&mut self, serial: u64, result: Result<forecast::Forecast, String>, ctx: &mut Ctx) {
        let Some(row) = &mut self.forecast else { return };
        let Some(request) = row.pending.take_if(|request| request.serial == serial) else { return };
        let f = match result {
            Ok(f) => f,
            Err(e) => {
                row.error = Some(e);
                return;
            }
        };
        if request.ids.is_empty() {
            row.error = Some("No forecast applied: the original flights moved or were removed".to_string());
            return;
        }
        let temperature = request.temperature.then_some(f.temperature_k).flatten();
        let edit = Edit::Forecast { speed: f.ground.speed, from: f.ground.from, levels: f.levels, temperature, source: f.source };
        self.forecast = None;
        self.edit(edit, &request.ids);
        self.commit(ctx, "Wind from forecast", None);
        let skipped = request.original_count - request.ids.len();
        if skipped > 0 {
            ctx.notify(format!("Forecast applied to {} flights · skipped {skipped} moved or removed", request.ids.len()));
        }
    }
}

/// Whether `open`'s badge has vanished after `id` turned off (`Landing` stays open until both landing checks are off).
pub(super) fn matches_check(open: OpenCheck, id: bowshock_app_core::checks::Id, checks: &bowshock_app_core::checks::Checks) -> bool {
    use bowshock_app_core::checks::Id;
    match open.target {
        CheckTarget::Check(other) => other == id,
        CheckTarget::FieldRadius => id == Id::OutsideField,
        CheckTarget::Landing => matches!(id, Id::LandingSpeed | Id::LandingEnergy) && !checks.on(Id::LandingSpeed) && !checks.on(Id::LandingEnergy),
    }
}
