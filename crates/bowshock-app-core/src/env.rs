//! Runtime environment and animation config: every `BOWSHOCK_*` variable and `$HOME` default is read once into an [`Env`] that
//! lives on `Ctx`, so screens never touch the process environment and unit tests never see the host's.

use std::ffi::OsString;
use std::path::PathBuf;

use iced::keyboard::Modifiers;

#[derive(Debug, Clone)]
pub struct Env {
    /// Camera and flash animations run (off in a headless `bowshock drive`, which delivers no frame ticks).
    pub animate: bool,
    /// `BOWSHOCK_FREEZE_FLASH`: hold the edit flash at its first frame so a screenshot can show it.
    pub freeze_flash: bool,
    /// `BOWSHOCK_OPEN`: a document to open at start-up.
    pub open_path: Option<PathBuf>,
    /// `BOWSHOCK_DRIVE_TAB`: press Tab once at start-up.
    pub drive_tab: bool,
    /// `BOWSHOCK_DRIVE_MODIFIERS`: modifiers a drive script holds.
    pub drive_modifiers: Modifiers,
    /// `BOWSHOCK_EXPORT_FILE`: answers the save dialog of an export or print.
    pub export_file: Option<PathBuf>,
    /// `BOWSHOCK_COMPARE_FILE`: a CSV loaded as the Analyze comparison at start-up.
    pub compare_file: Option<String>,
    /// `BOWSHOCK_CFD_DEMO`: scripted CFD demo names for the solve view.
    #[cfg(feature = "cfd")]
    pub cfd_demo: Vec<String>,
    /// `BOWSHOCK_EXPERIMENTAL_CFD=1`: switches Preferences > Experimental > CFD on at start-up (a build with the `cfd` feature; how a
    /// headless drive script, which keeps no settings file, gets the CFD screens). Ignored without the feature.
    pub experimental_cfd: bool,
    /// `BOWSHOCK_EXAMPLE=<id>`: the example `--example` and File > Open example load ([`crate::examples`]; `None`: the default).
    pub example: Option<String>,
    pub recent_file: Option<PathBuf>,
    pub settings_file: Option<PathBuf>,
    pub motors_dir: Option<PathBuf>,
    pub presets_dir: Option<PathBuf>,
    /// `BOWSHOCK_THRUSTCURVE_API`: base URL of the ThrustCurve.org client.
    pub thrustcurve_api: Option<String>,
    /// Where the check for a newer release asks (`BOWSHOCK_UPDATE_URL`, else GitHub's latest-release API in the windowed app); `None`
    /// (a headless run or a test without the variable): no check at start-up.
    pub update_url: Option<String>,
    /// Whether the first-launch welcome shows.
    pub welcome: Welcome,
    /// The URL of the parts-catalog server (`BOWSHOCK_PARTS_SERVER`); with none, Source never touches the network.
    pub parts_server: Option<String>,
    /// Fetch the motors a loaded document needs from ThrustCurve.org: in the windowed app, and in a headless run or a test only
    /// when `BOWSHOCK_THRUSTCURVE_API` names an endpoint explicitly.
    pub fetch_motors: bool,
    /// `BOWSHOCK_ASSEMBLIES_DIR`, else `~/.config/bowshock/assemblies/` in the windowed app: the assemblies library (`None`: no
    /// library at all, as in a headless drive run).
    pub assemblies_dir: Option<PathBuf>,
    /// `BOWSHOCK_SITES_FILE`, else `~/.config/bowshock/sites.toml` in the windowed app: the user's own launch sites (`None`: they
    /// live in memory only, as in a headless drive run).
    pub sites_file: Option<PathBuf>,
    /// `BOWSHOCK_IMPORT_FILE`: answers the file dialog of File > Import assemblies… (a drive script cannot pick a file).
    pub import_file: Option<PathBuf>,
    /// `BOWSHOCK_RECOVERY_DIR`, else `~/.config/bowshock/recovery/` in the windowed app: where the crash-recovery file of the open
    /// document is kept (`None`: no recovery file, nothing restored, as in a headless drive run).
    pub recovery_dir: Option<PathBuf>,
    /// `BOWSHOCK_HISTORY_DIR`, else `~/.config/bowshock/history/` in the windowed app: where the undo history of saved documents is
    /// kept on this computer (`None`: none is kept or restored).
    pub history_dir: Option<PathBuf>,
    /// `BOWSHOCK_LOG_DIR`, else `~/.config/bowshock/logs/` in the windowed app: rotating logs and crash reports (`None`: disabled).
    pub log_dir: Option<PathBuf>,
    /// Editing an assembly starts a second Bowshock on its file (the windowed app); headless runs and tests open it in this window.
    pub spawn_windows: bool,
    /// Download satellite imagery for the Simulate map and 3D replay: in the windowed app, and in a headless run or a test only
    /// with `BOWSHOCK_IMAGERY=1` (`BOWSHOCK_IMAGERY=0` switches it off in the windowed app too).
    pub fetch_imagery: bool,
    /// Where downloaded imagery tiles are cached: `BOWSHOCK_IMAGERY_CACHE`, else the platform cache directory's `bowshock/imagery` when
    /// [`Env::fetch_imagery`] is on. `None` with fetching off (no imagery; a headless drive draws the procedural ground).
    pub imagery_cache: Option<PathBuf>,
    /// `BOWSHOCK_CAPTURE_PNG`: where the 4K capture is written.
    #[cfg(any(test, feature = "test-support"))]
    pub capture_png: Option<PathBuf>,
}

