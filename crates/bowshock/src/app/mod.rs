//! The application: one [`App`] holding the shared context ([`Ctx`]) and one state per area, one top-level [`Message`] that wraps
//! each area's own, and the routing between them. See `ARCHITECTURE.md` next to `main.rs` for the contract every module follows.

pub mod bug_report;
#[cfg(test)]
mod examples_build;
mod files;
pub mod import;
mod message;
mod motor_fetch;
pub mod overlay;
pub mod part_menu;
mod route;
pub mod scale;
#[cfg(test)]
mod tests;

pub use bowshock_app_core::{diagnostics, dialogs, document, env, flash, library, menu, physics, recent, request, settings, worker};
pub use bowshock_app_core::{Action, Ctx, Mode, Request, Selection};
pub use message::{KeyPress, Message};

/// A file command held back by the "Save changes?" modal until the user answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    /// File > New.
    New,
    /// Open (the file dialog comes after the answer).
    Open,
    /// Open the built-in example.
    Example,
    /// Open the example with this id (File > EXAMPLES).
    OpenExample(&'static str),
    /// Import an OpenRocket design (the file dialog comes after the answer).
    Import,
    /// Open recent file (the path is already known).
    Recent(std::path::PathBuf),
    /// Quit the application (the window was asked to close).
    Exit,
}

use bowshock_model::PartId;
use iced::widget::{column, mouse_area};
use iced::{keyboard, mouse, Element, Task, Theme, Widget};

use bowshock_analyze::analyze;
use bowshock_build::build::{self, inspector, lanes, parts_bin, BuildCtx, BuildRef};
use bowshock_build::drag;
use bowshock_build::export;
use bowshock_build::viewport;
use bowshock_chrome::chrome;
use bowshock_chrome::{prefs, print};
#[cfg(feature = "parts")]
use bowshock_parts_ui::parts;
use bowshock_simulate::simulate;
use bowshock_ui::theme;
use route::part_ids;

/// The application state.
pub struct App {
    ctx: Ctx,
    /// The parts in hand, which only the Build screen reads (it gets them with `ctx` as a [`build::BuildCtx`]).
    drag: drag::Drags,
    layout: build::Layout,
    /// The ids in the rocket while the drag in progress carries its part, and the rocket as it was when the drag began (see
    /// [`App::track_drop`]).
    drag_start: Option<(Vec<PartId>, bowshock_model::Rocket)>,
    parts_bin: parts_bin::State,
    viewport: viewport::View,
    lanes: lanes::State,
    inspector: inspector::State,
    simulate: simulate::State,
    /// The Parts screen.
    #[cfg(feature = "parts")]
    parts: parts::State,
    analyze: analyze::State,
    chrome: chrome::State,
    /// The 3D model and image export dialogs.
    export: export::State,
    /// The print / PDF dialog.
    print: print::State,
    /// The Preferences window.
    prefs: prefs::State,
    /// The first-launch welcome.
    welcome: prefs::welcome::State,
    /// The in-app Bug Report modal and startup crash notice.
    bug_report: bug_report::BugReportModal,
    /// The Ground tests window.
    ground_tests: inspector::ground_tests::State,
    /// The document's revision and dirty flag the crash recovery file was last brought up to date for (see [`App::after_update`]).
    recovery_seen: Option<(u64, bool)>,
    /// The crash-recovery file of the open document and the local undo history of saved ones.
    recovery: bowshock_app_core::recovery::Recovery,
    /// The document load ticket last seen by [`App::after_update`] (a higher `ctx.load_ticket` means the document was replaced).
    seen_load_ticket: u64,
    /// A document was just opened or imported: the next update looks for the motors it is missing.
    fetch_wanted: bool,
    /// The Scale overlay, if open.
    scale: Option<overlay::ScaleDialog>,
    /// The File > Import assemblies… window, while it is open.
    import: Option<overlay::ImportDialog>,
    /// The part context menu (right-click on a part), if open.
    part_menu: Option<overlay::PartMenuOpen>,
    /// A file command that would discard unsaved changes, waiting on the "Save changes?" modal (open while this is set).
    unsaved: Option<Pending>,
    /// The same command while the Save As dialog the modal's Save opened is up; cancelling the dialog abandons it.
    saving_for: Option<Pending>,
    /// The active Analyze screen tab, for diagnostic context and bug reports.
    active_analysis: bowshock_app_core::aero::Analysis,
    /// Last context string sent to [`diagnostics::set_context`].
    diag_context: String,
}

