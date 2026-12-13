//! The live numbers the status strip, config menu and motor picker show, from `bowshock-sim` and the motor database.
//! [`Physics::sync`] recomputes when the revision, phase or units change; views read the cache (static balance at Mach 0.3, zero angle).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use bowshock_model::{ConfigId, MotorMount, Rocket, Stage};
use bowshock_motors::{Motor, MotorDb, FILE_ID_PREFIX};
use bowshock_sim::from_model::{self, Balance, BridgeError, Level, Phase, Warning};

use crate::checks::Checks;
use crate::health::{self, Flight};
use bowshock_ui::widgets::gauge::GaugeState;

/// Mach number of the builder's balance readout.
pub const BALANCE_MACH: f64 = 0.3;

/// Where the user's own motors live: the `.eng` and `.rse` files they loaded, the thrust curves stored in imported OpenRocket files (kept as `.eng`) and the ThrustCurve.org downloads (`<motorId>.motor`).
/// `$BOWSHOCK_MOTORS_DIR`, else `~/.config/bowshock/motors/`.
pub fn user_motors_dir() -> Option<PathBuf> {
    crate::env::default_motors_dir()
}

/// Where a motor in the database came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotorOrigin {
    /// The catalogue bundled with the app.
    Catalogue,
    /// Downloaded from ThrustCurve.org (and cached in [`user_motors_dir`]).
    Downloaded,
    /// One of the user's own `.eng` files.
    File,
}

/// Whether `db` already holds this motor: the same id, or the same curve data under another id (a user's `.eng` copy of a
/// catalogue motor).
fn has_motor(db: &MotorDb, m: &Motor) -> bool {
    db.motors.iter().any(|o| o.id == m.id || o.same_data(m))
}

/// Parses `.eng` text and appends the motors `db` lacks; returns `(added, skipped duplicates)`. Parse errors name file and line;
/// a same-designation motor with another curve is added as another motor.
pub fn import_eng(db: &mut MotorDb, name: &str, text: &str) -> Result<(usize, usize), String> {
    let parsed = bowshock_motors::parse_eng(text).map_err(|e| format!("{name} · line {}: {}", e.line, e.message))?;
    Ok(add_new(db, parsed))
}

/// Whether `name` is a RockSim engine file (`.rse`); anything else is read as RASP.
fn is_rse(name: &str) -> bool {
    Path::new(name).extension().is_some_and(|x| x.eq_ignore_ascii_case("rse"))
}

/// Parses `.rse` text and appends the motors `db` does not hold yet, like [`import_eng`]; the error is `Name.rse · <why>`.
pub fn import_rse(db: &mut MotorDb, name: &str, text: &str) -> Result<(usize, usize), String> {
    let parsed = bowshock_motors::parse_rse(text).map_err(|e| format!("{name} · {e}"))?;
    Ok(add_new(db, parsed))
}

/// Appends the motors of `parsed` that `db` does not hold yet; returns `(added, skipped)`.
fn add_new(db: &mut MotorDb, parsed: Vec<Motor>) -> (usize, usize) {
    let total = parsed.len();
    let mut added = 0;
    for motor in parsed {
        if !has_motor(db, &motor) {
            db.upsert(motor);
            added += 1;
        }
    }
    (added, total - added)
}

/// [`import_rse`] for a name ending in `.rse`, else [`import_eng`].
fn import_text(db: &mut MotorDb, name: &str, text: &str) -> Result<(usize, usize), String> {
    if is_rse(name) {
        import_rse(db, name, text)
    } else {
        import_eng(db, name, text)
    }
}

/// The RASP `.eng` text of `motor` (full precision, so reading it back gives the same [`Motor::id`]).
fn eng_text(motor: &Motor) -> String {
    let mut out = String::new();
    for line in &motor.comments {
        out.push_str(&format!("; {line}\n"));
    }
    let delays = if motor.delays.is_empty() { "P".to_string() } else { motor.delays.iter().map(ToString::to_string).collect::<Vec<_>>().join("-") };
    out.push_str(&format!(
        "{} {} {} {} {} {} {}\n",
        motor.designation,
        motor.diameter * 1000.0,
        motor.length * 1000.0,
        delays,
        motor.propellant_mass,
        motor.total_mass,
        motor.manufacturer
    ));
    for (t, f) in &motor.points {
        out.push_str(&format!("{t} {f}\n"));
    }
    out
}

