//! The Analyze screen (design/components/AnalyzeScreen): analyses list, method and conditions on the left, linked plots in
//! the centre, values at the cursor on the right.
//!
//! The physics lives in [`compute`] (pure; runs on a worker thread so the UI never waits), the "values at cursor" in
//! [`readout`], the plot data in [`plots`] and the drawing in `view`. [`State::refresh`] is the one hook the app calls after
//! every message while Analyze is showing: it starts a new computation when the document, the analysis, the method or a
//! condition changed, and rebuilds the plots when a result arrived or the unit system changed.
//!
//! Module contract (see `ARCHITECTURE.md`): [`State`] is this module's state, [`Message`] its messages; the app calls
//! [`State::update`], [`State::view`], [`State::on_key`], [`State::tick`] and [`State::animating`] with the shared [`Ctx`].
//! Plot zoom keys (`Enter`, `Esc`) are handled by the plots themselves while the pointer is over them.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use bowshock_app_core::worker;
use bowshock_sim::from_model::Phase;
use iced::{keyboard, Element, Task};

use bowshock_app_core::aero::{self, Analysis, Conditions, FinishChoice, Method};
use bowshock_app_core::checks::Id;
use bowshock_app_core::{Action, Ctx, Mode, Request};
#[cfg(feature = "cfd")]
use bowshock_model::CfdGrid;
use bowshock_model::Finish;
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::accordion::{self, Accordion};
use bowshock_ui::widgets::info::{self, Infos};
use bowshock_ui::widgets::plot::{PlotMessage, PlotState};

#[cfg(feature = "cfd")]
pub mod cfd;
#[cfg(feature = "cfd")]
mod cfd_state;
#[cfg(feature = "cfd")]
pub mod flow_view;
pub mod import;
#[cfg(feature = "cfd")]
mod openrocket;
pub mod optimize;
pub mod optimize_view;
pub mod overlay;
mod plots;
pub mod readout;
#[cfg(feature = "cfd")]
pub mod solve;
#[cfg(feature = "cfd")]
pub mod solve_demo;
#[cfg(feature = "cfd")]
pub mod solve_view;
mod view;

#[cfg(feature = "cfd")]
use cfd_state::uses_cfd;
#[cfg(feature = "cfd")]
pub(crate) use cfd_state::{Cfd, Stopped};

/// Which of the Mach fields a text edit belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MachField {
    /// The start of the Mach range.
    Low,
    /// The end of the Mach range.
    High,
    /// The single Mach of the angle-of-attack sweep.
    Fixed,
}

