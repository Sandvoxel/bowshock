//! Built-in launch sites: picking one sets a flight's site altitude and location (see `left::conditions`). The sites are the
//! `[[site]]` tables of `data/sites/<country>/<region>.toml` (see the data repo's README), embedded by `build.rs` and parsed on
//! first use; the file path says which region a site is in. A flight also stores a copy of its site (`SiteCopy`); [`resolve`]
//! decides which site the picker shows for it, given the built-in list and the user's.

use std::sync::LazyLock;

use bowshock_app_core::user_sites::UserSite;
use bowshock_model::{Location, SiteCopy, SiteOrigin};
use serde::Deserialize;

include!(concat!(env!("OUT_DIR"), "/sites.rs"));

/// The countries a site file's folder may name: (folder, name).
const COUNTRIES: [(&str, &str); 2] = [("ca", "Canada"), ("us", "United States")];

/// The regions a site file may be named for: (country folder, file stem, name).
const REGIONS: [(&str, &str, &str); 64] = [
    ("ca", "ab", "Alberta"),
    ("ca", "bc", "British Columbia"),
    ("ca", "mb", "Manitoba"),
    ("ca", "nb", "New Brunswick"),
    ("ca", "nl", "Newfoundland and Labrador"),
    ("ca", "ns", "Nova Scotia"),
    ("ca", "nt", "Northwest Territories"),
    ("ca", "nu", "Nunavut"),
    ("ca", "on", "Ontario"),
    ("ca", "pe", "Prince Edward Island"),
    ("ca", "qc", "Quebec"),
    ("ca", "sk", "Saskatchewan"),
    ("ca", "yt", "Yukon"),
    ("us", "al", "Alabama"),
    ("us", "ak", "Alaska"),
    ("us", "az", "Arizona"),
    ("us", "ar", "Arkansas"),
    ("us", "ca", "California"),
    ("us", "co", "Colorado"),
    ("us", "ct", "Connecticut"),
    ("us", "de", "Delaware"),
    ("us", "dc", "District of Columbia"),
    ("us", "fl", "Florida"),
    ("us", "ga", "Georgia"),
    ("us", "hi", "Hawaii"),
    ("us", "id", "Idaho"),
    ("us", "il", "Illinois"),
    ("us", "in", "Indiana"),
    ("us", "ia", "Iowa"),
    ("us", "ks", "Kansas"),
    ("us", "ky", "Kentucky"),
    ("us", "la", "Louisiana"),
    ("us", "me", "Maine"),
    ("us", "md", "Maryland"),
    ("us", "ma", "Massachusetts"),
    ("us", "mi", "Michigan"),
    ("us", "mn", "Minnesota"),
    ("us", "ms", "Mississippi"),
    ("us", "mo", "Missouri"),
    ("us", "mt", "Montana"),
    ("us", "ne", "Nebraska"),
    ("us", "nv", "Nevada"),
    ("us", "nh", "New Hampshire"),
    ("us", "nj", "New Jersey"),
    ("us", "nm", "New Mexico"),
    ("us", "ny", "New York"),
    ("us", "nc", "North Carolina"),
    ("us", "nd", "North Dakota"),
    ("us", "oh", "Ohio"),
    ("us", "ok", "Oklahoma"),
    ("us", "or", "Oregon"),
    ("us", "pa", "Pennsylvania"),
    ("us", "ri", "Rhode Island"),
    ("us", "sc", "South Carolina"),
    ("us", "sd", "South Dakota"),
    ("us", "tn", "Tennessee"),
    ("us", "tx", "Texas"),
    ("us", "ut", "Utah"),
    ("us", "vt", "Vermont"),
    ("us", "va", "Virginia"),
    ("us", "wa", "Washington"),
    ("us", "wv", "West Virginia"),
    ("us", "wi", "Wisconsin"),
    ("us", "wy", "Wyoming"),
];

