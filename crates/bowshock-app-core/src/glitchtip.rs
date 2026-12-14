//! Explicit opt-in GlitchTip / Sentry Envelope client for Bug Reports and User Feedback.
//! Never sends automatically; only invoked when the user clicks Send in the modal.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bowshock_model::Rocket;
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::ctx::{Ctx, Selection};
use crate::diagnostics;

/// Runtime and compile-time environment variable holding the GlitchTip/Sentry DSN.
pub const DSN_ENV: &str = "BOWSHOCK_GLITCHTIP_DSN";
/// The project's GlitchTip; a DSN is a public ingest key, safe to ship in the binary.
const DEFAULT_DSN: &str = "https://867e28a2ed154948973cb7919899e434@errors.bowshock.org/3";
/// Maximum byte size of `event.extra.rocket_json` (64 KiB).
pub const MAX_ROCKET_SNAPSHOT_BYTES: usize = 64 * 1024;
/// Maximum byte size of `event.extra.bundle_zip_b64` (96 KiB).
pub const MAX_BUNDLE_ZIP_B64_BYTES: usize = 96 * 1024;
/// Maximum number of undo/redo step labels attached in `event.extra.undo_steps`.
pub const MAX_UNDO_STEPS: usize = 100;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const SEND_TIMEOUT: Duration = Duration::from_secs(10);
const ROCKET_TRUNC_NOTE: &str = "\n...(truncated to 64 KiB)";

/// Parsed GlitchTip / Sentry Data Source Name (`https://<key>@<host>[:port][/<prefix>]/<project_id>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dsn {
    pub scheme: String,
    pub public_key: String,
    pub host: String,
    pub path_prefix: String,
    pub project_id: String,
}

impl Dsn {
    /// Parses a standard GlitchTip / Sentry DSN string.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let raw = raw.trim();
        if raw.is_empty() {
            return Err("DSN is empty".to_string());
        }
        if raw.bytes().any(|b| b.is_ascii_control() || b.is_ascii_whitespace() || matches!(b, b'?' | b'#')) {
            return Err("DSN contains invalid characters".to_string());
        }
        let (scheme_raw, rest) = raw.split_once("://").ok_or("DSN missing scheme")?;
        let scheme = scheme_raw.to_ascii_lowercase();
        if scheme != "https" && scheme != "http" {
            return Err(format!("Unsupported DSN scheme: {scheme}"));
        }
        let (userinfo, host_and_path) = rest.split_once('@').ok_or("DSN missing public key")?;
        if host_and_path.contains('@') {
            return Err("DSN contains unexpected '@'".to_string());
        }
        let public_key = userinfo.split(':').next().unwrap_or("");
        if public_key.is_empty() || !public_key.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
            return Err("DSN public key is invalid".to_string());
        }
        let (host, path_raw) = host_and_path.split_once('/').ok_or("DSN missing project ID")?;
        validate_host(host)?;

        let path = path_raw.trim_end_matches('/');
        if path.is_empty() {
            return Err("DSN missing project ID".to_string());
        }
        let segments: Vec<&str> = path.split('/').collect();
        if segments.iter().any(|s| s.is_empty()) {
            return Err("DSN path contains an empty segment".to_string());
        }
        let project_id = *segments.last().unwrap_or(&"");
        if project_id.is_empty() || !project_id.bytes().all(|b| b.is_ascii_digit()) {
            return Err("DSN project ID must be numeric".to_string());
        }
        let path_prefix = if segments.len() > 1 { format!("/{}", segments[..segments.len() - 1].join("/")) } else { String::new() };

        Ok(Self { scheme, public_key: public_key.to_string(), host: host.to_string(), path_prefix, project_id: project_id.to_string() })
    }

    /// Sentry/GlitchTip Envelope ingestion endpoint URL.
    pub fn envelope_url(&self) -> String {
        let prefix = self.path_prefix.trim_matches('/');
        if prefix.is_empty() {
            format!("{}://{}/api/{}/envelope/", self.scheme, self.host, self.project_id)
        } else {
            format!("{}://{}/{prefix}/api/{}/envelope/", self.scheme, self.host, self.project_id)
        }
    }

    /// Value for the `X-Sentry-Auth` HTTP header.
    pub fn auth_header(&self) -> String {
        format!("Sentry sentry_version=7, sentry_client=bowshock/{VERSION}, sentry_key={}", self.public_key)
    }
}

