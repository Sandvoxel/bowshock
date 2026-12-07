//! Searching a list of motors: a tolerant, ranked text [`Query`], a [`Filter`] on the catalogue's attributes and a [`Sort`] order,
//! shared by every motor list in the app (the parts bin's Motors tab, the motor chooser).
//!
//! A query is split on spaces; every word has to match (`aerotech 38`, `h 128`, `estes c6`). Case, spaces, dashes and slashes
//! do not matter (`h-128` is `H128`), a delay suffix is optional (`H128W-14A` finds `H128W`), and a word may be
//!
//! * a designation or a start of one (`H128`, `163H133`), or the common name (`H133` finds `163H133-14A`);
//! * a maker, by short name, full name or abbreviation (`AT`, `AeroTech`, `CTI`, `Cesaroni`, `animal`);
//! * a diameter (`38`, `29mm`), when the number is a standard motor diameter or ends in `mm`;
//! * an impulse class on its own (`J`; several letters (`h j`) or a span (`h-j`) are any of them);
//! * a propellant or a reload case (`white`, `rms29`).
//!
//! [`Query::rank`] orders the matches: an exact designation, then one that starts with the text, then a common name, then the
//! text inside a designation, then everything else.
//!
//! [`Listing`] reads a shop's product title the same way, to tell which motors it sells: how the parts pipeline's motor rows
//! become the motors' offers (`bowshock-parts`' `split_catalog`).

use crate::Motor;

/// Diameters in mm a bare number (without `mm`) is read as, rather than as part of a designation.
const STANDARD_DIAMETERS_MM: [u32; 12] = [13, 18, 24, 29, 38, 54, 64, 75, 76, 98, 111, 150];
/// Makers' abbreviations and the word of their name they stand for.
const MAKER_ALIASES: [(&str, &str); 4] = [("at", "aerotech"), ("cti", "cesaroni"), ("pro38", "cesaroni"), ("pro54", "cesaroni")];
/// Shortest text that may match the middle of a designation or a maker's name.
const MIN_INNER: usize = 2;

/// The match tiers of [`Query::rank`], best first.
mod tier {
    /// The designation, with or without its delay suffix.
    pub const EXACT: u32 = 0;
    /// The designation starts with the text.
    pub const PREFIX: u32 = 1;
    /// The common name is the text.
    pub const COMMON: u32 = 2;
    /// The text is inside the designation or starts a common name.
    pub const INSIDE: u32 = 3;
    /// A maker, diameter, propellant or case.
    pub const OTHER: u32 = 4;
}

