//! The version of this build, the check for a newer release, and the bug-report link (Preferences > About, the top bar).
//!
//! The check asks GitHub for the latest **published** release of the repository (drafts are not visible to it) and compares its tag
//! with this build's version ([`newer`]). Nothing is downloaded or installed: a newer release is offered as a link to its page, where
//! the installers are. The windowed app checks once at start-up while Preferences > About > *Check for updates at start-up* is on
//! (the default); a headless run or a test checks only when `BOWSHOCK_UPDATE_URL` names an endpoint ([`crate::env::Env::update_url`]).

use std::time::Duration;

/// This build's version (the workspace version of `Cargo.toml`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// How mature the app is, said next to the version and in the top bar.
pub const STAGE: &str = "pre-alpha";
/// The repository's releases page, where the installers are.
pub const RELEASES_URL: &str = "https://github.com/Sandvoxel/bowshock/releases";
/// GitHub's API for the latest published release of the repository.
pub const LATEST_API: &str = "https://api.github.com/repos/Sandvoxel/bowshock/releases/latest";
/// Where a bug is reported.
pub const ISSUES_URL: &str = "https://github.com/Sandvoxel/bowshock/issues/new";
/// The motor data's source, credited in Preferences > About.
pub const THRUSTCURVE_URL: &str = "https://www.thrustcurve.org";
/// The longest the check may take: short, so an offline machine finds out at once.
const TIMEOUT: Duration = Duration::from_secs(8);

/// What the last check found.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum UpdateStatus {
    /// Not checked in this session.
    #[default]
    NotChecked,
    /// A check is running.
    Checking,
    /// This build is the latest release (or no release is published yet).
    UpToDate,
    /// A newer release: its version (without the `v`) and its page.
    Available { version: String, url: String },
    /// The check failed: why, in the user's words.
    Failed(String),
}

/// A published release.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    /// The version of its tag, without the `v`.
    pub version: String,
    /// Its page.
    pub url: String,
}

/// The latest published release at `api` (GitHub's `releases/latest`); `Ok(None)` when none is published yet. Blocking: run it on a worker.
pub fn latest(api: &str) -> Result<Option<Release>, String> {
    let config = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(TIMEOUT))
        .user_agent(concat!("Bowshock/", env!("CARGO_PKG_VERSION"), " (update check)"))
        .build();
    let agent: ureq::Agent = config.into();
    let unreachable = |e: &dyn std::fmt::Display| format!("Could not reach GitHub: {e}");
    let mut response = agent.get(api).header("Accept", "application/vnd.github+json").call().map_err(|e| unreachable(&e))?;
    let status = response.status().as_u16();
    if status == 404 {
        return Ok(None);
    }
    if status != 200 {
        return Err(format!("GitHub answered {status}"));
    }
    let body = response.body_mut().read_to_string().map_err(|e| unreachable(&e))?;
    parse(&body).map(Some)
}

/// The release in a `releases/latest` answer.
fn parse(body: &str) -> Result<Release, String> {
    let json: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("Unreadable answer from GitHub: {e}"))?;
    let tag = json.get("tag_name").and_then(|v| v.as_str()).ok_or("GitHub's answer has no tag")?;
    let url = json.get("html_url").and_then(|v| v.as_str()).unwrap_or(RELEASES_URL);
    Ok(Release { version: tag.trim_start_matches('v').to_string(), url: url.to_string() })
}

/// What the check's outcome means for this build.
pub fn status(outcome: Result<Option<Release>, String>) -> UpdateStatus {
    match outcome {
        Ok(Some(r)) if newer(VERSION, &r.version) => UpdateStatus::Available { version: r.version, url: r.url },
        Ok(_) => UpdateStatus::UpToDate,
        Err(why) => UpdateStatus::Failed(why),
    }
}

/// Whether `candidate` is a later version than `current`: `major.minor.patch` compared as numbers, then a release is later than a
/// pre-release of the same numbers (`0.2.0` after `0.2.0-beta.1`), and two pre-releases compare by their text. A version that is
/// not `x.y.z` is never newer.
pub fn newer(current: &str, candidate: &str) -> bool {
    fn split(v: &str) -> Option<([u64; 3], Option<&str>)> {
        let v = v.trim().trim_start_matches('v');
        let (numbers, pre) = match v.split_once('-') {
            Some((n, p)) => (n, Some(p)),
            None => (v, None),
        };
        let mut parts = numbers.split('.').map(|p| p.parse::<u64>().ok());
        let triple = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some((triple, pre))
    }
    let (Some((a, a_pre)), Some((b, b_pre))) = (split(current), split(candidate)) else { return false };
    match b.cmp(&a) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (a_pre, b_pre) {
            (Some(_), None) => true,
            (Some(x), Some(y)) => y > x,
            _ => false,
        },
    }
}

/// A new GitHub issue with the version and the system filled in, for "Report a bug".
pub fn bug_report_url() -> String {
    let body = format!(
        "**What happened**\n\n\n**What you expected**\n\n\n**How to reproduce** (attach the .bowshock file if you can)\n\n\n---\nBowshock {VERSION} ({STAGE}), {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    format!("{ISSUES_URL}?body={}", percent_encode(&body))
}

/// `text` with everything but unreserved URL characters percent-encoded (RFC 3986).
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers_and_releases_follow_their_pre_releases() {
        assert!(newer("0.1.0", "0.2.0"));
        assert!(newer("0.9.0", "0.10.0"), "numbers, not text");
        assert!(newer("0.1.0", "v0.1.1"));
        assert!(newer("0.2.0-beta.1", "0.2.0"));
        assert!(newer("0.2.0-alpha.1", "0.2.0-beta.1"));
        assert!(!newer("0.2.0", "0.2.0"));
        assert!(!newer("0.2.0", "0.2.0-rc.1"), "a pre-release of this version is older");
        assert!(!newer("0.2.0", "0.1.9"));
        assert!(!newer("0.1.0", "nightly"), "an unreadable tag is never offered");
    }

    #[test]
    fn a_github_answer_becomes_a_release_and_a_status() {
        let r = parse(r#"{"tag_name":"v9.0.0","html_url":"https://github.com/Sandvoxel/bowshock/releases/tag/v9.0.0"}"#).unwrap();
        assert_eq!(r.version, "9.0.0");
        assert!(matches!(status(Ok(Some(r))), UpdateStatus::Available { ref version, .. } if version == "9.0.0"));
        assert_eq!(status(Ok(None)), UpdateStatus::UpToDate, "no release published yet is nothing to update to");
        assert!(parse("{}").is_err());
    }

    #[test]
    fn the_bug_report_link_carries_the_version_encoded() {
        let url = bug_report_url();
        assert!(url.starts_with(ISSUES_URL));
        assert!(url.contains(&percent_encode(VERSION)));
        assert!(!url[ISSUES_URL.len()..].contains(' ') && !url.contains('\n'));
    }
}