/// The Analyze screen's messages.
#[derive(Debug, Clone)]
pub enum Message {
    /// Pick an analysis in the left list.
    Select(Analysis),
    /// Pick the method.
    Method(Method),
    /// Re-solve the CFD table.
    #[cfg(feature = "cfd")]
    Resolve,
    /// Re-solve the table on the medium grid.
    #[cfg(feature = "cfd")]
    Refine,
    /// Re-solve on the draft grid (the 3D solver's quick option).
    #[cfg(feature = "cfd")]
    Quick,
    /// A Mach field was typed in.
    MachText(MachField, String),
    /// Enter in a Mach field: parse and apply.
    MachCommit,
    /// Angle of attack of the Mach sweeps (rad).
    Alpha(f64),
    /// Largest angle of the angle sweep (rad).
    AlphaMax(f64),
    /// Altitude that sets the Reynolds number (m).
    Altitude(f64),
    /// Which CG the margin uses (`true` = burnout).
    Burnout(bool),
    /// The surface finish.
    Finish(FinishChoice),
    /// The roughness of the custom finish (m).
    FinishRoughness(f64),
    /// Monte Carlo runs.
    Runs(usize),
    /// Mean wind of the Monte Carlo (m/s).
    Wind(f64),
    /// From the plots (hover, zoom).
    Plot(PlotMessage),
    /// A press on a head of the right panel's accordion.
    Section(accordion::Message),
    /// A press on an info mark.
    Info(info::Message),
    /// Show or hide the CP and CG curves under the margin plot (an overlay: the margin is their difference).
    CpCg(bool),
    /// Open or close the `Export` menu.
    ExportMenu,
    /// A press landed outside the open menu (`Export`, `Compare`): close it.
    CloseMenus,
    /// Leave for Build (the one action of the empty state).
    GoToBuild,
    /// Nothing to do (messages of widgets that only display).
    Ignore,
    /// Switch between plots and the table view.
    Table(bool),
    /// Export the numbers as CSV (opens the save dialog).
    ExportCsv,
    /// Export the rocket as a RASAero II `.CDX1` file (opens the save dialog).
    ExportCdx1,
    /// The `.CDX1` was written (or not): the path and what RASAero II could not hold.
    ExportedCdx1(Result<Option<(PathBuf, Vec<String>)>, String>),
    /// Export the CFD table as OpenRocket lookup tables (opens the save dialog).
    #[cfg(feature = "cfd")]
    ExportOpenRocket,
    /// The OpenRocket files were written (or not).
    #[cfg(feature = "cfd")]
    ExportedOpenRocket(Result<Option<Vec<PathBuf>>, String>),
    /// The save dialog answered: the written path, `None` if cancelled, or the error.
    Exported(Result<Option<PathBuf>, String>),
    /// The worker finished the computation for this request.
    Done(Key, Option<Arc<aero::Output>>),
    /// Open or close the `Compare ▾` menu.
    CompareMenu,
    /// Compare with the other built-in method.
    CompareWith(Method),
    /// Pick a file of another tool to compare with (opens the dialog).
    ImportCompare(import::Source),
    /// The open dialog answered: the source, the file's name and its text; `None` if cancelled, or the error.
    CompareFile(Result<Option<(import::Source, String, String)>, String>),
    /// Drop the comparison.
    ClearCompare,
    /// The worker finished the comparison method's computation for this request.
    CompareDone(Key, Option<Arc<aero::Output>>),
    /// A message from the running CFD solve (with the solve's serial: a cancelled solve's last words are ignored).
    #[cfg(feature = "cfd")]
    Cfd(u64, cfd::Event),
    /// Cancel the running CFD solve.
    #[cfg(feature = "cfd")]
    CfdCancel,
    /// Keep the points a cancelled solve had solved as the table.
    #[cfg(feature = "cfd")]
    CfdKeep,
    /// Drop the points a cancelled solve had solved.
    #[cfg(feature = "cfd")]
    CfdDiscard,
    /// Include the 3D angles in the solve, or leave them out (a quick table of the drag alone).
    #[cfg(feature = "cfd")]
    Angles(bool),
    /// Open Preferences at Compute (where the solves run).
    #[cfg(feature = "cfd")]
    OpenPrefs,
    /// A message of the Optimize screen.
    Optimize(optimize_view::Msg),
    /// A message from the running optimisation (with the run's serial: a cancelled run's last words are ignored).
    OptEvent(u64, optimize::Event),
    /// A message of the flow viewer (the Flow field view of a table, the picture of a solve).
    #[cfg(feature = "cfd")]
    Flow(flow_view::Msg),
}

/// What a computation was for; a result is used only while it is still the one wanted.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    revision: u64,
    phase: Phase,
    analysis: Analysis,
    method: Method,
    conditions: Conditions,
    serial: u64,
    /// The CFD table the drag comes from (its key and when it was solved), for the CFD table method.
    #[cfg(feature = "cfd")]
    cfd: Option<(u64, u64, Option<u64>)>,
    /// The key and solve time of each stage's table Dispersion flies on, for the CFD table method.
    #[cfg(feature = "cfd")]
    stage_tables: Vec<(u64, u64)>,
}