/// Lower case, letters and digits only: `H128W-14A` is `h128w14a`.
fn compact(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The impulse class letter of `motor` (`A` to `O`): the one its common name carries (`H` of `H128`, `I` of the
/// Animal Motor Works `GG-38-390`, whose ThrustCurve name is `I285`), else the class of its total impulse.
pub fn class_of(motor: &Motor) -> char {
    let tc = motor.thrustcurve.as_ref().map(|i| i.common_name.as_str()).filter(|n| !n.is_empty());
    let named = tc.map(str::to_string).unwrap_or_else(|| motor.common_name.clone());
    let mut chars = named.trim_start_matches(|c: char| c.is_ascii_digit()).chars();
    match (chars.next(), chars.next()) {
        (Some(letter), Some(next)) if ('A'..='O').contains(&letter.to_ascii_uppercase()) && next.is_ascii_digit() => letter.to_ascii_uppercase(),
        _ => motor.impulse_class(),
    }
}

/// One word of a query.
#[derive(Debug, Clone, PartialEq)]
enum Word {
    /// A diameter in mm.
    Diameter(u32),
    /// A maker's abbreviation (`AT`), expanded.
    Maker(String),
    /// Text to look for: its compact forms (a word with a dash also offers the part before it, the designation without the
    /// delay), and the maker it may stand for.
    Text { forms: Vec<String>, maker: String },
}

/// A parsed search text; see the [module](self).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Query {
    words: Vec<Word>,
    /// The impulse classes named by single letters and spans; empty when none.
    classes: Vec<char>,
}

/// The letters `A` to `O` from `a` to `b`, either way round.
fn span(a: char, b: char) -> Vec<char> {
    let (a, b) = (a.to_ascii_uppercase(), b.to_ascii_uppercase());
    (a.min(b)..=a.max(b)).collect()
}

/// A class letter: `a` to `o`, any case.
fn is_class(c: char) -> bool {
    ('a'..='o').contains(&c.to_ascii_lowercase())
}

impl Query {
    /// Parses the text of a search field.
    pub fn parse(text: &str) -> Query {
        let mut query = Query::default();
        // `h-j` and `h to j`: a span of classes.
        let lower = text.trim().to_lowercase();
        let spanned = lower.split(|c: char| c.is_whitespace() || matches!(c, '-' | '–')).filter(|w| !w.is_empty() && *w != "to").collect::<Vec<_>>();
        let separated = lower.contains(['-', '–']) || lower.split_whitespace().any(|w| w == "to");
        if let (true, [a, b]) = (separated, &spanned[..]) {
            if let (Some(a), None, Some(b), None) =
                (a.chars().next().filter(|c| is_class(*c)), a.chars().nth(1), b.chars().next().filter(|c| is_class(*c)), b.chars().nth(1))
            {
                query.classes = span(a, b);
                return query;
            }
        }
        let raw: Vec<&str> = text.split_whitespace().collect();
        for word in raw {
            let form = compact(word);
            if form.is_empty() {
                continue;
            }
            let mut single = form.chars();
            if let (Some(c), None) = (single.next(), single.next()) {
                if is_class(c) {
                    let c = c.to_ascii_uppercase();
                    if !query.classes.contains(&c) {
                        query.classes.push(c);
                    }
                    continue;
                }
            }
            let digits = form.strip_suffix("mm").unwrap_or(&form);
            if let Ok(mm) = digits.parse::<u32>() {
                if form.ends_with("mm") || STANDARD_DIAMETERS_MM.contains(&mm) {
                    query.words.push(Word::Diameter(mm));
                    continue;
                }
            }
            let mut forms = vec![form.clone()];
            if let Some((head, _)) = word.split_once('-') {
                let head = compact(head);
                if head.len() > 1 && head != form {
                    forms.push(head);
                }
            }
            if let Some((_, full)) = MAKER_ALIASES.iter().find(|(alias, _)| *alias == form) {
                query.words.push(Word::Maker((*full).to_string()));
                continue;
            }
            query.words.push(Word::Text { forms, maker: form });
        }
        query.classes.sort_unstable();
        query
    }

    /// Whether the text asks for nothing: every motor matches.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && self.classes.is_empty()
    }

    /// How well `motor` matches, lower is better; `None` when it does not match. The sum of the tiers of its words (an exact
    /// designation is 0, a designation that starts with the word 1, a common name 2, the word inside a designation 3, a maker,
    /// diameter, propellant or case 4), so a query of one word ranks by how that word matches.
    pub fn rank(&self, motor: &Motor) -> Option<u32> {
        if !self.classes.is_empty() && !self.classes.contains(&class_of(motor)) {
            return None;
        }
        if self.words.is_empty() {
            return Some(0);
        }
        let fields = Names::of(motor);
        let mut total = 0;
        for word in &self.words {
            total += fields.tier(word)?;
        }
        Some(total)
    }
}

/// The searchable text of a motor: its designation and names in compact form (see the module docs), its maker's words, its
/// propellant and case words, and its diameter. Built once per motor to match many texts against it.
#[derive(Debug, Clone)]
pub struct Names {
    designation: String,
    base: String,
    commons: [String; 2],
    maker: String,
    maker_words: Vec<String>,
    /// Words of the propellant and the reload case (`white`, `rms`, `rms29180`).
    other: Vec<String>,
    diameter_mm: u32,
}

