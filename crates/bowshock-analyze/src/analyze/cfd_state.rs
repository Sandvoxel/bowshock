//! The CFD table method's half of the Analyze screen: its state ([`Cfd`], [`Solving`], [`Stopped`]), the solve and what its events do
//! to the screen, the table the plots draw, the flow viewer's picture and the OpenRocket export. Only in a build with the `cfd`
//! feature; without it the screen has the Barrowman and Extended methods only.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use bowshock_core::Field3;
use bowshock_model::{CfdGrid, CfdTable};
use bowshock_sim::from_model::Phase;
use iced::Task;

use super::{cfd, flow_view, openrocket, solve, solve_demo, Analysis, Comparison, Message, Method, State};
use bowshock_app_core::aero;
use bowshock_app_core::{worker, Action, Ctx};

/// What the CFD table method hands the refresh: the table the plots draw, the tables Dispersion flies on, and whether the method has
/// nothing to draw.
pub(super) struct Inputs {
    /// The table the CFD method draws for the analysis on screen, if it has one.
    pub(super) table: Option<Arc<CfdTable>>,
    /// The drag table each stage of the Dispersion flies on (empty for the other analyses).
    pub(super) stage_tables: Vec<Option<bowshock_sim::DragTable>>,
    /// The key and solve time of each stage's table.
    pub(super) stage_stamp: Vec<(u64, u64)>,
    /// The CFD table method with no table to draw (not solved yet, a geometry the solver cannot take): the screen shows the method before it.
    pub(super) none: bool,
}

impl Inputs {
    /// The table's key, solve time and 3D solve time, for [`super::Key`].
    pub(super) fn stamp(&self) -> Option<(u64, u64, Option<u64>)> {
        self.table.as_ref().map(|t| (t.key, t.solved_at, t.lift.as_ref().map(|l| l.solved_at)))
    }
}

impl State {
    /// The CFD table method's inputs to a computation for the analysis on screen.
    pub(super) fn cfd_inputs(&self, ctx: &Ctx, phase: Phase) -> Inputs {
        // Dispersion flies each stage on its own stored table: a stage's table that is missing or stale flies on Extended.
        let stage_tables: Vec<Option<bowshock_sim::DragTable>> = if self.analysis == Analysis::Dispersion {
            (phase.first_stage()..=ctx.physics.stages().len().max(1)).map(|s| ctx.physics.drag_table(ctx.doc.rocket(), s).ok()).collect()
        } else {
            Vec::new()
        };
        let stage_stamp: Vec<(u64, u64)> = (phase.first_stage()..=ctx.physics.stages().len().max(1))
            .zip(&stage_tables)
            .filter_map(|(s, t)| t.as_ref().and_then(|_| ctx.doc.rocket().cfd_table(s as u32)).map(|t| (t.key, t.solved_at)))
            .collect();
        let table = self.cfd_table_for(self.analysis);
        let none = table.is_none() || (self.analysis == Analysis::Dispersion && stage_tables.iter().all(Option::is_none));
        Inputs { table, stage_tables, stage_stamp, none }
    }

    /// Whether there is a CFD table to draw or compare with (fresh or stale).
    pub(super) fn cfd_ready(&self) -> bool {
        self.cfd.table.is_some() && matches!(self.cfd.status, cfd::Status::Fresh | cfd::Status::Stale)
    }

    /// The one verdict on the stored table as a whole solve: the drag points and, when the solve takes them (Conditions: 3D angles), the
    /// 3D angles. Stale when either part was solved for other geometry or conditions, or the angles were left out of the solve and are
    /// wanted now.
    pub fn solve_status(&self) -> cfd::Status {
        let lift = cfd::lift_status(&self.cfd.plan, self.cfd.table.as_ref().and_then(|t| t.lift.as_ref()), self.cond.mach);
        // a draft table has no 3D angles and the coarse solve that follows it brings them: they are not missing while that solve is on its way
        let refining = self.cfd.refine.is_some() || (self.cfd.solving.is_some() && self.cfd.table.as_ref().is_some_and(|t| t.grid == CfdGrid::Draft));
        cfd::solve_status(&self.cfd.status, &lift, self.cfd.angles && !refining)
    }

