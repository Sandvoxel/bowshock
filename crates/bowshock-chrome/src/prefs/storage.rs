//! Preferences > Storage: where Bowshock keeps things on this computer, how much room each takes, `Open folder` for each and
//! `Clear` (confirmed) for the caches. Sizes are measured on a worker thread.

use std::ffi::OsString;
use std::fs::{DirEntry, Metadata};
use std::path::{Path, PathBuf};

use iced::widget::{column, container, row, text, Space};
use iced::{Element, Fill, Task, Widget};

use super::{card, Message as PrefsMessage};
use bowshock_app_core::{worker, Action, Ctx};
use bowshock_ui::theme::{self, MONO, SANS_MEDIUM};
use bowshock_ui::tokens::{SPACE_1, SPACE_2, SPACE_3, TEXT_BODY};
use bowshock_ui::widgets::button::{button, Weight};

/// One place Bowshock keeps data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `settings.json`: these preferences.
    Settings,
    /// The motors downloaded from ThrustCurve.org (the user motors directory, `<id>.motor` files).
    Motors,
    /// Luma's GPU kernel cache: compiled programs per graphics card and driver.
    Gpu,
    /// The satellite imagery tiles downloaded for the Simulate map and 3D replay.
    Imagery,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Settings, Kind::Motors, Kind::Imagery, Kind::Gpu];

    fn title(self) -> &'static str {
        match self {
            Kind::Settings => "Settings",
            Kind::Motors => "Downloaded motors",
            Kind::Gpu => "GPU kernel cache",
            Kind::Imagery => "Satellite imagery and terrain",
        }
    }

    fn note(self) -> &'static str {
        match self {
            Kind::Settings => "These preferences: the unit set, theme and where solves run.",
            Kind::Motors => "Motors fetched from ThrustCurve.org and kept for offline use. A rocket that uses one needs it fetched again after clearing.",
            Kind::Gpu => "Compiled GPU programs for your graphics card. They are rebuilt on the next solve, which then starts a few seconds slower.",
            Kind::Imagery => "Map tiles and elevation of the launch sites you simulated, kept for offline use. They are downloaded again when next needed.",
        }
    }

    /// Whether the entry is a cache that can be cleared.
    fn clearable(self) -> bool {
        self != Kind::Settings
    }
}

/// What is known about the size of one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    /// Being measured.
    Measuring,
    /// Nothing there (yet).
    Missing,
    /// Bytes on disk.
    Bytes(u64),
}

/// One row: where it is and how big.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    kind: Kind,
    path: Option<PathBuf>,
    size: Size,
}

/// The messages of the Storage page.
#[derive(Debug, Clone)]
pub enum Message {
    /// A size was measured (`None`: nothing at the path).
    Sized(Kind, Option<u64>),
    /// `Open folder`.
    OpenFolder(Kind),
    /// `Clear…`: ask first.
    Ask(Kind),
    /// The confirmation was declined.
    Cancel,
    /// The confirmation was accepted.
    Clear(Kind),
    /// The clearing finished.
    Cleared(Kind, Result<(), String>),
}

/// The page's state.
#[derive(Debug, Default)]
pub struct State {
    entries: Vec<Entry>,
    /// The entry whose `Clear` awaits its answer.
    confirm: Option<Kind>,
}

impl State {
    /// Reads where everything is from `ctx` and starts measuring each place.
    pub fn refresh(&mut self, ctx: &Ctx) -> Task<Action<PrefsMessage>> {
        self.confirm = None;
        self.entries = Kind::ALL
            .iter()
            .filter(|k| **k != Kind::Gpu || ctx.cfd_enabled())
            .map(|&kind| Entry { kind, path: path_of(kind, ctx), size: Size::Measuring })
            .collect();
        Task::batch(self.entries.iter().map(|e| measure(e.kind, e.path.clone())))
    }

    /// Drops an unanswered confirmation (the page was left).
    pub fn leave(&mut self) {
        self.confirm = None;
    }

    /// The entry whose `Clear` awaits its answer.
    pub(super) fn confirm(&self) -> Option<Kind> {
        self.confirm
    }