/// Where a site is: the country and the state or province its file is named for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Region {
    /// The country's folder name, lower case (`us`): sites sort by it, then by [`Region::code`].
    pub country: &'static str,
    /// The country's name (`United States`).
    pub country_name: &'static str,
    /// The state or province's two-letter code, upper case (`AL`).
    pub code: String,
    /// The state or province's name (`Alabama`).
    pub name: &'static str,
}

impl Region {
    /// The group heading in the pick list: `Alabama, United States`.
    pub fn label(&self) -> String {
        format!("{}, {}", self.name, self.country_name)
    }
}

/// A launch site the Conditions panel offers.
#[derive(Debug, Clone, PartialEq)]
pub struct LaunchSite {
    /// The name in the pick list.
    pub name: String,
    /// The club or body that runs the site.
    pub organiser: String,
    /// Where the site is.
    pub region: Region,
    /// Latitude (degrees, north positive).
    pub latitude: f64,
    /// Longitude (degrees, east positive).
    pub longitude: f64,
    /// Elevation above sea level (m).
    pub altitude: f64,
    /// What the coordinate marks (the pad, the range head, a gate).
    pub marks: String,
    /// The pages the values and the waiver come from.
    pub sources: Vec<String>,
    /// The day the values were last checked against the sources (`YYYY-MM-DD`).
    pub checked: String,
    /// The highest altitude (ft) the site's waiver allows: above ground level unless the note says otherwise.
    pub waiver_ft: Option<f64>,
    /// What the waiver covers, in words (days, windows, MSL).
    pub waiver_note: Option<String>,
    /// Anything else a flier should know.
    pub note: Option<String>,
}

/// One `[[site]]` table as written in a file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    name: String,
    organiser: String,
    latitude: f64,
    longitude: f64,
    altitude: f64,
    marks: String,
    sources: Vec<String>,
    checked: String,
    waiver_ft: Option<f64>,
    waiver_note: Option<String>,
    note: Option<String>,
}

/// A site file: its tables.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    site: Vec<Raw>,
}

/// The sites of one file, `path` being `<country>/<region>.toml` under `data/sites`.
fn parse(path: &str, text: &str) -> Result<Vec<LaunchSite>, String> {
    let (folder, file) = path.split_once('/').ok_or("not in a country folder")?;
    let stem = file.strip_suffix(".toml").ok_or("not a .toml file")?;
    let &(country, country_name) = COUNTRIES.iter().find(|(c, _)| *c == folder).ok_or_else(|| format!("unknown country folder `{folder}`"))?;
    let &(_, _, name) = REGIONS.iter().find(|(c, r, _)| *c == folder && *r == stem).ok_or_else(|| format!("unknown region `{stem}` in `{folder}`"))?;
    let region = Region { country, country_name, code: stem.to_uppercase(), name };
    let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
    Ok(file
        .site
        .into_iter()
        .map(|r| LaunchSite {
            name: r.name,
            organiser: r.organiser,
            region: region.clone(),
            latitude: r.latitude,
            longitude: r.longitude,
            altitude: r.altitude,
            marks: r.marks,
            sources: r.sources,
            checked: r.checked,
            waiver_ft: r.waiver_ft,
            waiver_note: r.waiver_note,
            note: r.note,
        })
        .collect())
}

/// The sites of `files` (`(path, text)` pairs), grouped by region (country, then state or province) and sorted by name
/// within a region.
fn load(files: &[(&str, &str)]) -> Result<Vec<LaunchSite>, String> {
    let mut all = Vec::new();
    for (path, text) in files {
        all.extend(parse(path, text).map_err(|e| format!("{path}: {e}"))?);
    }
    all.sort_by(|a, b| (a.region.country, &a.region.code, &a.name).cmp(&(b.region.country, &b.region.code, &b.name)));
    Ok(all)
}

/// The built-in sites, in pick-list order: grouped by region, sorted by name within a group.
///
/// # Panics
/// Never in practice: the files are checked by this module's tests.
pub fn sites() -> &'static [LaunchSite] {
    static SITES: LazyLock<Vec<LaunchSite>> = LazyLock::new(|| load(FILES).unwrap_or_else(|e| panic!("data/sites is invalid: {e}")));
    &SITES
}

