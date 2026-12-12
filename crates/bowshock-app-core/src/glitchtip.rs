//! Explicit opt-in GlitchTip / Sentry Envelope client for Bug Reports and User Feedback.
//! Never sends automatically; only invoked when the user clicks Send in the modal.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use crate::diagnostics;

/// Runtime and compile-time environment variable holding the GlitchTip/Sentry DSN.
pub const DSN_ENV: &str = "BOWSHOCK_GLITCHTIP_DSN";

const VERSION: &str = env!("CARGO_PKG_VERSION");
const SEND_TIMEOUT: Duration = Duration::from_secs(10);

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

/// Checks runtime `BOWSHOCK_GLITCHTIP_DSN` first, then compile-time `option_env!("BOWSHOCK_GLITCHTIP_DSN")`.
pub fn configured_dsn() -> Option<Dsn> {
    configured_dsn_from(std::env::var(DSN_ENV).ok().as_deref(), option_env!("BOWSHOCK_GLITCHTIP_DSN"))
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

/// Explicit user-initiated submission payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Submission {
    pub kind: ReportKind,
    pub summary: String,
    pub contact: String,
    pub report: Option<String>,
    pub is_crash: bool,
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
            "kind": kind_tag,
            "crash": if sub.is_crash { "true" } else { "false" },
        }),
    );
    event.insert("message".into(), Value::String(message.clone()));

    if !contact.is_empty() {
        let user = if looks_like_email(&contact) { json!({ "email": contact }) } else { json!({ "username": contact }) };
        event.insert("user".into(), user);
    }
    if let Some(report) = &sub.report {
        event.insert("extra".into(), json!({ "diagnostic_report": diagnostics::redact_paths(report) }));
    }

    let header = json!({ "event_id": event_id, "dsn": dsn.to_string() });
    let event_item_header = json!({ "type": "event" });

    let mut out = String::new();
    push_json_line(&mut out, &header);
    push_json_line(&mut out, &event_item_header);
    push_json_line(&mut out, &Value::Object(event));

    if sub.kind == ReportKind::Feedback || !contact.is_empty() || !summary.is_empty() {
        let user_report_header = json!({ "type": "user_report" });
        let email = if looks_like_email(&contact) { contact.as_str() } else { "" };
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
        let sub = Submission {
            kind: ReportKind::Feedback,
            summary: "Love the cutaway view".to_string(),
            contact: "@rocketeer".to_string(),
            report: None,
            is_crash: false,
        };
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
        assert_eq!(lines[4]["email"], "");
        assert_eq!(lines[4]["comments"], "Love the cutaway view");
    }

    #[test]
    fn envelope_without_contact_or_summary_for_bug_omits_user_report() {
        let dsn = Dsn::parse("https://abc123@glitch.example.com/9").unwrap();
        let sub = Submission { kind: ReportKind::Bug, summary: String::new(), contact: String::new(), report: None, is_crash: false };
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
        let sub = Submission {
            kind: ReportKind::Feedback,
            summary: "Great simulator".to_string(),
            contact: "dev@example.com".to_string(),
            report: None,
            is_crash: false,
        };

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
}