/// The Analyze screen's state.
pub struct State {
    pub(crate) analysis: Analysis,
    pub method: Method,
    pub cond: Conditions,
    /// Text of the Mach fields while they are being edited.
    pub(crate) mach_text: [String; 3],
    pub serial: u64,
    wanted: Option<Key>,
    pub(crate) pending: bool,
    pub(crate) error: Option<String>,
    /// Configurations left out because only four colours exist.
    pub(crate) omitted: usize,
    /// The note for configurations that could not be built (`1 configuration skipped: …`).
    pub(crate) skipped_note: Option<String>,
    pub(crate) done: Option<Arc<aero::Output>>,
    pub(crate) computed_at: Option<Instant>,
    generation: u64,
    built_for: Option<(u64, UnitSystem, u64, bool, Option<u64>)>,
    pub(crate) built: Option<plots::Built>,
    pub(crate) table: Option<aero::Table>,
    pub(crate) show_table: bool,
    /// Whether the CP and CG curves are drawn under the margin plot.
    pub(crate) show_cpcg: bool,
    /// Which section of the right panel is open, per analysis.
    pub(crate) accordion: Accordion,
    /// Which info popover is open.
    pub(crate) infos: Infos,
    /// Whether the `Export` menu is open.
    pub(crate) export_open: bool,
    /// The right panel's rows at the crosshair, rebuilt by [`State::refresh`] after every message.
    pub(crate) readout: Option<readout::Readout>,
    pub(crate) plot: PlotState,
    /// Where the crosshair rests when the pointer is not over the plots, in the plots' x units.
    default_x: Option<f64>,
    /// What the plots are compared with, if anything.
    pub compare: Option<Comparison>,
    /// Whether the `Compare ▾` menu is open.
    pub(crate) compare_open: bool,
    /// The other method's result while [`Comparison::Method`] is on.
    compare_out: Option<Arc<aero::Output>>,
    wanted_cmp: Option<Key>,
    /// Bumped whenever the comparison's data changes, so the plots are rebuilt.
    compare_rev: u64,
    /// The comparison's curves for the result on screen.
    pub(crate) overlay: Option<overlay::Overlay>,
    /// The method the CFD table falls back to while it has no table to draw: the last one chosen before it.
    #[cfg(feature = "cfd")]
    pub(crate) base_method: Method,
    /// The CFD table method's state.
    #[cfg(feature = "cfd")]
    pub cfd: Cfd,
    /// The optimiser's setup and run.
    pub(crate) optimize: optimize_view::State,
    /// The flow viewer: what its picture is coloured by, the camera, the Mach number of the Flow field view. Session-only.
    #[cfg(feature = "cfd")]
    pub flow: flow_view::State,
}

impl Default for State {
    fn default() -> Self {
        State::new()
    }
}

fn mach_text(m: f64) -> String {
    format!("{m:.2}")
}

impl State {
    /// An Analyze state showing Aerodynamics with the default conditions, reading nothing from the host.
    pub fn new() -> Self {
        State::from_env(&bowshock_app_core::env::Env::for_tests())
    }

    /// [`State::new`] with the start-up comparison file and scripted CFD demos from `env`.
    pub fn from_env(env: &bowshock_app_core::env::Env) -> Self {
        let cond = Conditions::default();
        State {
            analysis: Analysis::Aerodynamics,
            method: Method::Extended,
            mach_text: [mach_text(cond.mach.0), mach_text(cond.mach.1), mach_text(cond.mach_fixed)],
            cond,
            serial: 0,
            wanted: None,
            pending: false,
            error: None,
            omitted: 0,
            skipped_note: None,
            done: None,
            computed_at: None,
            generation: 0,
            built_for: None,
            built: None,
            table: None,
            show_table: false,
            show_cpcg: false,
            accordion: Accordion::default(),
            infos: Infos::default(),
            export_open: false,
            readout: None,
            plot: PlotState::new((0.0, 1.0)),
            default_x: None,
            compare: env.compare_file.as_deref().and_then(compare_from_path),
            compare_open: false,
            compare_out: None,
            wanted_cmp: None,
            compare_rev: 0,
            overlay: None,
            #[cfg(feature = "cfd")]
            base_method: Method::Extended,
            #[cfg(feature = "cfd")]
            cfd: Cfd::new(&env.cfd_demo),
            optimize: optimize_view::State::new(),
            #[cfg(feature = "cfd")]
            flow: flow_view::State::new(),
        }
    }

    /// The result to show: the latest one for the analysis on screen.
    pub(crate) fn output(&self) -> Option<&Arc<aero::Output>> {
        self.done.as_ref().filter(|o| o.analysis == self.analysis)
    }

