//! The user's own launch sites: `~/.config/bowshock/sites.toml`, shared by every rocket. The file is hand-editable and uses the
//! `[[site]]` tables of the built-in site files (see the data repo's README) with fewer fields: `name`, `latitude`, `longitude` and
//! `altitude` are required; `organiser`, `waiver_ft` and `note` are optional.
//!
//! The list is read when the app starts and again whenever the Site picker opens or the list is edited. A file that cannot be read
//! or holds a bad value gives no sites and a warning on stderr; it is then never written over, so a typo cannot cost the sites
//! around it.

use std::path::{Path, PathBuf};

use bowshock_model::{SiteCopy, SiteOrigin};
use serde::{Deserialize, Serialize};

/// One of the user's launch sites: a `[[site]]` table of the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserSite {
    /// The name in the pick list; unique among the user's sites, case aside.
    pub name: String,
    /// Latitude (degrees, north positive).
    pub latitude: f64,
    /// Longitude (degrees, east positive).
    pub longitude: f64,
    /// Elevation above sea level (m).
    pub altitude: f64,
    /// The club or body that runs the site.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organiser: Option<String>,
    /// The highest altitude (ft) the site's waiver allows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiver_ft: Option<f64>,
    /// Anything else a flier should know.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl UserSite {
    /// The copy a flight keeps of this site.
    pub fn copy(&self) -> SiteCopy {
        SiteCopy {
            name: self.name.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            altitude: self.altitude,
            organiser: self.organiser.clone(),
            waiver_ft: self.waiver_ft,
            note: self.note.clone(),
            origin: SiteOrigin::User,
        }
    }

    /// The site a stored copy describes, as one of the user's.
    pub fn from_copy(copy: &SiteCopy) -> UserSite {
        UserSite {
            name: copy.name.clone(),
            latitude: copy.latitude,
            longitude: copy.longitude,
            altitude: copy.altitude,
            organiser: copy.organiser.clone(),
            waiver_ft: copy.waiver_ft,
            note: copy.note.clone(),
        }
    }

    /// Whether every value is a place on Earth and the name is not blank.
    fn check(&self) -> Result<(), String> {
        let name = &self.name;
        if name.trim().is_empty() {
            return Err("a site has no name".to_string());
        }
        if !(-90.0..=90.0).contains(&self.latitude) || !(-180.0..=180.0).contains(&self.longitude) {
            return Err(format!("{name}: latitude or longitude out of range"));
        }
        if !(-400.0..=6000.0).contains(&self.altitude) {
            return Err(format!("{name}: altitude out of range (-400 to 6000 m)"));
        }
        if self.waiver_ft.is_some_and(|w| !w.is_finite() || w <= 0.0) {
            return Err(format!("{name}: waiver_ft must be positive"));
        }
        Ok(())
    }
}

/// The file's tables.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default)]
    site: Vec<UserSite>,
}

/// Why a list could not be changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The name is blank.
    NoName,
    /// A site of that name is already in the list.
    Taken(String),
    /// The file could not be read, so it is left alone.
    Unreadable,
    /// Writing the file failed.
    Write(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::NoName => write!(f, "A site needs a name"),
            Refused::Taken(name) => write!(f, "There is already a site called {name}"),
            Refused::Unreadable => write!(f, "The sites file could not be read, so it is left as it is"),
            Refused::Write(e) => write!(f, "Could not save the sites file: {e}"),
        }
    }
}

/// The user's sites and the file they live in.
#[derive(Debug, Clone, Default)]
pub struct UserSites {
    /// The file; `None` keeps the list in memory only.
    path: Option<PathBuf>,
    /// The sites, sorted by name (case aside).
    sites: Vec<UserSite>,
    /// Why the file could not be read, if so.
    problem: Option<String>,
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

impl UserSites {
    /// The list in `path` (a missing file is an empty list; `None` is an in-memory list).
    pub fn at(path: Option<PathBuf>) -> UserSites {
        let mut sites = UserSites { path, sites: Vec::new(), problem: None };
        sites.reload();
        sites
    }

    /// Reads the file again, after a hand edit. A file that cannot be read gives no sites and a warning on stderr.
    pub fn reload(&mut self) {
        let Some(path) = self.path.clone() else { return };
        match read(&path) {
            Ok(mut sites) => {
                sites.sort_by_key(|s| s.name.to_lowercase());
                self.sites = sites;
                self.problem = None;
            }
            Err(e) => {
                if self.problem.as_deref() != Some(e.as_str()) {
                    eprintln!("sites file {}: {e}", path.display());
                }
                self.sites = Vec::new();
                self.problem = Some(e);
            }
        }
    }