/// `text` lower-cased with the Latin accents removed (`Québec` → `quebec`).
fn fold(text: &str) -> String {
    text.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'ď' | 'đ' => 'd',
            'è'..='ë' | 'ē' | 'ė' | 'ę' | 'ě' => 'e',
            'ì'..='ï' | 'ī' | 'į' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ř' => 'r',
            'ś' | 'š' | 'ş' => 's',
            'ť' | 'ţ' => 't',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ź' | 'ż' | 'ž' => 'z',
            c => c,
        })
        .collect()
}

impl LaunchSite {
    /// Whether every word of `query` starts a word of the site's name, organiser, state or province code and name, or country
    /// code and name (case and accents ignored). An empty query matches every site.
    pub fn matches(&self, query: &str) -> bool {
        let country = COUNTRIES.iter().find(|(c, _)| *c == self.region.country).map_or("", |(c, _)| c);
        let haystack = fold(&format!("{} {} {} {} {} {}", self.name, self.organiser, self.region.code, self.region.name, country, self.region.country_name));
        let words: Vec<&str> = haystack.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
        fold(query).split_whitespace().all(|q| words.iter().any(|w| w.starts_with(q)))
    }
}

/// Whether a site at `at` (latitude, longitude, altitude) is where a flight with `location` and a site altitude of `altitude` (m)
/// is: the location within 0.01° and the altitude within 5 m.
fn near(at: (f64, f64, f64), location: Location, altitude: f64) -> bool {
    (at.0 - location.latitude).abs() <= 0.01 && (at.1 - location.longitude).abs() <= 0.01 && (at.2 - altitude).abs() <= 5.0
}

/// The built-in site a flight at `location` with a site altitude of `altitude` (m) is at: the location within 0.01° and the
/// altitude within 5 m of a site's.
pub fn matching(location: Option<Location>, altitude: f64) -> Option<&'static LaunchSite> {
    let at = location?;
    sites().iter().find(|s| near((s.latitude, s.longitude, s.altitude), at, altitude))
}

impl LaunchSite {
    /// The copy a flight keeps of this site.
    pub fn copy(&self) -> SiteCopy {
        SiteCopy {
            name: self.name.clone(),
            latitude: self.latitude,
            longitude: self.longitude,
            altitude: self.altitude,
            organiser: Some(self.organiser.clone()),
            waiver_ft: self.waiver_ft,
            note: self.note.clone(),
            origin: SiteOrigin::BuiltIn,
        }
    }
}

/// Whether a flight at `location` with a site altitude of `altitude` is at the place `copy` records (within the tolerance of
/// [`matching`]).
pub fn is_at(copy: &SiteCopy, location: Option<Location>, altitude: f64) -> bool {
    location.is_some_and(|at| near((copy.latitude, copy.longitude, copy.altitude), at, altitude))
}

/// Whether every word of `query` starts a word of the user site's name, organiser or note (case and accents ignored).
pub fn user_matches(site: &UserSite, query: &str) -> bool {
    words_match(&site.name, site.organiser.as_deref(), site.note.as_deref(), query)
}

/// [`user_matches`] for the copy of a site a rocket carries.
pub fn copy_matches(copy: &SiteCopy, query: &str) -> bool {
    words_match(&copy.name, copy.organiser.as_deref(), copy.note.as_deref(), query)
}

fn words_match(name: &str, organiser: Option<&str>, note: Option<&str>, query: &str) -> bool {
    let haystack = fold(&format!("{name} {} {}", organiser.unwrap_or(""), note.unwrap_or("")));
    let words: Vec<&str> = haystack.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    fold(query).split_whitespace().all(|q| words.iter().any(|w| w.starts_with(q)))
}

/// Which site the Site picker shows a flight at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chosen {
    /// A place that is not a listed site (or no place at all).
    Custom,
    /// Built-in site `i`.
    BuiltIn(usize),
    /// The user's site `i`.
    User(usize),
    /// The site the rocket file carries, which neither list has (or has elsewhere).
    InRocket,
}