/// Writes `motor` into the user motors directory `dir` as `<designation>-<hash>.eng`, where the next start loads it.
fn keep_as_eng(dir: &Path, motor: &Motor) -> Result<(), String> {
    if motor.designation.split_whitespace().count() != 1 || motor.designation.contains(['/', '\\', ':']) {
        return Err(format!("`{}` cannot be a file name", motor.designation));
    }
    let name = format!("{}-{}.eng", motor.designation, motor.id.trim_start_matches(FILE_ID_PREFIX));
    std::fs::create_dir_all(dir).and_then(|()| std::fs::write(dir.join(name), eng_text(motor))).map_err(|e| e.to_string())
}

/// Loads the user motors directory into `db`: cached downloads (`*.motor`, replacing the catalogue's copy), then every `.eng`/`.rse` by name.
/// Unreadable files are skipped with a note on stderr. Returns the ids of the cached downloads.
fn load_dir(db: &mut MotorDb, dir: &Path) -> HashSet<String> {
    let (cached, failed) = bowshock_motors::load_cached(dir);
    for (path, e) in failed {
        log::warn!("cached motor {} skipped: {e}", path.display());
    }
    let downloaded = cached.iter().map(|m| m.id.clone()).collect();
    for motor in cached {
        db.upsert(motor);
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return downloaded;
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("eng") || x.eq_ignore_ascii_case("rse")))
        .collect();
    files.sort();
    for file in files {
        let name = file.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let result = std::fs::read_to_string(&file).map_err(|e| format!("{name}: {e}")).and_then(|text| import_text(db, &name, &text));
        if let Err(e) = result {
            log::warn!("motor file skipped: {e}");
        }
    }
    downloaded
}

/// Imports `paths` into `db`, copying each good file into `dir`; returns the notice and whether the catalogue changed.
fn import_files(db: &mut MotorDb, dir: Option<&Path>, paths: &[PathBuf]) -> (String, bool) {
    let mut notes = Vec::new();
    let mut changed = false;
    for path in paths {
        let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => {
                notes.push(format!("{name}: cannot read ({e})"));
                continue;
            }
        };
        match import_text(db, &name, &text) {
            Err(e) => notes.push(e),
            Ok((added, skipped)) => {
                changed |= added != 0;
                if let Some(dir) = dir {
                    if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(dir.join(&name), &text)) {
                        notes.push(format!("{name}: loaded, but not kept for next time ({e})"));
                    }
                }
                let plural = if added == 1 { "motor" } else { "motors" };
                notes.push(if skipped == 0 {
                    format!("Loaded {added} {plural} from {name}")
                } else {
                    format!("Loaded {added} {plural} from {name} ({skipped} already known)")
                });
            }
        }
    }
    (notes.join(" · "), changed)
}