impl fmt::Display for Dsn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let prefix = self.path_prefix.trim_matches('/');
        if prefix.is_empty() {
            write!(f, "{}://{}@{}/{}", self.scheme, self.public_key, self.host, self.project_id)
        } else {
            write!(f, "{}://{}@{}/{prefix}/{}", self.scheme, self.public_key, self.host, self.project_id)
        }
    }
}

/// Runtime `BOWSHOCK_GLITCHTIP_DSN` first, then the compile-time one, then the project's GlitchTip.
pub fn configured_dsn() -> Option<Dsn> {
    let built_in = option_env!("BOWSHOCK_GLITCHTIP_DSN").unwrap_or(DEFAULT_DSN);
    configured_dsn_from(std::env::var(DSN_ENV).ok().as_deref(), Some(built_in))
}

fn configured_dsn_from(runtime: Option<&str>, compile_time: Option<&str>) -> Option<Dsn> {
    let raw = runtime.filter(|s| !s.trim().is_empty()).or_else(|| compile_time.filter(|s| !s.trim().is_empty()))?;
    Dsn::parse(raw).ok()
}

/// Whether the user is submitting a bug report or general feedback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReportKind {
    #[default]
    Bug,
    Feedback,
}

/// Structured application state included in `event.contexts.bowshock`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AppContext {
    pub git_sha: String,
    pub mode: String,
    pub screen_detail: Option<String>,
    pub units: String,
    pub theme: String,
    pub parts: usize,
    pub stages: usize,
    pub active_config: String,
    pub selected_part: Option<String>,
    pub rocket_mass_kg: Option<f64>,
    pub margin_cal: Option<f64>,
    pub active_warnings: Vec<String>,
    pub dirty: bool,
}

impl AppContext {
    /// Captures the current application state from `ctx`.
    pub fn from_ctx(ctx: &Ctx) -> Self {
        let rocket = ctx.doc.rocket();
        let parts = rocket.parts().len() + rocket.radials().len() + rocket.internals().len();
        let stages = rocket.stages().len();
        let active_config = rocket.active_configuration().display_name();
        let selected_part = match ctx.selection {
            Selection::None => None,
            Selection::Part(id) => rocket
                .part(id)
                .map(|p| p.display_name())
                .or_else(|| rocket.radial(id).map(|r| r.display_name()))
                .or_else(|| rocket.internal(id).map(|i| i.display_name())),
            Selection::Separation(stage) => Some(format!("Stage {stage} separation")),
            Selection::Parked(id) => rocket.parked_section(id).map(|p| p.name().to_string()),
        };
        let mut active_warnings = Vec::new();
        for w in ctx.physics.issues() {
            let msg = diagnostics::redact_paths(&w.message);
            if !active_warnings.contains(&msg) {
                active_warnings.push(msg);
                if active_warnings.len() >= 6 {
                    break;
                }
            }
        }
        let balance = ctx.physics.balance();
        Self {
            git_sha: diagnostics::GIT_SHA.to_string(),
            mode: format!("{:?}", ctx.mode),
            screen_detail: None,
            units: ctx.units.label(),
            theme: if ctx.dark { "dark" } else { "light" }.to_string(),
            parts,
            stages,
            active_config,
            selected_part,
            rocket_mass_kg: balance.map(|b| b.mass).filter(|v| v.is_finite()),
            margin_cal: balance.map(|b| b.margin_cal).filter(|v| v.is_finite()),
            active_warnings,
            dirty: ctx.doc.is_dirty(),
        }
    }

    /// Attaches the active screen detail (e.g. Analyze tab name or open modal).
    pub fn with_screen_detail(mut self, detail: Option<String>) -> Self {
        self.screen_detail = detail;
        self
    }