    /// Handles one of the screen's messages.
    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<Message>> {
        // With CFD off (no `cfd` feature, or Preferences > Experimental > CFD unchecked) nothing that starts or shows a solve is heard.
        #[cfg(feature = "cfd")]
        if !ctx.cfd_enabled() && cfd_state::is_cfd_message(&message) {
            return Task::none();
        }
        match message {
            Message::Select(a) => {
                self.analysis = a;
                self.show_table = false;
                self.export_open = false;
                self.compare_open = false;
                #[cfg(feature = "cfd")]
                {
                    self.flow.open = false;
                }
                self.plot.set_hover(None);
            }
            Message::Method(m) => {
                self.method = m;
                #[cfg(feature = "cfd")]
                if m != Method::CfdTable {
                    self.base_method = m;
                }
                if self.compare == Some(Comparison::Method(m)) {
                    self.compare = Some(Comparison::Method(other_method(m)));
                    self.compare_rev += 1;
                }
            }
            #[cfg(feature = "cfd")]
            Message::Resolve => self.request_solve(CfdGrid::Coarse),
            #[cfg(feature = "cfd")]
            Message::Refine => self.request_solve(CfdGrid::Medium),
            #[cfg(feature = "cfd")]
            Message::Quick => self.request_solve(CfdGrid::Draft),
            Message::MachText(field, text) => self.mach_text[field as usize] = text,
            Message::MachCommit => self.commit_mach(ctx),
            Message::Alpha(a) => self.cond.alpha = a.clamp(-30f64.to_radians(), 30f64.to_radians()),
            Message::AlphaMax(a) => self.cond.alpha_max = a.clamp(1f64.to_radians(), 45f64.to_radians()),
            Message::Altitude(h) => self.cond.altitude = h.clamp(0.0, 30_000.0),
            Message::Burnout(b) => self.cond.burnout = b,
            Message::Finish(f) => self.cond.finish = f,
            Message::FinishRoughness(m) => self.cond.finish = FinishChoice::All(Finish::custom(m)),
            Message::Runs(n) => self.cond.runs = n,
            Message::Wind(w) => self.cond.wind = w.clamp(0.0, 25.0),
            Message::Plot(PlotMessage::Hover(None)) => self.plot.set_hover(self.default_x),
            Message::Plot(m) => self.plot.update(m),
            Message::Section(m) => self.accordion.update(m),
            Message::Info(m) => self.infos.update(m),
            Message::CpCg(on) => self.show_cpcg = on,
            Message::ExportMenu => {
                self.export_open = !self.export_open;
                self.compare_open = false;
            }
            Message::CloseMenus => {
                self.export_open = false;
                self.compare_open = false;
            }
            Message::GoToBuild => return Task::done(Action::Request(Request::Mode(Mode::Build))),
            Message::Ignore => {}
            // The view switch: Plots (false) and Table (true) both leave the Flow field view.
            Message::Table(on) => {
                self.show_table = on;
                #[cfg(feature = "cfd")]
                {
                    self.flow.open = false;
                }
            }
            #[cfg(feature = "cfd")]
            Message::Flow(m) => {
                if matches!(m, flow_view::Msg::Open(true)) {
                    self.show_table = false;
                }
                self.flow.update(m);
            }
            Message::ExportCsv => {
                self.export_open = false;
                return self.export(ctx);
            }
            Message::ExportCdx1 => {
                self.export_open = false;
                return self.export_cdx1(ctx);
            }
            Message::ExportedCdx1(result) => match result {
                Ok(Some((path, warnings))) => ctx.notify(cdx1_notice(&path, &warnings)),
                Ok(None) => {}
                Err(e) => ctx.notify(format!("Export failed: {e}")),
            },
            #[cfg(feature = "cfd")]
            Message::ExportOpenRocket => {
                self.export_open = false;
                return self.export_openrocket(ctx);
            }
            #[cfg(feature = "cfd")]
            Message::ExportedOpenRocket(result) => match result {
                Ok(Some(paths)) => ctx.notify(format!("Wrote {}", paths.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join(" and "))),
                Ok(None) => {}
                Err(e) => ctx.notify(format!("Export failed: {e}")),
            },
            Message::Exported(result) => match result {
                Ok(Some(path)) => ctx.notify(format!("Wrote {}", path.display())),
                Ok(None) => {}
                Err(e) => ctx.notify(format!("Export failed: {e}")),
            },
            Message::Done(key, out) => {
                if self.wanted.as_ref() == Some(&key) {
                    self.pending = false;
                    match out {
                        Some(out) => {
                            self.done = Some(out);
                            self.generation += 1;
                            self.computed_at = Some(Instant::now());
                            self.error = None;
                        }
                        None => self.error = Some("the analysis stopped unexpectedly".to_string()),
                    }
                }
            }
            Message::CompareMenu => {
                self.compare_open = !self.compare_open;
                self.export_open = false;
            }
            Message::CompareWith(m) => {
                self.compare_open = false;
                self.compare = Some(Comparison::Method(m));
                self.compare_out = None;
                self.wanted_cmp = None;
                self.compare_rev += 1;
            }
            Message::ClearCompare => {
                self.compare_open = false;
                self.compare = None;
                self.compare_out = None;
                self.wanted_cmp = None;
                self.compare_rev += 1;
            }
            Message::ImportCompare(source) => {
                self.compare_open = false;
                return pick_compare_file(source);
            }
            Message::CompareFile(result) => match result {
                Ok(Some((source, name, text))) => match import::parse(&text, source) {
                    Ok(data) => {
                        ctx.notify(format!("Comparing with {} ({} rows from {name})", source.label(), data.rows.len()));
                        self.compare = Some(Comparison::File { data: Arc::new(data), name });
                        self.compare_out = None;
                        self.wanted_cmp = None;
                        self.compare_rev += 1;
                    }
                    Err(e) => ctx.notify(format!("Cannot read {name}: {e}")),
                },
                Ok(None) => {}
                Err(e) => ctx.notify(format!("Import failed: {e}")),
            },
            Message::CompareDone(key, out) => {
                if self.wanted_cmp.as_ref() == Some(&key) {
                    self.compare_out = out;
                    self.compare_rev += 1;
                }
            }
            #[cfg(feature = "cfd")]
            Message::Cfd(serial, event) => self.cfd_event(serial, event, ctx),
            #[cfg(feature = "cfd")]
            Message::CfdCancel => self.cancel_solve(ctx),
            #[cfg(feature = "cfd")]
            Message::CfdKeep => self.keep_stopped(ctx),
            #[cfg(feature = "cfd")]
            Message::CfdDiscard => self.cfd.stopped = None,
            #[cfg(feature = "cfd")]
            Message::Angles(on) => self.set_angles(on),
            #[cfg(feature = "cfd")]
            Message::OpenPrefs => return Task::done(Action::Request(Request::PrefsOpen(bowshock_app_core::menu::PrefsSection::Compute))),
            Message::Optimize(m) => return self.optimize.update(m, ctx),
            Message::OptEvent(serial, event) => self.optimize.event(serial, event, ctx),
        }
        Task::none()
    }

