//! Rotating file logger, in-memory ring buffer, panic hook, crash detection and redacted bug-report helpers.

use std::collections::VecDeque;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::update::{ISSUES_URL, STAGE, VERSION};

/// Short git commit SHA captured at build time, or `"unknown"`.
pub const GIT_SHA: &str = env!("BOWSHOCK_GIT_SHA");

/// Maximum size of `bowshock.log` before rotating to `.1` and `.2` (2 MB).
pub const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
/// Maximum lines kept in the in-memory ring buffer.
pub const RING_CAPACITY: usize = 2000;
/// Number of recent log lines written into a crash log.
pub const CRASH_TAIL_LINES: usize = 200;
/// Maximum byte length of a generated GitHub new-issue URL.
pub const MAX_ISSUE_URL_LEN: usize = 7000;

const LOG_FILE: &str = "bowshock.log";
const SEEN_MARKER: &str = "last_seen_crash";
const TRUNC_NOTE: &str = "\n\n...(truncated — paste full report from clipboard or saved file)";

/// Log severity level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
        }
    }
}

/// An unseen crash log found on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashReport {
    pub path: PathBuf,
    pub file_name: String,
    pub contents: String,
}

struct LoggerState {
    dir: Option<PathBuf>,
    ring: VecDeque<String>,
    context: String,
}

impl LoggerState {
    const fn new() -> Self {
        LoggerState { dir: None, ring: VecDeque::new(), context: String::new() }
    }
}

static LOGGER: Mutex<LoggerState> = Mutex::new(LoggerState::new());
static PANIC_HOOK_INSTALLED: AtomicBool = AtomicBool::new(false);

/// Initializes the rotating file logger in `dir` (creating it if needed) and makes it the `log` crate's backend.
pub fn init(dir: PathBuf) {
    let _ = fs::create_dir_all(&dir);
    let (secs, millis) = epoch_millis();
    let marker =
        format!("{} === session start Bowshock {VERSION} ({GIT_SHA}) {}/{} ===", format_utc_ms(secs, millis), std::env::consts::OS, std::env::consts::ARCH,);
    {
        let mut state = LOGGER.lock().unwrap_or_else(|e| e.into_inner());
        state.dir = Some(dir.clone());
        if state.ring.len() >= RING_CAPACITY {
            state.ring.pop_front();
        }
        state.ring.push_back(marker.clone());
        let _ = append_log_line(&dir, &marker, MAX_LOG_BYTES);
    }
    install_facade();
}

/// Routes the `log` crate's macros (`log::info!` from any crate) into [`log`]: Bowshock's crates from Info (Debug in debug builds),
/// everything else (wgpu, iced, ureq) only its errors. A second call is a no-op.
pub fn install_facade() {
    if ::log::set_logger(&FACADE).is_ok() {
        ::log::set_max_level(if cfg!(debug_assertions) { ::log::LevelFilter::Debug } else { ::log::LevelFilter::Info });
    }
}

struct Facade;
static FACADE: Facade = Facade;

impl ::log::Log for Facade {
    fn enabled(&self, meta: &::log::Metadata) -> bool {
        meta.target().starts_with("bowshock") || meta.level() <= ::log::Level::Error
    }

    fn log(&self, record: &::log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = match record.level() {
            ::log::Level::Error => Level::Error,
            ::log::Level::Warn => Level::Warn,
            ::log::Level::Info => Level::Info,
            ::log::Level::Debug | ::log::Level::Trace => Level::Debug,
        };
        log(level, format_target(record.target()), record.args());
    }

    fn flush(&self) {}
}

/// Strips the leading `bowshock*` crate prefix so `bowshock::physics` reads `physics`, while keeping external crate names on errors.
fn format_target(target: &str) -> &str {
    if target.starts_with("bowshock") {
        target.split_once("::").map_or(target, |(_, rest)| rest)
    } else {
        target
    }
}