    fn redacted(&self) -> Self {
        Self {
            git_sha: diagnostics::redact_paths(&self.git_sha),
            mode: diagnostics::redact_paths(&self.mode),
            screen_detail: self.screen_detail.as_deref().map(diagnostics::redact_paths),
            units: diagnostics::redact_paths(&self.units),
            theme: diagnostics::redact_paths(&self.theme),
            parts: self.parts,
            stages: self.stages,
            active_config: diagnostics::redact_paths(&self.active_config),
            selected_part: self.selected_part.as_deref().map(diagnostics::redact_paths),
            rocket_mass_kg: self.rocket_mass_kg.filter(|v| v.is_finite()),
            margin_cal: self.margin_cal.filter(|v| v.is_finite()),
            active_warnings: self.active_warnings.iter().map(|w| diagnostics::redact_paths(w)).collect(),
            dirty: self.dirty,
        }
    }
}

/// Serializes `rocket` to redacted JSON capped to [`MAX_ROCKET_SNAPSHOT_BYTES`].
pub fn snapshot_rocket(rocket: &Rocket) -> Option<String> {
    let raw = serde_json::to_string(rocket).ok()?;
    Some(cap_rocket_snapshot(&raw))
}

/// Redacts home paths and caps a rocket JSON snapshot to [`MAX_ROCKET_SNAPSHOT_BYTES`].
pub fn cap_rocket_snapshot(raw: &str) -> String {
    let redacted = diagnostics::redact_paths(raw);
    truncate_utf8(&redacted, MAX_ROCKET_SNAPSHOT_BYTES, ROCKET_TRUNC_NOTE)
}

/// Base64-encodes `zip_bytes` if the encoded payload fits within [`MAX_BUNDLE_ZIP_B64_BYTES`].
pub fn encode_bundle_zip_b64(zip_bytes: &[u8]) -> Option<String> {
    if zip_bytes.is_empty() || zip_bytes.len().div_ceil(3).saturating_mul(4) > MAX_BUNDLE_ZIP_B64_BYTES {
        return None;
    }
    Some(base64_encode(zip_bytes))
}

/// Explicit user-initiated submission payload.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Submission {
    pub kind: ReportKind,
    pub summary: String,
    pub contact: String,
    pub report: Option<String>,
    pub is_crash: bool,
    pub app_context: Option<AppContext>,
    pub rocket_snapshot: Option<String>,
    pub undo_steps: Vec<String>,
    pub bundle_zip_b64: Option<String>,
}