    fn commit_mach(&mut self, ctx: &mut Ctx) {
        let parse = |t: &str| t.trim().parse::<f64>().ok().filter(|m| m.is_finite());
        let (lo, hi, fixed) = (parse(&self.mach_text[0]), parse(&self.mach_text[1]), parse(&self.mach_text[2]));
        let ok = |m: f64| (0.01..=8.0).contains(&m);
        if let (Some(lo), Some(hi)) = (lo, hi) {
            let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
            if ok(lo) && ok(hi) && hi - lo >= 0.05 {
                self.cond.mach = (lo, hi);
            } else {
                ctx.notify("Mach range: 0.01 to 8, at least 0.05 wide");
            }
        }
        if let Some(m) = fixed.filter(|m| ok(*m)) {
            self.cond.mach_fixed = m;
        }
        self.mach_text = [mach_text(self.cond.mach.0), mach_text(self.cond.mach.1), mach_text(self.cond.mach_fixed)];
    }

    fn export(&self, ctx: &Ctx) -> Task<Action<Message>> {
        let Some(out) = self.output() else {
            return Task::none();
        };
        let csv = out.table(ctx.units).csv();
        let name = format!("{}-{}.csv", ctx.doc.title(), out.analysis.name().to_lowercase().replace(' ', "-"));
        bowshock_app_core::dialogs::save_file(ctx.env.export_file.clone(), "Export analysis", name, ("CSV", &["csv"]), move |path| {
            let res = match path {
                Some(p) => std::fs::write(&p, &csv).map(|()| Some(p)).map_err(|e| e.to_string()),
                None => Ok(None),
            };
            Action::Own(Message::Exported(res))
        })
    }

    /// Export > *RASAero .CDX1*: the airframe as a RASAero II file ([`bowshock_model::cdx1`]). The nozzle exit diameters are the motors' (the
    /// estimate the drag uses), top stage first. What RASAero II cannot hold is in the notice and in the file's Comments.
    fn export_cdx1(&self, ctx: &Ctx) -> Task<Action<Message>> {
        let rocket = ctx.doc.rocket();
        let nozzle_exit = bowshock_sim::from_model::vehicle(rocket, ctx.physics.motors(), Phase::Full)
            .map(|v| v.stages.iter().rev().map(|s| s.motor.as_ref().map_or(0.0, |m| m.curve.nozzle_exit_diameter())).collect())
            .unwrap_or_default();
        let export = match bowshock_model::cdx1::export(rocket, &bowshock_model::cdx1::Options { nozzle_exit, ..Default::default() }) {
            Ok(e) => e,
            Err(e) => {
                return Task::done(Action::Own(Message::ExportedCdx1(Err(e))));
            }
        };
        let name = format!("{}.CDX1", ctx.doc.title());
        bowshock_app_core::dialogs::save_file(ctx.env.export_file.clone(), "Export RASAero II file", name, ("RASAero II", &["CDX1", "cdx1"]), move |path| {
            let res = match path {
                Some(p) => std::fs::write(&p, &export.xml).map(|()| Some((p, export.warnings))).map_err(|e| e.to_string()),
                None => Ok(None),
            };
            Action::Own(Message::ExportedCdx1(res))
        })
    }

