//! The registry of Preferences: one entry per setting (its page, label, keywords and what draws it). A page is its entries in order;
//! the search box lists the entries that match, under their page names, drawn by the same code, so a setting has one definition.

use super::PrefsSection;
use bowshock_app_core::checks::{Group, Id};
use bowshock_app_core::Ctx;

/// What draws an entry (see `State::draw`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Body {
    Theme,
    Maps,
    Placing,
    StartView,
    UnitSet,
    PerQuantity,
    /// One row of the Checks page.
    Check(Id),
    #[cfg(feature = "cfd")]
    Compute,
    Storage,
    #[cfg(feature = "cfd")]
    Cfd,
    /// About: the version and the check for a newer release.
    Updates,
    /// About: reporting a bug.
    Report,
    /// About: the motor data's source and the licence.
    Credits,
}

/// One setting.
#[derive(Debug, Clone, Copy)]
pub(super) struct Entry {
    pub section: PrefsSection,
    pub label: &'static str,
    /// Other words that find it (lower case).
    pub keywords: &'static [&'static str],
    pub body: Body,
}

const fn entry(section: PrefsSection, label: &'static str, keywords: &'static [&'static str], body: Body) -> Entry {
    Entry { section, label, keywords, body }
}

/// The setting entries of the settings that are not a check, in page order.
const FIXED: &[Entry] = &[
    entry(PrefsSection::Appearance, "Theme", &["dark", "light", "appearance", "colour", "color", "mode"], Body::Theme),
    entry(PrefsSection::Appearance, "Maps", &["satellite", "imagery", "terrain", "hills", "elevation", "download", "offline"], Body::Maps),
    entry(
        PrefsSection::Editor,
        "Placing parts",
        &["drag", "drop", "click", "place", "carry", "build", "symmetry", "copies", "fins", "snap", "angle"],
        Body::Placing,
    ),
    entry(PrefsSection::Editor, "Build view", &["view", "2d", "3d", "solid", "cutaway", "x-ray", "xray", "default", "start"], Body::StartView),
    entry(PrefsSection::Units, "Unit set", &["metric", "imperial", "mm", "inch", "si", "system", "custom"], Body::UnitSet),
    entry(
        PrefsSection::Units,
        "Per-quantity units",
        &["length", "mass", "velocity", "speed", "pressure", "force", "inches", "kilograms", "mm", "g", "ft"],
        Body::PerQuantity,
    ),
    entry(
        PrefsSection::Storage,
        "Files and caches",
        &["storage", "cache", "motors", "folder", "clear", "gpu", "disk", "settings", "delete", "space"],
        Body::Storage,
    ),
    entry(PrefsSection::About, "Version and updates", &["version", "update", "updates", "release", "new", "download", "about"], Body::Updates),
    entry(PrefsSection::About, "Report a bug", &["bug", "issue", "problem", "crash", "report", "feedback", "github"], Body::Report),
    entry(PrefsSection::About, "Credits and licence", &["thrustcurve", "motor", "data", "licence", "license", "credits", "open source"], Body::Credits),
    #[cfg(feature = "cfd")]
    entry(PrefsSection::Compute, "Where solves run", &["compute", "gpu", "cpu", "solver", "machine", "remote", "share", "cfd", "device"], Body::Compute),
];

/// Words that find a check, by the group of its page.
fn check_keywords(id: Id) -> &'static [&'static str] {
    match id.group() {
        Group::Build => &["warning", "warnings", "check", "status strip", "build", "error", "this rocket", "override"],
        Group::Flight => &["warning", "warnings", "check", "flight", "inspector", "threshold", "error", "this rocket", "override"],
        Group::Simulate => &["warning", "warnings", "check", "simulate", "result", "verdict", "threshold", "this rocket", "override"],
    }
}

/// Every entry of this build, in page order.
pub(super) fn all() -> Vec<Entry> {
    let mut out: Vec<Entry> = Vec::new();
    for section in PrefsSection::ALL {
        for e in FIXED.iter().filter(|e| e.section == section) {
            out.push(*e);
        }
        if section == PrefsSection::Checks {
            out.extend(Id::ALL.into_iter().map(|id| entry(PrefsSection::Checks, id.label(), check_keywords(id), Body::Check(id))));
        }
        #[cfg(feature = "cfd")]
        if section == PrefsSection::Experimental {
            out.push(entry(PrefsSection::Experimental, "CFD", &["experimental", "solver", "feature", "flow", "table"], Body::Cfd));
        }
    }
    out
}

impl Entry {
    /// Whether every word of `query` is in the label, a keyword or the page name.
    fn matches(&self, query: &str) -> bool {
        let section = self.section.label().to_lowercase();
        let label = self.label.to_lowercase();
        query.split_whitespace().all(|word| {
            let word = word.to_lowercase();
            label.contains(&word) || section.contains(&word) || self.keywords.iter().any(|k| k.contains(word.as_str()))
        })
    }
}

/// The entries that match `query` and are listed in this session, in page order.
pub(super) fn find(query: &str, ctx: &Ctx) -> Vec<Entry> {
    all().into_iter().filter(|e| e.section.shown(ctx) && e.matches(query)).collect()
}

pub(super) fn matches_storage(query: &str) -> bool {
    FIXED.iter().any(|e| e.body == Body::Storage && e.matches(query))
}