    /// File > Export > *OpenRocket CFD tables*: the stored CFD table (fresh or stale, as the screen labels it) as OpenRocket's drag and stability lookup tables
    /// ([`openrocket`]): `<name>-drag.csv` and, with a 3D solve, `<name>-stability.csv`.
    pub(super) fn export_openrocket(&self, ctx: &Ctx) -> Task<Action<Message>> {
        let Some(table) = self.cfd.table.clone() else {
            return Task::none();
        };
        let files = openrocket::export(&table);
        let name = format!("{}-openrocket.csv", ctx.doc.title());
        bowshock_app_core::dialogs::save_file(ctx.env.export_file.clone(), "Export OpenRocket CFD tables", name, ("CSV", &["csv"]), move |path| {
            let res = match path {
                Some(p) => {
                    let (drag, stability) = openrocket::file_names(&p);
                    let mut written = Vec::new();
                    let mut write = |path: PathBuf, text: &str| std::fs::write(&path, text).map(|()| written.push(path)).map_err(|e| e.to_string());
                    write(drag, &files.drag).and_then(|()| files.stability.as_deref().map_or(Ok(()), |t| write(stability, t))).map(|()| Some(written))
                }
                None => Ok(None),
            };
            Action::Own(Message::ExportedOpenRocket(res))
        })
    }

    /// CFD was switched off (or never on): the CFD table method is not on offer, so a screen that was showing it goes back to the method
    /// before it, a comparison with it is dropped, and a solve in flight is cancelled.
    pub(super) fn drop_cfd(&mut self) {
        if let Some(s) = self.cfd.solving.take() {
            s.stream.request_cancel();
            s.stream.abort();
        }
        self.cfd.stopped = None;
        self.cfd.force = None;
        self.cfd.refine = None;
        self.flow.open = false;
        if self.method == Method::CfdTable {
            self.method = if self.base_method == Method::CfdTable { Method::Extended } else { self.base_method };
        }
        if self.compare == Some(Comparison::Method(Method::CfdTable)) {
            self.compare = None;
            self.compare_out = None;
            self.wanted_cmp = None;
            self.compare_rev += 1;
        }
    }

    /// The angles option was changed. It is only what the next solve takes: the plots are not redone, but a table solved without the angles
    /// reads as stale (see [`State::solve_status`]) while they are wanted.
    pub(super) fn set_angles(&mut self, on: bool) {
        self.cfd.angles = on;
    }

    /// Re-solve (coarse) or Refine (medium) was pressed: the next refresh solves on `grid`.
    pub(super) fn request_solve(&mut self, grid: CfdGrid) {
        self.serial += 1;
        self.cfd.force = (self.method == Method::CfdTable && uses_cfd(self.analysis) && self.cfd.solving.is_none()).then_some(grid);
    }