    /// Called by the app after every message while Analyze is showing: starts a computation when what is wanted changed and
    /// brings the plots and table up to date. The returned task carries the result back as [`Message::Done`].
    pub fn refresh(&mut self, ctx: &Ctx) -> Task<Action<Message>> {
        #[cfg(feature = "cfd")]
        if !ctx.cfd_enabled() {
            self.drop_cfd();
        }
        if self.analysis == Analysis::Optimize {
            // The optimiser owns its state and worker: nothing to compute for the plots.
            self.optimize.sync(ctx);
            return Task::none();
        }
        let phase = ctx.physics.phase();
        #[cfg(feature = "cfd")]
        let (mut task, cfd) = (self.refresh_cfd(ctx, phase), self.cfd_inputs(ctx, phase));
        #[cfg(not(feature = "cfd"))]
        let mut task = Task::none();
        #[cfg(feature = "cfd")]
        let method = if self.method == Method::CfdTable && cfd.none { self.base_method } else { self.method };
        #[cfg(not(feature = "cfd"))]
        let method = self.method;
        let method = if self.analysis == Analysis::Altitude { Method::Extended } else { method };
        let key = Key {
            revision: ctx.doc.revision(),
            phase,
            analysis: self.analysis,
            method,
            conditions: self.conditions(ctx),
            serial: self.serial,
            #[cfg(feature = "cfd")]
            cfd: if method == Method::CfdTable { cfd.stamp() } else { None },
            #[cfg(feature = "cfd")]
            stage_tables: if method == Method::CfdTable { cfd.stage_stamp.clone() } else { Vec::new() },
        };
        if let Some(Comparison::Method(m)) = self.compare {
            let wants = has_method(key.analysis, ctx.cfd_enabled());
            // Comparing with the CFD table needs one to compare with.
            #[cfg(feature = "cfd")]
            let ready = m != Method::CfdTable || !cfd.none;
            #[cfg(not(feature = "cfd"))]
            let ready = true;
            let ckey = Key {
                method: m,
                #[cfg(feature = "cfd")]
                cfd: if m == Method::CfdTable { cfd.stamp() } else { None },
                #[cfg(feature = "cfd")]
                stage_tables: if m == Method::CfdTable { cfd.stage_stamp.clone() } else { Vec::new() },
                ..key.clone()
            };
            if wants && ready && self.wanted_cmp.as_ref() != Some(&ckey) {
                self.wanted_cmp = Some(ckey.clone());
                if let Ok((jobs, _)) = aero::jobs(ctx.doc.rocket(), ctx.physics.motors(), ckey.phase) {
                    let request = aero::Request {
                        analysis: ckey.analysis,
                        method: m,
                        conditions: ckey.conditions,
                        jobs,
                        bands: ctx.doc.rocket().stability_bands(),
                        #[cfg(feature = "cfd")]
                        cfd: if m == Method::CfdTable { cfd.table.clone() } else { None },
                        #[cfg(feature = "cfd")]
                        drag_tables: if m == Method::CfdTable && ckey.analysis == Analysis::Dispersion { cfd.stage_tables.clone() } else { Vec::new() },
                    };
                    task = Task::batch([task, spawn(request, ckey, true)]);
                }
            } else if wants && !ready && self.wanted_cmp.take().is_some() {
                self.compare_out = None;
                self.compare_rev += 1;
            }
        }
        if self.wanted.as_ref() != Some(&key) {
            self.wanted = Some(key.clone());
            match aero::jobs(ctx.doc.rocket(), ctx.physics.motors(), key.phase) {
                Ok((jobs, left)) => {
                    self.error = None;
                    self.omitted = left.over_limit;
                    self.skipped_note = left.skipped_note();
                    self.pending = true;
                    let request = aero::Request {
                        analysis: key.analysis,
                        method: key.method,
                        conditions: key.conditions,
                        jobs,
                        bands: ctx.doc.rocket().stability_bands(),
                        #[cfg(feature = "cfd")]
                        cfd: if key.method == Method::CfdTable { cfd.table } else { None },
                        #[cfg(feature = "cfd")]
                        drag_tables: if key.method == Method::CfdTable && key.analysis == Analysis::Dispersion { cfd.stage_tables.clone() } else { Vec::new() },
                    };
                    task = Task::batch([task, spawn(request, key, false)]);
                }
                Err(e) => {
                    self.error = Some(e);
                    self.pending = false;
                    self.done = None;
                    self.built = None;
                    self.built_for = None;
                }
            }
        }
        #[cfg(feature = "cfd")]
        self.sync_flow();
        self.sync_view(ctx);
        task
    }