/// Cached physics of the open document. See the module docs.
pub struct Physics {
    motors: MotorDb,
    motor_revision: u64,
    /// Where the user's motors are kept (`None`: nowhere, as in tests).
    motors_dir: Option<PathBuf>,
    /// Ids of the motors downloaded from ThrustCurve.org (cached or fetched this session).
    downloaded: HashSet<String>,
    /// What is flying: the whole stack or only the upper stages. A view setting, not part of the document.
    phase: Phase,
    /// The document revision and phase the cache was computed for.
    computed_for: Option<(u64, Phase)>,
    /// The `(revision, phase)` last logged to `bowshock::physics` (deferred while live-editing).
    logged_for: Option<(u64, Phase)>,
    /// Warning/error messages already logged, to avoid repeating unchanged messages across revisions.
    logged_warns: HashSet<String>,
    logged_errs: HashSet<String>,
    logged_health_issues: HashSet<String>,
    #[cfg(feature = "cfd")]
    /// Whether the flight flies the solved jet's effect on the base where the CFD table has it (opt-in, DESIGN3D item 58: [`crate::cfd_plan::power_on_requested`] at start-up);
    /// off, it keeps the build-up's exit-area correction of the motor-on base.
    pub solved_jet: bool,
    /// The CFD plan of the stack from each stage (index `k` is model stage `k + 1`).
    #[cfg(feature = "cfd")]
    cfd_plans: Vec<Result<crate::cfd_plan::Plan, String>>,
    /// The units `cfd_plans` was made in.
    #[cfg(feature = "cfd")]
    cfd_units: Option<bowshock_ui::units::UnitSystem>,
    liftoff: Result<Balance, BridgeError>,
    burnout: Result<Balance, BridgeError>,
    warnings: Vec<Warning>,
    /// The health list of the rocket as a carried part would leave it (see [`show_warnings`](Self::show_warnings)), shown in
    /// place of `warnings` while the carry lasts.
    previewed: Option<Vec<Warning>>,
    /// What the flight (default launch, whole stack) says is wrong: a fin set flutters, an ejection delay is off. Counted by
    /// [`issues`](Physics::issues) beside `warnings`, and kept while a previewed list is shown.
    flight_issues: Vec<Warning>,
    /// The checks that are on and their thresholds (Preferences > Checks): the user's, which the open rocket's own overrides are
    /// applied to ([`Checks::with_overrides`]) wherever the health list and the flight issues are judged.
    checks: Checks,
    /// `checks` changed since the flight issues were last made.
    checks_changed: bool,
    /// The flight of the document at revision `flight_for`, which the Inspector's chips judge against.
    flight: Option<Rc<Flight>>,
    flight_for: Option<u64>,
    stages: Vec<Stage>,
    /// Margin of every configuration (whole stack, liftoff), in the document's order.
    config_margins: Vec<(ConfigId, Option<f64>)>,
    gauge: GaugeState,
}

impl Default for Physics {
    fn default() -> Self {
        Physics::new()
    }
}

impl Physics {
    /// An empty cache with the bundled motor database.
    pub fn new() -> Self {
        Physics::with_motors_dir(None)
    }

    /// The cache with the user's motors from `env.motors_dir` added to the bundled database.
    pub fn from_env(env: &crate::env::Env) -> Self {
        Physics::with_motors_dir(env.motors_dir.clone())
    }

    fn with_motors_dir(motors_dir: Option<PathBuf>) -> Self {
        let (motors, downloaded) = Physics::initial_motors(motors_dir.as_deref());
        Physics {
            motors,
            motor_revision: 0,
            motors_dir,
            downloaded,
            phase: Phase::Full,
            computed_for: None,
            logged_for: None,
            logged_warns: HashSet::new(),
            logged_errs: HashSet::new(),
            logged_health_issues: HashSet::new(),
            #[cfg(feature = "cfd")]
            solved_jet: crate::cfd_plan::power_on_requested(),
            #[cfg(feature = "cfd")]
            cfd_plans: Vec::new(),
            #[cfg(feature = "cfd")]
            cfd_units: None,
            liftoff: Err(BridgeError::EmptyRocket),
            burnout: Err(BridgeError::EmptyRocket),
            warnings: Vec::new(),
            previewed: None,
            flight_issues: Vec::new(),
            checks: Checks::default(),
            checks_changed: false,
            flight: None,
            flight_for: None,
            stages: Vec::new(),
            config_margins: Vec::new(),
            gauge: GaugeState::new(0.0),
        }
    }

    /// The bundled catalogue plus the user's directory, and the ids of the cached downloads. The catalogue decodes in a few
    /// milliseconds, so this runs at startup.
    fn initial_motors(dir: Option<&Path>) -> (MotorDb, HashSet<String>) {
        let mut db = MotorDb::bundled();
        let downloaded = dir.map(|dir| load_dir(&mut db, dir)).unwrap_or_default();
        (db, downloaded)
    }