    /// Keeps what the CFD table method knows about the document current (the mapped geometry, the stored table, whether it is
    /// stale) and starts a solve when the method is on and there is no table for what is on screen.
    pub(super) fn refresh_cfd(&mut self, ctx: &Ctx, phase: Phase) -> Task<Action<Message>> {
        if !uses_cfd(self.analysis) {
            return Task::none();
        }
        let rocket = ctx.doc.rocket();
        if let Some(plan) = ctx.physics.cfd_plan(phase.first_stage()) {
            self.cfd.plan = Arc::new(plan.clone());
        }
        let stage = phase.first_stage() as u32;
        let stored = rocket.cfd_table(stage);
        self.cfd.status = cfd::status(&self.cfd.plan, stored, self.cond.altitude, self.cond.mach);
        match stored {
            Some(t)
                if self.cfd.table.as_ref().is_some_and(|a| {
                    (a.key, a.solved_at, a.lift.as_ref().map(|l| (l.key, l.solved_at))) == (t.key, t.solved_at, t.lift.as_ref().map(|l| (l.key, l.solved_at)))
                }) => {}
            Some(t) => self.cfd.table = Some(Arc::new(t.clone())),
            None => self.cfd.table = None,
        }
        // The fields belong to the table they were solved for and the geometry it was solved for.
        let geometry = (*self.cfd.plan).as_ref().ok().map(|p| p.geometry);
        self.cfd.fields.retain_for(self.cfd.table.as_deref(), geometry);
        let force = std::mem::take(&mut self.cfd.force);
        let refine = std::mem::take(&mut self.cfd.refine);
        let (Ok(plan), Some(nodes)) = (self.cfd.plan.as_ref(), bowshock_app_core::cfd_plan::nodes(self.cond.mach)) else {
            return Task::none();
        };
        let key = Some(bowshock_app_core::cfd_plan::table_key(plan.geometry, self.cond.altitude, &nodes));
        if self.cfd.stopped.as_ref().is_some_and(|s| s.key != key) {
            self.cfd.stopped = None;
        }
        if force.is_some() {
            self.cfd.failed = None;
        }
        let wanted = force.is_some() || refine.is_some() || (self.cfd.status == cfd::Status::Missing && self.cfd.failed.as_ref().map(|f| f.0) != Some(key));
        if self.method != Method::CfdTable || self.cfd.solving.is_some() || !wanted {
            return Task::none();
        }
        self.cfd.serial += 1;
        let serial = self.cfd.serial;
        let asked = refine.or(force).unwrap_or(CfdGrid::Coarse);
        // The coarse solve of a table that is missing or stale goes through the draft grid first (a result in a fraction of the time, then the coarse table replaces it); the
        // solve that follows a draft table goes straight to its grid.
        let draft_first = refine.is_none() && self.cfd.draft_first && cfd::draft_first(asked, &self.cfd.status);
        let (grid, then) = if draft_first { (CfdGrid::Draft, Some(asked)) } else { (asked, None) };
        let job = Arc::new(cfd::Job {
            plan: plan.clone(),
            altitude: self.cond.altitude,
            nodes: nodes.clone(),
            stage,
            grid,
            compute: ctx.compute.clone(),
            cpu_only: ctx.local_solver == bowshock_app_core::settings::LocalSolver::Cpu,
            // the draft grid solves the drag alone (its angles are not worth their time, DESIGN3D item 57): the stability stays on Extended until the coarse solve brings the 3D angles
            stability: if self.cfd.angles && grid != CfdGrid::Draft {
                bowshock_app_core::cfd_plan::lift_nodes(self.cond.mach).unwrap_or_default()
            } else {
                Vec::new()
            },
            // opt-in (DESIGN3D item 58): the stack's motor burns and the power-on part is asked for, so the table also has the base flow with the jet in it; not solved by default
            power_on: if bowshock_app_core::cfd_plan::power_on_requested() && plan.motor.is_some() && grid != CfdGrid::Draft {
                bowshock_app_core::cfd_plan::power_on_nodes(&nodes)
            } else {
                Vec::new()
            },
        });
        let tracker = solve::Tracker::new(job.units());
        let script = self.cfd.demo.pop_front().map(|demo| solve_demo::events(demo, &job));
        let scripted = script.is_some();
        let (task, stream) = match script {
            Some(events) => spawn_script(events, serial),
            None => spawn_solve(job.clone(), serial),
        };
        self.cfd.stopped = None;
        self.cfd.summary = None;
        self.cfd.solving = Some(Solving {
            tracker,
            job: Some(job),
            grid,
            then,
            altitude: Some(self.cond.altitude.clamp(0.0, 20_000.0)),
            started: Instant::now(),
            cancelling: false,
            scripted,
            key,
            stream,
            picture: None,
            fields: Vec::new(),
        });
        task
    }

