//! Message routing: the modal overlays' interception, the dispatch of every [`Message`] to its area, and the key map.

use bowshock_model::PartId;
use iced::{keyboard, Task};

use super::message::{pick_intercept, shortcut};
use crate::app::{
    bug_report, diagnostics, files, import, motor_fetch, overlay, part_menu, scale, Action, App, Ctx, KeyPress, Message, Mode, Pending, Request, Selection,
};
use bowshock_build::build::inspector::{self, ground_tests};
use bowshock_build::build::parts_bin;
use bowshock_build::build::BuildCtx;
use bowshock_build::export;
use bowshock_build::viewport;
use bowshock_build::{assembly, drag};
use bowshock_chrome::{chrome, prefs, print};
use bowshock_simulate::simulate;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Modal {
    Welcome,
    Unsaved,
    Export,
    Print,
    Preferences,
    GroundTests,
    MotorPicker,
    Import,
    Scale,
    BugReport,
    #[cfg(feature = "parts")]
    Parts,
}

impl App {
    pub(super) fn active_modal(&self) -> Option<Modal> {
        let visible = [
            (self.unsaved.is_some(), Modal::Unsaved),
            (self.welcome.is_open(), Modal::Welcome),
            (self.export.is_open(), Modal::Export),
            (self.print.is_open(), Modal::Print),
            (self.prefs.is_open(), Modal::Preferences),
            (self.ground_tests.is_open(), Modal::GroundTests),
            (self.chrome.picker_open(), Modal::MotorPicker),
            (self.import.is_some(), Modal::Import),
            (self.scale.is_some(), Modal::Scale),
            (self.bug_report.is_open(), Modal::BugReport),
            #[cfg(feature = "parts")]
            (self.ctx.mode == Mode::Parts && self.parts.modal_open(), Modal::Parts),
        ];
        visible.into_iter().find_map(|(open, modal)| open.then_some(modal))
    }