/// Returns the active log directory, if [`init`] has been called.
pub fn log_dir() -> Option<PathBuf> {
    LOGGER.lock().unwrap_or_else(|e| e.into_inner()).dir.clone()
}

/// Records the active application mode for crash logs and diagnostic reports.
pub fn set_context(mode: &str) {
    let mut state = LOGGER.lock().unwrap_or_else(|e| e.into_inner());
    state.context.clear();
    state.context.push_str(mode);
}

/// Returns the last recorded application mode (`"unknown"` if unset).
pub fn context() -> String {
    let state = LOGGER.lock().unwrap_or_else(|e| e.into_inner());
    if state.context.is_empty() {
        "unknown".to_string()
    } else {
        state.context.clone()
    }
}

/// Logs one line into the in-memory ring buffer and, when initialized, the rotating log file.
pub fn log(level: Level, target: &str, msg: impl fmt::Display) {
    let raw = msg.to_string().replace(['\r', '\n'], " ");
    let trimmed = raw.trim_end();
    let (secs, millis) = epoch_millis();
    let ts = format_utc_ms(secs, millis);
    let line = format!("{ts} [{}] {target}: {trimmed}", level.as_str());
    #[cfg(not(test))]
    {
        use std::io::IsTerminal;
        if std::io::stderr().is_terminal() {
            let lvl_color = match level {
                Level::Error => "\x1b[31;1m",
                Level::Warn => "\x1b[33;1m",
                Level::Info => "\x1b[32m",
                Level::Debug => "\x1b[36m",
            };
            eprintln!("\x1b[2m{ts}\x1b[0m {lvl_color}[{}]\x1b[0m \x1b[1;34m{target}\x1b[0m: {trimmed}", level.as_str());
        } else {
            eprintln!("{line}");
        }
    }
    let mut state = LOGGER.lock().unwrap_or_else(|e| e.into_inner());
    if state.ring.len() >= RING_CAPACITY {
        state.ring.pop_front();
    }
    state.ring.push_back(line.clone());
    if let Some(dir) = state.dir.as_deref() {
        let _ = append_log_line(dir, &line, MAX_LOG_BYTES);
    }
}

/// Returns up to `max` most recent log lines in chronological order.
pub fn recent_lines(max: usize) -> Vec<String> {
    if max == 0 {
        return Vec::new();
    }
    let state = LOGGER.lock().unwrap_or_else(|e| e.into_inner());
    let skip = state.ring.len().saturating_sub(max);
    state.ring.iter().skip(skip).cloned().collect()
}

/// Appends `line` to `<dir>/bowshock.log`, rotating `.log` → `.log.1` → `.log.2` when size exceeds `max_bytes`.
pub fn append_log_line(dir: &Path, line: &str, max_bytes: u64) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let log_path = dir.join(LOG_FILE);
    let incoming = line.len() as u64 + 1;
    let current_size = fs::metadata(&log_path).ok().map_or(0, |m| m.len());
    if current_size >= max_bytes || (current_size > 0 && current_size.saturating_add(incoming) > max_bytes) {
        let log1 = dir.join("bowshock.log.1");
        let log2 = dir.join("bowshock.log.2");
        let _ = fs::remove_file(&log2);
        if log1.exists() {
            let _ = fs::rename(&log1, &log2);
        }
        let _ = fs::rename(&log_path, &log1);
    }
    let mut file = OpenOptions::new().create(true).append(true).open(&log_path)?;
    writeln!(file, "{line}")
}