impl App {
    /// An empty document, Build mode.
    #[cfg(test)]
    pub fn new() -> Self {
        App::with_env(env::Env::for_tests())
    }

    /// An empty document over the assemblies library in `dir` (tests: the library lives in a scratch folder).
    #[cfg(test)]
    pub fn with_library(dir: std::path::PathBuf) -> Self {
        App::with_env(env::Env { assemblies_dir: Some(dir), ..env::Env::for_tests() })
    }

    /// The app over `env`, with nothing loaded.
    pub fn with_env(env: env::Env) -> Self {
        let recovery = bowshock_app_core::recovery::Recovery::new(env.recovery_dir.clone(), env.history_dir.clone());
        App {
            parts_bin: parts_bin::State::from_env(&env),
            analyze: analyze::State::from_env(&env),
            ctx: Ctx::with_env(env),
            drag: drag::Drags::default(),
            layout: build::Layout::new(),
            drag_start: None,
            viewport: viewport::View::new(),
            lanes: lanes::State::new(),
            inspector: inspector::State::new(),
            simulate: simulate::State::new(),
            #[cfg(feature = "parts")]
            parts: parts::State::new(),
            chrome: chrome::State::new(),
            export: export::State::new(),
            print: print::State::new(),
            prefs: prefs::State::new(),
            welcome: prefs::welcome::State::new(false),
            bug_report: bug_report::BugReportModal::new(),
            ground_tests: inspector::ground_tests::State::new(),
            recovery_seen: None,
            recovery,
            seen_load_ticket: 0,
            fetch_wanted: false,
            scale: None,
            import: None,
            part_menu: None,
            unsaved: None,
            saving_for: None,
            active_analysis: bowshock_app_core::aero::Analysis::Aerodynamics,
            diag_context: String::new(),
        }
    }

    /// The app with the built-in example rocket loaded (tests; the binary starts through [`App::launch`]).
    #[cfg(test)]
    pub fn with_example() -> Self {
        App::launch(true, true)
    }

    /// The app as the binary starts it: empty, or with the built-in example when `example`. `BOWSHOCK_OPEN=<file>` opens that document (a `.bowshock`
    /// or an imported `.ork`) instead, so a drive script can start from a given rocket.
    pub fn launch(example: bool, animate: bool) -> Self {
        let env = if cfg!(test) { env::Env { animate, ..env::Env::for_tests() } } else { env::Env::from_process(animate) };
        App::launch_in(env, example)
    }

    /// [`launch`](Self::launch) over a given `env` (tests that need a recovery folder).
    pub(crate) fn launch_in(env: env::Env, example: bool) -> Self {
        let mut app = App::with_env(env);
        if example {
            app.fetch_wanted = files::example(&mut BuildCtx::new(&mut app.ctx, &mut app.drag));
        }
        if let Some(path) = app.ctx.env.open_path.clone() {
            app.fetch_wanted |= files::open(&mut BuildCtx::new(&mut app.ctx, &mut app.drag), &path);
        }
        app.ctx.recent = recent::Recent::load(app.ctx.env.recent_file.clone());
        // Unit choices are the user's, kept across documents and runs. Unit tests start from the defaults, never the real file.
        app.ctx.settings_file = app.ctx.env.settings_file.clone();
        let settings = settings::Settings::load(app.ctx.settings_file.as_deref());
        app.ctx.apply_settings(settings);
        app.viewport.start_as(app.ctx.settings.start_view);
        (app.drag.symmetry, app.drag.angle_snap) = (app.ctx.settings.placement.symmetry, app.ctx.settings.placement.angle_snap);
        // A first launch welcomes only on a plain start: one that opens a file or the example leaves it for the next.
        let welcome = match app.ctx.env.welcome {
            env::Welcome::Forced => true,
            env::Welcome::FirstLaunch => !example && app.ctx.env.open_path.is_none(),
            env::Welcome::Never => false,
        };
        app.welcome = prefs::welcome::State::new(welcome);
        if let Some(dir) = app.ctx.env.history_dir.clone() {
            bowshock_app_core::history::prune(&dir, bowshock_app_core::history::KEEP);
        }
        app.recover(example);
        diagnostics::set_context("Build");
        if let Some(dir) = app.ctx.env.log_dir.as_deref() {
            if let Some(crash) = diagnostics::latest_unseen_crash(dir) {
                diagnostics::log(diagnostics::Level::Warn, "app", format!("Detected unseen crash {}", crash.file_name));
                app.bug_report.set_pending_crash(crash);
            }
        }
        app.after_update();
        // A headless `drive` run delivers no key subscription events, so `BOWSHOCK_DRIVE_TAB=1` presses Tab once at start-up.
        if app.ctx.env.drive_tab {
            app.layout.toggle_sides();
        }
        app
    }