    /// The sites, sorted by name.
    pub fn sites(&self) -> &[UserSite] {
        &self.sites
    }

    /// Why the file could not be read; the list is empty and cannot be edited while it is set.
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Adds `site`, or refuses.
    ///
    /// # Errors
    /// [`Refused`] when the name is blank or taken, the file is unreadable or writing it fails.
    pub fn add(&mut self, site: UserSite) -> Result<(), Refused> {
        self.editable()?;
        let name = self.free(&site.name, None)?;
        self.change(|sites| {
            sites.push(UserSite { name, ..site });
        })
    }

    /// The index of the site called `name` (case and surrounding space aside).
    pub fn find(&self, name: &str) -> Option<usize> {
        self.sites.iter().position(|s| same_name(&s.name, name))
    }

    /// Saves `site`: replaces the place of the site of that name, keeping its name and its organiser, waiver and note where `site`
    /// has none, or adds it when there is none.
    ///
    /// # Errors
    /// [`Refused`] when the name is blank, the file is unreadable or writing it fails.
    pub fn save(&mut self, site: UserSite) -> Result<(), Refused> {
        self.editable()?;
        match self.find(&site.name) {
            None => self.add(site),
            Some(index) => self.change(|sites| {
                let old = &mut sites[index];
                old.latitude = site.latitude;
                old.longitude = site.longitude;
                old.altitude = site.altitude;
                old.organiser = site.organiser.or(old.organiser.take());
                old.waiver_ft = site.waiver_ft.or(old.waiver_ft);
                old.note = site.note.or(old.note.take());
            }),
        }
    }

    /// Renames site `index` to `name`, or refuses.
    ///
    /// # Errors
    /// As [`UserSites::add`].
    pub fn rename(&mut self, index: usize, name: &str) -> Result<(), Refused> {
        self.editable()?;
        let name = self.free(name, Some(index))?;
        self.change(|sites| {
            if let Some(site) = sites.get_mut(index) {
                site.name = name;
            }
        })
    }

    /// Removes site `index`.
    ///
    /// # Errors
    /// [`Refused`] when the file is unreadable or writing it fails.
    pub fn remove(&mut self, index: usize) -> Result<(), Refused> {
        self.editable()?;
        self.change(|sites| {
            if index < sites.len() {
                sites.remove(index);
            }
        })
    }

    fn editable(&self) -> Result<(), Refused> {
        if self.problem.is_some() {
            Err(Refused::Unreadable)
        } else {
            Ok(())
        }
    }

    /// `name` trimmed, if it is not blank and no other site (than `except`) has it.
    fn free(&self, name: &str, except: Option<usize>) -> Result<String, Refused> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Refused::NoName);
        }
        if self.sites.iter().enumerate().any(|(i, s)| Some(i) != except && same_name(&s.name, name)) {
            return Err(Refused::Taken(name.to_string()));
        }
        Ok(name.to_string())
    }

    /// Applies `edit` to a copy of the list and writes it; the list takes the change only once the file has it.
    fn change(&mut self, edit: impl FnOnce(&mut Vec<UserSite>)) -> Result<(), Refused> {
        let mut next = self.sites.clone();
        edit(&mut next);
        next.sort_by_key(|s| s.name.to_lowercase());
        if let Some(path) = &self.path {
            write(path, &next).map_err(Refused::Write)?;
        }
        self.sites = next;
        Ok(())
    }
}

fn read(path: &Path) -> Result<Vec<UserSite>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.to_string()),
    };
    let file: File = toml::from_str(&text).map_err(|e| e.to_string())?;
    file.site.iter().try_for_each(UserSite::check)?;
    Ok(file.site)
}