    pub fn update(&mut self, message: Message, ctx: &mut Ctx) -> Task<Action<PrefsMessage>> {
        match message {
            Message::Sized(kind, bytes) => {
                if let Some(e) = self.entries.iter_mut().find(|e| e.kind == kind) {
                    e.size = bytes.map_or(Size::Missing, Size::Bytes);
                }
            }
            Message::OpenFolder(kind) => {
                if let Some(folder) = self.entries.iter().find(|e| e.kind == kind).and_then(folder_of) {
                    return worker::perform(move || open_folder(&folder), |_| Action::Own(PrefsMessage::Nothing));
                }
            }
            Message::Ask(kind) if kind.clearable() => self.confirm = Some(kind),
            Message::Ask(_) => {}
            Message::Cancel => self.confirm = None,
            Message::Clear(kind) => {
                if self.confirm != Some(kind) {
                    return Task::none();
                }
                self.confirm = None;
                let Some(path) = self.entries.iter().find(|e| e.kind == kind).and_then(|e| e.path.clone()) else { return Task::none() };
                return worker::perform(
                    move || clear(kind, &path),
                    move |done| Action::Own(PrefsMessage::Storage(Message::Cleared(kind, done.unwrap_or_else(|| Err("the work stopped".into()))))),
                );
            }
            Message::Cleared(kind, result) => match result {
                Ok(()) => {
                    ctx.notify(format!("Cleared {}", kind.title().to_lowercase()));
                    let path = self.entries.iter().find(|e| e.kind == kind).and_then(|e| e.path.clone());
                    return measure(kind, path);
                }
                Err(e) => ctx.notify(format!("Could not clear {}: {e}", kind.title().to_lowercase())),
            },
        }
        Task::none()
    }

    /// The page body.
    pub fn view(&self) -> Element<'_, PrefsMessage> {
        let mut page = column![].spacing(SPACE_3);
        for entry in &self.entries {
            page = page.push(self.row(entry));
        }
        page.push(text("Cleared caches never touch your rockets or settings.").size(12.0).style(theme::faint).boxed()).boxed()
    }

    fn row<'a>(&'a self, entry: &'a Entry) -> Element<'a, PrefsMessage> {
        let kind = entry.kind;
        let path: Element<'a, Message> = match (&entry.path, kind) {
            (Some(p), _) => text(p.display().to_string()).font(MONO).size(12.0).style(theme::faint).boxed(),
            (None, Kind::Settings) => text("Not kept in this session").size(12.0).style(theme::faint).boxed(),
            (None, _) => text("Not available on this computer").size(12.0).style(theme::faint).boxed(),
        };
        let size = match entry.size {
            Size::Measuring => "…".to_string(),
            Size::Missing => "empty".to_string(),
            Size::Bytes(b) => format_size(b),
        };
        let open: Element<'a, Message> = match folder_of(entry) {
            Some(_) => button("Open folder", Weight::Secondary).small().on_press(Message::OpenFolder(kind)).into(),
            None => button("Open folder", Weight::Secondary).small().disabled("There is no folder yet").into(),
        };
        let mut actions = row![open].spacing(SPACE_2).align_y(iced::Center);
        if kind.clearable() {
            if self.confirm == Some(kind) {
                actions = actions.push(text(format!("Clear {}?", kind.title().to_lowercase())).size(12.0).style(theme::muted).boxed());
                actions = actions.push(Element::from(button("Cancel", Weight::Ghost).key("Esc").small().on_press(Message::Cancel)));
                actions = actions.push(Element::from(button("Clear", Weight::Destructive).small().on_press(Message::Clear(kind))));
            } else if matches!(entry.size, Size::Bytes(b) if b > 0) {
                actions = actions.push(Element::from(button("Clear…", Weight::Secondary).small().on_press(Message::Ask(kind))));
            } else {
                actions = actions.push(Element::from(button("Clear…", Weight::Secondary).small().disabled("Nothing to clear")));
            }
        }
        let info = column![
            row![text(kind.title()).font(SANS_MEDIUM).size(TEXT_BODY).style(theme::ink), Space::new().width(Fill), tag(size)].align_y(iced::Center),
            path,
            text(kind.note()).size(12.0).style(theme::muted),
        ]
        .spacing(SPACE_1 + 2.0);
        let actions = row![Space::new().width(Fill).boxed(), actions.boxed()].spacing(SPACE_2).align_y(iced::Center);
        let rows: Vec<Element<'a, Message>> =
            vec![container(info).padding(SPACE_3).width(Fill).boxed(), container(actions).padding([SPACE_2, SPACE_3]).width(Fill).boxed()];
        Element::map(card(rows), PrefsMessage::Storage).boxed()
    }
}