/// Builds a newline-delimited Sentry Envelope JSON payload for `sub`.
pub fn build_envelope(dsn: &Dsn, sub: &Submission, event_id: &str) -> String {
    let summary = diagnostics::redact_paths(sub.summary.trim());
    let contact = diagnostics::redact_paths(sub.contact.trim());
    let message = if !summary.is_empty() {
        summary.clone()
    } else if sub.is_crash {
        "Crash report".to_string()
    } else {
        match sub.kind {
            ReportKind::Bug => "Bug report".to_string(),
            ReportKind::Feedback => "User feedback".to_string(),
        }
    };

    let level = if sub.is_crash || sub.kind == ReportKind::Bug { "error" } else { "info" };
    let kind_tag = match sub.kind {
        ReportKind::Bug => "bug",
        ReportKind::Feedback => "feedback",
    };

    let mut event = Map::new();
    event.insert("event_id".into(), Value::String(event_id.to_string()));
    event.insert("release".into(), Value::String(format!("bowshock@{VERSION}")));
    event.insert("platform".into(), Value::String("other".to_string()));
    event.insert("level".into(), Value::String(level.to_string()));
    event.insert(
        "tags".into(),
        json!({
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "git_sha": diagnostics::GIT_SHA,
            "kind": kind_tag,
            "crash": if sub.is_crash { "true" } else { "false" },
        }),
    );
    event.insert("message".into(), Value::String(message.clone()));

    if !contact.is_empty() {
        let user = if looks_like_email(&contact) { json!({ "email": contact }) } else { json!({ "username": contact }) };
        event.insert("user".into(), user);
    }
    if let Some(app_ctx) = &sub.app_context {
        event.insert("contexts".into(), json!({ "bowshock": app_ctx.redacted() }));
    }
    let mut extra = Map::new();
    if let Some(report) = &sub.report {
        extra.insert("diagnostic_report".into(), Value::String(diagnostics::redact_paths(report)));
    }
    if let Some(rocket) = &sub.rocket_snapshot {
        extra.insert("rocket_json".into(), Value::String(cap_rocket_snapshot(rocket)));
    }
    if !sub.undo_steps.is_empty() {
        let start = sub.undo_steps.len().saturating_sub(MAX_UNDO_STEPS);
        let steps: Vec<Value> = sub.undo_steps[start..].iter().map(|s| Value::String(diagnostics::redact_paths(s))).collect();
        extra.insert("undo_steps".into(), Value::Array(steps));
    }
    if let Some(b64) = &sub.bundle_zip_b64 {
        if !b64.is_empty() && b64.len() <= MAX_BUNDLE_ZIP_B64_BYTES {
            extra.insert("bundle_zip_b64".into(), Value::String(b64.clone()));
        }
    }
    if !extra.is_empty() {
        event.insert("extra".into(), Value::Object(extra));
    }

    let header = json!({ "event_id": event_id, "dsn": dsn.to_string() });
    let event_item_header = json!({ "type": "event" });

    let mut out = String::new();
    push_json_line(&mut out, &header);
    push_json_line(&mut out, &event_item_header);
    push_json_line(&mut out, &Value::Object(event));

    if sub.kind == ReportKind::Feedback || !contact.is_empty() || !summary.is_empty() {
        let user_report_header = json!({ "type": "user_report" });
        let email = if looks_like_email(&contact) { contact.as_str() } else { "noreply@bowshock.app" };
        let name = if !contact.is_empty() { contact.as_str() } else { "Bowshock user" };
        let comments = if !summary.is_empty() { summary.as_str() } else { message.as_str() };
        let user_report = json!({
            "event_id": event_id,
            "name": name,
            "email": email,
            "comments": comments,
        });
        push_json_line(&mut out, &user_report_header);
        push_json_line(&mut out, &user_report);
    }

    out
}

/// Sends `sub` as a Sentry Envelope to `dsn`, returning the generated 32-hex `event_id` on 2xx.
pub fn send(dsn: &Dsn, sub: &Submission) -> Result<String, String> {
    let started = std::time::Instant::now();
    let result = send_inner(dsn, sub);
    let ms = started.elapsed().as_millis();
    match &result {
        Ok(id) => log::info!(target: "bowshock::net", "bug report sent: event {id}, {ms} ms"),
        Err(e) => log::warn!(target: "bowshock::net", "bug report not sent after {ms} ms: {e}"),
    }
    result
}

fn send_inner(dsn: &Dsn, sub: &Submission) -> Result<String, String> {
    let event_id = generate_event_id();
    let envelope = build_envelope(dsn, sub, &event_id);
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(SEND_TIMEOUT))
        .user_agent(concat!("Bowshock/", env!("CARGO_PKG_VERSION")))
        .build();
    let agent: ureq::Agent = config.into();
    let response = agent
        .post(&dsn.envelope_url())
        .header("Content-Type", "application/x-sentry-envelope")
        .header("X-Sentry-Auth", &dsn.auth_header())
        .send(envelope)
        .map_err(|e| format!("Could not send report: {e}"))?;
    let status = response.status().as_u16();
    if (200..300).contains(&status) {
        Ok(event_id)
    } else {
        Err(format!("Server returned HTTP {status}"))
    }
}

fn validate_host(host: &str) -> Result<(), String> {
    if host.is_empty() {
        return Err("DSN host is empty".to_string());
    }
    if let Some(rest) = host.strip_prefix('[') {
        let (addr, after) = rest.split_once(']').ok_or("DSN IPv6 host missing ']'")?;
        if addr.is_empty() {
            return Err("DSN IPv6 host is empty".to_string());
        }
        if !after.is_empty() {
            let port = after.strip_prefix(':').ok_or("DSN host has invalid port")?;
            port.parse::<u16>().map_err(|_| "DSN port is invalid".to_string())?;
        }
        return Ok(());
    }
    if let Some((name, port)) = host.rsplit_once(':') {
        if name.is_empty() || name.contains(':') {
            return Err("DSN host is invalid".to_string());
        }
        port.parse::<u16>().map_err(|_| "DSN port is invalid".to_string())?;
    }
    Ok(())
}

