//! Issue chip: the count of problems as one [`chip`](super::chip). Hovering it lists every issue (so the strip never prints a
//! cause as text); pressing it publishes the first cause that can be selected, which the screen turns into a selection (a part,
//! a field) so the user lands on the fault.
//!
//! The chip does not know what a cause is: `C` is whatever the screen selects (`PartId`, a field key). The status strip builds
//! one chip per severity from `ctx.physics.issues()`:
//!
//! ```ignore
//! let issues: Vec<Issue<PartId>> = .. // Issue::new(Severity::Err, "Unstable · 0.31 cal (min 1.0)").cause(part)
//! issue_chip(Severity::Err, &issues, |part| Message::Select(part))
//! ```

use iced::widget::tooltip;
use iced::Element;

use super::chip::{chip, Severity};
use super::tip::Tip;

/// The most issues a tip lists; the rest are counted.
pub const LISTED: usize = 8;

/// One problem: how bad, what it says, and what to select to find it.
#[derive(Debug, Clone, PartialEq)]
pub struct Issue<C> {
    /// How bad it is. [`issue_chip`] counts only the issues of the severity it is asked for.
    pub severity: Severity,
    /// What it says: `what · by how much (limit)`.
    pub text: String,
    /// What a click selects to reach the cause (a part), if there is one.
    pub cause: Option<C>,
}

impl<C> Issue<C> {
    /// An issue with no cause to jump to.
    pub fn new(severity: Severity, text: impl Into<String>) -> Self {
        Issue { severity, text: text.into(), cause: None }
    }

    /// Names the cause a click selects.
    pub fn cause(mut self, cause: C) -> Self {
        self.cause = Some(cause);
        self
    }
}

/// `1 error`, `4 errors`, `2 warnings`.
pub fn count_label(severity: Severity, n: usize) -> String {
    let noun = match severity {
        Severity::Err => "error",
        Severity::Warn => "warning",
        Severity::Ok | Severity::Info => "note",
    };
    format!("{n} {noun}{}", if n == 1 { "" } else { "s" })
}

/// A chip counting the `issues` of `severity` (`None` when there are none, so the strip shows nothing). Hovering lists them
/// (at most [`LISTED`]); pressing publishes `on_select(cause)` with the cause of the first listed issue that has one (an issue
/// without a cause makes a chip that only informs).
pub fn issue_chip<'a, C: Clone, M: Clone + 'a>(severity: Severity, issues: &[Issue<C>], on_select: impl Fn(C) -> M) -> Option<Element<'a, M>> {
    let of: Vec<&Issue<C>> = issues.iter().filter(|i| i.severity == severity).collect();
    if of.is_empty() {
        return None;
    }
    let label = count_label(severity, of.len());
    let cause = of.iter().find_map(|i| i.cause.clone());
    let mut tip = Tip::new(label.clone());
    for issue in of.iter().take(LISTED) {
        tip = tip.body(issue.text.clone());
    }
    if of.len() > LISTED {
        tip = tip.line(format!("+{} more", of.len() - LISTED));
    }
    if cause.is_some() {
        tip = tip.line("Click to select the cause");
    }
    let mut chip = chip(severity, label);
    if let Some(cause) = cause {
        chip = chip.on_press(on_select(cause));
    }
    Some(tip.over(Element::from(chip), tooltip::Position::Top))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_counts_and_pluralises() {
        assert_eq!(count_label(Severity::Err, 1), "1 error");
        assert_eq!(count_label(Severity::Err, 4), "4 errors");
        assert_eq!(count_label(Severity::Warn, 2), "2 warnings");
    }

    #[test]
    fn no_issues_of_the_severity_means_no_chip() {
        let issues = vec![Issue::new(Severity::Warn, "Fin flutter · 0.94× (min 1.25)").cause(7u32)];
        assert!(issue_chip(Severity::Err, &issues, |c| c).is_none());
        assert!(issue_chip(Severity::Warn, &issues, |c| c).is_some());
    }
}
