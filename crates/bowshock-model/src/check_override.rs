//! Per-document overrides of the app's checks (Preferences > Checks): a rocket can switch a warning on or off, or judge it by
//! its own threshold, whatever the user's settings say. The keys are the check ids of the app (`"flutter"`, `"landing_speed"`);
//! this crate does not know what they mean, it only keeps them with the document. Older readers skip the field, so adding it did
//! not raise [`Rocket::requires`](crate::Rocket::requires).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::rocket::Rocket;

/// What one document says about one check. `None` follows the user's setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CheckOverride {
    /// `Some(false)` turns the check off for this document, `Some(true)` on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// The threshold this document judges by, SI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold: Option<f64>,
}

impl CheckOverride {
    /// Whether it changes nothing (and so is not stored).
    pub fn is_empty(&self) -> bool {
        self.enabled.is_none() && self.threshold.is_none()
    }
}

impl Rocket {
    /// The document's check overrides by check id (empty for most documents).
    pub fn check_overrides(&self) -> &BTreeMap<String, CheckOverride> {
        &self.check_overrides
    }

    /// The override of check `id`, if the document has one.
    pub fn check_override(&self, id: &str) -> Option<CheckOverride> {
        self.check_overrides.get(id).copied()
    }

    /// Sets or, with an empty override, removes the override of check `id`. Not a design edit: the caller records the undo step.
    pub fn set_check_override(&mut self, id: &str, value: CheckOverride) {
        if value.is_empty() {
            self.check_overrides.remove(id);
        } else {
            self.check_overrides.insert(id.to_string(), value);
        }
    }

    /// Removes every check override.
    pub fn clear_check_overrides(&mut self) {
        self.check_overrides.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_overrides_are_not_stored_and_not_written() {
        let mut rocket = Rocket::default();
        let plain = rocket.to_bytes();
        rocket.set_check_override("flutter", CheckOverride { enabled: Some(false), threshold: None });
        assert_eq!(rocket.check_override("flutter").unwrap().enabled, Some(false));
        assert_ne!(rocket.to_bytes(), plain);
        rocket.set_check_override("flutter", CheckOverride::default());
        assert!(rocket.check_overrides().is_empty());
        assert_eq!(rocket.to_bytes(), plain, "a document without overrides is byte-identical to before");
    }

    #[test]
    fn overrides_round_trip_and_unknown_ids_are_kept() {
        let mut rocket = Rocket::default();
        rocket.set_check_override("flutter", CheckOverride { enabled: Some(false), threshold: None });
        rocket.set_check_override("landing_speed", CheckOverride { enabled: None, threshold: Some(9.0) });
        rocket.set_check_override("from_the_future", CheckOverride { enabled: Some(true), threshold: Some(2.0) });
        let back = Rocket::from_bytes(&rocket.to_bytes()).unwrap();
        assert_eq!(back.check_overrides(), rocket.check_overrides());
        assert_eq!(back, rocket);
    }

    #[test]
    fn a_file_without_the_field_loads_with_none() {
        let back = Rocket::from_bytes(&Rocket::default().to_bytes()).unwrap();
        assert!(back.check_overrides().is_empty());
    }
}