fn looks_like_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else { return false };
    !local.is_empty() && !domain.is_empty() && domain.contains('.') && !domain.contains('@')
}

fn truncate_utf8(s: &str, max_bytes: usize, note: &str) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let budget = max_bytes.saturating_sub(note.len());
    let mut end = budget.min(s.len());
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = String::with_capacity(end + note.len());
    out.push_str(&s[..end]);
    if note.len() <= max_bytes {
        out.push_str(note);
    }
    out
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 0x3f) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 0x3f) as usize] as char } else { '=' });
    }
    out
}

fn push_json_line(out: &mut String, val: &Value) {
    if let Ok(line) = serde_json::to_string(val) {
        out.push_str(&line);
        out.push('\n');
    }
}

fn generate_event_id() -> String {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let pid = u64::from(std::process::id());
    let hi = mix64((nanos as u64) ^ pid.rotate_left(17) ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let lo = mix64(((nanos >> 64) as u64) ^ hi ^ seq.rotate_left(31) ^ pid.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    format!("{hi:016x}{lo:016x}")
}

fn mix64(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_dsn_without_port_or_prefix() {
        let dsn = Dsn::parse("https://abc123def@glitchtip.example.com/42").unwrap();
        assert_eq!(dsn.scheme, "https");
        assert_eq!(dsn.public_key, "abc123def");
        assert_eq!(dsn.host, "glitchtip.example.com");
        assert_eq!(dsn.path_prefix, "");
        assert_eq!(dsn.project_id, "42");
        assert_eq!(dsn.envelope_url(), "https://glitchtip.example.com/api/42/envelope/");
        assert_eq!(dsn.auth_header(), format!("Sentry sentry_version=7, sentry_client=bowshock/{VERSION}, sentry_key=abc123def"));
        assert_eq!(dsn.to_string(), "https://abc123def@glitchtip.example.com/42");
    }

    #[test]
    fn parses_dsn_with_port_and_path_prefix() {
        let dsn = Dsn::parse("http://pub_key:secret@localhost:8000/ops/glitch/7/").unwrap();
        assert_eq!(dsn.scheme, "http");
        assert_eq!(dsn.public_key, "pub_key");
        assert_eq!(dsn.host, "localhost:8000");
        assert_eq!(dsn.path_prefix, "/ops/glitch");
        assert_eq!(dsn.project_id, "7");
        assert_eq!(dsn.envelope_url(), "http://localhost:8000/ops/glitch/api/7/envelope/");
        assert_eq!(dsn.to_string(), "http://pub_key@localhost:8000/ops/glitch/7");
    }

    #[test]
    fn rejects_invalid_dsns() {
        for bad in [
            "",
            "   ",
            "ftp://key@host/1",
            "https://host/1",
            "https://@host/1",
            "https://key@/1",
            "https://key@host/",
            "https://key@host",
            "https://key@host/not-a-number",
            "https://key@host:notaport/1",
            "https://key@host//1",
            "https://key@host/1?foo=bar",
            "https://key@host/1\nfoo",
            "https://key@ho st/1",
        ] {
            assert!(Dsn::parse(bad).is_err(), "expected error for {bad:?}");
        }
    }

    #[test]
    fn configured_dsn_prefers_runtime_over_compile_time() {
        let rt = "https://runtimekey@rt.example.com/1";
        let ct = "https://compilekey@ct.example.com/2";
        assert_eq!(configured_dsn_from(Some(rt), Some(ct)).unwrap().public_key, "runtimekey");
        assert_eq!(configured_dsn_from(Some("  "), Some(ct)).unwrap().public_key, "compilekey");
        assert_eq!(configured_dsn_from(None, Some(ct)).unwrap().public_key, "compilekey");
        assert!(configured_dsn_from(None, None).is_none());
        assert!(configured_dsn_from(Some("invalid"), Some(ct)).is_none());
        assert_eq!(Dsn::parse(DEFAULT_DSN).unwrap().envelope_url(), "https://errors.bowshock.org/api/3/envelope/");
    }

    #[test]
    fn envelope_for_bug_and_crash_includes_event_and_redacted_extra() {
        let dsn = Dsn::parse("https://abc123@glitch.example.com/9").unwrap();
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
        let raw_report = if home.is_empty() { "log line at /tmp/file".to_string() } else { format!("panic at {home}/projects/rocket.bowshock") };
        let sub = Submission {
            kind: ReportKind::Bug,
            summary: if home.is_empty() { "Fin crash".to_string() } else { format!("Opened {home}/rocket.bowshock") },
            contact: "pilot@example.com".to_string(),
            report: Some(raw_report),
            is_crash: true,
            ..Submission::default()
        };
        let env = build_envelope(&dsn, &sub, "0123456789abcdef0123456789abcdef");
        let lines: Vec<Value> = env.lines().map(|l| serde_json::from_str(l).expect("valid json line")).collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0]["event_id"], "0123456789abcdef0123456789abcdef");
        assert_eq!(lines[0]["dsn"], "https://abc123@glitch.example.com/9");
        assert_eq!(lines[1]["type"], "event");
        assert_eq!(lines[2]["release"], format!("bowshock@{VERSION}"));
        assert_eq!(lines[2]["platform"], "other");
        assert_eq!(lines[2]["level"], "error");
        assert_eq!(lines[2]["tags"]["kind"], "bug");
        assert_eq!(lines[2]["tags"]["crash"], "true");
        assert_eq!(lines[2]["tags"]["os"], std::env::consts::OS);
        assert_eq!(lines[2]["tags"]["arch"], std::env::consts::ARCH);
        assert_eq!(lines[2]["tags"]["git_sha"], diagnostics::GIT_SHA);
        assert_eq!(lines[2]["user"]["email"], "pilot@example.com");

        let extra_report = lines[2]["extra"]["diagnostic_report"].as_str().unwrap();
        if !home.is_empty() {
            assert!(!extra_report.contains(&home), "home path leaked in extra: {extra_report}");
            assert!(extra_report.contains("~/projects/rocket.bowshock"));
            assert!(!lines[2]["message"].as_str().unwrap().contains(&home));
        }

        assert_eq!(lines[3]["type"], "user_report");
        assert_eq!(lines[4]["event_id"], "0123456789abcdef0123456789abcdef");
        assert_eq!(lines[4]["email"], "pilot@example.com");
    }

    #[test]
    fn envelope_for_feedback_uses_info_level_and_omits_extra_when_no_report() {
        let dsn = Dsn::parse("https://abc123@glitch.example.com/9").unwrap();
        let sub =
            Submission { kind: ReportKind::Feedback, summary: "Love the cutaway view".to_string(), contact: "@rocketeer".to_string(), ..Submission::default() };
        let env = build_envelope(&dsn, &sub, "fedcba9876543210fedcba9876543210");
        let lines: Vec<Value> = env.lines().map(|l| serde_json::from_str(l).expect("valid json line")).collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[2]["level"], "info");
        assert_eq!(lines[2]["tags"]["kind"], "feedback");
        assert_eq!(lines[2]["tags"]["crash"], "false");
        assert_eq!(lines[2]["message"], "Love the cutaway view");
        assert_eq!(lines[2]["user"]["username"], "@rocketeer");
        assert!(lines[2].get("extra").is_none());
        assert_eq!(lines[3]["type"], "user_report");
        assert_eq!(lines[4]["name"], "@rocketeer");
        assert_eq!(lines[4]["email"], "noreply@bowshock.app");
        assert_eq!(lines[4]["comments"], "Love the cutaway view");
    }

    #[test]
    fn envelope_without_contact_or_summary_for_bug_omits_user_report() {
        let dsn = Dsn::parse("https://abc123@glitch.example.com/9").unwrap();
        let sub = Submission { kind: ReportKind::Bug, ..Submission::default() };
        let env = build_envelope(&dsn, &sub, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        let lines: Vec<Value> = env.lines().map(|l| serde_json::from_str(l).expect("valid json line")).collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[2]["message"], "Bug report");
        assert_eq!(lines[2]["level"], "error");
    }

    #[test]
    fn event_ids_are_32_lowercase_hex_and_unique() {
        let a = generate_event_id();
        let b = generate_event_id();
        assert_eq!(a.len(), 32);
        assert_eq!(b.len(), 32);
        assert!(a.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
        assert!(b.bytes().all(|c| matches!(c, b'0'..=b'9' | b'a'..=b'f')));
        assert_ne!(a, b);
    }

    #[test]
    fn send_posts_envelope_with_headers_and_handles_status() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let mut captured = Vec::new();
            for status_line in ["HTTP/1.1 200 OK", "HTTP/1.1 500 Internal Server Error"] {
                let (mut stream, _) = listener.accept().unwrap();
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let mut expected_total = None;
                loop {
                    let n = stream.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    raw.extend_from_slice(&buf[..n]);
                    if expected_total.is_none() {
                        if let Some(hdr_end) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                            let hdr = String::from_utf8_lossy(&raw[..hdr_end]);
                            let cl = hdr
                                .lines()
                                .find_map(|l| {
                                    l.split_once(':')
                                        .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                                        .and_then(|(_, v)| v.trim().parse::<usize>().ok())
                                })
                                .unwrap_or(0);
                            expected_total = Some(hdr_end + 4 + cl);
                        }
                    }
                    if expected_total.is_some_and(|total| raw.len() >= total) {
                        break;
                    }
                }
                captured.push(String::from_utf8_lossy(&raw).into_owned());
                let resp = format!("{status_line}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}");
                stream.write_all(resp.as_bytes()).unwrap();
            }
            captured
        });

        let dsn = Dsn::parse(&format!("http://testkey@{addr}/42")).unwrap();
        let sub =
            Submission { kind: ReportKind::Feedback, summary: "Great simulator".to_string(), contact: "dev@example.com".to_string(), ..Submission::default() };

        let id = send(&dsn, &sub).expect("200 OK should succeed");
        assert_eq!(id.len(), 32);
        let err = send(&dsn, &sub).expect_err("500 should fail");
        assert!(err.contains("500"), "unexpected err: {err}");

        let reqs = handle.join().unwrap();
        assert!(reqs[0].starts_with("POST /api/42/envelope/ HTTP/1.1\r\n"));
        let lower = reqs[0].to_ascii_lowercase();
        assert!(lower.contains("content-type: application/x-sentry-envelope\r\n"));
        assert!(lower.contains("x-sentry-auth: sentry sentry_version=7"));
        assert!(reqs[0].contains(&id));
    }

    #[test]
    fn envelope_includes_app_context_and_merges_rocket_json_extra() {
        let dsn = Dsn::parse("https://abc123@glitch.example.com/9").unwrap();
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
        let cfg_name = if home.is_empty() { "H128W".to_string() } else { format!("{home}/motor") };
        let sub = Submission {
            kind: ReportKind::Bug,
            summary: "Stability mismatch".to_string(),
            contact: String::new(),
            report: Some("log line".to_string()),
            is_crash: false,
            app_context: Some(AppContext {
                git_sha: diagnostics::GIT_SHA.to_string(),
                mode: "Simulate".to_string(),
                screen_detail: Some("Nominal flight".to_string()),
                units: "mm · g · s".to_string(),
                theme: "dark".to_string(),
                parts: 7,
                stages: 2,
                active_config: cfg_name,
                selected_part: Some("Fin set".to_string()),
                rocket_mass_kg: Some(1.25),
                margin_cal: Some(1.8),
                active_warnings: vec!["No motor".to_string()],
                dirty: true,
            }),
            rocket_snapshot: Some(r#"{"name":"Test"}"#.to_string()),
            ..Submission::default()
        };
        let env = build_envelope(&dsn, &sub, "0123456789abcdef0123456789abcdef");
        let lines: Vec<Value> = env.lines().map(|l| serde_json::from_str(l).expect("valid json line")).collect();
        let event = &lines[2];
        let ctx = &event["contexts"]["bowshock"];
        assert_eq!(ctx["git_sha"], diagnostics::GIT_SHA);
        assert_eq!(ctx["mode"], "Simulate");
        assert_eq!(ctx["screen_detail"], "Nominal flight");
        assert_eq!(ctx["units"], "mm · g · s");
        assert_eq!(ctx["theme"], "dark");
        assert_eq!(ctx["parts"], 7);
        assert_eq!(ctx["stages"], 2);
        assert_eq!(ctx["selected_part"], "Fin set");
        assert_eq!(ctx["rocket_mass_kg"], 1.25);
        assert_eq!(ctx["margin_cal"], 1.8);
        assert_eq!(ctx["active_warnings"], json!(["No motor"]));
        assert_eq!(ctx["dirty"], true);
        if !home.is_empty() {
            assert!(!ctx["active_config"].as_str().unwrap().contains(&home));
            assert_eq!(ctx["active_config"], "~/motor");
        }
        assert_eq!(event["extra"]["diagnostic_report"], "log line");
        assert_eq!(event["extra"]["rocket_json"], r#"{"name":"Test"}"#);
    }

    #[test]
    fn rocket_json_is_redacted_and_capped_to_64_kib() {
        let dsn = Dsn::parse("https://abc123@glitch.example.com/9").unwrap();
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_default();
        let mut huge = if home.is_empty() { "{\"name\":\"π".to_string() } else { format!("{{\"path\":\"{home}/secret.bowshock\",\"pad\":\"") };
        while huge.len() < MAX_ROCKET_SNAPSHOT_BYTES + 4096 {
            huge.push_str("🚀αβγ");
        }
        let sub = Submission {
            kind: ReportKind::Bug,
            summary: "Huge rocket".to_string(),
            contact: String::new(),
            report: None,
            is_crash: false,
            app_context: None,
            rocket_snapshot: Some(huge),
            ..Submission::default()
        };
        let env = build_envelope(&dsn, &sub, "11111111111111111111111111111111");
        let lines: Vec<Value> = env.lines().map(|l| serde_json::from_str(l).expect("valid json line")).collect();
        let rocket_json = lines[2]["extra"]["rocket_json"].as_str().unwrap();
        assert!(rocket_json.len() <= MAX_ROCKET_SNAPSHOT_BYTES, "len={}", rocket_json.len());
        assert!(rocket_json.ends_with(ROCKET_TRUNC_NOTE));
        assert!(lines[2]["extra"].get("diagnostic_report").is_none());
        if !home.is_empty() {
            assert!(!rocket_json.contains(&home));
            assert!(rocket_json.contains("~/secret.bowshock"));
        }
    }

    #[test]
    fn envelope_includes_undo_steps_and_respects_96_kib_bundle_cap() {
        let dsn = Dsn::parse("https://abc123@glitch.example.com/9").unwrap();
        assert_eq!(encode_bundle_zip_b64(b"foobar").as_deref(), Some("Zm9vYmFy"));
        assert!(encode_bundle_zip_b64(&vec![0u8; MAX_BUNDLE_ZIP_B64_BYTES]).is_none());

        let zip_b64 = encode_bundle_zip_b64(b"PK\x03\x04test-zip").unwrap();
        let sub = Submission {
            kind: ReportKind::Bug,
            summary: "Bundle test".to_string(),
            undo_steps: (0..120).map(|i| format!("undo: step {i}")).collect(),
            bundle_zip_b64: Some(zip_b64.clone()),
            ..Submission::default()
        };
        let env = build_envelope(&dsn, &sub, "22222222222222222222222222222222");
        let lines: Vec<Value> = env.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        let steps = lines[2]["extra"]["undo_steps"].as_array().unwrap();
        assert_eq!(steps.len(), MAX_UNDO_STEPS);
        assert_eq!(steps[0], "undo: step 20");
        assert_eq!(lines[2]["extra"]["bundle_zip_b64"], zip_b64);

        let oversized = Submission { kind: ReportKind::Bug, bundle_zip_b64: Some("A".repeat(MAX_BUNDLE_ZIP_B64_BYTES + 4)), ..Submission::default() };
        let env2 = build_envelope(&dsn, &oversized, "33333333333333333333333333333333");
        let lines2: Vec<Value> = env2.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
        assert!(lines2[2].get("extra").is_none(), "oversized bundle_zip_b64 must be omitted");
    }
}