    /// Lets worker results through, blocks input behind the active modal, and maps the modal's keyboard actions.
    pub(super) fn intercept_modals(&self, message: &mut Message) -> bool {
        if message.background() {
            return false;
        }
        let Some(modal) = self.active_modal() else { return false };
        let close = matches!(message, Message::CloseRequested);
        if close || matches!(message, Message::Cancel) {
            *message = match modal {
                Modal::Welcome => Message::Welcome(prefs::welcome::Message::Start(prefs::welcome::Start::Skip)),
                Modal::Unsaved => Message::UnsavedCancel,
                Modal::Export => Message::Export(export::Message::Close),
                Modal::Print => Message::Print(print::Message::Close),
                Modal::Preferences if close => Message::Prefs(prefs::Message::Close),
                Modal::Preferences => Message::Prefs(self.prefs.escape_message()),
                Modal::GroundTests => Message::GroundTests(ground_tests::Message::Close),
                Modal::MotorPicker => Message::Chrome(chrome::Message::Picker(chrome::config_picker::Message::Cancel)),
                Modal::Import => Message::Import(import::Message::Close),
                Modal::Scale => Message::Scale(scale::Message::Close),
                Modal::BugReport => Message::BugReport(bug_report::Message::Close),
                #[cfg(feature = "parts")]
                Modal::Parts => Message::Parts(bowshock_parts_ui::parts::Message::CloseModal),
            };
            return false;
        }
        use keyboard::key::Named;
        if matches!(message, Message::Key(KeyPress { key: keyboard::Key::Named(Named::Enter), modifiers, captured: false }) if modifiers.is_empty()) {
            *message = match modal {
                Modal::Unsaved => Message::UnsavedSave,
                Modal::Export => Message::Export(export::Message::Save),
                Modal::Print => Message::Print(print::Message::Save),
                Modal::Scale => Message::Scale(scale::Message::Apply),
                _ => return false,
            };
            return false;
        }
        if matches!(
            message,
            Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Window(_)
                | Message::WindowResized
                | Message::WindowMaximized(_)
                | Message::Released
                | Message::Key(_)
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing)
        ) {
            return false;
        }
        !match modal {
            Modal::Welcome => matches!(message, Message::Welcome(_)),
            Modal::Unsaved => {
                matches!(message, Message::UnsavedSave | Message::UnsavedDiscard | Message::UnsavedCancel | Message::SavePath(_) | Message::OpenPath(_))
            }
            Modal::Export => matches!(message, Message::Export(_)),
            Modal::Print => matches!(message, Message::Print(_)),
            Modal::Preferences => matches!(message, Message::Prefs(_)),
            // Undo and Redo work with the window open: the log is the document's.
            Modal::GroundTests => matches!(message, Message::GroundTests(_) | Message::Undo | Message::Redo),
            Modal::MotorPicker => matches!(message, Message::Chrome(chrome::Message::Picker(_) | chrome::Message::MotorFiles(_)) | Message::Focused),
            Modal::Import => matches!(message, Message::Import(_) | Message::Focused),
            Modal::Scale => matches!(message, Message::Scale(_)),
            Modal::BugReport => matches!(message, Message::BugReport(_)),
            #[cfg(feature = "parts")]
            Modal::Parts => matches!(message, Message::Parts(_)),
        }
    }

    pub(super) fn route(&mut self, mut message: Message) -> Task<Message> {
        // A screen's request is routed as the message it stands for, before anything looks at it.
        if let Message::Request(r) = message {
            return self.route(request_message(r));
        }
        if self.intercept_modals(&mut message) {
            return Task::none();
        }
        // While a field is in pick mode a click on a part opens that part's value menu instead of selecting or grabbing it.
        if self.ctx.refs.is_picking() {
            if let Some(hit) = pick_intercept(&message) {
                if let (Some(part), Some(at)) = (hit, self.ctx.cursor) {
                    self.ctx.refs.open_menu(part, at);
                }
                return Task::none();
            }
        }
        // Pointer movement is not a decision: a hover highlight (the parts bin's rows, its keyboard-focus flag) must never close
        // a menu, and neither must news from a worker (a solve's progress). Only clicks, Esc and choosing an item do.
        let passive = message.background()
            || matches!(
                message,
                Message::Frame(_)
                    | Message::Cursor(_)
                    | Message::WindowResized
                    | Message::WindowMaximized(_)
                    | Message::Released
                    | Message::Focused
                    | Message::Key(_)
                    | Message::PartsBin(
                        parts_bin::Message::BinEnter
                            | parts_bin::Message::BinExit
                            | parts_bin::Message::RowHover(_)
                            | parts_bin::Message::ShelfEnter
                            | parts_bin::Message::ShelfExit
                            | parts_bin::Message::TileEnter(_)
                            | parts_bin::Message::TileLeave(_)
                            | parts_bin::Message::LibraryTileEnter(_)
                            | parts_bin::Message::LibraryTileLeave(_)
                    )
            );
        if !passive && !matches!(message, Message::OpenPartMenu(_) | Message::PartMenu(_) | Message::Chrome(chrome::Message::Nothing)) {
            self.part_menu = None;
        }
        // Folding a File-menu group out keeps the menu open.
        if !passive && !matches!(message, Message::Menu(_) | Message::Chrome(chrome::Message::Nothing | chrome::Message::SetGroup(_))) {
            self.ctx.menu = None;
        }
        // A part held with no button down (click to place) is out of the rocket: a command that reads or replaces the document
        // puts it back first, so a save never leaves it out.
        if matches!(
            message,
            Message::Save
                | Message::SaveAs
                | Message::New
                | Message::Open
                | Message::Example
                | Message::OpenExample(_)
                | Message::ImportOrk
                | Message::OpenRecent(_)
                | Message::OpenDropped(_)
                | Message::Run
                | Message::RunSelected
                | Message::RunPerConfiguration
        ) {
            drag::cancel(&mut BuildCtx::new(&mut self.ctx, &mut self.drag));
        }
        let ctx = &mut self.ctx;
        let carry = &mut self.drag;
        match message {
            Message::Resized(e) => self.layout.resize(e),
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
                #[cfg(feature = "parts")]
                if mode == Mode::Parts {
                    self.chrome.dismiss();
                    return self.parts.enter(ctx).map(lift(Message::Parts));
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
                self.lanes.cursor_moved(&mut BuildCtx::new(ctx, carry));
                return self.parts_bin.update(parts_bin::Message::CursorMoved, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin));
            }
            Message::Released => {
                self.lanes.released(&mut BuildCtx::new(ctx, carry));
                let task = self.parts_bin.update(parts_bin::Message::Released, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin));
                // A release no overlay took: over the shelf it is saved, over the rest of the bin it is the bin drop, anywhere else it
                // ends the carry (drag and drop); a part held by click to place stays in hand.
                let over = drag::over_bin_or_shelf(carry).unwrap_or(drag::Over::Elsewhere);
                drag::end_carry(&mut BuildCtx::new(ctx, carry), drag::Gesture::Release, over);
                ctx.doc.seal();
                return task;
            }
            Message::Cancel => {
                if ctx.mode == Mode::Build {
                    if !self.layout.sides_hidden() {
                        if let Some(message) = self.inspector.on_key(&keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::empty(), ctx) {
                            return self.route(Message::Inspector(message));
                        }
                    }
                    self.lanes.forget_press();
                    if self.lanes.cancel_edit(ctx) {
                        return Task::none();
                    }
                }
                if ctx.mode == Mode::Simulate {
                    if let Some(message) = self.simulate.on_key(&keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::empty(), ctx) {
                        return self.route(Message::Simulate(message));
                    }
                }
                #[cfg(feature = "parts")]
                if ctx.mode == Mode::Parts {
                    if let Some(message) = self.parts.on_key(&keyboard::Key::Named(keyboard::key::Named::Escape), keyboard::Modifiers::empty(), ctx) {
                        return self.route(Message::Parts(message));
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
                return task;
            }
            Message::Key(press) => return self.key(press),
            // Parts are only deleted where they are shown and selected for editing: the Build screen.
            Message::Delete if ctx.mode == Mode::Build => match ctx.selected_instance() {
                Some(instance) if !carry.active() => {
                    assembly::delete_instance(&mut BuildCtx::new(ctx, carry), instance);
                }
                _ => drag::delete_selection(&mut BuildCtx::new(ctx, carry)),
            },
            // In Simulate, Delete removes the selected flights, as the list's Remove does.
            Message::Delete if ctx.mode == Mode::Simulate => {
                return self.simulate.update(simulate::Message::RemoveFlight, ctx).map(lift(Message::Simulate));
            }
            Message::Delete => {}
            Message::Copy if ctx.mode == Mode::Build => assembly::copy_selection(&mut BuildCtx::new(ctx, carry)),
            Message::Paste if ctx.mode == Mode::Build => assembly::paste_clipboard(&mut BuildCtx::new(ctx, carry)),
            Message::Copy | Message::Paste => {}
            Message::Group if ctx.mode == Mode::Build => assembly::group_selection(&mut BuildCtx::new(ctx, carry)),
            Message::Ungroup if ctx.mode == Mode::Build => assembly::ungroup_selection(&mut BuildCtx::new(ctx, carry)),
            Message::Group | Message::Ungroup => {}
            Message::Import(m) => return import::update(ctx, &mut self.import, m),
            Message::Focused => {
                ctx.library.refresh();
            }
            Message::Undo => {
                let shift = ctx.doc.undo_shift();
                if let Some(label) = ctx.doc.undo() {
                    self.viewport.shift_axis(-shift);
                    ctx.notify_edit(format!("Undid {}", label.to_lowercase()));
                    self.ground_tests.sync(ctx.doc.rocket());
                }
            }
            Message::Redo => {
                let shift = ctx.doc.redo_shift();
                if let Some(label) = ctx.doc.redo() {
                    self.viewport.shift_axis(shift);
                    ctx.notify_edit(format!("Redid {}", label.to_lowercase()));
                    self.ground_tests.sync(ctx.doc.rocket());
                }
            }
            Message::New => {
                if files::guard(ctx, &mut self.unsaved, Pending::New) {
                    let prev_ticket = ctx.load_ticket;
                    files::new(&mut BuildCtx::new(ctx, carry));
                    self.fetch_wanted = false;
                    log_doc_loaded(ctx, prev_ticket, "new");
                }
            }
            Message::ReportBug => {
                let detail = screen_detail_of(ctx, self.ground_tests.is_open(), self.active_analysis, &self.simulate);
                return self.bug_report.update(bug_report::Message::Open, ctx, detail);
            }
            Message::BugReport(m) => {
                let detail = screen_detail_of(ctx, self.ground_tests.is_open(), self.active_analysis, &self.simulate);
                return self.bug_report.update(m, ctx, detail);
            }
            Message::InstallUpdate => {
                let bowshock_app_core::update::UpdateStatus::Available { version, asset: Some(asset), .. } = ctx.update.clone() else {
                    return Task::none();
                };
                ctx.update = bowshock_app_core::update::UpdateStatus::Downloading { version: version.clone() };
                return bowshock_app_core::worker::perform(
                    move || bowshock_app_core::update::download_and_verify(&asset),
                    move |res| Message::UpdateDownloaded(version, res.unwrap_or_else(|| Err("The download stopped".to_string()))),
                );
            }
            Message::UpdateDownloaded(version, Ok(staged)) => {
                ctx.update = bowshock_app_core::update::UpdateStatus::Installing { version };
                return bowshock_app_core::worker::perform(
                    move || bowshock_app_core::update::launch_installer(&staged),
                    |res| Message::UpdateInstalled(res.unwrap_or_else(|| Err("The installer did not start".to_string()))),
                );
            }
            Message::UpdateDownloaded(_, Err(err)) | Message::UpdateInstalled(Err(err)) => {
                ctx.update = bowshock_app_core::update::UpdateStatus::Failed(err);
            }
            Message::UpdateInstalled(Ok(())) => return iced::exit(),
            Message::Open => {
                if files::guard(ctx, &mut self.unsaved, Pending::Open) {
                    return files::pick_open();
                }
            }
            Message::OpenPath(path) => {
                if let Some(path) = path {
                    let prev_ticket = ctx.load_ticket;
                    self.fetch_wanted |= files::open(&mut BuildCtx::new(ctx, carry), &path);
                    log_doc_loaded(ctx, prev_ticket, "open");
                }
            }
            Message::Save => return files::save(ctx, &mut self.recovery),
            Message::SaveAs if ctx.assembly_doc.is_some() => files::save_assembly_as(ctx),
            Message::SaveAs => return files::pick_save(ctx),
            Message::SavePath(path) => {
                let prev_ticket = ctx.load_ticket;
                let task = files::saved_as(&mut BuildCtx::new(ctx, carry), &mut self.saving_for, &mut self.recovery, &mut self.fetch_wanted, path);
                log_doc_loaded(ctx, prev_ticket, "load");
                return task;
            }
            Message::DismissFileError => ctx.file_error = None,
            Message::Example => {
                if files::guard(ctx, &mut self.unsaved, Pending::Example) {
                    let prev_ticket = ctx.load_ticket;
                    self.fetch_wanted |= files::example(&mut BuildCtx::new(ctx, carry));
                    log_doc_loaded(ctx, prev_ticket, "example");
                }
            }
            Message::OpenExample(id) => {
                if files::guard(ctx, &mut self.unsaved, Pending::OpenExample(id)) {
                    let prev_ticket = ctx.load_ticket;
                    self.fetch_wanted |= files::open_example(&mut BuildCtx::new(ctx, carry), id);
                    log_doc_loaded(ctx, prev_ticket, "example");
                }
            }
            Message::Menu(menu) => {
                self.chrome.dismiss();
                ctx.menu = menu;
                ctx.menu_group = None;
            }
            Message::ImportOrk => {
                if files::guard(ctx, &mut self.unsaved, Pending::Import) {
                    return files::pick_import();
                }
            }
            Message::ExportOrk => return files::export_ork(ctx),
            Message::ExportedOrk(result) => match result {
                Ok(Some((path, warnings))) => {
                    ctx.file_error = None;
                    ctx.notify(bowshock_app_core::ork_export::notice(&path, &warnings));
                }
                Ok(None) => {}
                Err(e) => {
                    log::error!(target: "bowshock::files", "export_ork failed: {e}");
                    ctx.file_error = Some(format!("Export failed: {e}"));
                }
            },
            Message::ExportCdx1 => return files::export_cdx1(ctx),
            Message::ExportedCdx1(result) => match result {
                Some(Ok((path, warnings))) => {
                    ctx.file_error = None;
                    ctx.notify(files::cdx1_notice(&path, &warnings));
                }
                None => {}
                Some(Err(e)) => {
                    log::error!(target: "bowshock::files", "export_cdx1 failed: {e}");
                    ctx.file_error = Some(format!("Export failed: {e}"));
                }
            },
            Message::OpenRecent(path) | Message::OpenDropped(path) => {
                if files::guard(ctx, &mut self.unsaved, Pending::Recent(path.clone())) {
                    let prev_ticket = ctx.load_ticket;
                    self.fetch_wanted |= files::open(&mut BuildCtx::new(ctx, carry), &path);
                    log_doc_loaded(ctx, prev_ticket, "open");
                }
            }
            Message::UnsavedSave => {
                if let Some(what) = self.unsaved.take() {
                    let prev_ticket = ctx.load_ticket;
                    let task = files::save_then(&mut BuildCtx::new(ctx, carry), &mut self.saving_for, &mut self.recovery, &mut self.fetch_wanted, what);
                    log_doc_loaded(ctx, prev_ticket, "load");
                    return task;
                }
            }
            Message::UnsavedDiscard => {
                if let Some(what) = self.unsaved.take() {
                    let prev_ticket = ctx.load_ticket;
                    let task = files::proceed(&mut BuildCtx::new(ctx, carry), &mut self.recovery, &mut self.fetch_wanted, what);
                    log_doc_loaded(ctx, prev_ticket, "load");
                    return task;
                }
            }
            Message::UnsavedCancel => self.unsaved = None,
            Message::Window(request) => {
                use bowshock_app_core::WindowRequest as W;
                use iced::window;
                return window::latest().and_then(move |id| match request {
                    W::Drag => window::drag(id),
                    W::ToggleMaximize => window::toggle_maximize(id),
                    W::Minimize => window::minimize(id, true),
                    W::SystemMenu => window::show_system_menu(id),
                    W::Resize(direction) => window::drag_resize(id, direction),
                    // The close button asks through `Message::CloseRequested`, never here.
                    W::Close => Task::none(),
                });
            }
            Message::WindowResized => return iced::window::latest().and_then(iced::window::is_maximized).map(Message::WindowMaximized),
            Message::WindowMaximized(maximized) => ctx.window_maximized = maximized,
            Message::CloseRequested => {
                if files::guard(ctx, &mut self.unsaved, Pending::Exit) {
                    log::info!(target: "bowshock::app", "exiting");
                    self.recovery.shutdown();
                    return iced::exit();
                }
            }
            Message::OpenPartMenu(part) => {
                // The stand-in host of an assembly document has no menu: nothing can be done to it.
                if ctx.mode == Mode::Build && ctx.doc.rocket().stand_in() != Some(part) {
                    self.part_menu = ctx.cursor.map(|at| overlay::PartMenuOpen { part, at });
                }
            }
            Message::Scale(m) => return scale::update(ctx, &mut self.scale, m),
            Message::PartMenu(action) => {
                let Some(open) = self.part_menu.take() else { return Task::none() };
                let tasks: Vec<Task<Message>> = part_menu::messages(ctx, open.part, action).into_iter().map(|m| self.update(m)).collect();
                return Task::batch(tasks);
            }
            Message::Rename => {
                let part_selected = ctx.mode == Mode::Build && matches!(ctx.selection, Selection::Part(_));
                let message = if part_selected { Message::Inspector(inspector::Message::StartRename) } else { Message::Chrome(chrome::Message::BeginRename) };
                return self.update(message);
            }
            Message::RunSelected if ctx.mode != Mode::Simulate => return Task::none(),
            // Running never changes the screen: the flights fly in the background and Simulate shows them when it is opened.
            Message::Run | Message::RunSelected | Message::RunPerConfiguration => {
                self.chrome.dismiss();
                let message = match message {
                    Message::Run => simulate::Message::RunAll,
                    Message::RunSelected => simulate::Message::Run,
                    _ => simulate::Message::PerConfiguration,
                };
                return self.simulate.update(message, ctx).map(lift(Message::Simulate));
            }
            Message::DismissRun => ctx.dismiss_run(),
            Message::OpenRun => {
                if let Some(report) = ctx.run_toast_report() {
                    self.simulate.reveal_run(report);
                }
                return self.route(Message::Mode(Mode::Simulate));
            }
            Message::PartsBin(m) => return self.parts_bin.update(m, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin)),
            Message::Viewport(viewport::Message::ToggleSidePanes) if ctx.mode == Mode::Build && !ctx.doc.dragging() => {
                self.layout.toggle_sides();
                carry.over_bin = false;
                carry.over_shelf = false;
            }
            Message::Viewport(m) => return self.viewport.update(m, &mut BuildCtx::new(ctx, carry)).map(lift(Message::Viewport)),
            Message::Lanes(m) => return self.lanes.update(m, &mut BuildCtx::new(ctx, carry)).map(lift(Message::Lanes)),
            Message::Inspector(m) => {
                // A committed edit (not every tick of a scrub) flashes the part it changed.
                let (scrub, commit) = (matches!(m, inspector::Message::Edit(_, _, true)), matches!(m, inspector::Message::Edit(_, _, false)));
                let revision = ctx.doc.revision();
                let task = self.inspector.update(m, &mut BuildCtx::new(ctx, carry)).map(lift(Message::Inspector));
                if commit || (!scrub && ctx.doc.revision() != revision) {
                    if let Some(id) = ctx.selection.part() {
                        ctx.flash_part(id);
                    }
                }
                return task;
            }
            Message::Simulate(m) => return self.simulate.update(m, ctx).map(lift(Message::Simulate)),
            #[cfg(feature = "parts")]
            Message::Parts(m) => return self.parts.update(m, ctx).map(lift(Message::Parts)),
            Message::Analyze(m) => {
                if let bowshock_analyze::analyze::Message::Select(a) = m {
                    self.active_analysis = a;
                }
                return self.analyze.update(m, ctx).map(lift(Message::Analyze));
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
                return task;
            }
            Message::Export(m) => return self.export.update(m, ctx).map(lift(Message::Export)),
            Message::Print(m) => return self.print.update(m, ctx).map(lift(Message::Print)),
            Message::Prefs(m) => {
                // The window takes the screen: a part in hand goes back first. So does one when the way parts are placed changes, so
                // that one gesture never ends under the other's rules.
                if matches!(m, prefs::Message::Show | prefs::Message::Open(_)) || matches!(m, prefs::Message::Placing(click) if click != ctx.click_to_place) {
                    drag::cancel(&mut BuildCtx::new(ctx, carry));
                }
                // A new default takes effect at once, as well as at the next start.
                if let prefs::Message::Placement(p) = m {
                    (carry.symmetry, carry.angle_snap) = (p.symmetry, p.angle_snap);
                }
                return self.prefs.update(m, ctx).map(lift(Message::Prefs));
            }
            Message::Welcome(m) => {
                let start = matches!(m, prefs::welcome::Message::Start(_));
                if let prefs::welcome::Message::StartView(view) = m {
                    self.viewport.start_as(view);
                }
                let task = self.welcome.update(m, ctx).map(lift(Message::Welcome));
                // The update check waits for the welcome's answer.
                if start && ctx.check_updates && ctx.env.update_url.is_some() {
                    return Task::batch([task, Task::done(Message::Prefs(prefs::Message::CheckUpdates))]);
                }
                return task;
            }
            Message::GroundTests(m) => {
                if matches!(m, ground_tests::Message::Show | ground_tests::Message::Reveal(_)) {
                    if ctx.doc.rocket().charge_parts().is_empty() {
                        log::info!(target: "bowshock::ui", "ground_tests blocked: no ejection charges on rocket");
                        return Task::none();
                    }
                    // The window takes the screen: a part in hand goes back first.
                    drag::cancel(&mut BuildCtx::new(ctx, carry));
                }
                return self.ground_tests.update(m, ctx).map(lift(Message::GroundTests));
            }
            Message::MotorsFetched(ticket, results) => motor_fetch::apply(ctx, ticket, results),
            Message::Request(_) => unreachable!("requests are routed as their message first"),
        }
        Task::none()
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