    /// Where motor `index` came from.
    pub fn motor_origin(&self, index: usize) -> MotorOrigin {
        let id = self.motors.motors.get(index).map_or("", |m| m.id.as_str());
        if id.starts_with(FILE_ID_PREFIX) {
            MotorOrigin::File
        } else if self.downloaded.contains(id) {
            MotorOrigin::Downloaded
        } else {
            MotorOrigin::Catalogue
        }
    }

    /// Loads the user's `.eng` and `.rse` files (from the file dialog), keeps copies in [`user_motors_dir`], and returns the notice.
    pub fn load_user_motors(&mut self, paths: &[PathBuf]) -> String {
        let (notice, changed) = import_files(&mut self.motors, self.motors_dir.as_deref(), paths);
        log::info!("motor database: imported {} file(s): {notice}", paths.len());
        if changed {
            self.motor_catalog_changed();
        }
        notice
    }

    /// Adds a motor downloaded from ThrustCurve.org (replacing the catalogue's copy) and caches it in [`user_motors_dir`].
    /// Returns its index and, when the cache write failed, why.
    pub fn add_downloaded(&mut self, motor: Motor) -> (usize, Option<String>) {
        let kept = self.motors_dir.as_deref().map(|dir| bowshock_motors::save_cached(dir, &motor, &bowshock_motors::today()));
        let note = match kept {
            Some(Err(e)) => Some(format!("{}: downloaded, but not kept for next time ({e})", motor.designation)),
            _ => None,
        };
        log::info!("motor database: added downloaded motor {} ({})", motor.designation, motor.id);
        self.downloaded.insert(motor.id.clone());
        // A motor that was missing changes the balance and the warnings of the document already computed.
        (self.upsert_motor(motor), note)
    }

    /// Adds a motor made from a thrust curve stored in an OpenRocket file ([`Motor::renamed`]) and keeps it as an `.eng` in the motors directory.
    /// It is a file motor ([`MotorOrigin::File`]). Returns why it could not be kept, if so.
    pub fn add_embedded(&mut self, motor: Motor) -> Option<String> {
        let note = self
            .motors_dir
            .as_deref()
            .and_then(|dir| keep_as_eng(dir, &motor).err())
            .map(|e| format!("{}: thrust curve not kept for next time ({e})", motor.designation));
        self.upsert_motor(motor);
        note
    }

    /// Makes the motors `rocket` carries ([`Rocket::carried`]) available: unknown ids are added (not kept on disk), same-curve copies change nothing,
    /// a different curve under a known id becomes `eng:<hash>` and the rocket follows. Returns a notice for each of the latter.
    pub fn adopt_motor_copies(&mut self, rocket: &mut Rocket) -> Vec<String> {
        let mut notices = Vec::new();
        for copy in rocket.carried().motors.clone() {
            if copy.id.is_empty() {
                continue;
            }
            let mut motor = from_model::motor_from_copy(&copy);
            match self.motors.get(&copy.id) {
                None => {}
                Some(have) if have.content_hash() == motor.content_hash() => continue,
                Some(_) => {
                    motor.id = motor.file_id();
                    log::info!("motor {} ({}): document's thrust curve differs from the catalogue's, kept as {}", motor.designation, copy.id, motor.id);
                    rocket.rename_motor_id(&copy.id, &motor.id);
                    notices.push(format!(
                        "{}: this rocket keeps its own thrust curve; pick the catalogue's in the motor picker to use it instead",
                        motor.designation
                    ));
                }
            }
            log::info!("motor database: adopted {} ({}) carried by the document", motor.designation, motor.id);
            self.upsert_motor(motor);
        }
        notices
    }

    /// The motor database.
    pub fn motors(&self) -> &MotorDb {
        &self.motors
    }

    /// Changes whenever the motor catalogue's contents change, including in-place replacements.
    pub fn motor_revision(&self) -> u64 {
        self.motor_revision
    }