    /// The table the CFD method draws for `analysis`: the stored one, fresh or stale (a stale one is labelled so), if it covers
    /// what is plotted.
    pub(super) fn cfd_table_for(&self, analysis: Analysis) -> Option<Arc<CfdTable>> {
        if !uses_cfd(analysis) || !matches!(self.cfd.status, cfd::Status::Fresh | cfd::Status::Stale) {
            return None;
        }
        let table = self.cfd.table.clone().filter(|t| matches!(analysis, Analysis::Stability | Analysis::Dispersion) || cfd::covers(t, self.cond.mach))?;
        // The 3D stability solve is drawn only while it is fresh; a stale one leaves Extended's margin, CP and CNα.
        let fresh = cfd::lift_status(&self.cfd.plan, table.lift.as_ref(), self.cond.mach) == cfd::Status::Fresh;
        Some(if table.lift.is_some() && !fresh { Arc::new(CfdTable { lift: None, ..(*table).clone() }) } else { table })
    }

    /// A message from the running solve: what it reports goes to the solve's tracker; its end stores the table (or the 3D solve), or
    /// says why there is none, or, after a cancel, offers the points solved.
    pub(super) fn cfd_event(&mut self, serial: u64, event: cfd::Event, ctx: &mut Ctx) {
        let solving = self.cfd.solving.as_mut().filter(|s| s.stream.serial() == serial);
        let Some(solving) = solving else { return };
        match event {
            cfd::Event::Machines(infos) => solving.tracker.set_machines(&infos),
            cfd::Event::Machine { index, at, state } => solving.tracker.on_machine(index, at, state),
            cfd::Event::Iteration(it) => solving.tracker.on_iteration(&it),
            cfd::Event::Field(field) => solving.picture = Some(field.0),
            cfd::Event::PointField { field } => {
                solving.picture = Some(field.0.clone());
                solving.fields.push(field.0);
            }
            cfd::Event::Point(done) => solving.tracker.on_done(&done),
            cfd::Event::Tick => {}
            cfd::Event::Finished(result) => self.solve_finished(result, ctx),
        }
    }

    /// The solve ended: store its table (with its 3D angles, if it had them), or say why there is none, or (after a cancel) keep what
    /// was solved on offer.
    pub(super) fn solve_finished(&mut self, result: Result<CfdTable, String>, ctx: &mut Ctx) {
        let Some(mut solving) = self.cfd.solving.take() else { return };
        solving.stream.abort();
        let key = solving.key;
        match result {
            Ok(table) => {
                solving.tracker.finish();
                let (summary, brief) = (solving.tracker.summary(table.solve_seconds), solving.tracker.brief(table.solve_seconds));
                let table_key = table.key;
                self.cfd.store_fields(&table, std::mem::take(&mut solving.fields));
                if ctx.doc.store_cfd_table(table) {
                    self.cfd.summary = Some((table_key, summary));
                    match solving.then {
                        // the draft table is on screen: the next refresh starts the solve that replaces it
                        Some(next) => {
                            self.cfd.refine = Some(next);
                            ctx.notify(bowshock_app_core::cfd_wording::draft_ready(&brief));
                        }
                        None => ctx.notify(brief),
                    }
                } else {
                    self.cfd.failed = Some((key, "the solver returned no usable table".to_string()));
                }
            }
            Err(e) if e == cfd::CANCELLED => {
                solving.tracker.halt();
                let seconds = solving.started.elapsed().as_secs_f64().max(solving.tracker.clock());
                self.cfd.failed = Some((key, "solve cancelled".to_string()));
                let how_far = super::solve_view::how_far_brief(&solving.tracker);
                // a refinement of a draft table that is on screen: the complete draft table stays, a partial coarse one would replace it with less
                let refining = solving.grid != CfdGrid::Draft && self.cfd.table.as_ref().is_some_and(|t| t.grid == CfdGrid::Draft && Some(t.key) == key);
                let partial = solving.job.as_deref().and_then(|job| cfd::partial_table(job, &solving.tracker, seconds)).filter(|_| !refining);
                match partial {
                    Some(table) => {
                        ctx.notify(format!("Cancelled after {how_far}"));
                        let (grid, altitude) = (solving.grid, solving.altitude.unwrap_or_default());
                        let keep_label = bowshock_app_core::cfd_wording::keep_label(&table);
                        let fields = std::mem::take(&mut solving.fields);
                        self.cfd.stopped = Some(Stopped { key, tracker: solving.tracker, table: Some(table), seconds, grid, altitude, keep_label, fields });
                    }
                    None if refining => ctx.notify(bowshock_app_core::cfd_wording::refine_cancelled()),
                    None => ctx.notify("CFD solve cancelled"),
                }
            }
            // the draft solve failed (the draft grid is the less robust one): the coarse solve it was a first look for goes ahead on its own
            Err(e) if solving.then.is_some() => {
                ctx.notify(bowshock_app_core::cfd_wording::draft_failed(&e));
                self.cfd.refine = solving.then;
            }
            Err(e) => {
                ctx.notify(format!("CFD solve stopped: {e}"));
                self.cfd.failed = Some((key, e));
            }
        }
    }