impl Names {
    /// The names of `motor`.
    pub fn of(motor: &Motor) -> Names {
        let info = motor.thrustcurve.as_ref();
        let base = motor.designation.split('-').next().unwrap_or(&motor.designation);
        let maker_name = info.map_or("", |i| i.manufacturer_name.as_str());
        let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
        let mut maker_words = words(&motor.manufacturer);
        maker_words.extend(words(maker_name));
        maker_words.push(compact(&motor.manufacturer));
        maker_words.push(compact(maker_name));
        Names {
            designation: compact(&motor.designation),
            base: compact(base),
            commons: [compact(&motor.common_name), info.map_or_else(String::new, |i| compact(&i.common_name))],
            maker: compact(&motor.manufacturer),
            maker_words,
            other: info.map_or_else(Vec::new, |i| {
                let mut other = words(&i.propellant);
                other.extend(words(&i.case_info));
                other.push(compact(&i.case_info));
                other
            }),
            diameter_mm: (motor.diameter * 1000.0).round() as u32,
        }
    }

    /// The tier of the best way `word` matches, `None` for no way.
    fn tier(&self, word: &Word) -> Option<u32> {
        match word {
            Word::Diameter(mm) => (self.diameter_mm == *mm).then_some(tier::OTHER),
            Word::Maker(maker) => self.other_tier(&[], maker),
            Word::Text { forms, maker } => {
                let designation = forms.iter().filter_map(|f| self.designation_tier(f)).min();
                let other = self.other_tier(forms, maker);
                designation.into_iter().chain(other).min()
            }
        }
    }

    /// The tier of `form` in the designation or the common name.
    fn designation_tier(&self, form: &str) -> Option<u32> {
        if form == self.designation || form == self.base {
            Some(tier::EXACT)
        } else if self.designation.starts_with(form) {
            Some(tier::PREFIX)
        } else if self.commons.iter().any(|c| c == form) {
            Some(tier::COMMON)
        } else if form.len() >= MIN_INNER && (self.designation.contains(form) || self.commons.iter().any(|c| c.starts_with(form))) {
            Some(tier::INSIDE)
        } else {
            None
        }
    }

    /// The tier of the word as a maker, propellant or case.
    fn other_tier(&self, forms: &[String], maker: &str) -> Option<u32> {
        if maker.len() < MIN_INNER {
            return None;
        }
        let as_maker = self.maker.starts_with(maker) || self.maker_words.iter().any(|w| w.starts_with(maker));
        let as_other = forms.iter().any(|f| f.len() >= 3 && f.chars().any(char::is_alphabetic) && self.other.iter().any(|w| w.starts_with(f.as_str())));
        (as_maker || as_other).then_some(tier::OTHER)
    }
}

/// A shop's product title read for the motors it names, the way the parts pipeline lists a motor by what its shop calls it
/// (`AeroTech G77-10R 29mm Single Use`, `K570-CTI Classic`, `538I303-16A`): the words are compared in the compact form of a
/// search, and the delay may come in the middle of a designation (`G77-10R` is the `G77R` with a 10 s delay).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    /// Compact forms of the title's words and of the designations they may stand for.
    forms: Vec<String>,
    /// The lower-case words that may name a maker, abbreviations expanded.
    makers: Vec<String>,
}