    fn motor_catalog_changed(&mut self) {
        self.motor_revision += 1;
        self.computed_for = None;
        self.logged_for = None;
        self.flight_for = None;
    }

    fn upsert_motor(&mut self, motor: Motor) -> usize {
        if let Some(i) = self.motors.position(&motor.id).filter(|&i| self.motors.motors[i] == motor) {
            return i;
        }
        self.motor_catalog_changed();
        self.motors.upsert(motor)
    }

    /// The phase on show.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Chooses the phase on show (the next [`sync`](Self::sync) recomputes).
    pub fn set_phase(&mut self, phase: Phase) {
        self.phase = phase;
    }

    /// Recomputes if `revision`, the phase or the units changed; returns whether it did. With `live` the flight (and its issues) is not reflown;
    /// the first sync after the release flies it.
    pub fn sync(&mut self, rocket: &Rocket, revision: u64, units: bowshock_ui::units::UnitSystem, live: bool) -> bool {
        let geom_same = self.computed_for == Some((revision, self.phase));
        let fly = !live && self.flight_for != Some(revision);
        let log_balance = !live && self.logged_for != self.computed_for;
        if geom_same && !fly && !log_balance && !self.checks_changed && self.cfd_units_unchanged(units) {
            return false;
        }
        if !geom_same {
            // A phase that no longer exists (stages were removed) falls back to the whole stack.
            let stages = rocket.stages();
            if self.phase.first_stage() > stages.len().max(1) {
                self.phase = Phase::Full;
            }
            self.compute(rocket, stages);
            self.computed_for = Some((revision, self.phase));
        }
        if !live && self.logged_for != self.computed_for {
            self.log_balance(revision);
            self.logged_for = self.computed_for;
        }
        if fly {
            self.flight = health::fly(rocket, &self.motors).map(Rc::new);
            self.flight_for = Some(revision);
        }
        if fly || self.checks_changed {
            let checks = self.checks.with_overrides(rocket);
            self.flight_issues = self.flight.as_deref().map(|f| health::issues(rocket, &self.motors, f, &checks)).unwrap_or_default();
            self.checks_changed = false;
            self.log_health(revision, &checks);
        }
        #[cfg(feature = "cfd")]
        {
            self.cfd_plans = (1..=self.stages.len().max(1))
                .map(|stage| {
                    let phase = if stage <= 1 { Phase::Full } else { Phase::UpperFrom(stage) };
                    from_model::vehicle(rocket, &self.motors, phase).map_err(|e| e.to_string()).and_then(|v| crate::cfd_plan::plan(rocket, &v, units))
                })
                .collect();
            self.cfd_units = Some(units);
        }
        true
    }

    #[cfg(feature = "cfd")]
    /// The CFD plan of the stack from model stage `stage` (1 is the whole rocket), cached per revision and units.
    pub fn cfd_plan(&self, stage: usize) -> Option<&Result<crate::cfd_plan::Plan, String>> {
        self.cfd_plans.get(stage.checked_sub(1)?)
    }

    #[cfg(feature = "cfd")]
    /// The stored CFD drag table the stack from `stage` flies on, or why it flies on the build-up instead.
    pub fn drag_table(&self, rocket: &Rocket, stage: usize) -> Result<bowshock_sim::DragTable, String> {
        let Some(table) = rocket.cfd_table(stage as u32) else {
            return Err("No CFD table for this rocket yet: solve one in Analyze > CFD table. Flying on Extended.".to_string());
        };
        match self.cfd_plan(stage) {
            Some(Ok(plan)) if plan.geometry == table.geometry => {
                // the solved jet's effect on the base is opt-in (DESIGN3D item 58): by default the flight keeps the build-up's exit-area correction
                let jet = self.solved_jet.then(|| plan.jet()).flatten();
                Ok(bowshock_sim::DragTable::from_cfd(table, jet.as_ref()))
            }
            Some(Ok(_)) | None => Err("CFD table is stale (the rocket changed): flying on Extended.".to_string()),
            Some(Err(why)) => Err(format!("CFD cannot model this rocket ({why}): flying on Extended.")),
        }
    }