    /// Cancel was pressed: the solver ends the run in flight within a few tens of milliseconds and the solve ends with the points
    /// it had. A scripted solve (screenshots) ends at once.
    pub(super) fn cancel_solve(&mut self, ctx: &mut Ctx) {
        let Some(s) = self.cfd.solving.as_mut() else { return };
        s.stream.request_cancel();
        s.cancelling = true;
        if s.scripted {
            let serial = s.stream.serial();
            self.cfd_event(serial, cfd::Event::Finished(Err(cfd::CANCELLED.to_string())), ctx);
        }
    }

    /// Keep N solved points was pressed: the table of the points a cancelled solve had is stored with the document.
    pub(super) fn keep_stopped(&mut self, ctx: &mut Ctx) {
        let Some(stopped) = self.cfd.stopped.take() else { return };
        let Some(table) = stopped.table else { return };
        let toast = bowshock_app_core::cfd_wording::kept_text(&table);
        self.cfd.store_fields(&table, stopped.fields);
        if ctx.doc.store_cfd_table(table) {
            ctx.notify(toast);
        }
    }

    /// Keeps the flow viewer's picture current: the live snapshot of the solve running, else (in the Flow field view) the final field of
    /// the selected Mach number of the table on show. The viewer closes when there is no table to look at.
    pub(super) fn sync_flow(&mut self) {
        let on = self.method == Method::CfdTable && uses_cfd(self.analysis);
        let table = self.cfd.table.clone().filter(|_| on && self.cfd_ready());
        let running = self.cfd.solving.as_ref();
        if table.is_none() || running.is_some() {
            self.flow.open = false;
        }
        // the Mach numbers of the table, and those the 3D stability solve has a field at
        self.flow.machs = table.as_ref().map(|t| t.points.iter().map(|p| p.mach).collect()).unwrap_or_default();
        if let Some(t) = &table {
            self.flow.machs.extend(self.cfd.fields.machs(t));
            self.flow.machs.sort_by(f64::total_cmp);
            self.flow.machs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        }
        if self.flow.selected.is_none_or(|m| !self.flow.machs.iter().any(|x| (x - m).abs() < 1e-9)) {
            self.flow.selected = flow_view::default_mach(&self.flow.machs);
        }
        // the angles of attack the stored result has at the selected Mach number, and the one on show
        self.flow.alphas = match (&table, self.flow.selected) {
            (Some(t), Some(m)) => self.cfd.fields.alphas_at(t, m),
            _ => Vec::new(),
        };
        if self.flow.selected_alpha.is_none_or(|a| !self.flow.alphas.iter().any(|x| (x - a).abs() < 1e-9)) {
            self.flow.selected_alpha = self.flow.alphas.first().copied();
        }
        let picture: Option<Arc<Field3>> = match (running, &table, self.flow.selected, self.flow.selected_alpha) {
            (Some(s), _, _, _) if on => s.picture.clone(),
            (None, Some(t), Some(m), Some(a)) if self.flow.open => self.cfd.fields.get(t, m, a).cloned(),
            _ => None,
        };
        self.flow.set_field(picture.as_ref());
    }
}