impl Listing {
    /// Reads a product title.
    pub fn parse(title: &str) -> Listing {
        let mut listing = Listing::default();
        for word in title.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty()) {
            listing.forms.push(compact(word));
            if let Some((head, rest)) = word.split_once('-') {
                let rest: Vec<&str> = rest.split('-').collect();
                let digitless: String = rest.iter().map(|s| s.trim_start_matches(|c: char| c.is_ascii_digit())).collect();
                let wordy: String = rest.iter().filter(|s| !s.starts_with(|c: char| c.is_ascii_digit())).copied().collect();
                listing.forms.extend([compact(head), compact(&format!("{head}{digitless}")), compact(&format!("{head}{wordy}"))]);
            }
            for part in word.split(|c: char| !c.is_alphanumeric()).chain([word]) {
                let part = compact(part);
                if let Some((_, full)) = MAKER_ALIASES.iter().find(|(alias, _)| *alias == part) {
                    listing.makers.push((*full).to_string());
                }
                listing.makers.push(part);
            }
        }
        listing.forms.retain(|f| f.len() > 1);
        listing.forms.sort_unstable();
        listing.forms.dedup();
        listing
    }

    /// Whether the title names the motor's designation: a word of it is the designation, the designation without its delay
    /// suffix, or the common name.
    pub fn names(&self, motor: &Names) -> bool {
        self.forms.iter().any(|f| *f == motor.designation || *f == motor.base || motor.commons.contains(f))
    }

    /// Whether a word of the title is the start of the motor's designation, with only letters after it (`F52` for the `F52T`):
    /// a shop that leaves the propellant letter out.
    pub fn names_start(&self, motor: &Names) -> bool {
        let names = [&motor.designation, &motor.base, &motor.commons[0], &motor.commons[1]];
        self.forms
            .iter()
            .filter(|f| f.contains(|c: char| c.is_ascii_digit()))
            .any(|f| names.iter().any(|n| n.strip_prefix(f.as_str()).is_some_and(|rest| !rest.is_empty() && rest.chars().all(char::is_alphabetic))))
    }

    /// Whether the title names the motor's maker, by short name, full name or abbreviation (`AT`, `CTI`).
    pub fn names_maker(&self, motor: &Names) -> bool {
        self.makers.iter().any(|m| motor.maker_words.contains(m))
    }
}

/// What a motor is made of, as ThrustCurve.org files it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// Any.
    #[default]
    Any,
    /// Single use: the case is part of the motor.
    SingleUse,
    /// A reloadable case with a reload kit.
    Reload,
    /// Hybrid.
    Hybrid,
}

impl Kind {
    /// Every kind, in menu order.
    pub const ALL: [Kind; 4] = [Kind::Any, Kind::SingleUse, Kind::Reload, Kind::Hybrid];

    /// The kind's name in a menu.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Any => "Any type",
            Kind::SingleUse => "Single-use",
            Kind::Reload => "Reload",
            Kind::Hybrid => "Hybrid",
        }
    }

    /// Whether `motor` is of this kind. A motor with no ThrustCurve record (the user's own file) is only `Any`.
    pub fn admits(self, motor: &Motor) -> bool {
        let Some(info) = &motor.thrustcurve else {
            return self == Kind::Any;
        };
        match self {
            Kind::Any => true,
            Kind::SingleUse => info.motor_type.eq_ignore_ascii_case("su"),
            Kind::Reload => info.motor_type.eq_ignore_ascii_case("reload"),
            Kind::Hybrid => info.motor_type.eq_ignore_ascii_case("hybrid"),
        }
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label())
    }
}

/// The attributes a list of motors is narrowed by, besides the text.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Filter {
    /// The impulse classes shown; none selected shows all.
    pub classes: Vec<char>,
    /// The maker (short name, as [`Motor::manufacturer`]); `None` for all.
    pub maker: Option<String>,
    /// Single-use, reload or hybrid.
    pub kind: Kind,
    /// Only motors whose delay element can be drilled shorter ([`Motor::delay_adjustable`]).
    pub adjustable: bool,
    /// Leave out the motors ThrustCurve.org lists as out of production ([`Motor::discontinued`]).
    pub hide_discontinued: bool,
}

impl Filter {
    /// Adds class `c` to the shown classes, or takes it out when it is there.
    pub fn toggle_class(&mut self, c: char) {
        match self.classes.iter().position(|x| *x == c) {
            Some(i) => {
                self.classes.remove(i);
            }
            None => self.classes.push(c),
        }
    }

    /// Whether the filter shows everything.
    pub fn is_open(&self) -> bool {
        *self == Filter::default()
    }

    /// Whether `motor` passes.
    pub fn admits(&self, motor: &Motor) -> bool {
        (self.classes.is_empty() || self.classes.contains(&class_of(motor)))
            && self.maker.as_ref().is_none_or(|m| *m == motor.manufacturer)
            && self.kind.admits(motor)
            && (!self.adjustable || motor.delay_adjustable())
            && !(self.hide_discontinued && motor.discontinued())
    }
}

/// What a list is ordered by after its text ranking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    /// Total impulse.
    #[default]
    Impulse,
    /// Average thrust.
    Thrust,
    /// Burn time.
    Burn,
    /// The longest ejection delay (a plugged motor has none: 0).
    Delay,
    /// Designation, alphabetical.
    Name,
}