/// What [`resolve`] decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved {
    /// The site shown.
    pub chosen: Chosen,
    /// For a built-in site the rocket carries that has since moved: the built-in site of that name, to offer as the new place.
    pub updated: Option<usize>,
}

/// The site a flight at `location` with a site altitude of `altitude` is shown at, given the site `copy` its conditions carry.
///
/// A copy that is where the flight is and that a list has (the same name, within the tolerance of [`matching`]) is that listed
/// site, the flight's own origin's list first. A copy no list has stays [`Chosen::InRocket`] and the flight keeps flying its stored
/// values, even when a site of that name is somewhere else on the list: a list never moves a flight. A built-in copy whose name a
/// built-in site still has, at another place, also gets that site as [`Resolved::updated`]. Without a copy, or with one that is not
/// where the flight is, the place alone decides: a built-in site there, else one of the user's, else custom.
pub fn resolve(builtin: &[LaunchSite], user: &[UserSite], location: Option<Location>, altitude: f64, copy: Option<&SiteCopy>) -> Resolved {
    let no_update = |chosen| Resolved { chosen, updated: None };
    let Some(at) = location else { return no_update(Chosen::Custom) };
    let find_builtin = |c: Option<&SiteCopy>| {
        builtin.iter().position(|s| match c {
            Some(c) => s.name == c.name && near((s.latitude, s.longitude, s.altitude), Location { latitude: c.latitude, longitude: c.longitude }, c.altitude),
            None => near((s.latitude, s.longitude, s.altitude), at, altitude),
        })
    };
    let find_user = |c: Option<&SiteCopy>| {
        user.iter().position(|s| match c {
            Some(c) => s.name == c.name && near((s.latitude, s.longitude, s.altitude), Location { latitude: c.latitude, longitude: c.longitude }, c.altitude),
            None => near((s.latitude, s.longitude, s.altitude), at, altitude),
        })
    };
    let Some(copy) = copy.filter(|c| near((c.latitude, c.longitude, c.altitude), at, altitude)) else {
        return no_update(find_builtin(None).map(Chosen::BuiltIn).or_else(|| find_user(None).map(Chosen::User)).unwrap_or(Chosen::Custom));
    };
    let (b, u) = (find_builtin(Some(copy)).map(Chosen::BuiltIn), find_user(Some(copy)).map(Chosen::User));
    let listed = if copy.origin == SiteOrigin::User { u.or(b) } else { b.or(u) };
    match listed {
        Some(chosen) => no_update(chosen),
        None => {
            let updated = (copy.origin == SiteOrigin::BuiltIn).then(|| builtin.iter().position(|s| s.name == copy.name)).flatten();
            Resolved { chosen: Chosen::InRocket, updated }
        }
    }
}