/// Installs a panic hook that writes `<log_dir>/crash-<epoch_secs>.log` and chains to the previous hook.
pub fn install_panic_hook() {
    if PANIC_HOOK_INSTALLED.swap(true, Ordering::SeqCst) {
        return;
    }
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "<non-string panic payload>".to_string()
        };
        let location = info.location().map_or_else(|| "unknown".to_string(), |l| format!("{}:{}:{}", l.file(), l.line(), l.column()));
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        let (dir, mode, recent) = {
            let state = LOGGER.lock().unwrap_or_else(|e| e.into_inner());
            let mode = if state.context.is_empty() { "unknown".to_string() } else { state.context.clone() };
            let skip = state.ring.len().saturating_sub(CRASH_TAIL_LINES);
            let recent: Vec<String> = state.ring.iter().skip(skip).cloned().collect();
            (state.dir.clone(), mode, recent)
        };
        if let Some(dir) = dir {
            let _ = write_crash_log(&dir, &msg, &location, &backtrace, &mode, &recent);
        }
        prev(info);
    }));
}

/// Writes a crash log into `dir` as `crash-<epoch_secs>.log` and returns its path.
pub fn write_crash_log(dir: &Path, message: &str, location: &str, backtrace: &str, mode: &str, recent: &[String]) -> std::io::Result<PathBuf> {
    let (secs, millis) = epoch_millis();
    write_crash_log_at(dir, secs, millis, message, location, backtrace, mode, recent)
}

fn write_crash_log_at(
    dir: &Path,
    ts: u64,
    millis: u32,
    message: &str,
    location: &str,
    backtrace: &str,
    mode: &str,
    recent: &[String],
) -> std::io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = unique_path(dir, &format!("crash-{ts}"), "log");
    let mut out = format!(
        "Bowshock Crash Report\nTimestamp: {}\nVersion: {}\nOS/Arch: {}/{}\nMode: {mode}\nLocation: {location}\nPanic: {message}\n\nBacktrace:\n{backtrace}\n\nRecent log ({} lines):\n",
        format_utc_ms(ts, millis),
        version_line(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        recent.len()
    );
    for line in recent {
        out.push_str(line);
        out.push('\n');
    }
    fs::write(&path, out)?;
    Ok(path)
}

/// Returns the latest `crash-*.log` in `dir` not yet recorded in `<dir>/last_seen_crash`.
pub fn latest_unseen_crash(dir: &Path) -> Option<CrashReport> {
    let entries = fs::read_dir(dir).ok()?;
    let mut latest: Option<((u64, u32), String, PathBuf)> = None;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(String::from) else { continue };
        let Some(key) = parse_crash_key(&name) else { continue };
        let newer = latest.as_ref().is_none_or(|(k, n, _)| (key, &name) > (*k, n));
        if newer {
            latest = Some((key, name, path));
        }
    }
    let (latest_key, file_name, path) = latest?;
    if let Ok(seen_raw) = fs::read_to_string(dir.join(SEEN_MARKER)) {
        let seen = seen_raw.trim();
        if seen == file_name || parse_crash_key(seen).is_some_and(|k| k >= latest_key) {
            return None;
        }
    }
    let contents = fs::read_to_string(&path).ok()?;
    Some(CrashReport { path, file_name, contents })
}

/// Marks `file_name` as seen by writing `<dir>/last_seen_crash`.
pub fn mark_crash_seen(dir: &Path, file_name: &str) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::write(dir.join(SEEN_MARKER), file_name)
}