/// Every part id in `rocket`: axial parts first, then radial, then internal.
/// A screen's task output as the app's message: its own message wrapped by `wrap`, a request as [`Message::Request`].
pub(super) fn lift<M>(wrap: fn(M) -> Message) -> impl Fn(Action<M>) -> Message {
    move |a| match a {
        Action::Own(m) => wrap(m),
        Action::Request(r) => Message::Request(r),
    }
}

/// The app message a Build pane's message stands for.
pub(super) fn build_message(m: bowshock_build::build::Message) -> Message {
    use bowshock_build::build::Message as Build;
    match m {
        Build::PartsBin(m) => Message::PartsBin(m),
        Build::Viewport(m) => Message::Viewport(m),
        Build::Lanes(m) => Message::Lanes(m),
        Build::Inspector(m) => Message::Inspector(m),
        Build::Resized(e) => Message::Resized(e),
    }
}

/// The app message a screen's request stands for: exactly what the screen sent before it named requests.
pub(super) fn request_message(r: Request) -> Message {
    match r {
        Request::Mode(mode) => Message::Mode(mode),
        Request::Undo => Message::Undo,
        Request::Copy => Message::Copy,
        Request::Paste => Message::Paste,
        Request::Delete => Message::Delete,
        Request::Ungroup => Message::Ungroup,
        Request::New => Message::New,
        Request::RunSelected => Message::RunSelected,
        Request::RunPerConfiguration => Message::RunPerConfiguration,
        Request::DismissRun => Message::DismissRun,
        Request::OpenRun => Message::OpenRun,
        Request::OpenPartMenu(id) => Message::OpenPartMenu(id),
        Request::ShowAnalysis(a) => Message::Analyze(bowshock_analyze::analyze::Message::Select(a)),
        Request::InspectorFocus(target) => Message::Inspector(inspector::Message::Reveal(target)),
        Request::InspectorRevealMotor => Message::Inspector(inspector::Message::RevealMotor),
        Request::GroundTestsShow => Message::GroundTests(ground_tests::Message::Show),
        Request::GroundTestsReveal(id) => Message::GroundTests(ground_tests::Message::Reveal(id)),
        Request::ViewportTravel(along) => Message::Viewport(viewport::Message::Travel(along)),
        Request::ViewportFocus(id) => Message::Viewport(viewport::Message::Focus(id)),
        Request::ChromeEditConfig(id, mount) => Message::Chrome(chrome::Message::EditMount(id, mount)),
        Request::ChromeToggleConfigMenu => Message::Chrome(chrome::Message::ToggleConfigMenu),
        Request::ChromeSelectIssue(part, dim) => Message::Chrome(chrome::Message::SelectIssue(part, dim)),
        Request::PrefsOpen(section) => Message::Prefs(prefs::Message::Open(section)),
        Request::PrefsShow => Message::Prefs(prefs::Message::Show),
        Request::ScaleOpenWhole => Message::Scale(scale::Message::OpenWhole),
        Request::ExportModel => Message::Export(export::Message::Open),
        Request::ExportOrk => Message::ExportOrk,
        Request::ExportCdx1 => Message::ExportCdx1,
        Request::PrintOpen => Message::Print(print::Message::Open),
        Request::PrintSelection => Message::Print(print::Message::OpenSelection),
        // analyze/ (add here)

        // build/, viewport/, export/ (add here)

        // simulate/ (add here)

        // chrome/, prefs/, print/ (add here)
        Request::Redo => Message::Redo,
        Request::Run => Message::Run,
        Request::Open => Message::Open,
        Request::OpenExample(id) => Message::OpenExample(id),
        Request::Save => Message::Save,
        Request::SaveAs => Message::SaveAs,
        Request::ImportOrk => Message::ImportOrk,
        Request::ImportPick => Message::Import(import::Message::Pick),
        Request::OpenRecent(path) => Message::OpenRecent(path),
        Request::Rename => Message::Rename,
        Request::Group => Message::Group,
        Request::Menu(menu) => Message::Menu(menu),
        // Exactly what the OS's close button sends, so the unsaved-changes guard and the modals treat both alike.
        Request::Window(bowshock_app_core::WindowRequest::Close) => Message::CloseRequested,
        Request::Window(request) => Message::Window(request),
        Request::ReportBug => Message::ReportBug,
        Request::InstallUpdate => Message::InstallUpdate,
    }
}

pub(super) fn part_ids(rocket: &bowshock_model::Rocket) -> Vec<PartId> {
    rocket.parts().iter().map(|p| p.id).chain(rocket.radials().iter().map(|p| p.id)).chain(rocket.internals().iter().map(|p| p.id)).collect()
}

/// Logs a document reset/load when `load_ticket` advanced.
fn log_doc_loaded(ctx: &Ctx, prev_ticket: u64, kind: &str) {
    if ctx.load_ticket != prev_ticket {
        let rocket = ctx.doc.rocket();
        let parts = rocket.parts().len() + rocket.radials().len() + rocket.internals().len();
        let config = rocket.active_configuration().display_name();
        log::info!(target: "bowshock::app", "doc={kind} title=\"{}\" parts={parts} config=\"{config}\"", ctx.doc.title());
    }
}

/// Human-readable sub-screen detail (active Analyze tab, selected part, active flight, or Ground tests).
pub(super) fn screen_detail_of(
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