fn write(path: &Path, sites: &[UserSite]) -> Result<(), String> {
    let text = toml::to_string(&File { site: sites.to_vec() }).map_err(|e| e.to_string())?;
    crate::library::write_atomic(path, text.as_bytes()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(name: &str) -> UserSite {
        UserSite { name: name.to_string(), latitude: 34.5, longitude: -86.25, altitude: 210.0, organiser: None, waiver_ft: None, note: None }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bowshock-user-sites-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("sites.toml")
    }

    #[test]
    fn sites_are_saved_sorted_and_read_back() {
        let path = temp("round");
        let mut list = UserSites::at(Some(path.clone()));
        assert!(list.sites().is_empty() && list.problem().is_none(), "a missing file is an empty list");
        list.add(UserSite { organiser: Some("Club".to_string()), waiver_ft: Some(1500.0), note: Some("Gate B".to_string()), ..site("Zed field") }).unwrap();
        list.add(site("alpha farm")).unwrap();
        let again = UserSites::at(Some(path.clone()));
        let names: Vec<&str> = again.sites().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["alpha farm", "Zed field"]);
        assert_eq!(again.sites()[1].waiver_ft, Some(1500.0));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("[[site]]") && !text.contains("organiser = \"\""), "{text}");
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn saving_over_a_site_replaces_its_place_and_keeps_what_it_had() {
        let path = temp("save");
        let mut list = UserSites::at(Some(path.clone()));
        list.add(UserSite { organiser: Some("Club".to_string()), note: Some("Gate B".to_string()), waiver_ft: Some(1500.0), ..site("Back forty") }).unwrap();
        list.save(UserSite { latitude: 35.0, altitude: 300.0, ..site(" back FORTY ") }).unwrap();
        let again = UserSites::at(Some(path.clone()));
        assert_eq!(again.sites().len(), 1);
        let s = &again.sites()[0];
        assert_eq!((s.name.as_str(), s.latitude, s.altitude), ("Back forty", 35.0, 300.0));
        assert_eq!((s.organiser.as_deref(), s.note.as_deref(), s.waiver_ft), (Some("Club"), Some("Gate B"), Some(1500.0)));
        list.save(UserSite { organiser: Some("New club".to_string()), ..site("Back forty") }).unwrap();
        assert_eq!(list.sites()[0].organiser.as_deref(), Some("New club"));
        list.save(site("Other")).unwrap();
        assert_eq!(list.sites().len(), 2);
        assert_eq!(list.save(site(" ")), Err(Refused::NoName));
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn rename_delete_and_names() {
        let path = temp("edit");
        let mut list = UserSites::at(Some(path.clone()));
        list.add(site("One")).unwrap();
        list.add(site("Two")).unwrap();
        assert_eq!(list.add(site(" one ")), Err(Refused::Taken("one".to_string())));
        assert_eq!(list.add(site("  ")), Err(Refused::NoName));
        assert_eq!(list.rename(0, "Two"), Err(Refused::Taken("Two".to_string())));
        list.rename(0, "Three").unwrap();
        list.remove(1).unwrap();
        let again = UserSites::at(Some(path.clone()));
        assert_eq!(again.sites().iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Three"]);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_is_no_sites_and_is_never_overwritten() {
        let path = temp("bad");
        let bad = "[[site]]\nname = \"Half\"\nlatitude = 1.0\n";
        std::fs::write(&path, bad).unwrap();
        let mut list = UserSites::at(Some(path.clone()));
        assert!(list.sites().is_empty() && list.problem().is_some());
        assert_eq!(list.add(site("New")), Err(Refused::Unreadable));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bad, "the file is untouched");
        // A bad value is as unreadable as a bad table.
        std::fs::write(&path, "[[site]]\nname = \"Far\"\nlatitude = 99.0\nlongitude = 0.0\naltitude = 0.0\n").unwrap();
        list.reload();
        assert!(list.problem().is_some_and(|p| p.contains("Far")));
        // Fixing it by hand brings the sites back.
        std::fs::write(&path, "[[site]]\nname = \"Fixed\"\nlatitude = 1.0\nlongitude = 2.0\naltitude = 3.0\n").unwrap();
        list.reload();
        assert!(list.problem().is_none() && list.sites().len() == 1);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_hand_written_file_with_only_the_required_fields_loads() {
        let path = temp("hand");
        std::fs::write(&path, "# my fields\n[[site]]\nname = \"Back forty\"\nlatitude = 40.0\nlongitude = -100.5\naltitude = 650\n").unwrap();
        let list = UserSites::at(Some(path.clone()));
        assert_eq!(list.sites(), [UserSite { latitude: 40.0, longitude: -100.5, altitude: 650.0, ..site("Back forty") }]);
        assert_eq!(list.sites()[0].copy().origin, SiteOrigin::User);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn without_a_file_the_list_lives_in_memory() {
        let mut list = UserSites::at(None);
        list.add(site("Here")).unwrap();
        assert_eq!(list.sites().len(), 1);
    }
}
