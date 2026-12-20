//! Window, input, mode, preferences, update, and bug-report routing, plus global keyboard dispatch.

use iced::{keyboard, Task};

use super::super::message::shortcut;
use super::lift;
use crate::app::{bug_report, diagnostics, files, App, Ctx, KeyPress, Message, Mode, Pending, Selection};
use bowshock_build::build::parts_bin;
use bowshock_build::build::BuildCtx;
use bowshock_build::drag;
use bowshock_chrome::{chrome, prefs};
use bowshock_simulate::simulate;

impl App {
    #[allow(clippy::result_large_err)]
    pub(super) fn route_window(&mut self, message: Message) -> Result<Task<Message>, Message> {
        let ctx = &mut self.ctx;
        let carry = &mut self.drag;
        match message {
            // An assembly opened as a document has no flights: it stays in Build.
            Message::Mode(mode) if mode != Mode::Build && ctx.assembly_doc.is_some() => ctx.notify(crate::app::document::NO_FLIGHTS),
            Message::Mode(mode) => {
                let prev = ctx.mode;
                ctx.mode = mode;
                if mode != prev {
                    let mode_name = format!("{mode:?}");
                    diagnostics::set_context(&mode_name);
                    log::info!(target: "bowshock::app", "mode={prev:?}->{mode:?}");
                }
                // A notice belongs to the screen that raised it.
                ctx.notice = None;
                // The viewport, the lanes and the bin only exist in Build: a part in hand goes back when it is left.
                if mode != Mode::Build {
                    drag::cancel(&mut BuildCtx::new(ctx, carry));
                    carry.over_bin = false;
                    carry.over_shelf = false;
                }
                if mode != Mode::Simulate {
                    self.simulate.open_check = None;
                }
                #[cfg(feature = "parts")]
                if mode == Mode::Parts {
                    self.chrome.dismiss();
                    return Ok(self.parts.enter(ctx).map(lift(Message::Parts)));
                }
                self.chrome.dismiss();
            }
            Message::Frame(now) => {
                if let Some((_, since)) = ctx.flash {
                    if crate::app::flash::done(crate::app::flash::age(since, now, ctx.env.freeze_flash)) {
                        ctx.flash = None;
                    }
                }
                self.viewport.tick(now);
                ctx.physics.tick(now);
                self.simulate.tick(now);
                self.analyze.tick(now);
                if ctx.notice.as_ref().is_some_and(|(_, until)| now >= *until) {
                    ctx.notice = None;
                }
                if ctx.run.as_ref().is_some_and(|r| r.until.is_some_and(|until| now >= until)) {
                    ctx.run = None;
                }
            }
            Message::Cursor(at) => {
                ctx.cursor = Some(at);
                carry.refresh_over(ctx.cursor);
                self.lanes.cursor_moved(&mut BuildCtx::new(ctx, carry));
                return Ok(self.parts_bin.update(parts_bin::Message::CursorMoved, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin)));
            }
            Message::Released => {
                self.lanes.released(&mut BuildCtx::new(ctx, carry));
                let task = self.parts_bin.update(parts_bin::Message::Released, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin));
                // A release no overlay took: over the shelf it is saved, over the rest of the bin it is the bin drop, anywhere else it
                // ends the carry (drag and drop); a part held by click to place stays in hand.
                carry.refresh_over(ctx.cursor);
                let over = drag::over_bin_or_shelf(carry).unwrap_or(drag::Over::Elsewhere);
                drag::end_carry(&mut BuildCtx::new(ctx, carry), drag::Gesture::Release, over);
                ctx.doc.seal();
                return Ok(task);
            }
            Message::Cancel => {
                if ctx.mode == Mode::Build {
                    if !self.layout.sides_hidden() {
                        if let Some(message) = self.inspector.on_key(&keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::empty(), ctx) {
                            return Ok(self.route(Message::Inspector(message)));
                        }
                    }
                    self.lanes.forget_press();
                    if self.lanes.cancel_edit(ctx) {
                        return Ok(Task::none());
                    }
                }
                if ctx.mode == Mode::Simulate {
                    if let Some(message) = self.simulate.on_key(&keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::empty(), ctx) {
                        return Ok(self.route(Message::Simulate(message)));
                    }
                }
                #[cfg(feature = "parts")]
                if ctx.mode == Mode::Parts {
                    if let Some(message) = self.parts.on_key(&keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::empty(), ctx) {
                        return Ok(self.route(Message::Parts(message)));
                    }
                }
                self.scale = None;
                if !carry.active() {
                    ctx.clear_multi();
                }
                let task = self.parts_bin.update(parts_bin::Message::Cancel, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin));
                drag::cancel(&mut BuildCtx::new(ctx, carry));
                self.chrome.dismiss();
                self.viewport.cancel(ctx.env.animate);
                self.simulate.dismiss_picker();
                return Ok(task);
            }
            Message::Key(press) => return Ok(self.key(press)),
            Message::Focused => {
                ctx.library.refresh();
            }
            Message::Menu(menu) => {
                self.chrome.dismiss();
                ctx.menu = menu;
                ctx.menu_group = None;
            }
            Message::Chrome(m) => {
                let prev_config = ctx.doc.rocket().active_config_id();
                let issue_pick = match m {
                    chrome::Message::SelectIssue(Some(part), target) => Some((part, target)),
                    _ => None,
                };
                let task = self.chrome.update(m, ctx).map(lift(Message::Chrome));
                let rocket = ctx.doc.rocket();
                if rocket.active_config_id() != prev_config {
                    log::info!(target: "bowshock::app", "config=\"{}\"", rocket.active_configuration().display_name());
                }
                if let Some((part, target)) = issue_pick {
                    match target {
                        Some(field) => log::info!(target: "bowshock::app", "issue_select={part:?} field={field:?}"),
                        None => log::info!(target: "bowshock::app", "issue_select={part:?}"),
                    }
                }
                return Ok(task);
            }
            Message::Window(request) => {
                use bowshock_app_core::WindowRequest as W;
                use iced::window;
                return Ok(window::latest().and_then(move |id| match request {
                    W::Drag => window::drag(id),
                    W::ToggleMaximize => window::toggle_maximize(id),
                    W::Minimize => window::minimize(id, true),
                    W::SystemMenu => window::show_system_menu(id),
                    W::Resize(direction) => window::drag_resize(id, direction),
                    // The close button asks through `Message::CloseRequested`, never here.
                    W::Close => Task::none(),
                }));
            }
            Message::WindowResized => return Ok(iced::window::latest().and_then(iced::window::is_maximized).map(Message::WindowMaximized)),
            Message::WindowMaximized(maximized) => ctx.window_maximized = maximized,
            Message::CloseRequested => {
                if files::guard(ctx, &mut self.unsaved, Pending::Exit) {
                    log::info!(target: "bowshock::app", "exiting");
                    self.recovery.shutdown();
                    return Ok(iced::exit());
                }
            }
            Message::Prefs(m) => {
                // The window takes the screen: a part in hand goes back first, and also when placement mode flips mid-gesture.
                if matches!(m, prefs::Message::Show | prefs::Message::Open(_))
                    || matches!(m, prefs::Message::Placing(click) if click != ctx.settings.click_to_place)
                {
                    drag::cancel(&mut BuildCtx::new(ctx, carry));
                }
                if let prefs::Message::Placement(p) = m {
                    (carry.symmetry, carry.angle_snap) = (p.symmetry, p.angle_snap);
                }
                return Ok(self.prefs.update(m, ctx).map(lift(Message::Prefs)));
            }
            Message::Welcome(m) => {
                let start = matches!(m, prefs::welcome::Message::Start(_));
                if let prefs::welcome::Message::StartView(view) = m {
                    self.viewport.start_as(view);
                }
                let task = self.welcome.update(m, ctx).map(lift(Message::Welcome));
                // The update check waits for the welcome's answer.
                if start && ctx.settings.check_updates && ctx.env.update_url.is_some() {
                    return Ok(Task::batch([task, Task::done(Message::Prefs(prefs::Message::CheckUpdates))]));
                }
                return Ok(task);
            }
            Message::ReportBug => {
                let detail = screen_detail_of(ctx, self.ground_tests.is_open(), self.active_analysis, &self.simulate);
                return Ok(self.bug_report.update(bug_report::Message::Open, ctx, detail));
            }
            Message::BugReport(m) => {
                let detail = screen_detail_of(ctx, self.ground_tests.is_open(), self.active_analysis, &self.simulate);
                return Ok(self.bug_report.update(m, ctx, detail));
            }
            Message::InstallUpdate => {
                let bowshock_app_core::update::UpdateStatus::Available { version, asset: Some(asset), .. } = ctx.update.clone() else {
                    return Ok(Task::none());
                };
                ctx.update = bowshock_app_core::update::UpdateStatus::Downloading { version: version.clone() };
                return Ok(bowshock_app_core::worker::perform(
                    move || bowshock_app_core::update::download_and_verify(&asset),
                    move |res| Message::UpdateDownloaded(version, res.unwrap_or_else(|| Err("The download stopped".to_string()))),
                ));
            }
            Message::UpdateDownloaded(version, Ok(staged)) => {
                ctx.update = bowshock_app_core::update::UpdateStatus::Installing { version };
                return Ok(bowshock_app_core::worker::perform(
                    move || bowshock_app_core::update::launch_installer(&staged),
                    |res| Message::UpdateInstalled(res.unwrap_or_else(|| Err("The installer did not start".to_string()))),
                ));
            }
            Message::UpdateDownloaded(_, Err(err)) | Message::UpdateInstalled(Err(err)) => {
                ctx.update = bowshock_app_core::update::UpdateStatus::Failed(err);
            }
            Message::UpdateInstalled(Ok(())) => return Ok(iced::exit()),
            other => return Err(other),
        }
        Ok(Task::none())
    }

    /// Global shortcuts first (they work whatever has focus), then the active area's own.
    pub(super) fn key(&mut self, press: KeyPress) -> Task<Message> {
        if press.captured && press.key == keyboard::Key::Named(keyboard::key::Named::Escape) {
            return Task::none();
        }
        if let Some(message) = shortcut(&press) {
            return self.route(message);
        }
        if !press.captured && press.key == keyboard::Key::Named(keyboard::key::Named::Tab) {
            return match press.modifiers {
                modifiers if modifiers.is_empty() => iced::widget::operation::focus_next(),
                keyboard::Modifiers::SHIFT => iced::widget::operation::focus_previous(),
                _ => Task::none(),
            };
        }
        // The motor chooser's keys: typing is its search, the arrows move its highlight, Enter uses it, P pins it.
        if self.chrome.picker_open() {
            let key = chrome::config_picker::Message::Key(press.key.clone(), press.modifiers, press.captured);
            return self.route(Message::Chrome(chrome::Message::Picker(key)));
        }
        // Non-global keys belong to the foreground dialog, not to the screen behind it.
        if self.active_modal().is_some() {
            return Task::none();
        }
        if press.captured {
            return Task::none();
        }
        let (key, modifiers) = (&press.key, press.modifiers);
        let ctx = &self.ctx;
        let message = match ctx.mode {
            Mode::Build => self
                .parts_bin
                .on_key(key, modifiers, ctx)
                .map(Message::PartsBin)
                .or_else(|| self.viewport.on_key(key, modifiers, ctx).map(Message::Viewport))
                .or_else(|| self.lanes.on_key(key, modifiers, ctx).map(Message::Lanes))
                .or_else(|| self.inspector.on_key(key, modifiers, ctx).map(Message::Inspector)),
            Mode::Simulate => self.simulate.on_key(key, modifiers, ctx).map(Message::Simulate),
            Mode::Analyze => self.analyze.on_key(key, modifiers, ctx).map(Message::Analyze),
            #[cfg(feature = "parts")]
            Mode::Parts => self.parts.on_key(key, modifiers, ctx).map(Message::Parts),
        };
        match message {
            Some(message) => self.route(message),
            None => Task::none(),
        }
    }
}