impl Sort {
    /// The number this order sorts `motor` by; `Name` has none (see [`Sort::name_key`]).
    fn number(self, motor: &Motor) -> f64 {
        match self {
            Sort::Impulse => motor.total_impulse(),
            Sort::Thrust => motor.average_thrust(),
            Sort::Burn => motor.burn_time(),
            Sort::Delay => motor.delays.iter().copied().fold(0.0, f64::max),
            Sort::Name => 0.0,
        }
    }

    /// The text `Name` sorts `motor` by (empty for the other orders).
    fn name_key(self, motor: &Motor) -> String {
        if self == Sort::Name {
            compact(&motor.designation)
        } else {
            String::new()
        }
    }
}

/// A [`Sort`] and its direction: a column header's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Order {
    /// What the list is ordered by.
    pub by: Sort,
    /// Largest (or last in the alphabet) first.
    pub descending: bool,
}

impl Order {
    /// What a click on the header of `by` does: it orders by `by` ascending, or reverses the order when the list is already by
    /// `by` ascending. A third click goes back to ascending.
    pub fn clicked(self, by: Sort) -> Order {
        Order { by, descending: self.by == by && !self.descending }
    }
}

impl From<Sort> for Order {
    fn from(by: Sort) -> Order {
        Order { by, descending: false }
    }
}

/// The indices of `candidates` (indices into `motors`) that match `query` and pass `filter`, best text match first, then by
/// `group` (a caller's tier, say whether the motor fits; lower first), then by `order` (a [`Sort`] or an [`Order`]); with no
/// text, by `group` and `order`. The sort is stable, so motors equal in all three keys keep the order of `candidates`.
pub fn search(
    motors: &[Motor],
    candidates: impl IntoIterator<Item = usize>,
    query: &Query,
    filter: &Filter,
    order: impl Into<Order>,
    group: impl Fn(usize) -> u32,
) -> Vec<usize> {
    let Order { by: sort, descending } = order.into();
    let mut found: Vec<(u32, u32, f64, String, usize)> = candidates
        .into_iter()
        .filter(|&i| filter.admits(&motors[i]))
        .filter_map(|i| query.rank(&motors[i]).map(|rank| (rank, group(i), sort.number(&motors[i]), sort.name_key(&motors[i]), i)))
        .collect();
    let directed = |o: std::cmp::Ordering| if descending { o.reverse() } else { o };
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then_with(|| directed(a.2.total_cmp(&b.2))).then_with(|| directed(a.3.cmp(&b.3))));
    found.into_iter().map(|f| f.4).collect()
}

/// The makers (short names) of `candidates`, alphabetical, each once.
pub fn makers(motors: &[Motor], candidates: impl IntoIterator<Item = usize>) -> Vec<String> {
    let mut names: Vec<String> = candidates.into_iter().map(|i| motors[i].manufacturer.clone()).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup();
    names
}

