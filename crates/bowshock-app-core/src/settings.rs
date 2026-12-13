//! App settings kept per user in `~/.config/bowshock/settings.json` (or `$BOWSHOCK_SETTINGS_FILE`): units, theme, where CFD solves run ([`Compute`]),
//! the local device ([`LocalSolver`]) and part placement. A missing, unreadable or malformed file is the defaults; unknown keys are ignored.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use bowshock_ui::units::UnitSystem;

use crate::render::scene::InsideView;

/// What is stored on disk: the unit symbol chosen for each [`bowshock_ui::units::Family`], by its key.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    units: BTreeMap<String, String>,
    /// Kept as loose JSON so a value an older or newer build wrote cannot cost the unit set.
    #[serde(default)]
    compute: Option<serde_json::Value>,
    /// `"dark"` or `"light"` (loose, like `compute`).
    #[serde(default)]
    theme: Option<serde_json::Value>,
    /// `"auto"` or `"cpu"` (loose, like `compute`).
    #[serde(default)]
    solver: Option<serde_json::Value>,
    /// `"drag"` or `"click"` (loose, like `compute`).
    #[serde(default)]
    placing: Option<serde_json::Value>,
    /// `true` when Preferences > Experimental > CFD is on (loose, like `compute`). Kept whether or not this build has the `cfd`
    /// feature, so a build without it never switches a user's choice off.
    #[serde(default)]
    experimental_cfd: Option<serde_json::Value>,
    /// `false` when Preferences > Appearance > Satellite imagery is off (loose, like `compute`).
    #[serde(default)]
    imagery: Option<serde_json::Value>,
    /// `false` when Preferences > Appearance > Terrain is off (loose, like `compute`).
    #[serde(default)]
    terrain: Option<serde_json::Value>,
    /// Preferences > Checks: which checks are off and their thresholds (loose, like `compute`).
    #[serde(default)]
    checks: Option<serde_json::Value>,
    /// `false` when Preferences > About > Check for updates at start-up is off (loose, like `compute`).
    #[serde(default)]
    check_updates: Option<serde_json::Value>,
    /// Preferences > Editor > Build view: `"2d"` or `"3d"` (loose, like `compute`).
    #[serde(default)]
    view: Option<serde_json::Value>,
    /// Preferences > Editor > Build view: `"solid"`, `"cutaway"` or `"xray"` (loose, like `compute`).
    #[serde(default)]
    shell: Option<serde_json::Value>,
    /// Copies a new radial part gets at start-up (loose, like `compute`).
    #[serde(default)]
    symmetry: Option<serde_json::Value>,
    /// Angle snap at start-up, degrees (loose, like `compute`).
    #[serde(default)]
    angle_snap: Option<serde_json::Value>,
}

/// How parts are placed in Build at start-up (Preferences > Editor): the symmetry count of a new radial part and the angle snap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// One of [`Placement::SYMMETRY`].
    pub symmetry: u8,
    /// One of [`Placement::ANGLE_SNAP`], degrees (0 for none).
    pub angle_snap: u8,
}

impl Default for Placement {
    fn default() -> Self {
        Placement { symmetry: 3, angle_snap: 0 }
    }
}