/// Human-readable sub-screen detail (active Analyze tab, selected part, active flight, or Ground tests).
pub(in crate::app) fn screen_detail_of(
    ctx: &Ctx,
    ground_tests_open: bool,
    active_analysis: bowshock_app_core::aero::Analysis,
    simulate: &simulate::State,
) -> Option<String> {
    if ground_tests_open {
        return Some("Ground tests".to_string());
    }
    match ctx.mode {
        Mode::Build => {
            let rocket = ctx.doc.rocket();
            match ctx.selection {
                Selection::None => None,
                Selection::Part(id) => rocket
                    .part(id)
                    .map(|p| p.display_name())
                    .or_else(|| rocket.radial(id).map(|r| r.display_name()))
                    .or_else(|| rocket.internal(id).map(|i| i.display_name())),
                Selection::Separation(stage) => Some(format!("Stage {stage} separation")),
                Selection::Parked(id) => rocket.parked_section(id).map(|p| p.name().to_string()),
            }
        }
        Mode::Analyze => Some(active_analysis.name().to_string()),
        Mode::Simulate => (!simulate.flights.is_empty()).then(|| simulate.selected_flight().name.clone()).filter(|n| !n.is_empty()),
        #[cfg(feature = "parts")]
        Mode::Parts => None,
    }
}