/// One-line system summary displayed in the Bug Report modal (`Bowshock v<ver> · <os>/<arch>`).
pub fn system_summary() -> String {
    format!("Bowshock v{VERSION} · {}/{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Full build version string with stage and git commit SHA (`0.1.0 (pre-alpha, <sha>)`).
pub fn version_line() -> String {
    format!("{VERSION} ({STAGE}, {GIT_SHA})")
}

/// Replaces the current user's home directory path (`$HOME` / `$USERPROFILE`) with `~`.
pub fn redact_paths(text: &str) -> String {
    let mut owned = Vec::new();
    for key in ["HOME", "USERPROFILE"] {
        if let Ok(val) = std::env::var(key) {
            if !val.is_empty() {
                owned.push(val);
            }
        }
    }
    let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
    redact_paths_with(text, &refs)
}

/// Replaces any of `home_dirs` in `text` with `~`.
pub fn redact_paths_with(text: &str, home_dirs: &[&str]) -> String {
    let mut patterns: Vec<String> = Vec::new();
    for raw in home_dirs {
        let trimmed = raw.trim_end_matches(['/', '\\']);
        if trimmed.is_empty() || trimmed == "/" || trimmed == "\\" {
            continue;
        }
        patterns.push(trimmed.to_string());
        if trimmed.contains('\\') {
            patterns.push(trimmed.replace('\\', "/"));
        }
    }
    patterns.sort_by_key(|a| std::cmp::Reverse(a.len()));
    patterns.dedup();
    let mut out = text.to_string();
    for pat in &patterns {
        out = out.replace(pat.as_str(), "~");
    }
    out
}

/// Builds the redacted monospace preview shown inside the Bug Report modal.
pub fn diagnostic_preview(crash_log: Option<&str>, recent: &[String]) -> String {
    let raw = if let Some(crash) = crash_log {
        crash.to_string()
    } else if recent.is_empty() {
        "No log entries recorded yet.".to_string()
    } else {
        recent.join("\n")
    };
    redact_paths(&raw)
}

/// Builds a redacted Markdown diagnostic report suitable for clipboard, file export or GitHub issues.
pub fn build_report(user_note: &str, crash_log: Option<&str>, recent: &[String]) -> String {
    let note = user_note.trim();
    let note_body = if note.is_empty() { "(not provided)" } else { note };
    let mut raw =
        format!("## What happened\n\n{note_body}\n\n## Environment\n\n- {}\n- Version: {}\n- Active mode: {}\n", system_summary(), version_line(), context());
    if let Some(crash) = crash_log {
        raw.push_str("\n## Crash log\n\n```\n");
        raw.push_str(crash.trim_end());
        raw.push_str("\n```\n");
    } else {
        raw.push_str("\n## Recent log\n\n```\n");
        if recent.is_empty() {
            raw.push_str("(no log entries)");
        } else {
            raw.push_str(&recent.join("\n"));
        }
        raw.push_str("\n```\n");
    }
    redact_paths(&raw)
}

/// Saves `report` to `<dir>/bowshock-report-<epoch_secs>.txt` and returns the written path.
pub fn save_report(dir: &Path, report: &str) -> std::io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = unique_path(dir, &format!("bowshock-report-{}", epoch_secs()), "txt");
    fs::write(&path, report)?;
    Ok(path)
}

/// Builds a percent-encoded GitHub new-issue URL capped to [`MAX_ISSUE_URL_LEN`] bytes.
pub fn github_issue_url(title: &str, body: &str) -> String {
    let short_title: String = title.trim().chars().take(200).collect();
    let prefix = format!("{ISSUES_URL}?title={}&body=", percent_encode(&short_title));
    let budget = MAX_ISSUE_URL_LEN.saturating_sub(prefix.len());
    let encoded_body = percent_encode(body);
    if encoded_body.len() <= budget {
        return format!("{prefix}{encoded_body}");
    }
    let note_enc = percent_encode(TRUNC_NOTE);
    if note_enc.len() >= budget {
        return prefix[..prefix.len().min(MAX_ISSUE_URL_LEN)].to_string();
    }
    let body_budget = budget - note_enc.len();
    let mut out = String::with_capacity(prefix.len() + budget);
    out.push_str(&prefix);
    let mut used = 0usize;
    for ch in body.chars() {
        let mut buf = [0u8; 4];
        let s = ch.encode_utf8(&mut buf);
        let enc_len: usize = s.bytes().map(|b| if is_unreserved(b) { 1 } else { 3 }).sum();
        if used + enc_len > body_budget {
            break;
        }
        push_percent_encoded(&mut out, s);
        used += enc_len;
    }
    out.push_str(&note_enc);
    out
}

/// Percent-encodes `text` per RFC 3986 (leaving unreserved characters untouched).
pub fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    push_percent_encoded(&mut out, text);
    out
}