impl Placement {
    /// The symmetry counts on offer, with their labels.
    pub const SYMMETRY: [(u8, &'static str); 6] = [(1, "1"), (2, "2"), (3, "3"), (4, "4"), (6, "6"), (8, "8")];
    /// The angle snaps on offer, degrees, with their labels.
    pub const ANGLE_SNAP: [(u8, &'static str); 3] = [(0, "off"), (15, "15°"), (45, "45°")];

    fn load(symmetry: Option<&serde_json::Value>, angle_snap: Option<&serde_json::Value>) -> Placement {
        let pick = |v: Option<&serde_json::Value>, options: &[(u8, &str)], default: u8| {
            v.and_then(serde_json::Value::as_u64).and_then(|n| options.iter().find(|(o, _)| u64::from(*o) == n)).map_or(default, |(o, _)| *o)
        };
        let d = Placement::default();
        Placement { symmetry: pick(symmetry, &Self::SYMMETRY, d.symmetry), angle_snap: pick(angle_snap, &Self::ANGLE_SNAP, d.angle_snap) }
    }
}

/// How the Build view starts: 2D or 3D, and the shell view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartView {
    /// 3D (else the side-on 2D profile).
    pub three_d: bool,
    /// Solid, Cutaway or X-ray.
    pub shell: InsideView,
}

impl Default for StartView {
    fn default() -> Self {
        StartView { three_d: false, shell: InsideView::Solid }
    }
}

impl StartView {
    /// The shell views a start can use, with their stored keys.
    pub const SHELLS: [(InsideView, &'static str); 3] = [(InsideView::Solid, "solid"), (InsideView::Cutaway, "cutaway"), (InsideView::XRay, "xray")];

    fn load(view: Option<&serde_json::Value>, shell: Option<&serde_json::Value>) -> StartView {
        let shell = shell.and_then(|v| v.as_str()).and_then(|s| Self::SHELLS.iter().find(|(_, k)| *k == s)).map_or(InsideView::Solid, |(v, _)| *v);
        StartView { three_d: view.and_then(|v| v.as_str()) == Some("3d"), shell }
    }

    fn shell_key(self) -> &'static str {
        Self::SHELLS.iter().find(|(v, _)| *v == self.shell).map_or("solid", |(_, k)| k)
    }
}

/// Which device the solves that run on this computer use.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LocalSolver {
    /// The GPU when there is one, else the CPU.
    #[default]
    Auto,
    /// The CPU only, even when a GPU is present.
    Cpu,
}

fn yes() -> bool {
    true
}

/// A computer the solves can run on besides this one: its GPU over SSH (`bowshock_cfd::remote`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    /// `user@host` or an `ssh` alias.
    pub target: String,
    /// The SSH port when it is not 22.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Switched on: used by the solves. A machine that is off is never contacted.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// A name for the list; the target when there is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Machine {
    /// A machine from the text of the target field: `user@host`, or `user@host:port` for an SSH port other than 22. Switched on.
    #[cfg(any(feature = "cfd", test))]
    pub fn parse(text: &str) -> Machine {
        let text = text.trim();
        if let Some((target, port)) = text.rsplit_once(':') {
            if let Ok(port) = port.parse::<u16>() {
                return Machine { target: target.trim().to_string(), port: Some(port), enabled: true, label: None };
            }
        }
        Machine { target: text.to_string(), port: None, enabled: true, label: None }
    }

    /// What names the machine in the settings: `user@host`, or `user@host:port`.
    pub fn key(&self) -> String {
        match self.port {
            Some(p) => format!("{}:{p}", self.target),
            None => self.target.clone(),
        }
    }

    /// The label, or the target.
    pub fn name(&self) -> String {
        self.label.as_deref().map(str::trim).filter(|l| !l.is_empty()).map_or_else(|| self.key(), str::to_string)
    }

    /// The SSH host, when a target is typed in.
    pub fn host(&self) -> Option<Host> {
        (!self.target.trim().is_empty()).then(|| Host { target: self.target.trim().to_string(), port: self.port })
    }
}

/// An SSH destination: what `bowshock_cfd::remote::RemoteHost` is, kept here so the settings compile without the `cfd` feature.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Host {
    /// `user@host` or an alias of the user's ssh config.
    pub target: String,
    /// The SSH port when it is not 22.
    pub port: Option<u16>,
}

/// One computer a solve can run on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MachineRef {
    /// This computer.
    This,
    /// The machine with this [`Machine::key`].
    Machine(String),
}

/// How the solves use the machines that are switched on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// All on one machine.
    Pick(MachineRef),
    /// The Mach numbers are shared out over every switched-on machine, each taking the next when it is free.
    Share,
}

/// Where a solve runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Where {
    /// This computer (its GPU, else its CPU).
    This,
    /// A machine over SSH.
    Remote {
        /// What the screen calls it.
        name: String,
        /// How to reach it.
        host: Host,
    },
}

impl Where {
    /// What the screen calls it.
    #[cfg(any(feature = "cfd", test))]
    pub fn name(&self) -> &str {
        match self {
            Where::This => "This computer",
            Where::Remote { name, .. } => name,
        }
    }
}

/// Where the CFD solves run: this computer and the machines added in Preferences, each switched on or off, used one at a time or
/// all together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compute {
    /// The machines besides this computer.
    #[serde(default)]
    pub machines: Vec<Machine>,
    /// Whether this computer takes part.
    #[serde(default = "yes")]
    pub use_this_computer: bool,
    /// One machine, or all that are on.
    pub mode: Mode,
}

impl Default for Compute {
    fn default() -> Self {
        Compute { machines: Vec::new(), use_this_computer: true, mode: Mode::Pick(MachineRef::This) }
    }
}