    /// Silently restores the unsaved work of windows that ended without quitting: the first into this window when it has nothing to open, the
    /// others in windows of their own. A window started on a recovery file leaves the rest to the window that started it.
    fn recover(&mut self, example: bool) {
        let Some(dir) = self.ctx.env.recovery_dir.clone() else { return };
        let opening = self.ctx.env.open_path.clone();
        if opening.as_ref().is_some_and(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case(bowshock_app_core::recovery::EXTENSION))) {
            return;
        }
        let mut orphans = bowshock_app_core::recovery::orphans(&dir).into_iter();
        if opening.is_none() && !example {
            if let Some(first) = orphans.next() {
                self.fetch_wanted |= files::restore(&mut BuildCtx::new(&mut self.ctx, &mut self.drag), &first);
            }
        }
        for path in orphans {
            if let Err(e) = library::open_in_new_window(&path) {
                diagnostics::log(diagnostics::Level::Error, "recovery", format!("Could not recover {}: {e}", path.display()));
                self.ctx.notify(format!("Could not recover {}: {e}", path.display()));
            }
        }
    }

    /// [`launch`](Self::launch), the lookup of motors a start-up document lacks (see [`motor_fetch`]) and the check for a newer release when
    /// Preferences > About asks for it and the environment allows the network ([`Env::update_url`](bowshock_app_core::env::Env::update_url)).
    pub fn boot(example: bool, animate: bool) -> (Self, Task<Message>) {
        let mut app = App::launch(example, animate);
        let fetch = motor_fetch::start(&mut app.ctx, &mut app.fetch_wanted);
        // The welcome asks first: its answer starts the check (see `route`).
        let updates = if app.ctx.settings.check_updates && app.ctx.env.update_url.is_some() && !app.welcome.is_open() {
            Task::done(Message::Prefs(prefs::Message::CheckUpdates))
        } else {
            Task::none()
        };
        (app, Task::batch([fetch, updates]))
    }

    /// The shared context (tests and drive hooks).
    #[cfg(test)]
    pub fn ctx(&self) -> &Ctx {
        &self.ctx
    }

    /// The shared context, mutably (tests).
    #[cfg(test)]
    pub fn ctx_mut(&mut self) -> &mut Ctx {
        &mut self.ctx
    }
    /// The context and the carry state together, to change (tests).
    #[cfg(test)]
    pub fn build_ctx(&mut self) -> BuildCtx<'_> {
        BuildCtx::new(&mut self.ctx, &mut self.drag)
    }

    /// The context and the carry state together, to read (tests).
    #[cfg(test)]
    pub fn build_ref(&self) -> BuildRef<'_> {
        BuildRef { core: &self.ctx, drag: &self.drag }
    }

    /// The Preferences window's state (tests).
    #[cfg(test)]
    pub fn prefs(&self) -> &prefs::State {
        &self.prefs
    }
    /// The Ground tests window's state (tests).
    #[cfg(test)]
    pub fn ground_tests(&self) -> &inspector::ground_tests::State {
        &self.ground_tests
    }
    /// The Bug Report modal's state (tests).
    #[cfg(test)]
    pub fn bug_report(&self) -> &bug_report::BugReportModal {
        &self.bug_report
    }

    /// Station Lanes' state (tests).
    #[cfg(test)]
    pub fn lanes(&self) -> &lanes::State {
        &self.lanes
    }

    /// Brings derived state up to date after a test changed the context directly.
    #[cfg(test)]
    pub fn sync(&mut self) {
        self.after_update();
    }

    /// Handles `message`, then brings everything derived from the document up to date.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let before = self.ctx.physics.balance().copied();
        let pinned = self.pin();
        let task = self.route(message);
        self.ctx.clear_stale_notice();
        self.hold_still(pinned);
        let task = Task::batch([task, motor_fetch::start(&mut self.ctx, &mut self.fetch_wanted)]);
        self.track_drop();
        self.after_update();
        self.ctx.track_live(before, self.drag.active());
        drag::sync_shown(&mut BuildCtx::new(&mut self.ctx, &mut self.drag));
        // The Analyze screen starts its off-thread computations (and rebuilds its plots) after every message while it shows.
        if self.ctx.mode == Mode::Analyze {
            return Task::batch([task, self.analyze.refresh(&self.ctx).map(route::lift(Message::Analyze))]);
        }
        // The Simulate screen starts the satellite tiles and the 3D replay's rope and cloth simulations it lacks.
        if self.ctx.mode == Mode::Simulate {
            return Task::batch([task, self.simulate.refresh(&self.ctx).map(route::lift(Message::Simulate))]);
        }
        task
    }

    /// Where each axial part of the core is along the axis now, for [`hold_still`](Self::hold_still), and which document it is.
    fn pin(&self) -> (u64, Vec<(PartId, f64)>) {
        let rocket = self.ctx.doc.rocket();
        let stations = rocket.stations();
        (self.ctx.load_ticket, rocket.parts().iter().zip(stations).map(|(p, z)| (p.id, z)).collect())
    }

    /// Stations run from the tip, so a part added at the front moves every other part along the axis: the camera follows the first part of
    /// `pinned` still present, keeping the rest of the rocket in place on screen. Not across a new document.
    fn hold_still(&mut self, (ticket, pinned): (u64, Vec<(PartId, f64)>)) {
        if ticket != self.ctx.load_ticket {
            return;
        }
        let rocket = self.ctx.doc.rocket();
        let stations = rocket.stations();
        let now = |id: PartId| rocket.parts().iter().position(|p| p.id == id).map(|i| stations[i]);
        let Some(dz) = pinned.iter().find_map(|&(id, z)| now(id).map(|z2| z2 - z)) else { return };
        if dz.abs() > 1e-9 {
            self.viewport.shift_axis(dz as f32);
        }
    }

    /// Notices a drag ending in a drop: the part that is in the rocket now but was not while it was carried (a new part from
    /// the bin, or one that was picked up and put down) is the one to flash and settle.
    fn track_drop(&mut self) {
        let ctx = &mut self.ctx;
        if self.drag.active() {
            if self.drag_start.is_none() {
                self.drag_start = Some((part_ids(ctx.doc.rocket()), ctx.doc.drag_base().cloned().unwrap_or_else(|| ctx.doc.rocket().clone())));
            }
        } else if let Some((carried, base)) = self.drag_start.take() {
            // A cancelled drag puts the document back exactly as it was: nothing landed, nothing to flash.
            if ctx.doc.rocket() == &base {
                return;
            }
            let new: Vec<PartId> = part_ids(ctx.doc.rocket()).into_iter().filter(|id| !carried.contains(id)).collect();
            let pick = ctx.selection.part().filter(|id| new.contains(id)).or_else(|| new.first().copied());
            if let Some(id) = pick {
                ctx.flash_part(id);
            }
        }
    }

    /// Recomputes what depends on the document (physics, viewport mesh), applies requests made during the update, makes Station Lanes follow
    /// the camera and syncs the crash recovery file (written while unsaved changes exist, removed otherwise; not mid-drag).
    fn after_update(&mut self) {
        let ctx = &mut self.ctx;
        let live = ctx.doc.editing_live();
        ctx.physics.sync(ctx.doc.rocket(), ctx.doc.revision(), ctx.settings.units, live);
        let reloaded = self.seen_load_ticket != ctx.load_ticket;
        self.seen_load_ticket = ctx.load_ticket;
        if reloaded {
            self.part_menu = None;
            self.scale = None;
            ctx.physics.snap_gauge();
        }
        let seen = (ctx.doc.revision(), ctx.doc.is_dirty());
        if self.recovery_seen != Some(seen) && !ctx.doc.dragging() {
            self.recovery_seen = Some(seen);
            if ctx.doc.is_dirty() {
                self.recovery.update(&ctx.doc, ctx.assembly_doc.as_ref());
            } else {
                self.recovery.discard();
            }
        }
        ctx.sanitize_selection(self.drag.active());
        self.parts_bin.sync_shelf(BuildRef { core: &self.ctx, drag: &self.drag });
        self.simulate.sync(&self.ctx, reloaded);
        self.ctx.selected_flight = Some(self.simulate.selected_id());
        self.ctx.physics.set_sim_warnings(self.simulate.active_warnings(&self.ctx));
        self.viewport.track_free(&mut BuildCtx::new(&mut self.ctx, &mut self.drag));
        self.viewport.resnap(&mut BuildCtx::new(&mut self.ctx, &mut self.drag));
        self.viewport.sync(BuildRef { core: &self.ctx, drag: &self.drag });
        if std::mem::take(&mut self.ctx.camera_fit) {
            self.viewport.fit(self.ctx.env.animate);
        }
        self.lanes.follow(&self.viewport);
        self.sync_diagnostic_context();
    }

    fn sync_diagnostic_context(&mut self) {
        let mode = format!("{:?}", self.ctx.mode);
        let next = match route::screen_detail_of(&self.ctx, self.ground_tests.is_open(), self.active_analysis, &self.simulate) {
            Some(detail) => format!("{mode} · {detail}"),
            None => mode,
        };
        if self.diag_context != next {
            diagnostics::set_context(&next);
            self.diag_context = next;
        }
    }

    /// The theme for the window.
    pub fn theme(&self) -> Theme {
        if self.ctx.settings.dark {
            theme::dark()
        } else {
            theme::light()
        }
    }

    /// Global events (keys, the button release that ends a drag or click wherever it lands) and the frame clock.
    pub fn subscription(&self) -> iced::Subscription<Message> {
        // The window's root widget also sees releases the viewport and bin did not take, but not ones outside the window.
        let events = iced::event::listen_with(|event, status, _| {
            let ignored = status == iced::event::Status::Ignored;
            match event {
                iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                    Some(Message::Key(KeyPress { key, modifiers, captured: !ignored }))
                }
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if ignored => Some(Message::Released),
                // A right-click on a unit chip changes the units of every field; any message makes the view rebuild.
                iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => Some(Message::Chrome(chrome::Message::Nothing)),
                // Another window may have saved to the assemblies library meanwhile: it is looked at again.
                iced::Event::Window(iced::window::Event::Focused) => Some(Message::Focused),
                iced::Event::Window(iced::window::Event::FileDropped(path)) => Some(Message::OpenDropped(path)),
                _ => None,
            }
        });
        #[cfg(feature = "parts")]
        let parts_animating = self.parts.animating();
        #[cfg(not(feature = "parts"))]
        let parts_animating = false;
        let animating = self.viewport.animating()
            || parts_animating
            || self.ctx.animating()
            || self.simulate.animating()
            || self.analyze.animating()
            || self.chrome.animating()
            || self.export.animating()
            || self.print.animating();
        let frames = animating.then(|| iced::window::frames().map(Message::Frame));
        let closes = iced::window::close_requests().map(|_| Message::CloseRequested);
        // The own title bar's Maximize / Restore glyph and whether the edges resize follow the window's size.
        let resizes = chrome::OWN_TITLE_BAR.then(|| iced::window::resize_events().map(|_| Message::WindowResized));
        // Documents Finder opens with the app (macOS), the same way as one dropped on the window.
        let opened = cfg!(target_os = "macos").then(|| iced::Subscription::run(crate::platform::opened_files).map(Message::OpenDropped));
        iced::Subscription::batch([events, closes].into_iter().chain(frames).chain(opened).chain(resizes))
    }

    /// The whole window: top bar, the screen of the current mode, status strip, and the chrome's overlays.
    pub fn view(&self) -> Element<'_, Message> {
        let ctx = &self.ctx;
        let screen: Element<'_, Message> = match ctx.mode {
            Mode::Build => {
                let ctx = BuildRef { core: ctx, drag: &self.drag };
                build::view(&self.layout, &self.parts_bin, &self.viewport, &self.lanes, &self.inspector, ctx).map(route::build_message).boxed()
            }
            Mode::Simulate => self.simulate.view(ctx).map(Message::Simulate).boxed(),
            #[cfg(feature = "parts")]
            Mode::Parts => self.parts.view(ctx).map(Message::Parts).boxed(),
            Mode::Analyze => self.analyze.view(ctx).map(Message::Analyze).boxed(),
        };
        let mut page = column![chrome::top_bar(ctx).map(from_chrome)];
        if let Some(error) = files::error_banner(ctx) {
            page = page.push(error);
        }
        let page = page.push(screen).push(chrome::status_strip(&self.chrome, ctx).map(from_chrome).boxed());
        // The page is always the first layer of one stack, so its widgets (a field being edited, say) keep their state while
        // a menu or the part menu of a pick comes and goes above it.
        use route::Modal;
        let active = self.active_modal();
        let mut layers: Vec<Element<'_, Message>> = vec![page.boxed()];
        if active != Some(Modal::MotorPicker) {
            layers.extend(self.chrome.overlay(ctx).map(|e| e.map(from_chrome).boxed()));
        }
        layers.extend(chrome::menu_overlay(ctx).map(|e| e.map(from_chrome).boxed()));
        layers.extend(chrome::run_toast(ctx).map(|e| e.map(from_chrome).boxed()));
        layers.extend(self.parts_bin.shelf().menu_layer(BuildRef { core: ctx, drag: &self.drag }).map(|e| e.map(Message::PartsBin).boxed()));
        layers.extend(self.bug_report.banner_view());
        layers.extend(build::inspector::refs_menu::menu_view(ctx).map(|e| e.map(Message::Inspector).boxed()));
        layers.extend(part_menu::view(ctx, self.part_menu));
        let background = bowshock_ui::widgets::modal_scope::background(iced::widget::Stack::with_children(layers).boxed(), active.is_some());
        let foreground = match active {
            None => None,
            Some(Modal::MotorPicker) => self.chrome.overlay(ctx).map(|e| e.map(from_chrome).boxed()),
            Some(Modal::Import) => import::view(ctx, &self.import),
            Some(Modal::Unsaved) => files::unsaved_modal(ctx, &self.unsaved),
            Some(Modal::Export) => self.export.view().map(|e| e.map(Message::Export).boxed()),
            Some(Modal::Print) => self.print.view().map(|e| e.map(Message::Print).boxed()),
            Some(Modal::Preferences) => self.prefs.view(ctx).map(|e| e.map(Message::Prefs).boxed()),
            Some(Modal::Welcome) => self.welcome.view(ctx).map(|e| e.map(Message::Welcome).boxed()),
            Some(Modal::BugReport) => self.bug_report.view(),
            Some(Modal::GroundTests) => self.ground_tests.view(ctx).map(|e| e.map(Message::GroundTests).boxed()),
            Some(Modal::Scale) => scale::view(ctx, &self.scale),
            #[cfg(feature = "parts")]
            Some(Modal::Parts) => self.parts.overlay(ctx).map(|e| e.map(Message::Parts).boxed()),
        };
        // Last, above any modal: the window controls and resize edges of the own title bar.
        let frame = chrome::window_frame(ctx, active.is_some()).map(|e| e.map(from_chrome).boxed());
        let root = iced::widget::Stack::with_children(std::iter::once(background).chain(foreground).chain(frame)).boxed();
        // The root sees every cursor move and any release the widgets below leave alone: that is what lets a drag begun in the
        // parts bin follow the cursor anywhere, and end (or be cancelled) wherever it is released.
        mouse_area(root).on_move(Message::Cursor).on_release(Message::Released).boxed()
    }
}

/// A chrome view's message as the app's: its requests go straight to the app (no extra update cycle), the rest to the chrome.
fn from_chrome(message: chrome::Message) -> Message {
    match message {
        chrome::Message::Request(request) => Message::Request(request),
        message => Message::Chrome(message),
    }
}