/// Whether `message` starts, shows or answers a CFD solve or table (ignored while CFD is off).
pub(super) fn is_cfd_message(message: &Message) -> bool {
    match message {
        Message::Method(m) | Message::CompareWith(m) => *m == Method::CfdTable,
        Message::Resolve
        | Message::Refine
        | Message::Quick
        | Message::ExportOpenRocket
        | Message::ExportedOpenRocket(_)
        | Message::Cfd(..)
        | Message::CfdCancel
        | Message::CfdKeep
        | Message::CfdDiscard
        | Message::Angles(_)
        | Message::Flow(_) => true,
        #[cfg(feature = "cfd")]
        Message::OpenPrefs => true,
        _ => false,
    }
}

/// The CFD table method's state: the document mapped for the solver, the table stored for it, and the solve in progress.
pub struct Cfd {
    /// The geometry as the solver takes it, or why it cannot.
    pub plan: Arc<Result<bowshock_app_core::cfd_plan::Plan, String>>,
    /// How the stored table relates to the rocket and the conditions on screen.
    pub status: cfd::Status,
    /// The table stored with the document for the stack on show.
    pub table: Option<Arc<CfdTable>>,
    /// The final flow fields of the points of that table, solved in this session: not saved with the document.
    pub fields: cfd::FieldStore,
    /// The solve in progress.
    pub solving: Option<Solving>,
    /// The solve takes the 3D angles too (Conditions: 3D angles); off, it is the drag table alone.
    pub angles: bool,
    /// A solve that was cancelled after some points, until its points are kept or discarded.
    pub stopped: Option<Stopped>,
    /// The account of the last solve that finished and the key of the table it made, shown while that table is the one on show.
    pub summary: Option<(u64, String)>,
    /// The key a solve was last wanted for and why it ended without a table (a failure or a cancel): no solve starts by itself
    /// again until the key changes or Re-solve is pressed.
    pub failed: Option<(Option<u64>, String)>,
    /// Re-solve or Refine was pressed: solve on this grid whether or not a table exists.
    pub(super) force: Option<CfdGrid>,
    /// A draft-first solve stored its table: the next refresh solves on this grid (see [`cfd::draft_first`]).
    pub(super) refine: Option<CfdGrid>,
    /// Whether a solve of a missing or stale table may go through the draft grid first (see [`cfd::draft_first`]); on, except in the tests of the scripted single solve (the 3D
    /// engine is the default engine now, and the draft-first flow is two solves).
    pub draft_first: bool,
    pub(super) serial: u64,
    /// Scripted solves the next solves play instead of running the solver (`BOWSHOCK_CFD_DEMO`, for screenshots).
    pub demo: VecDeque<solve_demo::Demo>,
}

impl Cfd {
    /// Keeps the final fields of a solve with its table: those at zero incidence beside the table's drag points, those at an angle of
    /// attack beside the table's 3D part (only the Mach numbers it has).
    fn store_fields(&mut self, table: &CfdTable, fields: Vec<Arc<Field3>>) {
        let (angled, flat): (Vec<_>, Vec<_>) = fields.into_iter().partition(|f| f.alpha_deg.abs() > 1e-6);
        self.fields.replace(table, flat);
        if let Some(lift) = &table.lift {
            let kept = angled.into_iter().filter(|f| lift.points.iter().any(|p| (p.mach - f.mach).abs() < 1e-9));
            self.fields.replace_stability(table, kept);
        }
    }
}