    #[cfg(feature = "cfd")]
    fn cfd_units_unchanged(&self, units: bowshock_ui::units::UnitSystem) -> bool {
        self.cfd_units == Some(units)
    }

    #[cfg(not(feature = "cfd"))]
    fn cfd_units_unchanged(&self, _units: bowshock_ui::units::UnitSystem) -> bool {
        true
    }

    fn compute(&mut self, rocket: &Rocket, stages: Vec<Stage>) {
        self.liftoff = from_model::balance(rocket, &self.motors, self.phase, BALANCE_MACH, 0.0, true);
        self.burnout = from_model::balance(rocket, &self.motors, self.phase, BALANCE_MACH, 0.0, false);
        self.warnings = self.warnings_for(rocket, self.liftoff.as_ref().ok());
        self.stages = stages;
        self.config_margins = rocket.configurations().iter().map(|c| (c.id, self.margin_of(rocket, c.id))).collect();
        if let Ok(balance) = &self.liftoff {
            self.gauge.set(balance.margin_cal as f32);
        }
    }

    fn log_balance(&mut self, revision: u64) {
        let info_on = log::log_enabled!(target: "bowshock::physics", log::Level::Info);
        let warn_on = log::log_enabled!(target: "bowshock::physics", log::Level::Warn);
        if !info_on && !warn_on {
            return;
        }
        let (mut warns, mut errs) = (0usize, 0usize);
        let mut next_warns = HashSet::new();
        let mut new_warns: Vec<&str> = Vec::new();
        for w in &self.warnings {
            match w.level {
                Level::Warn => {
                    warns += 1;
                    if next_warns.insert(w.message.clone()) && !self.logged_warns.contains(&w.message) && new_warns.len() < 5 {
                        new_warns.push(w.message.as_str());
                    }
                }
                Level::Err => errs += 1,
                Level::Ok => {}
            }
        }
        if info_on {
            let phase = match self.phase {
                Phase::Full => "full".to_string(),
                Phase::UpperFrom(k) => format!("stage{k}+"),
            };
            let warn_suffix = if new_warns.is_empty() {
                String::new()
            } else {
                let items = new_warns.iter().map(|m| format!("\"{m}\"")).collect::<Vec<_>>().join(", ");
                format!(" warn_msgs=[{items}]")
            };
            match &self.liftoff {
                Ok(b) => {
                    let mass = if b.mass < 1.0 { format!("{:.1}g", b.mass * 1000.0) } else { format!("{:.3}kg", b.mass) };
                    log::info!(
                        target: "bowshock::physics",
                        "rev={revision} phase={phase} mass={mass} cg={:.3}m cp={:.3}m margin={:.2}cal warn={warns} err={errs}{warn_suffix}",
                        b.cg,
                        b.cp,
                        b.margin_cal,
                    );
                }
                Err(e) => {
                    log::info!(
                        target: "bowshock::physics",
                        "rev={revision} phase={phase} balance=none({e}) warn={warns} err={errs}{warn_suffix}",
                    );
                }
            }
            self.logged_warns = next_warns;
        }
        if warn_on {
            let mut next_errs = HashSet::with_capacity(errs);
            for w in self.warnings.iter().filter(|w| w.level == Level::Err) {
                if !self.logged_errs.contains(&w.message) {
                    log::warn!(target: "bowshock::physics", "rev={revision} err=\"{}\"", w.message);
                }
                next_errs.insert(w.message.clone());
            }
            self.logged_errs = next_errs;
        }
    }