/// A document named on the command line (`bowshock <file>`; how a second window is started on an assembly to edit). It wins over
/// `BOWSHOCK_OPEN`.
static CLI_OPEN: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Records the document named on the command line; call once, before the app starts.
pub fn set_cli_open(path: PathBuf) {
    let _ = CLI_OPEN.set(path);
}

/// `--welcome` on the command line.
static CLI_WELCOME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Shows the welcome on this start whatever the settings file says (`--welcome`); call before the app starts.
pub fn set_cli_welcome() {
    CLI_WELCOME.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// When the first-launch welcome shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Welcome {
    #[default]
    Never,
    /// A windowed start with no settings file yet: shown unless the start opens a file or the example.
    FirstLaunch,
    /// `--welcome` or `BOWSHOCK_WELCOME=1`, for testing: shown on any start.
    Forced,
}

/// `shift`, `alt`, `ctrl` joined by `+`; anything else is ignored.
pub fn parse_drive_modifiers(raw: &str) -> Modifiers {
    let mut modifiers = Modifiers::empty();
    for name in raw.split('+') {
        modifiers |= match name.trim() {
            "shift" => Modifiers::SHIFT,
            "alt" => Modifiers::ALT,
            "ctrl" => Modifiers::CTRL,
            _ => Modifiers::empty(),
        };
    }
    modifiers
}

fn var(name: &str) -> Option<OsString> {
    std::env::var_os(name).filter(|s| !s.is_empty())
}

/// `~/.config/bowshock/<name>`: the home folder is `HOME`, else `USERPROFILE` (Windows sets only the latter), so the installed app
/// keeps its settings, library and recovery files there on every platform.
fn config_file(name: &str) -> Option<PathBuf> {
    var("HOME").or_else(|| var("USERPROFILE")).map(|h| PathBuf::from(h).join(".config").join("bowshock").join(name))
}

/// Where the user's own motors live: `$BOWSHOCK_MOTORS_DIR`, else `~/.config/bowshock/motors/`.
pub fn default_motors_dir() -> Option<PathBuf> {
    var("BOWSHOCK_MOTORS_DIR").map(PathBuf::from).or_else(|| config_file("motors"))
}

/// The parts catalog cache: `$BOWSHOCK_PARTS_CATALOG`, else `~/.config/bowshock/parts/catalog.bin`.
pub fn default_parts_catalog() -> Option<PathBuf> {
    var("BOWSHOCK_PARTS_CATALOG").map(PathBuf::from).or_else(|| config_file("parts/catalog.bin"))
}

/// The inventory of parts the user owns, shared by every rocket: `~/.config/bowshock/inventory.json`.
pub fn default_inventory() -> Option<PathBuf> {
    config_file("inventory.json")
}

/// The Source settings (shipping, excluded stores, parts server): `~/.config/bowshock/sourcing.json`.
pub fn default_sourcing_settings() -> Option<PathBuf> {
    config_file("sourcing.json")
}

/// Where rotating logs and crash reports live: `$BOWSHOCK_LOG_DIR`, else `~/.config/bowshock/logs/`.
pub fn default_log_dir() -> Option<PathBuf> {
    var("BOWSHOCK_LOG_DIR").map(PathBuf::from).or_else(|| config_file("logs"))
}

/// Whether satellite imagery is downloaded: `BOWSHOCK_IMAGERY` (`0`, `false` or `off` is no, anything else yes) decides when it is set,
/// else only the windowed app (`animate`) downloads.
fn fetch_imagery(flag: Option<&str>, animate: bool) -> bool {
    flag.map_or(animate, |v| !matches!(v.trim(), "0" | "false" | "off"))
}