impl Compute {
    /// Reads the `compute` of a settings file, this build's form or the one before it (`{"mode":"remote","target":…}`: one switched-on
    /// machine, picked; `{"mode":"local"}`: this computer). `None` for anything else.
    pub fn from_json(value: serde_json::Value) -> Option<Compute> {
        if value.get("machines").is_some() {
            return serde_json::from_value(value).ok();
        }
        match value.get("mode")?.as_str()? {
            "local" => Some(Compute::default()),
            "remote" => {
                let target = value.get("target")?.as_str()?.to_string();
                let port = value.get("port").and_then(|p| p.as_u64()).and_then(|p| u16::try_from(p).ok());
                let machine = Machine { target, port, enabled: true, label: None };
                Some(Compute { mode: Mode::Pick(MachineRef::Machine(machine.key())), machines: vec![machine], ..Compute::default() })
            }
            _ => None,
        }
    }

    /// The machine with this key.
    pub fn machine(&self, key: &str) -> Option<&Machine> {
        self.machines.iter().find(|m| m.key() == key)
    }

    /// Where `r` runs, if it can be used now: this computer when it takes part, a machine that is on with a target.
    fn place(&self, r: &MachineRef) -> Option<Where> {
        match r {
            MachineRef::This => self.use_this_computer.then_some(Where::This),
            MachineRef::Machine(key) => {
                let m = self.machine(key).filter(|m| m.enabled)?;
                Some(Where::Remote { name: m.name(), host: m.host()? })
            }
        }
    }

    /// Everything that can be picked: this computer when it takes part, then the machines that are on.
    pub fn pickable(&self) -> Vec<(MachineRef, String)> {
        let this = self.use_this_computer.then(|| (MachineRef::This, "This computer".to_string()));
        let machines = self.machines.iter().filter(|m| m.enabled && m.host().is_some()).map(|m| (MachineRef::Machine(m.key()), m.name()));
        this.into_iter().chain(machines).collect()
    }

    /// Keeps the settings consistent after an edit: the picked machine is one that can be used (else the first that can, this
    /// computer first), and no two machines share a key.
    pub fn normalise(&mut self) {
        let mut seen = Vec::new();
        self.machines.retain(|m| {
            let key = m.key();
            let fresh = !m.target.trim().is_empty() && !seen.contains(&key);
            seen.push(key);
            fresh
        });
        if let Mode::Pick(r) = &self.mode {
            if self.place(r).is_none() {
                if let Some((first, _)) = self.pickable().into_iter().next() {
                    self.mode = Mode::Pick(first);
                }
            }
        }
    }

    #[cfg(any(feature = "cfd", test))]
    /// Where a solve runs now: the picked machine, or every one that is on. An error for the text of the solve screen when there is
    /// none.
    pub fn places(&self) -> Result<Vec<Where>, String> {
        match &self.mode {
            Mode::Pick(r) => self
                .place(r)
                .map(|w| vec![w])
                .ok_or_else(|| "The machine picked in Preferences > Compute is switched off; switch it on or pick another.".to_string()),
            Mode::Share => {
                let places: Vec<Where> = self.pickable().iter().filter_map(|(r, _)| self.place(r)).collect();
                if places.is_empty() {
                    Err("No machine is switched on in Preferences > Compute.".to_string())
                } else {
                    Ok(places)
                }
            }
        }
    }

    /// The one-line `Runs on:` text: the picked machine (with what its last test found, `devices` by key), or the machines shared.
    #[cfg(any(feature = "cfd", test))]
    pub fn runs_on(&self, devices: &std::collections::BTreeMap<String, String>) -> String {
        match &self.mode {
            Mode::Pick(MachineRef::This) => "This computer".to_string(),
            Mode::Pick(MachineRef::Machine(key)) => match (devices.get(key), self.machine(key)) {
                (Some(device), _) => device.clone(),
                (None, Some(m)) => m.name(),
                (None, None) => key.clone(),
            },
            Mode::Share => match self.places() {
                Ok(p) => format!("Shared: {} machine{}", p.len(), if p.len() == 1 { "" } else { "s" }),
                Err(_) => "Shared: no machine is on".to_string(),
            },
        }
    }
}

