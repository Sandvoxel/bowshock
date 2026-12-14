//! The Analyze screen (design/components/AnalyzeScreen): analyses and conditions on the left, linked plots in the centre, values at the cursor on the right.
//! [`State`] and [`Message`] follow the module contract (`ARCHITECTURE.md`); [`State::refresh`] is the hook the app calls after every message while Analyze is showing.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use bowshock_sim::from_model::Phase;
use iced::{keyboard, Element, Task};

use bowshock_app_core::aero::{self, Analysis, Conditions, FinishChoice, Method};
use bowshock_app_core::{Action, Ctx, Mode, Request};
#[cfg(feature = "cfd")]
use bowshock_model::CfdGrid;
use bowshock_model::{ConfigId, Finish};
use bowshock_ui::units::UnitSystem;
use bowshock_ui::widgets::accordion::{self, Accordion};
use bowshock_ui::widgets::info::{self, Infos};
use bowshock_ui::widgets::plot::{PlotMessage, PlotState};

#[cfg(feature = "cfd")]
pub mod cfd;
#[cfg(feature = "cfd")]
mod cfd_state;
mod export;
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
mod refresh;
pub(crate) mod search;
#[cfg(feature = "cfd")]
pub mod solve;
#[cfg(feature = "cfd")]
pub mod solve_demo;
#[cfg(feature = "cfd")]
pub mod solve_view;
#[cfg(test)]
mod tests;
mod view;

#[cfg(feature = "cfd")]
use cfd_state::uses_cfd;
#[cfg(feature = "cfd")]
pub(crate) use cfd_state::{Cfd, Stopped};
use export::cdx1_notice;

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
    /// Apply the visible Mach fields (also submitted by Enter).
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
    /// Solo one configuration in the plots (clicking the already-soloed one restores all).
    SoloConfig(ConfigId),
    /// Show or hide a side panel in the compact layout.
    TogglePane(Pane),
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

/// The inputs of an analysis request.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    document: u64,
    revision: u64,
    motors: u64,
    active: ConfigId,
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

struct Completed {
    key: Key,
    out: Arc<aero::Output>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    Setup,
    Readout,
}

#[derive(Clone, Copy)]
enum MachEdit {
    Range,
    Fixed,
}

/// Cache key for the built plots and table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BuiltKey {
    generation: u64,
    units: UnitSystem,
    compare_rev: Option<u64>,
    show_cpcg: bool,
    flutter_min: Option<u64>,
    solo: Option<ConfigId>,
}

/// The Analyze screen's state.
pub struct State {
    pub(crate) analysis: Analysis,
    pub method: Method,
    pub cond: Conditions,
    /// Text of the Mach fields while they are being edited.
    pub(crate) mach_text: [String; 3],
    mach_attempted: [bool; 2],
    pub serial: u64,
    wanted: Option<Key>,
    pending: Option<aero::Left>,
    pub(crate) error: Option<String>,
    pub(crate) omitted: usize,
    /// The note for configurations that could not be built (`1 configuration skipped: …`).
    pub(crate) skipped_note: Option<String>,
    done: Option<Completed>,
    pub(crate) computed_at: Option<Instant>,
    built_for: Option<BuiltKey>,
    pub(crate) built: Option<plots::Built>,
    pub(crate) table: Option<aero::Table>,
    pub(crate) show_table: bool,
    /// Whether the CP and CG curves are drawn under the margin plot.
    pub(crate) show_cpcg: bool,
    /// Configuration soloed from the plot bar's legend, if any.
    pub(crate) solo_config: Option<ConfigId>,
    /// Which section of the right panel is open, per analysis.
    pub(crate) accordion: Accordion,
    compact_pane: Option<Pane>,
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
    compare_out: Option<Completed>,
    wanted_cmp: Option<Key>,
    generation: u64,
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
            mach_text: [cond.mach.0.to_string(), cond.mach.1.to_string(), cond.mach_fixed.to_string()],
            mach_attempted: [false; 2],
            cond,
            serial: 0,
            wanted: None,
            pending: None,
            error: None,
            omitted: 0,
            skipped_note: None,
            done: None,
            computed_at: None,
            generation: 0,
            built_for: None,
            built: None,
            table: None,
            compact_pane: Some(Pane::Setup),
            show_table: false,
            show_cpcg: false,
            solo_config: None,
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