/// The platform's per-user cache directory: `~/Library/Caches` on macOS, `%LOCALAPPDATA%` on Windows, else `$XDG_CACHE_HOME` (when
/// absolute) or `~/.cache`. `var` reads the environment.
fn cache_home(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| var(name).filter(|v| !v.is_empty());
    if cfg!(target_os = "macos") {
        return set("HOME").map(|home| PathBuf::from(home).join("Library").join("Caches"));
    }
    if cfg!(windows) {
        return set("LOCALAPPDATA").map(PathBuf::from);
    }
    set("XDG_CACHE_HOME").map(PathBuf::from).filter(|b| b.is_absolute()).or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".cache")))
}

impl Env {
    pub fn from_process(animate: bool) -> Self {
        let imagery = fetch_imagery(std::env::var("BOWSHOCK_IMAGERY").ok().as_deref(), animate);
        Env {
            animate,
            freeze_flash: std::env::var_os("BOWSHOCK_FREEZE_FLASH").is_some(),
            open_path: CLI_OPEN.get().cloned().or_else(|| var("BOWSHOCK_OPEN").map(PathBuf::from)),
            drive_tab: std::env::var_os("BOWSHOCK_DRIVE_TAB").is_some(),
            drive_modifiers: parse_drive_modifiers(&std::env::var("BOWSHOCK_DRIVE_MODIFIERS").unwrap_or_default()),
            export_file: var("BOWSHOCK_EXPORT_FILE").map(PathBuf::from),
            compare_file: var("BOWSHOCK_COMPARE_FILE").map(|p| p.to_string_lossy().into_owned()),
            #[cfg(feature = "cfd")]
            cfd_demo: std::env::var("BOWSHOCK_CFD_DEMO")
                .map(|v| v.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect())
                .unwrap_or_default(),
            experimental_cfd: std::env::var("BOWSHOCK_EXPERIMENTAL_CFD").is_ok_and(|v| !matches!(v.trim(), "" | "0" | "false" | "off")),
            example: std::env::var("BOWSHOCK_EXAMPLE").ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            recent_file: var("BOWSHOCK_RECENT_FILE").map(PathBuf::from).or_else(|| config_file("recent.txt")),
            // A headless `bowshock drive` (not `animate`) starts from the default settings and keeps none, so a script sees the same
            // theme, units and compute choice on every machine and never rewrites the user's file; `BOWSHOCK_SETTINGS_FILE` opts in.
            settings_file: var("BOWSHOCK_SETTINGS_FILE").map(PathBuf::from).or_else(|| if animate { config_file("settings.json") } else { None }),
            motors_dir: default_motors_dir(),
            presets_dir: var("BOWSHOCK_PRESETS_DIR").map(PathBuf::from).or_else(|| config_file("presets")),
            thrustcurve_api: std::env::var("BOWSHOCK_THRUSTCURVE_API").ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            update_url: std::env::var("BOWSHOCK_UPDATE_URL")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
                .or_else(|| animate.then(|| crate::update::LATEST_API.to_string())),
            welcome: if CLI_WELCOME.load(std::sync::atomic::Ordering::Relaxed) || std::env::var_os("BOWSHOCK_WELCOME").is_some_and(|v| v == "1") {
                Welcome::Forced
            } else if animate && var("BOWSHOCK_SETTINGS_FILE").is_none() && config_file("settings.json").is_some_and(|f| !f.exists()) {
                Welcome::FirstLaunch
            } else {
                Welcome::Never
            },
            parts_server: std::env::var("BOWSHOCK_PARTS_SERVER").ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            fetch_motors: animate || std::env::var("BOWSHOCK_THRUSTCURVE_API").is_ok_and(|v| !v.trim().is_empty()),
            // Like the settings: a headless `bowshock drive` keeps no library (a script must not write into the user's), unless
            // `BOWSHOCK_ASSEMBLIES_DIR` names one.
            assemblies_dir: var("BOWSHOCK_ASSEMBLIES_DIR").map(PathBuf::from).or_else(|| if animate { config_file("assemblies") } else { None }),
            sites_file: var("BOWSHOCK_SITES_FILE").map(PathBuf::from).or_else(|| if animate { config_file("sites.toml") } else { None }),
            // Like the library: a headless `bowshock drive` writes and restores nothing unless a variable names the folder.
            recovery_dir: var("BOWSHOCK_RECOVERY_DIR").map(PathBuf::from).or_else(|| if animate { config_file("recovery") } else { None }),
            history_dir: var("BOWSHOCK_HISTORY_DIR").map(PathBuf::from).or_else(|| if animate { config_file("history") } else { None }),
            log_dir: var("BOWSHOCK_LOG_DIR").map(PathBuf::from).or_else(|| if animate { config_file("logs") } else { None }),
            import_file: var("BOWSHOCK_IMPORT_FILE").map(PathBuf::from),
            spawn_windows: animate,
            fetch_imagery: imagery,
            imagery_cache: var("BOWSHOCK_IMAGERY_CACHE").map(PathBuf::from).or_else(|| {
                if imagery {
                    cache_home(|name| std::env::var_os(name)).map(|c| c.join("bowshock").join("imagery"))
                } else {
                    None
                }
            }),
            #[cfg(any(test, feature = "test-support"))]
            capture_png: var("BOWSHOCK_CAPTURE_PNG").map(PathBuf::from),
        }
    }