/// The user's settings.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// The display unit set.
    pub units: UnitSystem,
    /// Where the CFD solves run.
    pub compute: Compute,
    /// Dark theme (else light).
    pub dark: bool,
    /// The device local solves use.
    pub local_solver: LocalSolver,
    /// Parts are placed by clicking instead of dragging and dropping.
    pub click_to_place: bool,
    /// Preferences > Experimental > CFD: the CFD screens and solves are on. Only a build with the `cfd` feature offers the switch.
    pub experimental_cfd: bool,
    /// Preferences > Appearance > Satellite imagery: the Simulate map and 3D replay show (and download) satellite imagery of a site
    /// with a latitude and longitude. On by default.
    pub satellite_imagery: bool,
    /// Preferences > Appearance > Terrain: flights at a site with a latitude and longitude land on its terrain, which the 3D replay
    /// draws. On by default.
    pub terrain: bool,
    /// Preferences > Checks: the warnings and verdicts that are off and the thresholds that were changed.
    pub checks: crate::checks::Checks,
    /// Preferences > About > Check for updates at start-up. On by default.
    pub check_updates: bool,
    /// Preferences > Editor > Build view: how the Build view starts.
    pub start_view: StartView,
    /// Preferences > Editor > Placing: the symmetry count and angle snap Build starts with.
    pub placement: Placement,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            units: UnitSystem::default(),
            compute: Compute::default(),
            dark: true,
            local_solver: LocalSolver::default(),
            click_to_place: false,
            experimental_cfd: false,
            satellite_imagery: true,
            terrain: true,
            checks: crate::checks::Checks::default(),
            check_updates: true,
            start_view: StartView::default(),
            placement: Placement::default(),
        }
    }
}

impl Settings {
    /// The settings stored in `file`; the defaults when there is no file or it cannot be read.
    pub fn load(file: Option<&Path>) -> Settings {
        let stored: Stored = match file {
            None => Stored::default(),
            Some(f) => match std::fs::read_to_string(f) {
                Ok(text) => serde_json::from_str(&text).unwrap_or_else(|e| {
                    log::warn!("settings file {} could not be parsed, using defaults: {e}", f.display());
                    Stored::default()
                }),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Stored::default(),
                Err(e) => {
                    log::warn!("settings file {} could not be read, using defaults: {e}", f.display());
                    Stored::default()
                }
            },
        };
        let mut compute = stored.compute.and_then(Compute::from_json).unwrap_or_default();
        compute.normalise();
        let dark = stored.theme.as_ref().and_then(|v| v.as_str()) != Some("light");
        let local_solver = if stored.solver.as_ref().and_then(|v| v.as_str()) == Some("cpu") { LocalSolver::Cpu } else { LocalSolver::Auto };
        let click_to_place = stored.placing.as_ref().and_then(|v| v.as_str()) == Some("click");
        let experimental_cfd = stored.experimental_cfd.as_ref().and_then(|v| v.as_bool()) == Some(true);
        let satellite_imagery = stored.imagery.as_ref().and_then(|v| v.as_bool()) != Some(false);
        let terrain = stored.terrain.as_ref().and_then(|v| v.as_bool()) != Some(false);
        let checks = stored.checks.as_ref().map(crate::checks::Checks::from_json).unwrap_or_default();
        let check_updates = stored.check_updates.as_ref().and_then(|v| v.as_bool()) != Some(false);
        let start_view = StartView::load(stored.view.as_ref(), stored.shell.as_ref());
        let placement = Placement::load(stored.symmetry.as_ref(), stored.angle_snap.as_ref());
        let units = UnitSystem::from_symbols(stored.units.iter().map(|(k, v)| (k.as_str(), v.as_str())));
        log::info!("settings loaded from {}: units {}", file.map_or_else(|| "(none)".to_string(), |f| f.display().to_string()), units.label());
        Settings {
            units,
            compute,
            dark,
            local_solver,
            click_to_place,
            experimental_cfd,
            satellite_imagery,
            terrain,
            checks,
            check_updates,
            start_view,
            placement,
        }
    }

    /// Writes the settings to `file` (creating its directory); `None` is a session with nowhere to keep them.
    pub fn save(&self, file: Option<&Path>) -> std::io::Result<()> {
        let Some(file) = file else { return Ok(()) };
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let stored = Stored {
            units: self.units.symbols().into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            compute: serde_json::to_value(&self.compute).ok(),
            theme: Some(if self.dark { "dark" } else { "light" }.into()),
            solver: Some(if self.local_solver == LocalSolver::Cpu { "cpu" } else { "auto" }.into()),
            placing: Some(if self.click_to_place { "click" } else { "drag" }.into()),
            experimental_cfd: Some(self.experimental_cfd.into()),
            imagery: Some(self.satellite_imagery.into()),
            terrain: Some(self.terrain.into()),
            checks: Some(self.checks.to_json()),
            check_updates: Some(self.check_updates.into()),
            view: Some(if self.start_view.three_d { "3d" } else { "2d" }.into()),
            shell: Some(self.start_view.shell_key().into()),
            symmetry: Some(self.placement.symmetry.into()),
            angle_snap: Some(self.placement.angle_snap.into()),
        };
        let text = serde_json::to_string_pretty(&stored).map_err(std::io::Error::other)?;
        std::fs::write(file, text)
    }
}