    fn log_health(&mut self, revision: u64, checks: &Checks) {
        let Some(flight) = self.flight.as_deref() else {
            self.logged_health_issues.clear();
            return;
        };
        let info_on = log::log_enabled!(target: "bowshock::health", log::Level::Info);
        let warn_on = log::log_enabled!(target: "bowshock::health", log::Level::Warn);
        if !info_on && !warn_on {
            return;
        }
        let flutter_min = flight.flutter.as_ref().map(|a| a.min_margin()).filter(|m| m.is_finite());
        if info_on {
            let flutter = flutter_min.map_or_else(|| "none".to_string(), |m| format!("{m:.2}x"));
            let flutter_detail = match flight.flutter.as_ref() {
                Some(analysis) => {
                    let gov = analysis.governing();
                    let vf = analysis.trace.worst().flutter_velocity;
                    let vf_s = if vf.is_finite() { format!("{vf:.2}m/s") } else { "none".to_string() };
                    format!(" vf={vf_s} G={:.3}GPa tip2tip={}", gov.fin.shear_modulus / 1e9, gov.tip_to_tip)
                }
                None => String::new(),
            };
            let delay = flight.optimum_delay.map_or_else(|| "none".to_string(), |d| format!("{d:.1}s"));
            let descent = if flight.descent_rates.is_empty() {
                "none".to_string()
            } else {
                flight.descent_rates.iter().map(|(name, r)| format!("{name}:{r:.1}m/s")).collect::<Vec<_>>().join(",")
            };
            log::info!(
                target: "bowshock::health",
                "rev={revision} flutter_min={flutter}{flutter_detail} optimum_delay={delay} descent={descent} joints={} issues={}",
                flight.joints.len(),
                self.flight_issues.len(),
            );
        }
        if warn_on {
            if let (Some(analysis), Some(margin)) = (flight.flutter.as_ref(), flutter_min) {
                let min = checks.flutter_min();
                if margin < min {
                    let gov = analysis.governing();
                    let vf = analysis.trace.worst().flutter_velocity;
                    log::warn!(
                        target: "bowshock::health",
                        "rev={revision} flutter_min={margin:.2}x below={min:.2}x fin=\"{}\" vf={vf:.2}m/s G={:.3}GPa tip2tip={}",
                        gov.name,
                        gov.fin.shear_modulus / 1e9,
                        gov.tip_to_tip,
                    );
                }
            }
            let mut next_issues = HashSet::with_capacity(self.flight_issues.len());
            for w in &self.flight_issues {
                if !self.logged_health_issues.contains(&w.message) {
                    log::warn!(target: "bowshock::health", "rev={revision} issue=\"{}\"", w.message);
                }
                next_issues.insert(w.message.clone());
            }
            self.logged_health_issues = next_issues;
        }
    }

    /// The margin the whole stack would have in configuration `id` at liftoff.
    fn margin_of(&self, rocket: &Rocket, id: ConfigId) -> Option<f64> {
        let mut copy = rocket.clone();
        copy.select_configuration(id);
        from_model::balance(&copy, &self.motors, Phase::Full, BALANCE_MACH, 0.0, true).ok().map(|b| b.margin_cal)
    }

    /// Mass, length, CG, CP and margin of the phase on show at liftoff; `None` for a rocket without parts.
    pub fn balance(&self) -> Option<&Balance> {
        self.liftoff.as_ref().ok()
    }

    /// The liftoff balance of the phase on show for another rocket (a preview of an edit that has not been made); `None` when it
    /// has no balance.
    pub fn balance_of(&self, rocket: &Rocket) -> Option<Balance> {
        from_model::balance(rocket, &self.motors, self.phase, BALANCE_MACH, 0.0, true).ok()
    }

    /// Points the gauge at `margin` (a previewed one), or at the committed margin again when it is `None`.
    pub fn show_margin(&mut self, margin: Option<f64>) {
        if let Some(margin) = margin.or_else(|| self.balance().map(|b| b.margin_cal)) {
            self.gauge.set(margin as f32);
        }
    }