/// A size as a small mono tag in a 1 px `line-200` frame.
fn tag<'a>(size: String) -> Element<'a, Message> {
    container(text(size).font(MONO).size(11.0).style(theme::muted))
        .padding([2.0, 6.0])
        .style(|theme: &iced::Theme| container::Style { border: theme::frame(theme::tokens(theme).line_200), ..container::Style::default() })
        .boxed()
}

fn measure(kind: Kind, path: Option<PathBuf>) -> Task<Action<PrefsMessage>> {
    let Some(path) = path else { return Task::done(Action::Own(PrefsMessage::Storage(Message::Sized(kind, None)))) };
    worker::perform(move || entry_size(kind, &path), move |bytes| Action::Own(PrefsMessage::Storage(Message::Sized(kind, bytes.flatten()))))
}

/// Where `kind` is kept for this session.
fn path_of(kind: Kind, ctx: &Ctx) -> Option<PathBuf> {
    match kind {
        Kind::Settings => ctx.settings_file.clone(),
        Kind::Motors => ctx.env.motors_dir.clone(),
        Kind::Gpu => luma_cache_dir(),
        Kind::Imagery => ctx.env.imagery_cache.clone(),
    }
}

/// The folder `Open folder` shows: the directory itself, or the one holding the file; `None` when it does not exist yet.
fn folder_of(entry: &Entry) -> Option<PathBuf> {
    let path = entry.path.as_deref()?;
    let folder = if entry.kind == Kind::Settings { path.parent()? } else { path };
    folder.is_dir().then(|| folder.to_path_buf())
}

/// Luma's cache directory, resolved as Luma does (`LUMA_CACHE_DIR`, `$XDG_CACHE_HOME/luma`, `%LOCALAPPDATA%\luma`, `~/.cache/luma`);
/// `None` when `LUMA_CACHE=off` or no home is known.
pub fn luma_cache_dir() -> Option<PathBuf> {
    resolve_luma(|name| std::env::var_os(name))
}

fn resolve_luma(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if var("LUMA_CACHE").is_some_and(|v| ["0", "off", "false"].contains(&v.to_string_lossy().to_ascii_lowercase().as_str())) {
        return None;
    }
    let set = |name: &str| var(name).filter(|v| !v.is_empty());
    if let Some(dir) = set("LUMA_CACHE_DIR") {
        return Some(PathBuf::from(dir));
    }
    if let Some(base) = set("XDG_CACHE_HOME").map(PathBuf::from).filter(|b| b.is_absolute()) {
        return Some(base.join("luma"));
    }
    if cfg!(windows) {
        if let Some(base) = set("LOCALAPPDATA") {
            return Some(PathBuf::from(base).join("luma"));
        }
    }
    set("HOME").or_else(|| set("USERPROFILE")).map(|home| PathBuf::from(home).join(".cache").join("luma"))
}

/// Bytes under `path` (a file or a directory tree); `None` when there is nothing there.
pub fn size_of(path: &Path) -> Option<u64> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_dir() {
        return Some(meta.len());
    }
    let mut total = 0;
    for entry in std::fs::read_dir(path).ok()?.flatten() {
        total += size_of(&entry.path()).unwrap_or(0);
    }
    Some(total)
}

fn cached_motor(entry: &DirEntry) -> Option<Metadata> {
    if !Path::new(&entry.file_name()).extension().is_some_and(|e| e.eq_ignore_ascii_case(bowshock_motors::CACHE_EXTENSION)) {
        return None;
    }
    entry.metadata().ok().filter(Metadata::is_file)
}

fn entry_size(kind: Kind, path: &Path) -> Option<u64> {
    if kind != Kind::Motors {
        return size_of(path);
    }
    Some(std::fs::read_dir(path).ok()?.flatten().filter_map(|entry| cached_motor(&entry)).map(|meta| meta.len()).sum())
}