impl Cfd {
    /// The state of a screen that starts with the scripted solves `demo` (`BOWSHOCK_CFD_DEMO`, for screenshots) queued.
    pub(super) fn new(demo: &[String]) -> Cfd {
        Cfd {
            plan: Arc::new(Err("the geometry has not been mapped yet".to_string())),
            status: cfd::Status::Missing,
            table: None,
            fields: cfd::FieldStore::default(),
            solving: None,
            angles: aero::restricted_range().is_none(),
            stopped: None,
            summary: None,
            failed: None,
            force: None,
            refine: None,
            draft_first: true,
            serial: 0,
            demo: solve_demo::from_names(demo),
        }
    }
}

/// A CFD solve in progress.
pub struct Solving {
    /// What the worker has reported.
    pub tracker: solve::Tracker,
    /// The job, for the table of a solve that is stopped early.
    pub job: Option<Arc<cfd::Job>>,
    /// The grid it solves on.
    pub(crate) grid: CfdGrid,
    /// The grid the solve hands on to when its table is stored: a draft-first solve (see [`cfd::draft_first`]) is followed by this one, which replaces its table.
    pub(crate) then: Option<CfdGrid>,
    /// The altitude that sets the Reynolds number (m).
    pub(crate) altitude: Option<f64>,
    /// When it began (the screen's clock).
    pub(crate) started: Instant,
    /// Cancel was pressed; the solver is ending the run in flight.
    pub(crate) cancelling: bool,
    /// The events are played from a script, not a solver: Cancel answers at once.
    pub(super) scripted: bool,
    /// The key of the table it will produce.
    pub(super) key: Option<u64>,
    pub stream: worker::StreamHandle,
    /// The latest picture of the flow of a point in flight (or the final field of the point that ended last): the live view.
    pub picture: Option<Arc<Field3>>,
    /// The final fields of the points that ended, for the store of the table the solve makes.
    pub(super) fields: Vec<Arc<Field3>>,
}

/// A solve that was cancelled after some points: the partial curve and, with two or more drag points, the table to keep.
pub struct Stopped {
    /// The key of the table the solve was for.
    pub(super) key: Option<u64>,
    /// What the solve had reported when it stopped.
    pub(crate) tracker: solve::Tracker,
    /// The table of the points solved (at least two), if they make one.
    pub table: Option<CfdTable>,
    /// How long it ran (s).
    pub(crate) seconds: f64,
    /// The grid it solved on.
    pub(crate) grid: CfdGrid,
    /// The altitude that set the Reynolds number (m).
    pub(crate) altitude: f64,
    /// The label of the Keep button: `Keep 5 solved points`.
    pub keep_label: String,
    /// The final fields of the points solved, kept with the table if it is.
    pub(super) fields: Vec<Arc<Field3>>,
}

/// Whether the analysis uses the CFD table when the method is `CFD table` (the others do not use the method).
pub(super) fn uses_cfd(analysis: Analysis) -> bool {
    matches!(analysis, Analysis::Aerodynamics | Analysis::Drag | Analysis::Stability | Analysis::Dispersion)
}

/// Seconds between the worker's beats.
const BEAT: std::time::Duration = std::time::Duration::from_millis(250);

/// Runs `job` on its own thread and delivers its progress and its end as [`Message::Cfd`], with a beat so the clock on screen moves.
fn spawn_solve(job: Arc<cfd::Job>, serial: u64) -> (Task<Action<Message>>, worker::StreamHandle) {
    worker::spawn_stream(
        serial,
        Some((BEAT, || cfd::Event::Tick)),
        move |cancel, tx| {
            cfd::Event::Finished(cfd::solve(&job, &cancel, move |event| {
                let _ = tx.unbounded_send(event);
            }))
        },
        |serial, event| Action::Own(Message::Cfd(serial, event)),
    )
}

/// Plays `events` as the messages of the solve `serial` instead of running the solver (see [`solve_demo`]).
fn spawn_script(events: Vec<cfd::Event>, serial: u64) -> (Task<Action<Message>>, worker::StreamHandle) {
    worker::spawn_iter(serial, events, |serial, event| Action::Own(Message::Cfd(serial, event)))
}
