use std::collections::HashSet;

use super::body::{body_with_materials, read_body};
use super::container::{read_container, write_container, MAGIC};
use super::{required_by, FormatError, FormatVersion};
use crate::config::Configuration;
use crate::geometry::{PartKind, MAX_COUNT};
use crate::meta::{DocInfo, Meta, SaveInfo};
use crate::rocket::Rocket;
use crate::PartId;

/// A rocket file, opened ([`Rocket::from_file`]).
#[derive(Clone, Debug)]
pub struct Opened {
    /// The document (its [`Rocket::info`] filled from the metadata).
    pub rocket: Rocket,
    /// The file's metadata.
    pub meta: Meta,
    /// The version that wrote it (newer than [`FORMAT`](super::FORMAT) for a file from a newer app whose additions this build dropped).
    pub version: FormatVersion,
    /// Its PNG thumbnail.
    pub thumbnail: Option<Vec<u8>>,
}

impl Rocket {
    /// The least format version that reads this document: [`FORMAT_BASE`](super::FORMAT_BASE), raised only by additions the document uses
    /// (the table on [`FORMAT`](super::FORMAT)); a carried motor copy with a certified impulse needs 1.1.
    pub fn requires(&self) -> FormatVersion {
        let mut needs = required_by(self);
        if self.carried().motors.iter().any(|m| m.listed_impulse > 0.0) {
            // 1.1: `MotorCopy::listed_impulse`.
            needs = needs.max(FormatVersion { major: 1, minor: 1 });
        }
        if !self.parked().is_empty() {
            // 1.3: parked sections (an older reader would drop them on its next save).
            needs = needs.max(FormatVersion { major: 1, minor: 3 });
        }
        needs
    }

    /// The document as a `.bowshock` file (layout: [`write_container`]), with what `save` adds to its metadata.
    pub fn to_file(&self, save: &SaveInfo) -> Vec<u8> {
        let meta = Meta {
            written_with: save.app_version.to_string(),
            modified: save.now.to_string(),
            id: self.info.id.clone(),
            created: self.info.created.clone(),
            created_with: self.info.created_with.clone(),
            name: self.name.clone(),
            designer: self.designer.clone(),
            description: self.info.description.clone(),
            tags: self.info.tags.clone(),
            summary: save.summary.clone(),
            vendor: self.info.vendor.clone(),
        };
        write_container(MAGIC, self.requires(), &meta, save.thumbnail, &body_with_materials("rocket", self))
    }

    /// [`to_file`](Self::to_file) with no app version, time, summary or thumbnail: the bytes depend only on the document.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_file(&SaveInfo::anonymous())
    }

    /// Loads a document written by [`to_file`](Self::to_file) and checks it (ids, parents, nose cone, counts), repairing counters, configurations and orphan
    /// motors. Fails with `NotBowshock` (no magic), `NeedsNewer`, `Corrupt` or `Invalid`.
    pub fn from_file(bytes: &[u8]) -> Result<Opened, FormatError> {
        let c = read_container(bytes, MAGIC)?;
        let mut rocket: Rocket = read_body(&c, "rocket")?;
        rocket.info = DocInfo::from_meta(&c.meta);
        rocket.repair_and_check().map_err(FormatError::Invalid)?;
        Ok(Opened { rocket, meta: c.meta, version: c.version, thumbnail: c.thumbnail })
    }

    /// The document of [`from_file`](Self::from_file); the errors are the same.
    pub fn from_bytes(bytes: &[u8]) -> Result<Rocket, FormatError> {
        Self::from_file(bytes).map(|o| o.rocket)
    }

    fn repair_and_check(&mut self) -> Result<(), String> {
        let mut seen: HashSet<PartId> = HashSet::new();
        let ids = self.ids();
        for id in ids {
            if !seen.insert(id) {
                return Err(format!("part id {id} is used twice"));
            }
        }
        self.next_id = self.next_id.max(seen.iter().max().map_or(0, |m| m + 1));

        for (i, p) in self.parts.iter().enumerate() {
            let sizes = match p.kind {
                PartKind::NoseCone { length, diameter, .. } | PartKind::BodyTube { length, diameter } => [length, diameter, 0.0],
                PartKind::Transition { length, fore_diameter, aft_diameter } => [length, fore_diameter, aft_diameter],
            };
            if sizes.iter().any(|s| !s.is_finite() || *s < 0.0) || !p.thickness.is_finite() || p.thickness < 0.0 {
                return Err(format!("part {} has a negative or non-finite size", p.id));
            }
            if let PartKind::NoseCone { tip_radius, .. } = p.kind {
                if !tip_radius.is_finite() || tip_radius < 0.0 {
                    return Err(format!("nose cone {} has a negative or non-finite tip radius", p.id));
                }
                if tip_radius > 0.0 && p.kind.nose_blunt().is_none() {
                    return Err(format!(
                        "nose cone {} has a tip radius no tangent sphere fits (at most 0.9 of the base radius, and only where one is tangent)",
                        p.id
                    ));
                }
            }
            if matches!(p.kind, PartKind::NoseCone { .. }) && i != 0 {
                return Err(format!("nose cone {} is not at the fore end", p.id));
            }
        }
        if self.parts.len() > 1 && self.parts[1..].iter().any(|p| matches!(p.kind, PartKind::NoseCone { .. })) {
            return Err("more than one nose cone".to_string());
        }
        for r in &self.radials {
            if self.index_of(r.parent).is_none() {
                return Err(format!("radial part {} is on {}, which is not an airframe part", r.id, r.parent));
            }
            if r.count == 0 || r.count > MAX_COUNT {
                return Err(format!("radial part {} has {} copies", r.id, r.count));
            }
        }
        // Per-copy overrides that name a copy or field that does not exist are dropped.
        self.check_pods()?;
        for r in &mut self.radials {
            r.prune_overrides();
        }
        for i in &self.internals {
            if self.index_of(i.parent).is_none() {
                return Err(format!("internal part {} is in {}, which is not an airframe part", i.id, i.parent));
            }
        }

        if self.configs.is_empty() {
            self.configs.push(Configuration::new(self.next_config_id, ""));
        }
        let mut config_ids: HashSet<u64> = HashSet::new();
        for c in &self.configs {
            if !config_ids.insert(c.id) {
                return Err(format!("configuration id {} is used twice", c.id));
            }
        }
        self.next_config_id = self.next_config_id.max(config_ids.iter().max().map_or(0, |m| m + 1));
        if !config_ids.contains(&self.active_config) {
            self.active_config = self.configs[0].id;
        }
        self.prune_configs();
        self.repair_flights();
        self.repair_plots();
        self.repair_cfd();
        self.repair_formulas();
        self.repair_assemblies();
        Ok(())
    }
}