    /// The conditions a computation is asked for: the screen's, and for the Altitude analysis the launch site of the selected flight (else the first one), so that
    /// editing the site on the Simulate screen redraws the curves. Other analyses do not depend on it.
    fn conditions(&self, ctx: &Ctx) -> aero::Conditions {
        let mut cond = self.cond;
        if self.analysis == Analysis::Altitude {
            let rocket = ctx.doc.rocket();
            let flight = ctx.selected_flight.and_then(|id| rocket.flights().iter().find(|d| d.id == id)).or_else(|| rocket.flights().first());
            cond.site = flight.map(|d| (d.conditions.site_altitude, d.conditions.temperature));
        }
        cond
    }

    fn sync_view(&mut self, ctx: &Ctx) {
        let Some(out) = self.done.clone() else {
            self.readout = None;
            return;
        };
        let flutter_min = ctx.effective_checks().on(Id::Flutter).then(|| ctx.effective_checks().flutter_min());
        let stamp = (self.generation, ctx.units, self.compare_rev, self.show_cpcg, flutter_min.map(f64::to_bits));
        if self.built_for != Some(stamp) {
            let active = ctx.doc.rocket().active_config_id();
            self.overlay = match &self.compare {
                Some(Comparison::File { data, .. }) => Some(data.overlay(out.conditions.alpha, out.conditions.mach_fixed)),
                Some(Comparison::Method(m)) => {
                    self.compare_out.as_ref().filter(|c| c.analysis == out.analysis).and_then(|c| overlay::Overlay::from_output(c, active, m.name()))
                }
                None => None,
            };
            let built = plots::build(&out, ctx.units, self.overlay.as_ref(), active, self.show_cpcg, flutter_min);
            self.plot.set_full(built.group.x_extent());
            self.table = Some(out.table(ctx.units));
            self.built = Some(built);
            self.built_for = Some(stamp);
        }
        let (Some(scale), true) = (self.built.as_ref().map(|b| b.scale), out.analysis == self.analysis) else {
            self.readout = None;
            return;
        };
        // The crosshair starts at the cursor's default (the flight's maximum Mach) and returns there when the pointer leaves.
        let active = ctx.doc.rocket().active_config_id();
        let previous = self.default_x;
        self.default_x = (out.analysis != Analysis::Dispersion).then(|| readout::default_cursor(&out, active) / scale.x_si);
        if self.plot.hover_x().is_none() || self.plot.hover_x() == previous {
            self.plot.set_hover(self.default_x);
        }
        // The right panel's rows at the crosshair, and the comparison's beside them.
        let hover = self.plot.hover_x().map(|x| scale.to_si(x));
        let mut readout = readout::readout(&out, hover, active, ctx.units, self.show_cpcg, flutter_min);
        readout.sections.extend(self.overlay.as_ref().and_then(|o| readout::compare_section(&out, o, hover, active, ctx.units)));
        // What was open is gone (the comparison ended, another configuration's sections): the first section opens.
        let key = accordion_key(self.analysis);
        let first = readout.sections.first().map(|s| s.id);
        if self.accordion.open(key, first).is_some_and(|id| !readout.sections.iter().any(|s| s.id == id)) {
            self.accordion.update(accordion::Message::Set { key, open: first });
        }
        self.readout = Some(readout);
    }

    /// The shortcut `key` maps to on this screen, if any. Only called for keys no widget handled.
    pub fn on_key(&self, _key: &keyboard::Key, _modifiers: keyboard::Modifiers, _ctx: &Ctx) -> Option<Message> {
        None
    }

    /// Advances animations (called on frame ticks while [`animating`](Self::animating)).
    pub fn tick(&mut self, _now: Instant) {}