impl crate::Ctx {
    /// The settings as the context holds them now.
    pub fn settings(&self) -> Settings {
        Settings {
            units: self.units,
            compute: self.compute.clone(),
            dark: self.dark,
            local_solver: self.local_solver,
            click_to_place: self.click_to_place,
            experimental_cfd: self.experimental_cfd,
            satellite_imagery: self.satellite_imagery,
            terrain: self.terrain,
            checks: self.checks.clone(),
            check_updates: self.check_updates,
            start_view: self.start_view,
            placement: self.placement,
        }
    }

    /// Loads `settings` into the context (at start-up).
    pub fn apply_settings(&mut self, settings: Settings) {
        self.units = settings.units;
        self.compute = settings.compute;
        self.dark = settings.dark;
        self.local_solver = settings.local_solver;
        self.click_to_place = settings.click_to_place;
        self.experimental_cfd = settings.experimental_cfd;
        self.satellite_imagery = settings.satellite_imagery;
        self.terrain = settings.terrain;
        self.check_updates = settings.check_updates;
        self.start_view = settings.start_view;
        self.placement = settings.placement;
        self.set_checks_unsaved(settings.checks);
    }

    /// Writes every user setting to the settings file; a failure is a status message, never a stop.
    pub fn save_settings(&mut self) {
        if let Err(e) = self.settings().save(self.settings_file.as_deref()) {
            self.notify(format!("Could not save settings: {e}"));
        }
    }

    /// Switches to the unit set `units` (Preferences) and keeps it.
    pub fn set_units(&mut self, units: UnitSystem) {
        bowshock_ui::units::clear_unit_overrides();
        self.units = units;
        self.save_settings();
    }

    /// Switches between the dark and the light theme (Preferences) and keeps the choice.
    pub fn set_dark(&mut self, dark: bool) {
        self.dark = dark;
        self.save_settings();
    }

    /// Whether the CFD screens and solves are on: the build has the `cfd` feature and Preferences > Experimental > CFD is switched on.
    /// Every CFD entry point asks this; without the feature it is always `false`.
    pub fn cfd_enabled(&self) -> bool {
        cfg!(feature = "cfd") && self.experimental_cfd
    }

    /// Switches Preferences > Experimental > CFD and keeps the choice.
    #[cfg(feature = "cfd")]
    pub fn set_experimental_cfd(&mut self, on: bool) {
        self.experimental_cfd = on;
        self.save_settings();
    }

    /// Switches Preferences > About > Check for updates at start-up and keeps the choice.
    pub fn set_check_updates(&mut self, on: bool) {
        self.check_updates = on;
        self.save_settings();
    }

    /// Switches Preferences > Appearance > Satellite imagery and keeps the choice.
    pub fn set_satellite_imagery(&mut self, on: bool) {
        self.satellite_imagery = on;
        self.save_settings();
    }

    /// Switches Preferences > Appearance > Terrain and keeps the choice.
    pub fn set_terrain(&mut self, on: bool) {
        self.terrain = on;
        self.save_settings();
    }

    /// Switches checks on and off and sets their thresholds (Preferences > Checks): the health list is judged afresh, and the choice
    /// is kept.
    pub fn set_checks(&mut self, checks: crate::checks::Checks) {
        self.set_checks_unsaved(checks);
        self.save_settings();
    }

    /// The checks the open document is judged by: the user's with the document's own overrides applied ([`Checks::with_overrides`]).
    /// Everything that warns about, colours or fits the document reads these; Preferences edits [`checks`](Self::checks).
    pub fn effective_checks(&self) -> crate::checks::Checks {
        self.checks.with_overrides(self.doc.rocket())
    }

    /// Changes what the open document overrides for check `id` (one undo step, "Override check"; it dirties the file). `None`
    /// puts the check back to following the settings. A threshold is committed in one go, so it is its own step.
    pub fn override_check(&mut self, id: crate::checks::Id, over: Option<bowshock_model::CheckOverride>) {
        let over = over.unwrap_or_default();
        let key = id.key();
        let label = if over.is_empty() { "Restore check" } else { "Override check" };
        self.doc.edit(label, |r| r.set_check_override(key, over));
    }