    /// The health list of `rocket` with its liftoff `balance` (`None`: it has none, judged as weightless).
    pub fn warnings_for(&self, rocket: &Rocket, balance: Option<&Balance>) -> Vec<Warning> {
        let none = Balance { mass: 0.0, length: 0.0, reference_diameter: 0.0, cg: 0.0, cp: 0.0, margin_cal: 0.0, cn_alpha: 0.0, motor_mass: 0.0 };
        from_model::warnings_with(rocket, &self.motors, balance.unwrap_or(&none), &self.checks.with_overrides(rocket).limits())
    }

    /// Judges by `checks` from the next [`sync`](Self::sync) on: the health list and the flight's issues are made again.
    pub fn set_checks(&mut self, checks: &Checks) {
        if self.checks != *checks {
            self.checks = checks.clone();
            self.checks_changed = true;
            self.computed_for = None;
            self.logged_for = None;
        }
    }

    /// Shows `warnings` (the health of a previewed rocket) in place of the document's, or the document's again when `None`.
    pub fn show_warnings(&mut self, warnings: Option<Vec<Warning>>) {
        self.previewed = warnings;
    }

    /// The same with the motors burned out (casings only).
    #[cfg(any(test, feature = "test-support"))]
    pub fn burnout(&self) -> Option<&Balance> {
        self.burnout.as_ref().ok()
    }

    /// Why there is no balance (an empty rocket, a motor that is not in the database).
    #[cfg(any(test, feature = "test-support"))]
    pub fn error(&self) -> Option<&BridgeError> {
        self.liftoff.as_ref().err()
    }

    /// The flight of the document the health chips and the status strip judge against; `None` when the rocket cannot fly.
    pub fn flight(&self) -> Option<Rc<Flight>> {
        self.flight.clone()
    }

    /// The health list of the active configuration, worst first within each topic, including `Ok` readings.
    pub fn warnings(&self) -> &[Warning] {
        self.previewed.as_deref().unwrap_or(&self.warnings)
    }

    /// The warnings that are not mere `Ok` readings, and what the flight flags: what the status strip's chip counts.
    pub fn issues(&self) -> impl Iterator<Item = &Warning> {
        self.warnings().iter().chain(&self.flight_issues).filter(|w| w.level != Level::Ok)
    }

    /// The worst level among [`issues`](Self::issues), `Ok` when there are none.
    pub fn worst(&self) -> Level {
        self.issues().map(|w| w.level).max().unwrap_or(Level::Ok)
    }

    /// The stages of the document, firing order (stage 1 first).
    pub fn stages(&self) -> &[Stage] {
        &self.stages
    }

    /// Whether the rocket has more than one stage (the Phase switch appears).
    pub fn is_staged(&self) -> bool {
        self.stages.len() > 1
    }

    /// The margin of configuration `id` (whole stack at liftoff) for the config menu, `None` when it cannot be computed.
    pub fn config_margin(&self, id: ConfigId) -> Option<f64> {
        self.config_margins.iter().find(|(c, _)| *c == id).and_then(|(_, m)| *m)
    }

    /// The motor mounts of `rocket` that belong to model stage `stage` (from 1), fore to aft.
    pub fn mounts_of_stage(&self, rocket: &Rocket, stage: usize) -> Vec<MotorMount> {
        let Some(stage) = self.stages.iter().find(|s| s.index == stage) else {
            return Vec::new();
        };
        rocket.motor_mounts().into_iter().filter(|m| stage.mounts.contains(&m.id)).collect()
    }

    /// The margin gauge the status strip draws; animated, see [`GaugeState`].
    pub fn gauge(&self) -> &GaugeState {
        &self.gauge
    }

    /// Advances the gauge animation.
    pub fn tick(&mut self, now: std::time::Instant) {
        self.gauge.tick(now);
    }

    /// Whether the gauge needs frame ticks.
    pub fn animating(&self) -> bool {
        self.gauge.moving()
    }

    /// Jumps the gauge to the current margin without animating (after loading a document).
    pub fn snap_gauge(&mut self) {
        if let Ok(balance) = &self.liftoff {
            self.gauge.snap(balance.margin_cal as f32);
        }
    }
}

#[cfg(test)]
mod tests;