/// The ejection delays of `motor` in a few characters: `P` for a plugged motor, `7` for one delay, `4–14` for a span, with
/// ` adj` when the delay can be drilled shorter.
pub fn delays_label(motor: &Motor) -> String {
    let (Some(first), Some(last)) = (motor.delays.first(), motor.delays.last()) else {
        return "P".to_string();
    };
    let (lo, hi) = motor.delays.iter().fold((*first, *last), |(lo, hi), &d| (lo.min(d), hi.max(d)));
    let span = if (hi - lo).abs() < 0.05 { format!("{lo:.0}") } else { format!("{lo:.0}–{hi:.0}") };
    if motor.delay_adjustable() {
        format!("{span} adj")
    } else {
        span
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MotorDb;

    /// A motor with a curve and nothing else.
    fn bare(designation: &str, common: &str, maker: &str) -> Motor {
        Motor {
            id: format!("eng:{designation}"),
            thrustcurve: None,
            designation: designation.into(),
            manufacturer: maker.into(),
            common_name: common.into(),
            diameter: 0.038,
            length: 0.2,
            delays: Vec::new(),
            propellant_mass: 0.1,
            total_mass: 0.2,
            points: vec![(0.0, 0.0), (1.0, 100.0)],
            approximated: false,
            comments: Vec::new(),
            offers: Vec::new(),
        }
    }

    fn db() -> MotorDb {
        MotorDb::bundled()
    }

    /// The designations of the first `n` motors `text` finds among all of `db`.
    fn found(db: &MotorDb, text: &str, n: usize) -> Vec<String> {
        let hits = search(&db.motors, 0..db.motors.len(), &Query::parse(text), &Filter::default(), Sort::Impulse, |_| 0);
        hits.into_iter().take(n).map(|i| format!("{} {}", db.motors[i].manufacturer, db.motors[i].designation)).collect()
    }

    fn hits(db: &MotorDb, text: &str) -> Vec<usize> {
        search(&db.motors, 0..db.motors.len(), &Query::parse(text), &Filter::default(), Sort::Impulse, |_| 0)
    }

    #[test]
    fn a_shop_title_names_the_motors_it_sells() {
        let db = db();
        let names = |designation: &str| Names::of(db.find(designation).unwrap());
        let (h128, f52t) = (names("H128W"), names("F52T"));
        let listing = Listing::parse("AeroTech H128W-14A 29mm x 194mm Single Use DMS 1-Motor Kit - 081414");
        assert!(listing.names(&h128) && listing.names_maker(&h128) && !listing.names(&f52t));
        // The delay in the middle, a maker's abbreviation and Cesaroni's leading impulse number.
        assert!(Listing::parse("G77-10R Redline").names(&names("G77R")));
        let cti = Names::of(db.motors.iter().find(|m| m.designation.starts_with("163H133")).unwrap());
        let listing = Listing::parse("H133-14A (CTI)");
        assert!(listing.names(&cti) && listing.names_maker(&cti) && !Listing::parse("Estes H133").names_maker(&cti));
        // `X123` is the start of a designation, not a designation, when ThrustCurve has no common name for it.
        let x123t = Names::of(&bare("X123T", "X123T", "Acme"));
        let listing = Listing::parse("Acme X123 Blue Thunder 29 mm");
        assert!(!listing.names(&x123t) && listing.names_start(&x123t) && listing.names_maker(&x123t) && !listing.names_start(&h128));
    }

    #[test]
    fn a_designation_is_found_however_it_is_typed() {
        let db = db();
        let canonical = hits(&db, "H128W");
        assert!(!canonical.is_empty());
        for text in ["h128w", "H128", "h 128", "h-128", " H128 ", "h128w-14a", "H128W-14", "aerotech h128", "at h128", "AT H128W"] {
            let got = hits(&db, text);
            assert!(got.iter().any(|&i| db.motors[i].designation == "H128W"), "{text:?} does not find H128W: {:?}", found(&db, text, 5));
        }
        // The exact designation comes before the longer ones it prefixes.
        assert_eq!(db.motors[hits(&db, "H128W")[0]].designation, "H128W");
        assert_eq!(db.motors[hits(&db, "h128")[0]].common_name, "H128W");
    }

    #[test]
    fn exact_beats_prefix_beats_common_name_beats_the_rest() {
        let mk = |designation: &str, common: &str, maker: &str| bare(designation, common, maker);
        let motors = vec![
            mk("Z1H1285", "H1285", "Other"),    // H128 inside the designation
            mk("163H128-14A", "H128", "Other"), // the common name H128
            mk("H1280W", "H1280W", "Other"),    // starts with H128
            mk("H128", "H128", "Other"),        // exact
            mk("X9", "X9", "H128"),             // the maker
        ];
        let order: Vec<&str> = search(&motors, 0..motors.len(), &Query::parse("h128"), &Filter::default(), Sort::Impulse, |_| 0)
            .iter()
            .map(|&i| motors[i].designation.as_str())
            .collect();
        assert_eq!(order, ["H128", "H1280W", "163H128-14A", "Z1H1285", "X9"]);
        // A common name that only starts with the word ranks with the designations that contain it.
    }

    #[test]
    fn makers_are_found_by_name_and_abbreviation() {
        let db = db();
        let makers_of = |text: &str| -> Vec<String> {
            let mut names: Vec<String> = hits(&db, text).into_iter().map(|i| db.motors[i].manufacturer.clone()).collect();
            names.sort();
            names.dedup();
            names
        };
        // KBA is Kosdon by AeroTech.
        assert_eq!(makers_of("at"), ["AeroTech", "KBA"]);
        assert_eq!(makers_of("AeroTech"), ["AeroTech", "KBA"]);
        assert_eq!(makers_of("cti"), ["Cesaroni"]);
        assert_eq!(makers_of("cesaroni technology"), ["Cesaroni"]);
        assert_eq!(makers_of("animal"), ["AMW"]);
        assert_eq!(makers_of("estes"), ["Estes"]);
        // Maker and class together.
        let cti_j = hits(&db, "cti j");
        assert!(!cti_j.is_empty() && cti_j.iter().all(|&i| db.motors[i].manufacturer == "Cesaroni" && class_of(&db.motors[i]) == 'J'));
    }

    #[test]
    fn a_class_letter_alone_is_a_class() {
        let db = db();
        let j = hits(&db, "J");
        assert!(j.len() > 20 && j.iter().all(|&i| class_of(&db.motors[i]) == 'J'));
        // `J350` is a motor, not a class.
        assert!(hits(&db, "J350").iter().all(|&i| db.motors[i].designation.to_lowercase().contains("j350")
            || db.motors[i].common_name.to_lowercase().contains("j350")
            || db.motors[i].thrustcurve.as_ref().is_some_and(|t| t.common_name == "J350")));
        // Several letters and spans are any of them.
        let spans = hits(&db, "h-j");
        assert!(spans.iter().all(|&i| matches!(class_of(&db.motors[i]), 'H'..='J')));
        assert!(['H', 'I', 'J'].iter().all(|c| spans.iter().any(|&i| class_of(&db.motors[i]) == *c)));
        assert_eq!(hits(&db, "h j").len(), hits(&db, "h to j").len() - hits(&db, "i").len());
        // The common name decides the class of a motor whose designation is a code.
        let amw = db.motors.iter().find(|m| m.designation == "GG-38-390").unwrap();
        assert_eq!(class_of(amw), 'I');
    }

    #[test]
    fn diameters_are_read_with_or_without_mm() {
        let db = db();
        for text in ["aerotech 38", "AeroTech 38mm", "38mm aerotech"] {
            let got = hits(&db, text);
            assert!(!got.is_empty(), "{text}: {:?}", Query::parse(text));
            assert!(
                got.iter().all(|&i| matches!(db.motors[i].manufacturer.as_str(), "AeroTech" | "KBA") && (db.motors[i].diameter - 0.038).abs() < 0.001),
                "{text}"
            );
        }
        // A number that is not a diameter is part of a designation.
        assert!(hits(&db, "128").iter().all(|&i| db.motors[i].designation.contains("128")));
    }

    #[test]
    fn a_query_that_matches_nothing_matches_nothing() {
        let db = db();
        assert!(hits(&db, "zzzz").is_empty());
        assert!(hits(&db, "aerotech zzzz").is_empty());
        assert_eq!(hits(&db, "").len(), db.motors.len());
        assert_eq!(hits(&db, "  - ").len(), db.motors.len());
    }

    #[test]
    fn filters_combine() {
        let db = db();
        let all: Vec<usize> = (0..db.motors.len()).collect();
        let run = |filter: Filter, text: &str, sort: Sort| search(&db.motors, all.iter().copied(), &Query::parse(text), &filter, sort, |_| 0);
        let kinds = run(Filter { kind: Kind::Reload, ..Filter::default() }, "", Sort::Impulse);
        assert!(!kinds.is_empty() && kinds.iter().all(|&i| db.motors[i].thrustcurve.as_ref().unwrap().motor_type == "reload"));
        let su = run(Filter { kind: Kind::SingleUse, ..Filter::default() }, "", Sort::Impulse);
        assert!(!su.is_empty() && su.iter().all(|&i| db.motors[i].thrustcurve.as_ref().unwrap().motor_type == "SU"));
        let adjustable = run(Filter { adjustable: true, ..Filter::default() }, "", Sort::Impulse);
        assert!(!adjustable.is_empty() && adjustable.iter().all(|&i| db.motors[i].delay_adjustable()));
        let combined = run(
            Filter { classes: vec!['I', 'J'], maker: Some("Cesaroni".into()), kind: Kind::Reload, adjustable: true, hide_discontinued: false },
            "38",
            Sort::Thrust,
        );
        assert!(!combined.is_empty());
        for &i in &combined {
            let m = &db.motors[i];
            assert!(matches!(class_of(m), 'I' | 'J') && m.manufacturer == "Cesaroni" && m.delay_adjustable() && (m.diameter - 0.038).abs() < 0.001);
        }
        assert!(combined.windows(2).all(|w| db.motors[w[0]].average_thrust() <= db.motors[w[1]].average_thrust()));
        // Toggling a class twice is a no-op.
        let mut filter = Filter::default();
        filter.toggle_class('H');
        assert_eq!(filter.classes, ['H']);
        filter.toggle_class('H');
        assert!(filter.is_open());
        // The text ranks before the sort: an exact designation leads a by-name list.
        let first = run(Filter::default(), "H128W", Sort::Name)[0];
        assert_eq!(db.motors[first].designation, "H128W");
        assert_eq!(makers(&db.motors, all.iter().copied()).first().map(String::as_str), Some("AeroTech"));
    }

    #[test]
    fn a_header_click_orders_ascending_then_reverses() {
        let db = db();
        let all: Vec<usize> = (0..db.motors.len()).collect();
        let run = |order: Order| search(&db.motors, all.iter().copied(), &Query::default(), &Filter::default(), order, |_| 0);
        let order = Order::default().clicked(Sort::Thrust);
        assert_eq!(order, Order { by: Sort::Thrust, descending: false });
        let up = run(order);
        assert!(up.windows(2).all(|w| db.motors[w[0]].average_thrust() <= db.motors[w[1]].average_thrust()));
        let order = order.clicked(Sort::Thrust);
        assert!(order.descending);
        let down = run(order);
        assert!(down.windows(2).all(|w| db.motors[w[0]].average_thrust() >= db.motors[w[1]].average_thrust()));
        // Another column starts ascending again; by name, descending runs from the end of the alphabet.
        assert_eq!(order.clicked(Sort::Name), Order { by: Sort::Name, descending: false });
        let names = run(Order { by: Sort::Name, descending: true });
        assert!(names.windows(2).all(|w| compact(&db.motors[w[0]].designation) >= compact(&db.motors[w[1]].designation)));
        // By delay: the longest listed delay, a plugged motor first.
        let delays = run(Sort::Delay.into());
        let longest = |i: usize| db.motors[i].delays.iter().copied().fold(0.0, f64::max);
        assert!(delays.windows(2).all(|w| longest(w[0]) <= longest(w[1])));
    }

    #[test]
    fn discontinued_motors_can_be_left_out() {
        let db = db();
        let all: Vec<usize> = (0..db.motors.len()).collect();
        let run = |filter: Filter| search(&db.motors, all.iter().copied(), &Query::default(), &filter, Sort::Impulse, |_| 0);
        let everything = run(Filter::default());
        let current = run(Filter { hide_discontinued: true, ..Filter::default() });
        assert!(current.len() < everything.len(), "the catalogue lists out-of-production motors");
        assert!(current.iter().all(|&i| !db.motors[i].discontinued()));
        assert_eq!(everything.iter().filter(|&&i| db.motors[i].discontinued()).count(), everything.len() - current.len());
        assert!(!bare("X", "X", "X").discontinued(), "a motor of one's own is never discontinued");
    }

    #[test]
    fn delays_read_in_a_few_characters() {
        let mut m = bare("X", "X", "X");
        assert_eq!(delays_label(&m), "P");
        m.delays = vec![7.0];
        assert_eq!(delays_label(&m), "7");
        m.delays = vec![4.0, 6.0, 10.0];
        assert_eq!(delays_label(&m), "4–10");
    }
}
