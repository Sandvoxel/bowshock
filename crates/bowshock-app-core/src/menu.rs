//! The small enums that name a menu, a Preferences page or an export dialog, so a [`Request`](crate::request::Request) can carry
//! them: the screens that draw them (the menu bar, Preferences, Export) own their views.

/// The menus of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopMenu {
    File,
    Edit,
    View,
    Help,
}

impl TopMenu {
    /// The menus in bar order.
    pub const ALL: [TopMenu; 4] = [TopMenu::File, TopMenu::Edit, TopMenu::View, TopMenu::Help];

    /// The label in the bar.
    pub fn label(self) -> &'static str {
        match self {
            TopMenu::File => "File",
            TopMenu::Edit => "Edit",
            TopMenu::View => "View",
            TopMenu::Help => "Help",
        }
    }
}

/// A File-menu row that folds out the items under it (one at a time).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuGroup {
    Recent,
    Examples,
    Import,
    Export,
}

/// A page of the Preferences window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrefsSection {
    /// The theme.
    #[default]
    Appearance,
    /// How parts are placed.
    Editor,
    /// The display unit set.
    Units,
    /// The warnings and verdicts: which are on, and their thresholds.
    Checks,
    /// Files and caches.
    Storage,
    /// The version, the check for updates, reporting a bug, credits.
    About,
}

impl PrefsSection {
    /// Every section, in the order of the list.
    pub const ALL: [PrefsSection; 6] =
        [PrefsSection::Appearance, PrefsSection::Editor, PrefsSection::Units, PrefsSection::Checks, PrefsSection::Storage, PrefsSection::About];

    /// The name in the list and over the page.
    pub fn label(self) -> &'static str {
        match self {
            PrefsSection::Appearance => "Appearance",
            PrefsSection::Editor => "Editor",
            PrefsSection::Units => "Units",
            PrefsSection::Checks => "Checks",
            PrefsSection::Storage => "Storage",
            PrefsSection::About => "About",
        }
    }
}