    /// The completed result to show, even while a newer request is running for the same analysis.
    pub(crate) fn output(&self) -> Option<&aero::Output> {
        self.done.as_ref().filter(|d| d.key.analysis == self.analysis).map(|d| d.out.as_ref())
    }

    fn output_is_current(&self) -> bool {
        self.done.as_ref().is_some_and(|d| d.key.analysis == self.analysis && Some(&d.key) == self.wanted.as_ref())
    }

    fn shown_run(&self) -> Option<&aero::Run> {
        let active = self.done.as_ref()?.key.active;
        readout::active_run(self.output()?, self.solo_config.unwrap_or(active))
    }

    fn csv_blocker(&self) -> Option<&'static str> {
        if self.mach_dirty() {
            Some("Apply the Mach edits first")
        } else if !self.output_is_current() {
            Some("Wait for the updated analysis")
        } else if self.table.as_ref().is_none_or(|table| table.rows.is_empty()) {
            Some("No data to export")
        } else {
            None
        }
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
                if self.analysis != a {
                    log::info!(target: "bowshock::analyze", "analysis={} method={}", a.name(), self.method.name());
                }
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
                if self.method != m {
                    log::info!(target: "bowshock::analyze", "analysis={} method={}", self.analysis.name(), m.name());
                }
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
            Message::MachCommit => self.commit_mach(),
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
            Message::SoloConfig(id) => {
                self.solo_config = if self.solo_config == Some(id) { None } else { Some(id) };
                self.plot.set_hover(None);
            }
            Message::TogglePane(pane) => {
                self.compact_pane = if self.compact_pane == Some(pane) { None } else { Some(pane) };
                self.export_open = false;
                self.compare_open = false;
            }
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
                Err(e) => ctx.file_error = Some(format!("Export failed: {e}")),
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
                Err(e) => ctx.file_error = Some(format!("Export failed: {e}")),
            },
            Message::Exported(result) => match result {
                Ok(Some(path)) => ctx.notify(format!("Wrote {}", path.display())),
                Ok(None) => {}
                Err(e) => ctx.file_error = Some(format!("Export failed: {e}")),
            },
            Message::Done(key, out) => {
                if self.wanted.as_ref() == Some(&key) {
                    if let Some(left) = self.pending.take() {
                        match out {
                            Some(out) => {
                                log_analysis_done(key.active, &out);
                                self.done = Some(Completed { key, out });
                                self.generation += 1;
                                self.omitted = left.over_limit;
                                self.skipped_note = left.skipped_note();
                                self.computed_at = Some(Instant::now());
                                self.error = None;
                            }
                            None => {
                                log::warn!(target: "bowshock::analyze", "analysis={} failed=no_result", key.analysis.name());
                                self.error = Some("the analysis stopped unexpectedly".to_string());
                            }
                        }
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
                    if out.is_none() {
                        log::warn!(target: "bowshock::analyze", "analysis={} compare_failed=no_result", key.analysis.name());
                    }
                    self.compare_out = out.map(|out| Completed { key, out });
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

    fn mach_group(&self) -> Option<MachEdit> {
        match self.analysis {
            Analysis::Aerodynamics | Analysis::Drag | Analysis::Altitude => Some(MachEdit::Range),
            Analysis::Stability => Some(MachEdit::Fixed),
            _ => None,
        }
    }

    fn parse_mach(text: &str) -> Option<f64> {
        text.trim().parse::<f64>().ok().filter(|m| (0.01..=8.0).contains(m))
    }

    fn mach_dirty(&self) -> bool {
        let matches = |field: MachField, mach| Self::parse_mach(&self.mach_text[field as usize]) == Some(mach);
        match self.mach_group() {
            Some(MachEdit::Range) => !matches(MachField::Low, self.cond.mach.0) || !matches(MachField::High, self.cond.mach.1),
            Some(MachEdit::Fixed) => !matches(MachField::Fixed, self.cond.mach_fixed),
            None => false,
        }
    }

    fn mach_range(&self) -> Result<(f64, f64), &'static str> {
        let parse = |field: MachField| Self::parse_mach(&self.mach_text[field as usize]);
        let (Some(lo), Some(hi)) = (parse(MachField::Low), parse(MachField::High)) else {
            return Err("Enter two Mach numbers from 0.01 to 8.");
        };
        if hi - lo + 1e-12 < 0.05 {
            return Err("Maximum Mach must be at least 0.05 above minimum Mach.");
        }
        Ok((lo, hi))
    }

    fn mach_fixed(&self) -> Result<f64, &'static str> {
        Self::parse_mach(&self.mach_text[MachField::Fixed as usize]).ok_or("Enter a Mach number from 0.01 to 8.")
    }

    fn mach_error(&self) -> Option<&'static str> {
        let group = self.mach_group()?;
        if !self.mach_attempted[group as usize] {
            return None;
        }
        match group {
            MachEdit::Range => self.mach_range().err(),
            MachEdit::Fixed => self.mach_fixed().err(),
        }
    }

    fn commit_mach(&mut self) {
        let Some(group) = self.mach_group() else { return };
        self.mach_attempted[group as usize] = true;
        if matches!(group, MachEdit::Range) {
            if let Ok(range) = self.mach_range() {
                self.cond.mach = range;
                self.mach_attempted[group as usize] = false;
            }
        } else if let Ok(mach) = self.mach_fixed() {
            self.cond.mach_fixed = mach;
            self.mach_attempted[group as usize] = false;
        }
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

fn supports_comparison(analysis: Analysis) -> bool {
    matches!(analysis, Analysis::Aerodynamics | Analysis::Drag | Analysis::Stability)
}

/// The Monte Carlo offers Extended and the CFD table; the Altitude analysis is always Extended.
fn has_method(analysis: Analysis, cfd: bool) -> bool {
    supports_comparison(analysis) || (analysis == Analysis::Dispersion && cfd)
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

pub(crate) fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted[(((sorted.len() - 1) as f64 * p).round() as usize).min(sorted.len() - 1)]
}

fn log_analysis_done(active: ConfigId, out: &aero::Output) {
    let (dt_ms, configs, method) = (out.elapsed.as_secs_f64() * 1000.0, out.runs.len(), out.method.name());
    match out.analysis {
        Analysis::Aerodynamics | Analysis::Stability => {
            let (mut lo, mut hi, mut peak_cd) = (f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
            let mut push = |m: f64, cd: f64| {
                lo = lo.min(m);
                hi = hi.max(m);
                peak_cd = peak_cd.max(cd);
            };
            for r in &out.runs {
                match &r.data {
                    aero::Data::Mach(pts) => pts.iter().for_each(|p| push(p.margin_cal, p.drag.total)),
                    aero::Data::Alpha(pts) => pts.iter().for_each(|p| push(p.margin_cal, p.drag.total)),
                    _ => {}
                }
            }
            if out.analysis == Analysis::Aerodynamics {
                log::info!(target: "bowshock::analyze", "analysis=Aerodynamics method={method} configs={configs} mach={:.2}..{:.2} margin={lo:.2}..{hi:.2}cal peak_cd={peak_cd:.3} dt_ms={dt_ms:.1}", out.conditions.mach.0, out.conditions.mach.1);
            } else {
                log::info!(target: "bowshock::analyze", "analysis=Stability method={method} configs={configs} mach={:.2} alpha=0..{:.0}deg margin={lo:.2}..{hi:.2}cal peak_cd={peak_cd:.3} dt_ms={dt_ms:.1}", out.conditions.mach_fixed, out.conditions.alpha_max.to_degrees());
            }
        }
        Analysis::Flutter => {
            let worst = out
                .runs
                .iter()
                .filter_map(|r| match &r.data {
                    aero::Data::Flutter(Some(fa)) => Some(fa),
                    _ => None,
                })
                .min_by(|a, b| a.min_margin().total_cmp(&b.min_margin()));
            if let Some(fa) = worst {
                let (margin, pt, fin) = (fa.min_margin(), fa.trace.worst(), &fa.governing().name);
                let level = if margin < 1.0 { log::Level::Warn } else { log::Level::Info };
                log::log!(target: "bowshock::analyze", level, "analysis=Flutter configs={configs} min_margin={margin:.2}x fin={fin:?} speed={:.1}m/s mach={:.2} dt_ms={dt_ms:.1}", pt.speed, pt.mach);
            } else {
                log::info!(target: "bowshock::analyze", "analysis=Flutter configs={configs} fins=none dt_ms={dt_ms:.1}");
            }
        }
        Analysis::Dispersion => {
            let scatter = out.runs.iter().find(|r| r.id == active).or_else(|| out.runs.first()).and_then(|r| match &r.data {
                aero::Data::Dispersion(Some(s)) => Some(s),
                _ => None,
            });
            if let Some(sc) = scatter {
                let mut apogees: Vec<f64> = sc.apogees.iter().copied().filter(|x| x.is_finite()).collect();
                apogees.sort_by(f64::total_cmp);
                let [mx, my] = sc.stats.landing_mean;
                let mut radii: Vec<f64> = sc.landings.iter().map(|l| (l[0] - mx).hypot(l[1] - my)).filter(|x| x.is_finite()).collect();
                radii.sort_by(f64::total_cmp);
                log::info!(target: "bowshock::analyze", "analysis=Dispersion method={method} configs={configs} runs={} wind={:.1}m/s apogee_p10={:.0}m apogee_p50={:.0}m apogee_p90={:.0}m r90={:.0}m dt_ms={dt_ms:.1}", sc.apogees.len(), out.conditions.wind, percentile(&apogees, 0.10), percentile(&apogees, 0.50), percentile(&apogees, 0.90), percentile(&radii, 0.90));
            } else {
                log::info!(target: "bowshock::analyze", "analysis=Dispersion method={method} configs={configs} runs=0 dt_ms={dt_ms:.1}");
            }
        }
        Analysis::Drag | Analysis::Altitude => {
            let (mut peak_cd, mut curves) = (f64::NEG_INFINITY, 0usize);
            for r in &out.runs {
                match &r.data {
                    aero::Data::Mach(pts) => {
                        curves += 1;
                        pts.iter().for_each(|p| peak_cd = peak_cd.max(p.drag.total));
                    }
                    aero::Data::Altitude(cs) => {
                        curves += cs.len();
                        for c in cs {
                            c.points.iter().for_each(|p| peak_cd = peak_cd.max(p.drag.total));
                            if let Some(on) = &c.cd_power_on {
                                on.iter().for_each(|&cd| peak_cd = peak_cd.max(cd));
                            }
                        }
                    }
                    _ => {}
                }
            }
            log::info!(target: "bowshock::analyze", "analysis={} method={method} configs={configs} curves={curves} mach={:.2}..{:.2} peak_cd={peak_cd:.3} dt_ms={dt_ms:.1}", out.analysis.name(), out.conditions.mach.0, out.conditions.mach.1);
        }
        Analysis::Optimize => log::info!(target: "bowshock::analyze", "analysis=Optimize configs={configs} dt_ms={dt_ms:.1}"),
    }
}