/// Removes what a cache holds: the `.motor` files of the motors directory (and nothing else in it), or everything inside the GPU
/// cache directory. The directory itself stays.
fn clear(kind: Kind, dir: &Path) -> Result<(), String> {
    let only_motors = kind == Kind::Motors;
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    for entry in entries.flatten() {
        if only_motors && cached_motor(&entry).is_none() {
            continue;
        }
        let path = entry.path();
        let removed = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        removed.map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// Shows `folder` in the system file manager.
fn open_folder(folder: &Path) {
    bowshock_app_core::open::open(folder);
}

/// `1.4 MB`, `812 kB`, `37 B`.
pub fn format_size(bytes: u64) -> String {
    let b = bytes as f64;
    if bytes < 1_000 {
        format!("{bytes} B")
    } else if bytes < 1_000_000 {
        format!("{:.0} kB", b / 1e3)
    } else if bytes < 1_000_000_000 {
        format!("{:.1} MB", b / 1e6)
    } else {
        format!("{:.2} GB", b / 1e9)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bowshock_storage_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sizes_are_summed_over_the_tree_and_a_missing_path_has_none() {
        let dir = scratch("size");
        std::fs::write(dir.join("a.bin"), [0u8; 1500]).unwrap();
        std::fs::create_dir(dir.join("sub")).unwrap();
        std::fs::write(dir.join("sub").join("b.bin"), [0u8; 500]).unwrap();
        assert_eq!(size_of(&dir), Some(2000));
        assert_eq!(size_of(&dir.join("a.bin")), Some(1500));
        assert_eq!(size_of(&dir.join("nope")), None);
        assert_eq!(format_size(37), "37 B");
        assert_eq!(format_size(812_000), "812 kB");
        assert_eq!(format_size(9_100_000), "9.1 MB");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clearing_motors_keeps_other_files_and_clearing_the_gpu_cache_empties_it() {
        let dir = scratch("clear");
        std::fs::write(dir.join("1.motor"), b"x").unwrap();
        std::fs::write(dir.join("2.MOTOR"), b"xyz").unwrap();
        std::fs::write(dir.join("mine.eng"), b"imported motor").unwrap();
        let other = dir.join("project.motor");
        std::fs::create_dir(&other).unwrap();
        std::fs::write(other.join("design.txt"), b"my design").unwrap();
        assert_eq!(entry_size(Kind::Motors, &dir), Some(4), "only downloaded motors count against the cache");
        clear(Kind::Motors, &dir).unwrap();
        assert_eq!(entry_size(Kind::Motors, &dir), Some(0));
        assert_eq!(std::fs::read(dir.join("mine.eng")).unwrap(), b"imported motor");
        assert_eq!(std::fs::read(other.join("design.txt")).unwrap(), b"my design");
        clear(Kind::Gpu, &dir).unwrap();
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert!(dir.is_dir(), "the directory stays");
        assert!(clear(Kind::Gpu, &dir.join("missing")).is_ok(), "nothing to clear is fine");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_gpu_cache_directory_follows_lumas_rules() {
        let env = |pairs: &'static [(&'static str, &'static str)]| move |name: &str| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| OsString::from(*v));
        assert_eq!(resolve_luma(env(&[("LUMA_CACHE_DIR", "/x/y"), ("HOME", "/h")])), Some(PathBuf::from("/x/y")));
        assert_eq!(resolve_luma(env(&[("XDG_CACHE_HOME", "/c"), ("HOME", "/h")])), Some(PathBuf::from("/c/luma")));
        assert_eq!(resolve_luma(env(&[("HOME", "/h")])), Some(PathBuf::from("/h/.cache/luma")));
        assert_eq!(resolve_luma(env(&[("HOME", "/h"), ("LUMA_CACHE", "off")])), None);
        assert_eq!(resolve_luma(env(&[])), None);
    }

    #[test]
    fn clear_asks_first_and_the_answer_is_kept_per_entry() {
        let mut ctx = Ctx::new();
        let mut state = State::default();
        let _ = state.refresh(&ctx);
        // The GPU kernel cache is listed only while CFD is on; the imagery cache always.
        assert_eq!(state.entries.len(), if ctx.cfd_enabled() { 4 } else { 3 });
        assert_eq!(state.confirm, None);
        let _ = state.update(Message::Ask(Kind::Settings), &mut ctx);
        assert_eq!(state.confirm, None, "settings cannot be cleared");
        let _ = state.update(Message::Ask(Kind::Motors), &mut ctx);
        assert_eq!(state.confirm, Some(Kind::Motors));
        state.leave();
        assert_eq!(state.confirm, None, "leaving the page drops an unanswered question");
    }
}