/// The standard-atmosphere temperature at `altitude` above sea level (K): 288.15 K falling 6.5 K per km (ISO 2533).
pub fn isa_temperature(altitude: f64) -> f64 {
    288.15 - 0.0065 * altitude
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_name(name: &str) -> usize {
        sites().iter().position(|s| s.name == name).unwrap_or_else(|| panic!("no site {name}"))
    }

    #[test]
    fn every_site_file_parses_and_its_values_are_sane() {
        let all = load(FILES).expect("the bundled files parse");
        assert_eq!(all.len(), 10);
        let mut names = std::collections::HashSet::new();
        for s in &all {
            assert!(names.insert(&s.name), "{} is listed twice", s.name);
            assert!((-90.0..=90.0).contains(&s.latitude), "{}: latitude", s.name);
            assert!((-180.0..=180.0).contains(&s.longitude), "{}: longitude", s.name);
            assert!((-400.0..=6000.0).contains(&s.altitude), "{}: altitude", s.name);
            assert!(!s.sources.is_empty(), "{} has no source", s.name);
            assert!(s.sources.iter().all(|u| u.starts_with("http")), "{}: a source is not a URL", s.name);
            assert!(!s.organiser.is_empty() && !s.marks.is_empty(), "{}: organiser and marks are required", s.name);
            assert_eq!(s.checked.len(), 10, "{}: checked is YYYY-MM-DD", s.name);
            assert!(s.waiver_ft.is_none_or(|w| w > 0.0), "{}: waiver", s.name);
        }
    }

    #[test]
    fn a_bad_file_names_its_path() {
        let e = load(&[("us/al.toml", "[[site]]\nname = \"x\"\n")]).unwrap_err();
        assert!(e.starts_with("us/al.toml:"), "{e}");
        assert!(load(&[("us/zz.toml", "site = []")]).is_err());
    }

    #[test]
    fn sites_are_grouped_by_region_and_sorted_by_name() {
        let all = sites();
        assert_eq!(all[0].name, "Launch Canada, Timmins (ON)");
        let keys: Vec<_> = all.iter().map(|s| (s.region.country, s.region.code.clone(), s.name.clone())).collect();
        assert!(keys.windows(2).all(|w| w[0] <= w[1]));
        let tx: Vec<&str> = all.iter().filter(|s| s.region.code == "TX").map(|s| s.name.as_str()).collect();
        assert_eq!(tx, ["Spaceport America Cup, Midland (TX)", "Tripoli North Texas, Seymour (TX)"]);
    }

    #[test]
    fn search_reads_name_organiser_and_region() {
        let sears = &sites()[by_name("SEARS, Samson (AL)")];
        for q in ["alabama", "AL", "sears", "rocketry society", "united states", "alab samson"] {
            assert!(sears.matches(q), "{q}");
        }
        assert!(sears.matches(""));
        assert!(!sears.matches("texas") && !sears.matches("sod"));
        let timmins = &sites()[by_name("Launch Canada, Timmins (ON)")];
        assert!(timmins.matches("ontario") && timmins.matches("canada") && timmins.matches("ON"));
        assert!(fold("QUÉBEC Ñandú") == "quebec nandu");
    }

    fn fixture(name: &str, latitude: f64, longitude: f64, altitude: f64) -> LaunchSite {
        LaunchSite {
            name: name.to_string(),
            organiser: "Club".to_string(),
            region: Region { country: "us", country_name: "United States", code: "AL".to_string(), name: "Alabama" },
            latitude,
            longitude,
            altitude,
            marks: "pad".to_string(),
            sources: Vec::new(),
            checked: "2026-01-01".to_string(),
            waiver_ft: None,
            waiver_note: None,
            note: None,
        }
    }

    fn mine(name: &str, latitude: f64, longitude: f64, altitude: f64) -> UserSite {
        UserSite { name: name.to_string(), latitude, longitude, altitude, organiser: None, waiver_ft: None, note: None }
    }

    fn at(latitude: f64, longitude: f64) -> Option<Location> {
        Some(Location { latitude, longitude })
    }

    #[test]
    fn a_copy_that_a_list_has_shows_as_that_site() {
        let (built, user) = ([fixture("Pad A", 30.0, -90.0, 100.0)], [mine("Back forty", 40.0, -100.0, 650.0)]);
        let resolve = |location, altitude, copy: Option<&SiteCopy>| resolve(&built, &user, location, altitude, copy);
        // Within the tolerance (0.01°, 5 m) of the copy and of the site.
        let a = SiteCopy { latitude: 30.005, longitude: -90.0, altitude: 103.0, ..built[0].copy() };
        assert_eq!(resolve(at(30.005, -90.0), 103.0, Some(&a)).chosen, Chosen::BuiltIn(0));
        let b = mine("Back forty", 40.0, -100.0, 650.0).copy();
        assert_eq!(resolve(at(40.0, -100.0), 650.0, Some(&b)), Resolved { chosen: Chosen::User(0), updated: None });
        // No copy (an old file): the place decides, built-in first, then the user's.
        assert_eq!(resolve(at(30.0, -90.0), 100.0, None).chosen, Chosen::BuiltIn(0));
        assert_eq!(resolve(at(40.0, -100.0), 650.0, None).chosen, Chosen::User(0));
        assert_eq!(resolve(at(41.0, -100.0), 650.0, None).chosen, Chosen::Custom);
        assert_eq!(resolve(None, 650.0, Some(&b)).chosen, Chosen::Custom);
    }

    #[test]
    fn an_unknown_site_stays_in_the_rocket_and_the_same_name_elsewhere_does_not_move_it() {
        let built = [fixture("Pad A", 30.0, -90.0, 100.0)];
        let user = [mine("Mine", 40.0, -100.0, 650.0)];
        let unknown = SiteCopy {
            name: "Elsewhere".to_string(),
            latitude: 10.0,
            longitude: 20.0,
            altitude: 5.0,
            organiser: None,
            waiver_ft: None,
            note: None,
            origin: SiteOrigin::User,
        };
        assert_eq!(resolve(&built, &user, at(10.0, 20.0), 5.0, Some(&unknown)), Resolved { chosen: Chosen::InRocket, updated: None });
        // A user site of the same name at another place: the flight keeps its own values and is not offered the list's.
        let clash = SiteCopy { name: "Mine".to_string(), latitude: 41.0, ..user[0].copy() };
        assert_eq!(resolve(&built, &user, at(41.0, -100.0), 650.0, Some(&clash)), Resolved { chosen: Chosen::InRocket, updated: None });
        // The same place at another altitude is not the site either.
        let high = SiteCopy { altitude: 700.0, ..user[0].copy() };
        assert_eq!(resolve(&built, &user, at(40.0, -100.0), 700.0, Some(&high)).chosen, Chosen::InRocket);
        // A copy that is not where the flight is (typed over since) is ignored.
        assert_eq!(resolve(&built, &user, at(50.0, 0.0), 0.0, Some(&unknown)).chosen, Chosen::Custom);
    }

    #[test]
    fn a_moved_built_in_site_offers_its_new_place() {
        let built = [fixture("Pad A", 31.0, -90.0, 100.0)];
        let old = SiteCopy { latitude: 30.0, ..built[0].copy() };
        assert_eq!(resolve(&built, &[], at(30.0, -90.0), 100.0, Some(&old)), Resolved { chosen: Chosen::InRocket, updated: Some(0) });
        // Only a built-in copy is offered built-in updates.
        let user_copy = SiteCopy { origin: SiteOrigin::User, ..old };
        assert_eq!(resolve(&built, &[], at(30.0, -90.0), 100.0, Some(&user_copy)).updated, None);
    }

    #[test]
    fn the_flights_own_origin_wins_when_both_lists_have_the_site() {
        let built = [fixture("Same", 30.0, -90.0, 100.0)];
        let user = [mine("Same", 30.0, -90.0, 100.0)];
        let user_copy = user[0].copy();
        assert_eq!(resolve(&built, &user, at(30.0, -90.0), 100.0, Some(&user_copy)).chosen, Chosen::User(0));
        assert_eq!(resolve(&built, &user, at(30.0, -90.0), 100.0, Some(&built[0].copy())).chosen, Chosen::BuiltIn(0));
    }

    #[test]
    fn user_sites_search_by_name_organiser_and_note() {
        let site = UserSite { organiser: Some("Prairie Rocketry".to_string()), note: Some("Gate B".to_string()), ..mine("Back forty", 0.0, 0.0, 0.0) };
        assert!(user_matches(&site, "back") && user_matches(&site, "prairie rock") && user_matches(&site, "gate") && user_matches(&site, ""));
        assert!(!user_matches(&site, "texas"));
    }

    #[test]
    fn a_site_matches_its_own_conditions_only() {
        let far = &sites()[by_name("FAR (Mojave, CA)")];
        let at = Some(Location { latitude: far.latitude, longitude: far.longitude });
        assert_eq!(matching(at, far.altitude), Some(far));
        assert_eq!(matching(at, 100.0), None);
        assert_eq!(matching(None, far.altitude), None);
    }
}