fn is_unreserved(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~')
}

fn push_percent_encoded(out: &mut String, text: &str) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for b in text.bytes() {
        if is_unreserved(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
}

fn parse_crash_key(file_name: &str) -> Option<(u64, u32)> {
    let stem = file_name.strip_prefix("crash-")?.strip_suffix(".log")?;
    if let Some((a, b)) = stem.split_once('-') {
        Some((a.parse().ok()?, b.parse().ok()?))
    } else {
        Some((stem.parse().ok()?, 0))
    }
}

fn unique_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    for i in 1u32..1000 {
        let candidate = dir.join(format!("{stem}-{i}.{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    first
}

fn epoch_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn epoch_millis() -> (u64, u32) {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or((0, 0), |d| (d.as_secs(), d.subsec_millis()))
}

fn format_utc_ms(secs: u64, millis: u32) -> String {
    let days = (secs / 86_400) as i64;
    let tod = secs % 86_400;
    let h = tod / 3600;
    let m = (tod % 3600) / 60;
    let s = tod % 60;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if mo <= 2 { y + 1 } else { y };
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{m:02}:{s:02}.{millis:03}Z")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    fn temp_dir(label: &str) -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("bowshock-diag-{}-{label}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn log_rotates_through_two_generations() {
        let dir = temp_dir("rotate");
        let limit = 64;
        // Write 3 chunks that each exceed half of `limit`, forcing two rotations.
        let chunk = |c: char| std::iter::repeat_n(c, 40).collect::<String>();
        append_log_line(&dir, &chunk('A'), limit).unwrap();
        assert!(dir.join("bowshock.log").exists());
        assert!(!dir.join("bowshock.log.1").exists());

        append_log_line(&dir, &chunk('B'), limit).unwrap();
        assert!(fs::read_to_string(dir.join("bowshock.log")).unwrap().contains('B'));
        assert!(fs::read_to_string(dir.join("bowshock.log.1")).unwrap().contains('A'));
        assert!(!dir.join("bowshock.log.2").exists());

        append_log_line(&dir, &chunk('C'), limit).unwrap();
        assert!(fs::read_to_string(dir.join("bowshock.log")).unwrap().contains('C'));
        assert!(fs::read_to_string(dir.join("bowshock.log.1")).unwrap().contains('B'));
        assert!(fs::read_to_string(dir.join("bowshock.log.2")).unwrap().contains('A'));

        // A fourth rotation drops 'A' and shifts B -> .2, C -> .1, D -> .log.
        append_log_line(&dir, &chunk('D'), limit).unwrap();
        assert!(fs::read_to_string(dir.join("bowshock.log")).unwrap().contains('D'));
        assert!(fs::read_to_string(dir.join("bowshock.log.1")).unwrap().contains('C'));
        assert!(fs::read_to_string(dir.join("bowshock.log.2")).unwrap().contains('B'));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn redact_paths_replaces_unix_and_windows_homes() {
        let input = "Opened /Users/alice/rockets/foo.bowshock and C:\\Users\\alice\\docs\\bar.ork and C:/Users/alice/baz";
        let redacted = redact_paths_with(input, &["/Users/alice/", "C:\\Users\\alice\\"]);
        assert_eq!(redacted, "Opened ~/rockets/foo.bowshock and ~\\docs\\bar.ork and ~/baz");
        assert!(!redacted.contains("alice"));
    }

    #[test]
    fn github_issue_url_encodes_and_caps_length() {
        let url = github_issue_url("Crash on open & save", "Line 1\nLine 2: 100%");
        assert!(url.starts_with("https://github.com/Sandvoxel/bowshock/issues/new?title="));
        assert!(url.contains("Crash%20on%20open%20%26%20save"));
        assert!(url.contains("Line%201%0ALine%202%3A%20100%25"));
        assert!(url.len() <= MAX_ISSUE_URL_LEN);

        // A huge body with multi-byte UTF-8 characters is truncated cleanly under the cap.
        let huge = "rocket🚀 crash line\n".repeat(1000);
        let capped = github_issue_url("Huge report", &huge);
        assert!(capped.len() <= MAX_ISSUE_URL_LEN, "got {}", capped.len());
        assert!(capped.ends_with(&percent_encode(TRUNC_NOTE)));
    }

    #[test]
    fn crash_log_write_detect_and_mark_seen() {
        let dir = temp_dir("crash");
        assert!(latest_unseen_crash(&dir).is_none());

        let recent = vec!["2026-01-01 00:00:00.000Z [INFO] app: started".to_string()];
        let p1 = write_crash_log_at(&dir, 1_700_000_001, 12, "boom 1", "src/a.rs:10:5", "bt1", "Build", &recent).unwrap();
        let p2 = write_crash_log_at(&dir, 1_700_000_050, 345, "boom 2", "src/b.rs:20:3", "bt2", "Simulate", &recent).unwrap();
        assert!(p1.exists() && p2.exists());

        let unseen = latest_unseen_crash(&dir).expect("latest crash should be detected");
        assert_eq!(unseen.file_name, "crash-1700000050.log");
        assert!(unseen.contents.contains("Panic: boom 2"));
        assert!(unseen.contents.contains("Mode: Simulate"));
        assert!(unseen.contents.contains(&version_line()));
        assert!(unseen.contents.contains("2023-11-14 22:14:10.345Z"));
        assert!(unseen.contents.contains("src/b.rs:20:3"));

        mark_crash_seen(&dir, &unseen.file_name).unwrap();
        assert!(latest_unseen_crash(&dir).is_none(), "marked crash is no longer unseen");

        // A newer crash is detected again.
        let _p3 = write_crash_log_at(&dir, 1_700_000_100, 0, "boom 3", "src/c.rs:1:1", "bt3", "Analyze", &[]).unwrap();
        let next = latest_unseen_crash(&dir).expect("newer crash is unseen");
        assert_eq!(next.file_name, "crash-1700000100.log");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn format_utc_ms_matches_epoch_and_known_date() {
        assert_eq!(format_utc_ms(0, 0), "1970-01-01 00:00:00.000Z");
        assert_eq!(format_utc_ms(1_700_000_000, 456), "2023-11-14 22:13:20.456Z");
    }

    #[test]
    fn init_writes_session_start_marker_with_git_sha() {
        let dir = temp_dir("session-marker");
        init(dir.clone());
        let file_log = fs::read_to_string(dir.join(LOG_FILE)).unwrap();
        let expected = format!("=== session start Bowshock {VERSION} ({GIT_SHA}) {}/{} ===", std::env::consts::OS, std::env::consts::ARCH);
        assert!(file_log.contains(&expected), "missing session marker in file: {file_log}");
        assert!(recent_lines(10).iter().any(|l| l.contains(&expected)), "missing session marker in ring");
        assert!(version_line().contains(GIT_SHA));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_report_writes_file_in_dir() {
        let dir = temp_dir("report");
        let report = build_report("clicked run", None, &["line 1".to_string()]);
        assert!(report.contains("clicked run"));
        assert!(report.contains(&system_summary()));
        let saved = save_report(&dir, &report).unwrap();
        assert!(saved.starts_with(&dir));
        assert_eq!(fs::read_to_string(&saved).unwrap(), report);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn format_target_strips_bowshock_crate_prefix_only() {
        assert_eq!(format_target("bowshock::physics"), "physics");
        assert_eq!(format_target("bowshock_app_core::physics"), "physics");
        assert_eq!(format_target("bowshock_simulate::simulate::worker"), "simulate::worker");
        assert_eq!(format_target("wgpu_core::device"), "wgpu_core::device");
    }
}