    /// Makes the open document follow the settings for check `id`, or run or skip it whatever they say (one undo step). A threshold
    /// the document overrides for it stays.
    pub fn set_check_stance(&mut self, id: crate::checks::Id, stance: crate::checks::Stance) {
        use crate::checks::Stance;
        if id.locked() {
            return;
        }
        let mut over = self.doc.rocket().check_override(id.key()).unwrap_or_default();
        over.enabled = match stance {
            Stance::Follow => None,
            Stance::On => Some(true),
            Stance::Off => Some(false),
        };
        self.override_check(id, Some(over));
    }

    /// Makes the open document judge check `id` by `value` (SI), or by the settings again with `None`.
    pub fn set_check_threshold(&mut self, id: crate::checks::Id, value: Option<f64>) {
        let mut over = self.doc.rocket().check_override(id.key()).unwrap_or_default();
        over.threshold = id.threshold().zip(value.filter(|v| v.is_finite())).map(|(t, v)| v.max(t.min));
        self.override_check(id, Some(over));
    }

    fn set_checks_unsaved(&mut self, checks: crate::checks::Checks) {
        self.physics.set_checks(&checks);
        self.checks = checks;
    }

    /// Chooses how parts are placed (Preferences > Editor): `true` to click to place, `false` to drag and drop. The app puts a part
    /// in hand back before it changes, so one gesture never ends under the other's rules.
    pub fn set_click_to_place(&mut self, click: bool) {
        self.click_to_place = click;
        self.save_settings();
    }

    /// Chooses how the Build view starts (Preferences > Editor > Build view); the open view keeps its own until the next start.
    pub fn set_start_view(&mut self, start: StartView) {
        self.start_view = start;
        self.save_settings();
    }