    /// Whether the screen needs frame ticks.
    pub fn animating(&self) -> bool {
        false
    }

    /// The screen: the analyses, method and conditions; the linked plots; the values at the cursor.
    pub fn view<'a>(&'a self, ctx: &'a Ctx) -> Element<'a, Message> {
        view::screen(self, ctx)
    }
}

/// What the plots are compared with.
#[derive(Debug, Clone, PartialEq)]
pub enum Comparison {
    /// The other built-in method.
    Method(Method),
    /// A file imported from OpenRocket or RASAero.
    File {
        /// The parsed rows.
        data: Arc<import::Imported>,
        /// The file's name.
        name: String,
    },
}

impl Comparison {
    /// The source name drawn on the series and in the menu.
    pub fn label(&self) -> String {
        match self {
            Comparison::Method(m) => m.name().to_string(),
            Comparison::File { data, .. } => data.source.label().to_string(),
        }
    }
}

/// The other built-in method a comparison starts with: Extended for Barrowman and the CFD table, Barrowman for Extended.
pub fn other_method(m: Method) -> Method {
    if m == Method::Extended {
        Method::Barrowman
    } else {
        Method::Extended
    }
}

/// Whether the analysis has a method to choose, and so a Compare with another one: the curves have Barrowman, Extended and the CFD
/// table; the Monte Carlo has the CFD table only (it flies on Extended otherwise); fin flutter has none.
fn has_method(analysis: Analysis, cfd: bool) -> bool {
    match analysis {
        Analysis::Aerodynamics | Analysis::Drag | Analysis::Stability => true,
        Analysis::Dispersion => cfd,
        // The Altitude tables are Extended's: Barrowman has no Reynolds number, and a CFD table is solved at one altitude.
        Analysis::Flutter | Analysis::Altitude | Analysis::Optimize => false,
    }
}

/// The name the right panel's accordion remembers its open section under, one per analysis.
fn accordion_key(analysis: Analysis) -> &'static str {
    match analysis {
        Analysis::Aerodynamics => "analyze_aerodynamics",
        Analysis::Stability => "analyze_stability",
        Analysis::Drag => "analyze_drag",
        Analysis::Altitude => "analyze_altitude",
        Analysis::Flutter => "analyze_flutter",
        Analysis::Dispersion => "analyze_dispersion",
        Analysis::Optimize => "analyze_optimize",
    }
}

/// Opens the file dialog for an export of `source` and delivers its text as [`Message::CompareFile`].
fn pick_compare_file(source: import::Source) -> Task<Action<Message>> {
    bowshock_app_core::dialogs::pick_named_text(format!("Import {} CSV", source.label()), ("CSV", &["csv", "txt"]), move |res| {
        Action::Own(Message::CompareFile(res.map(|opt| opt.map(|(name, text)| (source, name, text)))))
    })
}

/// The file at `path` (`BOWSHOCK_COMPARE_FILE`), as a comparison (a name with `rasaero` in it is read as RASAero II's format).
fn compare_from_path(path: &str) -> Option<Comparison> {
    let name = std::path::Path::new(path).file_name()?.to_string_lossy().into_owned();
    let source = if name.to_lowercase().contains("rasaero") { import::Source::RasAero } else { import::Source::OpenRocket };
    match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| import::parse(&t, source)) {
        Ok(data) => Some(Comparison::File { data: Arc::new(data), name }),
        Err(e) => {
            eprintln!("BOWSHOCK_COMPARE_FILE: {e}");
            None
        }
    }
}

/// Runs `request` on its own thread and delivers the result as [`Message::Done`] (or [`Message::CompareDone`] when `compare`).
fn spawn(request: aero::Request, key: Key, compare: bool) -> Task<Action<Message>> {
    worker::perform(
        move || Arc::new(aero::compute(&request)),
        move |out| {
            let key = key.clone();
            Action::Own(if compare { Message::CompareDone(key, out) } else { Message::Done(key, out) })
        },
    )
}

/// The status line after a `.CDX1` export (the strip is narrow: the file's name, then how many things RASAero II could not hold and the first of them; all
/// are in the file's Comments, *Options > Comments* in RASAero II).
fn cdx1_notice(path: &std::path::Path, warnings: &[String]) -> String {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    match warnings.first() {
        None => format!("Wrote {name}"),
        Some(first) => format!("Wrote {name}; {} not carried over (listed in its Comments): {first}", warnings.len()),
    }
}