    /// Animations on, nothing read from the host: tests never touch `~/.config/bowshock` or inherit a stray variable.
    pub fn for_tests() -> Self {
        Env {
            animate: true,
            freeze_flash: false,
            open_path: None,
            drive_tab: false,
            drive_modifiers: Modifiers::empty(),
            export_file: None,
            compare_file: None,
            #[cfg(feature = "cfd")]
            cfd_demo: Vec::new(),
            // The tests of the CFD screens run with CFD on (those that check it is off switch it off); without the feature there is none.
            experimental_cfd: cfg!(feature = "cfd"),
            example: None,
            recent_file: None,
            settings_file: None,
            motors_dir: None,
            presets_dir: None,
            thrustcurve_api: None,
            update_url: None,
            welcome: Welcome::Never,
            parts_server: None,
            fetch_motors: false,
            assemblies_dir: None,
            sites_file: None,
            recovery_dir: None,
            history_dir: None,
            log_dir: None,
            import_file: None,
            spawn_windows: false,
            fetch_imagery: false,
            imagery_cache: None,
            #[cfg(any(test, feature = "test-support"))]
            capture_png: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_env_reads_nothing_from_the_host() {
        let env = Env::for_tests();
        assert!(env.animate && !env.freeze_flash && !env.drive_tab && env.example.is_none());
        assert!(env.drive_modifiers.is_empty());
        #[cfg(feature = "cfd")]
        assert!(env.cfd_demo.is_empty());
        assert!(env.open_path.is_none() && env.export_file.is_none() && env.compare_file.is_none());
        assert!(env.recent_file.is_none() && env.settings_file.is_none() && env.motors_dir.is_none() && env.presets_dir.is_none());
        assert!(env.update_url.is_none());
        assert!(env.thrustcurve_api.is_none() && env.parts_server.is_none() && !env.fetch_motors && env.capture_png.is_none());
        assert!(env.assemblies_dir.is_none() && env.sites_file.is_none() && env.import_file.is_none() && !env.spawn_windows);
        assert!(!env.fetch_imagery && env.imagery_cache.is_none());
        assert!(env.recovery_dir.is_none() && env.history_dir.is_none());
        assert!(env.log_dir.is_none());
    }

    #[test]
    fn drive_modifiers_join_on_plus() {
        assert_eq!(parse_drive_modifiers("shift+alt"), Modifiers::SHIFT | Modifiers::ALT);
        assert_eq!(parse_drive_modifiers(" ctrl "), Modifiers::CTRL);
        assert!(parse_drive_modifiers("").is_empty());
        assert!(parse_drive_modifiers("meta+nonsense").is_empty());
    }

    #[test]
    fn imagery_downloads_in_the_window_and_in_a_drive_only_when_asked() {
        assert!(fetch_imagery(None, true) && !fetch_imagery(None, false));
        assert!(fetch_imagery(Some("1"), false) && !fetch_imagery(Some("0"), true) && !fetch_imagery(Some(" off "), true));
        let env = |pairs: &'static [(&'static str, &'static str)]| move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| OsString::from(v));
        let home = cache_home(env(&[("HOME", "/h"), ("XDG_CACHE_HOME", "/c"), ("LOCALAPPDATA", "/l")]));
        let expected = if cfg!(target_os = "macos") {
            "/h/Library/Caches"
        } else if cfg!(windows) {
            "/l"
        } else {
            "/c"
        };
        assert_eq!(home, Some(PathBuf::from(expected)));
        assert_eq!(cache_home(env(&[])), None);
    }
}