    /// Chooses the symmetry count and angle snap Build starts with (Preferences > Editor > Placing).
    pub fn set_placement(&mut self, placement: Placement) {
        self.placement = placement;
        self.save_settings();
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use bowshock_ui::units::Family;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("bowshock_settings_{}_{name}", std::process::id()))
    }

    #[test]
    fn the_unit_set_survives_a_restart() {
        let file = temp("round.json");
        let units = UnitSystem::MM_G_S.with(Family::Length, "in").with(Family::Mass, "kg").with(Family::Pressure, "psi");
        Settings { units, ..Settings::default() }.save(Some(&file)).unwrap();
        let loaded = Settings::load(Some(&file));
        assert_eq!(loaded.units, units);
        assert_eq!(loaded.units.label(), "in · kg · s");
        assert_eq!(loaded.compute, Compute::default(), "compute is this computer unless chosen");
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn the_checks_survive_a_restart() {
        use crate::checks::{Checks, Id};
        let file = temp("checks.json");
        let mut checks = Checks::default();
        checks.set_on(Id::NoNose, false);
        checks.set_on(Id::Flutter, false);
        checks.set_value(Id::RailExit, 20.0);
        checks.set_value(Id::EjectionDelay, 1.5);
        Settings { checks: checks.clone(), ..Settings::default() }.save(Some(&file)).unwrap();
        let loaded = Settings::load(Some(&file));
        assert_eq!(loaded.checks, checks);
        assert!(!loaded.checks.on(Id::Flutter) && loaded.checks.on(Id::Stability));
        assert_eq!(loaded.checks.rail_exit(), 20.0);
        // The other settings are untouched, and a file without checks is every check on at its default.
        assert_eq!(loaded.units, UnitSystem::default());
        std::fs::write(&file, r#"{"theme":"light"}"#).unwrap();
        assert!(Settings::load(Some(&file)).checks.all_default());
        // Locked checks cannot be written off by hand.
        std::fs::write(&file, r#"{"checks":{"off":["no_parts","flutter"]}}"#).unwrap();
        let hand = Settings::load(Some(&file)).checks;
        assert!(hand.on(Id::NoParts) && !hand.on(Id::Flutter));
        let _ = std::fs::remove_file(&file);
    }

    fn two_machines() -> Compute {
        let mut c = Compute {
            machines: vec![Machine::parse("sandvoxel@192.168.1.88"), Machine { label: Some("Laptop".into()), enabled: false, ..Machine::parse("me@box:2222") }],
            ..Compute::default()
        };
        c.mode = Mode::Share;
        c
    }

    #[test]
    fn the_compute_choice_survives_a_restart() {
        let file = temp("compute.json");
        let compute = two_machines();
        Settings { compute: compute.clone(), ..Settings::default() }.save(Some(&file)).unwrap();
        assert_eq!(Settings::load(Some(&file)).compute, compute);
        let picked = Compute { mode: Mode::Pick(MachineRef::Machine("me@box:2222".into())), ..Compute::default() };
        assert_eq!(picked.mode, Mode::Pick(MachineRef::Machine("me@box:2222".into())));
        Settings::default().save(Some(&file)).unwrap();
        assert_eq!(Settings::load(Some(&file)).compute, Compute::default());
        // A value the build does not know leaves the units alone and compute at its default.
        std::fs::write(&file, r#"{"units":{"length":"in"},"compute":{"mode":"cloud"}}"#).unwrap();
        let loaded = Settings::load(Some(&file));
        assert_eq!(loaded.compute, Compute::default());
        assert_eq!(loaded.units, UnitSystem::MM_G_S.with(Family::Length, "in"));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn the_single_machine_settings_of_the_build_before_are_read_losslessly() {
        let file = temp("migrate.json");
        std::fs::write(&file, r#"{"units":{"length":"in"},"compute":{"mode":"remote","target":"sandvoxel@192.168.1.88","port":2222}}"#).unwrap();
        let loaded = Settings::load(Some(&file));
        let machine = Machine { target: "sandvoxel@192.168.1.88".into(), port: Some(2222), enabled: true, label: None };
        assert_eq!(loaded.compute.machines, vec![machine]);
        assert_eq!(loaded.compute.mode, Mode::Pick(MachineRef::Machine("sandvoxel@192.168.1.88:2222".into())));
        assert!(loaded.compute.use_this_computer);
        assert_eq!(loaded.compute.places().unwrap().iter().map(|w| w.name().to_string()).collect::<Vec<_>>(), ["sandvoxel@192.168.1.88:2222"]);
        assert_eq!(loaded.units, UnitSystem::MM_G_S.with(Family::Length, "in"));
        std::fs::write(&file, r#"{"compute":{"mode":"remote","target":"me@box"}}"#).unwrap();
        assert_eq!(Settings::load(Some(&file)).compute.machines[0].port, None);
        std::fs::write(&file, r#"{"compute":{"mode":"local"}}"#).unwrap();
        assert_eq!(Settings::load(Some(&file)).compute, Compute::default());
        // Saved again it is the new form and reads back the same.
        let again = Settings { compute: loaded.compute.clone(), ..Settings::default() };
        again.save(Some(&file)).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("\"machines\""));
        assert_eq!(Settings::load(Some(&file)).compute, loaded.compute);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn the_target_field_reads_a_port_and_a_machine_is_named_by_its_label() {
        assert_eq!(Machine::parse(" me@box ").key(), "me@box");
        assert_eq!(Machine::parse("me@box:2200").port, Some(2200));
        assert_eq!(Machine::parse("me@box:2200").key(), "me@box:2200");
        assert_eq!(Machine::parse("me@box:2200").name(), "me@box:2200");
        assert_eq!(Machine { label: Some("Laptop".into()), ..Machine::parse("me@box") }.name(), "Laptop");
        assert_eq!(Machine::parse("").host(), None, "an empty target is no host");
    }

    #[test]
    fn the_places_of_a_solve_are_the_picked_machine_or_every_one_that_is_on() {
        let mut c = two_machines();
        let names = |c: &Compute| c.places().map(|p| p.iter().map(|w| w.name().to_string()).collect::<Vec<_>>());
        // Share: this computer and the machine that is on; the one that is off is not a place.
        assert_eq!(names(&c).unwrap(), ["This computer", "sandvoxel@192.168.1.88"]);
        assert_eq!(c.runs_on(&Default::default()), "Shared: 2 machines");
        c.use_this_computer = false;
        assert_eq!(names(&c).unwrap(), ["sandvoxel@192.168.1.88"]);
        c.machines[0].enabled = false;
        assert!(names(&c).unwrap_err().contains("No machine is switched on"));
        // Pick: the picked one; switching it off moves the pick to one that can be used.
        let mut c = two_machines();
        c.mode = Mode::Pick(MachineRef::Machine("sandvoxel@192.168.1.88".into()));
        assert_eq!(names(&c).unwrap(), ["sandvoxel@192.168.1.88"]);
        let devices = std::collections::BTreeMap::from([("sandvoxel@192.168.1.88".to_string(), "RTX 3080 on omarchy".to_string())]);
        assert_eq!(c.runs_on(&devices), "RTX 3080 on omarchy");
        c.machines[0].enabled = false;
        assert!(names(&c).is_err(), "before normalising the pick is off");
        c.normalise();
        assert_eq!(c.mode, Mode::Pick(MachineRef::This));
        assert_eq!(names(&c).unwrap(), ["This computer"]);
        assert_eq!(c.pickable().len(), 1);
        // Duplicates and empty targets are dropped.
        c.machines = vec![Machine::parse("a@b"), Machine::parse("a@b"), Machine::parse("  ")];
        c.normalise();
        assert_eq!(c.machines.len(), 1);
    }

    #[test]
    fn a_missing_or_damaged_file_is_the_defaults() {
        assert_eq!(Settings::load(None), Settings::default());
        assert_eq!(Settings::load(Some(&temp("missing.json"))), Settings::default());
        let file = temp("damaged.json");
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(Settings::load(Some(&file)), Settings::default());
        // Unknown keys and symbols are skipped; what is known still applies.
        std::fs::write(&file, r#"{"units":{"length":"in","mass":"stone","colour":"red"},"theme":"dark"}"#).unwrap();
        let units = Settings::load(Some(&file)).units;
        assert_eq!(units, UnitSystem::MM_G_S.with(Family::Length, "in"));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn saving_creates_the_directory() {
        let dir = temp("dir");
        let file = dir.join("nested").join("settings.json");
        Settings::default().save(Some(&file)).unwrap();
        assert!(file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn the_theme_and_the_local_solver_survive_a_restart() {
        let file = temp("theme.json");
        assert!(Settings::default().dark, "dark is the default");
        assert_eq!(Settings::default().local_solver, LocalSolver::Auto);
        Settings { dark: false, local_solver: LocalSolver::Cpu, ..Settings::default() }.save(Some(&file)).unwrap();
        let loaded = Settings::load(Some(&file));
        assert!(!loaded.dark);
        assert_eq!(loaded.local_solver, LocalSolver::Cpu);
        assert!(std::fs::read_to_string(&file).unwrap().contains(r#""theme": "light""#));
        Settings::default().save(Some(&file)).unwrap();
        let loaded = Settings::load(Some(&file));
        assert!(loaded.dark && loaded.local_solver == LocalSolver::Auto);
        // A value this build does not know is the default and costs nothing else.
        std::fs::write(&file, r#"{"units":{"length":"in"},"theme":7,"solver":"quantum"}"#).unwrap();
        let loaded = Settings::load(Some(&file));
        assert!(loaded.dark && loaded.local_solver == LocalSolver::Auto);
        assert_eq!(loaded.units, UnitSystem::MM_G_S.with(Family::Length, "in"));
        // A file from before these settings existed is dark with Auto.
        std::fs::write(&file, r#"{"units":{"length":"in"}}"#).unwrap();
        assert!(Settings::load(Some(&file)).dark);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn how_parts_are_placed_survives_a_restart() {
        let file = temp("placing.json");
        assert!(!Settings::default().click_to_place, "drag and drop is the default");
        Settings { click_to_place: true, ..Settings::default() }.save(Some(&file)).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains(r#""placing": "click""#));
        assert!(Settings::load(Some(&file)).click_to_place);
        Settings::default().save(Some(&file)).unwrap();
        assert!(!Settings::load(Some(&file)).click_to_place);
        // A value this build does not know, and a file from before the setting existed, are drag and drop.
        std::fs::write(&file, r#"{"units":{"length":"in"},"placing":7}"#).unwrap();
        assert!(!Settings::load(Some(&file)).click_to_place);
        std::fs::write(&file, r#"{"units":{"length":"in"}}"#).unwrap();
        assert!(!Settings::load(Some(&file)).click_to_place);
        // The context keeps it and writes it with everything else.
        let mut ctx = crate::Ctx::new();
        ctx.settings_file = Some(file.clone());
        ctx.set_click_to_place(true);
        assert!(Settings::load(Some(&file)).click_to_place && ctx.settings().click_to_place);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn the_build_view_start_survives_a_restart_and_unknown_values_fall_back_to_2d_solid() {
        let file = temp("start-view.json");
        assert_eq!(Settings::default().start_view, StartView::default());
        let mut ctx = crate::Ctx::new();
        ctx.settings_file = Some(file.clone());
        for (three_d, shell) in [(true, InsideView::XRay), (false, InsideView::Cutaway), (true, InsideView::Solid)] {
            ctx.set_start_view(StartView { three_d, shell });
            assert_eq!(Settings::load(Some(&file)).start_view, StartView { three_d, shell });
        }
        std::fs::write(&file, r#"{"units":{"length":"in"},"view":"4d","shell":"exploded"}"#).unwrap();
        assert_eq!(Settings::load(Some(&file)).start_view, StartView::default());
        std::fs::write(&file, r#"{"units":{"length":"in"}}"#).unwrap();
        assert_eq!(Settings::load(Some(&file)).start_view, StartView::default());
        let _ = std::fs::remove_file(&file);
    }
}
