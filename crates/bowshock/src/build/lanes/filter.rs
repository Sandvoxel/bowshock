//! The legend's filter: which systems the lanes show. UI-only state (not in the document, no undo).

use bowshock_model::System;

/// Every system, in the legend's order.
pub const ALL: [System; 5] = [System::Structure, System::Aero, System::Propulsion, System::Recovery, System::Avionics];

/// The systems the user has hidden from the lanes (all shown by default).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    hidden: [bool; 5],
}

fn index(system: System) -> usize {
    ALL.iter().position(|&s| s == system).unwrap_or(0)
}

impl Filter {
    /// Whether `system` is shown.
    pub fn shows(&self, system: System) -> bool {
        !self.hidden[index(system)]
    }

    /// Whether any system is hidden.
    pub fn active(&self) -> bool {
        self.hidden.iter().any(|&h| h)
    }

    /// A click on a legend entry: hides or shows that system. Hiding the last shown one shows everything instead.
    pub fn toggle(&mut self, system: System) {
        let i = index(system);
        self.hidden[i] = !self.hidden[i];
        if self.hidden.iter().all(|&h| h) {
            *self = Filter::default();
        }
    }

    /// A Shift-click: only that system shown; again on the solo system shows all.
    pub fn solo(&mut self, system: System) {
        let only = ALL.iter().all(|&s| self.shows(s) == (s == system));
        if only {
            *self = Filter::default();
        } else {
            self.hidden = ALL.map(|s| s != system);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_hides_and_shows() {
        let mut f = Filter::default();
        assert!(!f.active());
        f.toggle(System::Recovery);
        assert!(!f.shows(System::Recovery) && f.shows(System::Aero) && f.active());
        f.toggle(System::Recovery);
        assert!(!f.active());
    }

    #[test]
    fn hiding_every_system_shows_all() {
        let mut f = Filter::default();
        for s in [System::Structure, System::Aero, System::Propulsion, System::Recovery] {
            f.toggle(s);
        }
        assert!(f.shows(System::Avionics));
        f.toggle(System::Avionics);
        assert_eq!(f, Filter::default());
    }

    #[test]
    fn solo_then_solo_again_shows_all() {
        let mut f = Filter::default();
        f.solo(System::Propulsion);
        assert!(ALL.iter().all(|&s| f.shows(s) == (s == System::Propulsion)));
        f.solo(System::Aero);
        assert!(f.shows(System::Aero) && !f.shows(System::Propulsion));
        f.solo(System::Aero);
        assert_eq!(f, Filter::default());
    }

    #[test]
    fn toggling_the_solo_system_shows_all() {
        let mut f = Filter::default();
        f.solo(System::Propulsion);
        f.toggle(System::Propulsion);
        assert_eq!(f, Filter::default());
    }
}
