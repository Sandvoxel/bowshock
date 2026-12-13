//! Message routing: the modal overlays' interception, the dispatch of every [`Message`] to its area, and the key map.

use bowshock_model::PartId;
use iced::{keyboard, Task};

use super::message::{pick_intercept, shortcut};
use crate::app::{
    bug_report, diagnostics, files, import, motor_fetch, overlay, part_menu, scale, wizard, Action, App, KeyPress, Message, Mode, Pending, Request, Selection,
};
use bowshock_build::build::inspector::{self, ground_tests};
use bowshock_build::build::parts_bin;
use bowshock_build::build::BuildCtx;
use bowshock_build::export;
use bowshock_build::viewport;
use bowshock_build::{assembly, drag};
use bowshock_chrome::{chrome, prefs, print};
use bowshock_simulate::simulate;

impl App {
    /// The modal overlays (unsaved changes, export, print, scale) take everything: Escape cancels, Enter confirms, only the clock, cursor, layout,
    /// viewport size reports and the dialogs' own answers get through. `true` when `message` is blocked.
    pub(super) fn intercept_modals(&self, message: &mut Message) -> bool {
        use keyboard::key::Named;
        let enter = matches!(message, Message::Key(KeyPress { key: keyboard::Key::Named(Named::Enter), modifiers, .. }) if modifiers.is_empty());
        let uncaptured_enter = matches!(
            message,
            Message::Key(KeyPress { key: keyboard::Key::Named(Named::Enter), modifiers, captured: false }) if modifiers.is_empty()
        );
        if self.welcome.is_open() {
            match message {
                Message::Cancel => *message = Message::Welcome(prefs::welcome::Message::Start(prefs::welcome::Start::Blank)),
                Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::Welcome(_)
                | Message::MotorsFetched(..)
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing) => {}
                _ => return true,
            }
        }
        if self.ctx.unsaved.is_some() {
            match message {
                Message::Cancel => *message = Message::UnsavedCancel,
                _ if enter => *message = Message::UnsavedSave,
                Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::UnsavedSave
                | Message::UnsavedDiscard
                | Message::UnsavedCancel
                | Message::SavePath(_)
                | Message::OpenPath(_)
                | Message::Chrome(chrome::Message::Nothing) => {}
                _ => return true,
            }
        }
        if self.export.is_open() || self.print.is_open() {
            let printing = self.print.is_open();
            match message {
                Message::Cancel => *message = if printing { Message::Print(print::Message::Close) } else { Message::Export(export::Message::Close) },
                _ if enter => *message = if printing { Message::Print(print::Message::Save) } else { Message::Export(export::Message::Save) },
                Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::Export(_)
                | Message::Print(_)
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing) => {}
                _ => return true,
            }
        }
        if self.prefs.is_open() {
            match message {
                Message::Cancel => {
                    *message = Message::Prefs(if self.prefs.searching() { prefs::Message::ClearSearch } else { prefs::Message::Close })
                }
                Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::Prefs(_)
                // Results of work that was already running (a solve, a flight) still arrive; the scrim keeps clicks from the page.
                | Message::Analyze(_)
                | Message::Simulate(_)
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing) => {}
                #[cfg(feature = "parts")]
                Message::Parts(_) => {}
                _ => return true,
            }
        }
        if self.ground_tests.is_open() {
            match message {
                Message::Cancel => *message = Message::GroundTests(ground_tests::Message::Close),
                // Undo and Redo work with the window open: the log is the document's.
                Message::Undo
                | Message::Redo
                | Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::GroundTests(_)
                | Message::Analyze(_)
                | Message::Simulate(_)
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing) => {}
                #[cfg(feature = "parts")]
                Message::Parts(_) => {}
                _ => return true,
            }
        }
        if self.chrome.picker_open() {
            // The motor chooser takes the screen: Escape cancels it, the keys are its own, and only the clock, the cursor, news from
            // work already running and the chooser's own messages get through.
            match message {
                Message::Cancel => *message = Message::Chrome(chrome::Message::Picker(chrome::config_picker::Message::Cancel)),
                Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::Focused
                | Message::Analyze(_)
                | Message::Simulate(_)
                | Message::MotorsFetched(..)
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing | chrome::Message::Picker(_) | chrome::Message::MotorFiles(_)) => {}
                #[cfg(feature = "parts")]
                Message::Parts(_) => {}
                _ => return true,
            }
        }
        if self.ctx.import.is_some() {
            match message {
                Message::Cancel => *message = Message::Import(import::Message::Close),
                Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::Import(_)
                | Message::Focused
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing) => {}
                _ => return true,
            }
        }
        if self.ctx.scale.is_some() {
            match message {
                Message::Cancel => *message = Message::Scale(scale::Message::Close),
                _ if enter => *message = Message::Scale(scale::Message::Apply),
                Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::Scale(_)
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing) => {}
                _ => return true,
            }
        }
        if self.wizard.is_open() {
            match message {
                Message::Cancel => *message = Message::Wizard(wizard::Message::Close),
                _ if uncaptured_enter => *message = Message::Wizard(wizard::Message::Create),
                Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::Wizard(_)
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing) => {}
                _ => return true,
            }
        }
        if self.bug_report.is_open() {
            match message {
                Message::Cancel => *message = Message::BugReport(bug_report::Message::Close),
                Message::Frame(_)
                | Message::Cursor(_)
                | Message::Resized(_)
                | Message::Released
                | Message::Key(_)
                | Message::BugReport(_)
                | Message::Viewport(viewport::Message::Fit(_) | viewport::Message::Resized(_))
                | Message::Chrome(chrome::Message::Nothing) => {}
                _ => return true,
            }
        }
        false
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
                    | Message::Released
                    | Message::Focused
                    | Message::PartsBin(
                        parts_bin::Message::Hover(_)
                            | parts_bin::Message::RowHover(_)
                            | parts_bin::Message::ShelfHover(_)
                            | parts_bin::Message::TileEnter(_)
                            | parts_bin::Message::TileLeave(_)
                            | parts_bin::Message::LibraryTileEnter(_)
                            | parts_bin::Message::LibraryTileLeave(_)
                    )
            );
        if !passive && !matches!(message, Message::OpenPartMenu(_) | Message::PartMenu(_) | Message::Chrome(chrome::Message::Nothing)) {
            self.ctx.part_menu = None;
        }
        // Folding a File-menu group out keeps the menu open.
        if !passive && !matches!(message, Message::Menu(_) | Message::Chrome(chrome::Message::Nothing | chrome::Message::ToggleGroup(_))) {
            self.ctx.menu = None;
        }
        // A part held with no button down (click to place) is out of the rocket: a command that reads or replaces the document
        // puts it back first, so a save never leaves it out.
        if matches!(
            message,
            Message::Save
                | Message::SaveAs
                | Message::New
                | Message::NewWizard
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
                ctx.mode = mode;
                let mode_name = format!("{mode:?}");
                diagnostics::set_context(&mode_name);
                diagnostics::log(diagnostics::Level::Info, "app", format!("Mode switched to {mode_name}"));
                // A notice belongs to the screen that raised it.
                ctx.notice = None;
                // The viewport, the lanes and the bin only exist in Build: a part in hand goes back when it is left.
                if mode != Mode::Build {
                    drag::cancel(&mut BuildCtx::new(ctx, carry));
                    ctx.over_bin = false;
                    ctx.over_shelf = false;
                }
                // Simulate shows the results itself.
                if mode == Mode::Simulate {
                    ctx.run = None;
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
                ctx.refresh_over();
                return self.parts_bin.update(parts_bin::Message::CursorMoved, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin));
            }
            Message::Released => {
                let task = self.parts_bin.update(parts_bin::Message::Released, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin));
                // A release no overlay took: over the shelf it is saved, over the rest of the bin it is the bin drop, anywhere else it
                // ends the carry (drag and drop); a part held by click to place stays in hand.
                ctx.refresh_over();
                let over = drag::over_bin_or_shelf(ctx).unwrap_or(drag::Over::Elsewhere);
                drag::end_carry(&mut BuildCtx::new(ctx, carry), drag::Gesture::Release, over);
                ctx.doc.seal();
                return task;
            }
            Message::Cancel => {
                ctx.scale = None;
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
            Message::Delete => {}
            Message::Group if ctx.mode == Mode::Build => assembly::group_selection(&mut BuildCtx::new(ctx, carry)),
            Message::Ungroup if ctx.mode == Mode::Build => assembly::ungroup_selection(&mut BuildCtx::new(ctx, carry)),
            Message::Group | Message::Ungroup => {}
            Message::Import(m) => return import::update(ctx, m),
            Message::Focused => {
                ctx.library.refresh();
            }
            Message::Undo => {
                let shift = ctx.doc.undo_shift();
                if let Some(label) = ctx.doc.undo() {
                    self.viewport.shift_axis(-shift);
                    ctx.notify(format!("Undid {}", label.to_lowercase()));
                    self.ground_tests.sync(ctx.doc.rocket());
                }
            }
            Message::Redo => {
                let shift = ctx.doc.redo_shift();
                if let Some(label) = ctx.doc.redo() {
                    self.viewport.shift_axis(shift);
                    ctx.notify(format!("Redid {}", label.to_lowercase()));
                    self.ground_tests.sync(ctx.doc.rocket());
                }
            }
            Message::New => {
                if files::guard(ctx, Pending::New) {
                    files::new(&mut BuildCtx::new(ctx, carry));
                }
            }
            Message::NewWizard => {
                if files::guard(ctx, Pending::NewWizard) {
                    self.wizard.open();
                }
            }
            Message::Wizard(m) => return self.wizard.update(m, &mut BuildCtx::new(ctx, carry)),
            Message::ReportBug => return self.bug_report.update(bug_report::Message::Open, ctx),
            Message::BugReport(m) => return self.bug_report.update(m, ctx),
            Message::Open => {
                if files::guard(ctx, Pending::Open) {
                    return files::pick_open();
                }
            }
            Message::OpenPath(path) => {
                if let Some(path) = path {
                    files::open(&mut BuildCtx::new(ctx, carry), &path);
                }
            }
            Message::Save => return files::save(ctx),
            Message::SaveAs if ctx.assembly_doc.is_some() => files::save_assembly_as(ctx),
            Message::SaveAs => return files::pick_save(ctx),
            Message::SavePath(path) => return files::saved_as(&mut BuildCtx::new(ctx, carry), path),
            Message::Example => {
                if files::guard(ctx, Pending::Example) {
                    files::example(&mut BuildCtx::new(ctx, carry));
                }
            }
            Message::OpenExample(id) => {
                if files::guard(ctx, Pending::OpenExample(id)) {
                    files::open_example(&mut BuildCtx::new(ctx, carry), id);
                }
            }
            Message::Menu(menu) => {
                self.chrome.dismiss();
                ctx.menu = menu;
                ctx.menu_group = None;
            }
            Message::ImportOrk => {
                if files::guard(ctx, Pending::Import) {
                    return files::pick_import();
                }
            }
            Message::ExportOrk => return files::export_ork(ctx),
            Message::ExportedOrk(result) => match result {
                Ok(Some((path, warnings))) => ctx.notify(bowshock_app_core::ork_export::notice(&path, &warnings)),
                Ok(None) => {}
                Err(e) => {
                    diagnostics::log(diagnostics::Level::Error, "files", format!("Export failed: {e}"));
                    ctx.notify(format!("Export failed: {e}"));
                }
            },
            Message::OpenRecent(path) | Message::OpenDropped(path) => {
                if files::guard(ctx, Pending::Recent(path.clone())) {
                    files::open(&mut BuildCtx::new(ctx, carry), &path);
                }
            }
            Message::UnsavedSave => {
                if let Some(what) = ctx.unsaved.take() {
                    return files::save_then(&mut BuildCtx::new(ctx, carry), what);
                }
            }
            Message::UnsavedDiscard => {
                if let Some(what) = ctx.unsaved.take() {
                    return files::proceed(&mut BuildCtx::new(ctx, carry), what);
                }
            }
            Message::UnsavedCancel => ctx.unsaved = None,
            Message::CloseRequested => {
                if files::guard(ctx, Pending::Exit) {
                    diagnostics::log(diagnostics::Level::Info, "app", "Exiting");
                    ctx.recovery.shutdown();
                    return iced::exit();
                }
            }
            Message::OpenPartMenu(part) => {
                // The stand-in host of an assembly document has no menu: nothing can be done to it.
                if ctx.mode == Mode::Build && ctx.doc.rocket().stand_in() != Some(part) {
                    ctx.part_menu = ctx.cursor.map(|at| overlay::PartMenuOpen { part, at });
                }
            }
            Message::Scale(m) => return scale::update(ctx, m),
            Message::PartMenu(action) => {
                let Some(open) = ctx.part_menu.take() else { return Task::none() };
                let tasks: Vec<Task<Message>> = part_menu::messages(ctx, open.part, action).into_iter().map(|m| self.update(m)).collect();
                return Task::batch(tasks);
            }
            Message::Rename => {
                let part_selected = ctx.mode == Mode::Build && matches!(ctx.selection, Selection::Part(_));
                let message = if part_selected { Message::Inspector(inspector::Message::StartRename) } else { Message::Chrome(chrome::Message::BeginRename) };
                return self.update(message);
            }
            Message::Run | Message::RunSelected | Message::RunPerConfiguration if ctx.assembly_doc.is_some() => ctx.notify(crate::app::document::NO_FLIGHTS),
            // Running never changes the screen: the flights fly in the background and Simulate shows them when it is opened.
            Message::Run => {
                self.chrome.dismiss();
                return self.simulate.update(simulate::Message::RunAll, ctx).map(lift(Message::Simulate));
            }
            Message::DismissRun => ctx.run = None,
            Message::RunSelected => {
                self.chrome.dismiss();
                return self.simulate.update(simulate::Message::Run, ctx).map(lift(Message::Simulate));
            }
            Message::RunPerConfiguration => {
                self.chrome.dismiss();
                return self.simulate.update(simulate::Message::PerConfiguration, ctx).map(lift(Message::Simulate));
            }
            Message::PartsBin(m) => return self.parts_bin.update(m, &mut BuildCtx::new(ctx, carry)).map(lift(Message::PartsBin)),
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
            Message::Analyze(m) => return self.analyze.update(m, ctx).map(lift(Message::Analyze)),
            Message::Chrome(m) => return self.chrome.update(m, ctx).map(lift(Message::Chrome)),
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
                if matches!(m, ground_tests::Message::Show) {
                    if ctx.doc.rocket().charge_parts().is_empty() {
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
        if let Some(message) = shortcut(&press) {
            return self.route(message);
        }
        // The motor chooser's keys: typing is its search, the arrows move its highlight, Enter uses it, P pins it.
        if self.chrome.picker_open() {
            let key = chrome::config_picker::Message::Key(press.key.clone(), press.modifiers, press.captured);
            return self.route(Message::Chrome(chrome::Message::Picker(key)));
        }
        // Typing in Preferences is not a shortcut of the screen behind it.
        if self.prefs.is_open() || self.ground_tests.is_open() || self.welcome.is_open() || self.wizard.is_open() || self.bug_report.is_open() {
            return Task::none();
        }
        if press.captured {
            return Task::none();
        }
        // Tab folds both side columns away for a full-screen viewport (and brings them back).
        if press.key == keyboard::Key::Named(keyboard::key::Named::Tab) && press.modifiers.is_empty() && self.ctx.mode == Mode::Build {
            self.layout.toggle_sides();
            self.ctx.over_bin = false;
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
        Request::Delete => Message::Delete,
        Request::Ungroup => Message::Ungroup,
        Request::New => Message::New,
        Request::NewWizard => Message::NewWizard,
        Request::RunSelected => Message::RunSelected,
        Request::RunPerConfiguration => Message::RunPerConfiguration,
        Request::DismissRun => Message::DismissRun,
        Request::OpenPartMenu(id) => Message::OpenPartMenu(id),
        Request::ShowAnalysis(a) => Message::Analyze(bowshock_analyze::analyze::Message::Select(a)),
        Request::InspectorFocus(dim) => Message::Inspector(inspector::Message::Focus(dim)),
        Request::InspectorRevealMotor => Message::Inspector(inspector::Message::RevealMotor),
        Request::GroundTestsShow => Message::GroundTests(ground_tests::Message::Show),
        Request::ViewportTravel(along) => Message::Viewport(viewport::Message::Travel(along)),
        Request::ViewportFocus(id) => Message::Viewport(viewport::Message::Focus(id)),
        Request::ChromeEditConfig(id) => Message::Chrome(chrome::Message::EditConfig(id)),
        Request::ChromeToggleConfigMenu => Message::Chrome(chrome::Message::ToggleConfigMenu),
        Request::ChromeSelectIssue(part, dim) => Message::Chrome(chrome::Message::SelectIssue(part, dim)),
        Request::PrefsOpen(section) => Message::Prefs(prefs::Message::Open(section)),
        Request::PrefsShow => Message::Prefs(prefs::Message::Show),
        Request::ScaleOpenWhole => Message::Scale(scale::Message::OpenWhole),
        Request::ExportModel => Message::Export(export::Message::Open),
        Request::ExportOrk => Message::ExportOrk,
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
        Request::ReportBug => Message::ReportBug,
    }
}

pub(super) fn part_ids(rocket: &bowshock_model::Rocket) -> Vec<PartId> {
    rocket.parts().iter().map(|p| p.id).chain(rocket.radials().iter().map(|p| p.id)).chain(rocket.internals().iter().map(|p| p.id)).collect()
}
