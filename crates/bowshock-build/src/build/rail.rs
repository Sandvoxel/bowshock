//! Where to put rail buttons: the common high-power guidance as a pure recommendation, and the short wording the Build screen
//! shows while a button is placed or moved (a tag at the cursor, a line in the inspector).
//!
//! The rules, as the high-power community gives them (stations are measured from the nose tip, buttons by their centre):
//!
//! * **Aft button: as far aft as practical.** It keeps the rocket on the rail longest, and it is placed 1/2 to 1 in (2 to 3 cm)
//!   in from the aft end of the airframe (on the booster tube, between the fins, or on the fin can). [`AFT_AIM`] is that
//!   distance, [`AFT_LIMIT`] the most before the verdict is to move it aft.
//! * **Forward button: at or near the CG** (loaded, at launch), so the rocket is guided by both buttons until it has speed;
//!   some builders put it up to a calibre ahead. [`CG_BEHIND`] and [`CG_AHEAD`] are the bands the verdict allows.
//! * **Spacing: not close together.** About three body diameters (plus or minus one) between the two, and never less than four
//!   inches, or the button-to-rail clearance lets the rocket wobble on the rail ([`MIN_SPACING`], [`MIN_SPACING_CAL`]).
//! * **A third button** is a pad-stability extra: it sits anywhere between the two and only has to keep its distance.
//!
//! The sizes (1010 for most rockets and motors, 1515 for the heaviest or the longest-burn motors), the standoff (the head clears
//! the rail's slot and the fins) and keeping every button in line along one rail are the builder's to check on the airframe;
//! they are not stations, so this module does not judge them.
//!
//! The flight simulation does not model where the buttons are: [`bowshock_sim`] ends the rail when the rocket has travelled the
//! launch rail length along the launch axis, so moving the aft button does not change the rail exit velocity, and the tag does
//! not claim it does.
//!
//! Sources (read 2026-12): Rocketry Forum, "rail button placement and fixation"
//! <https://rocketryforum.com/threads/rail-button-placement-and-fixation.128557/> (aft button 1/2 to 1 in from the aft end, forward
//! button at the CG, both low so they are on the rail until the speed is safe); "where to put rail buttons"
//! <https://www.rocketryforum.com/threads/where-to-put-rail-buttons.180754/> (aft button 2 to 3 cm in from the end between the
//! fins, forward near the CG); "Rail Button Locations" <https://www.rocketryforum.com/threads/rail-button-locations.17317/>
//! (forward button 3 +/- 1 airframe diameters ahead of the aft one); "Rocketry Warehouse's Adventurer 3 Rail Button Placement"
//! <https://www.rocketryforum.com/threads/rocketry-warehouses-adventurer-3-rail-button-placement.130808/> (not less than 4 in
//! apart); "Another rail button placement question" <https://www.rocketryforum.com/threads/another-rail-button-placement-question-specific-example.162279/>
//! (the aft button as far back as you can put it); "Rail Button Placement on HPR"
//! <https://www.rocketryforum.com/threads/rail-button-placement-on-hpr.84692/> (three buttons, two near the aft end and one
//! near the CG); Apogee Peak of Flight 489 <https://apogeerockets.com/Peak-of-Flight/Newsletter489> (the aft button near the back
//! end of the tube); Rocketry Forum, "1515 rail buttons... at what point do we need them"
//! <https://www.rocketryforum.com/threads/1515-rail-buttons-at-what-point-do-we-need-them.169151> (1010 versus 1515 by motor).

use bowshock_model::{PartId, RadialKind, Rocket};

use bowshock_ui::units::{len, len_unit, UnitSystem};

/// Where the aft button should sit: this far in from the aft end of the airframe (1 in), metres.
pub const AFT_AIM: f64 = 0.025;
/// The most the aft button may stand from the aft end before the advice is to move it aft (2 in), metres.
pub const AFT_LIMIT: f64 = 0.050;
/// The least distance between two buttons (4 in), metres.
pub const MIN_SPACING: f64 = 0.1016;
/// The least distance between two buttons in body diameters (the community's "3 plus or minus 1").
pub const MIN_SPACING_CAL: f64 = 2.0;
/// How far behind the CG the forward button may sit, in body diameters (never less than [`CG_BEHIND_MIN`]).
pub const CG_BEHIND: f64 = 0.5;
/// The floor of the band behind the CG, metres (1 in): a very slim rocket still gets a usable band.
pub const CG_BEHIND_MIN: f64 = 0.025;
/// How far ahead of the CG the forward button may sit, in body diameters.
pub const CG_AHEAD: f64 = 1.0;
/// Two buttons closer than this (metres) are one station (the copies of a group, or buttons side by side round the tube).
const SAME: f64 = 0.001;

/// The airframe a button is placed on: what the recommendation needs, apart from the button itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Site {
    /// Station of the aft end of the airframe, metres.
    pub aft_end: f64,
    /// Station of the CG at launch (loaded motors, the configuration on show), metres; `None` when it is not known.
    pub cg: Option<f64>,
    /// The body diameter (the largest), metres: the unit of the spacing and CG bands.
    pub calibre: f64,
    /// Stations of the centres of the other rail buttons, metres, fore to aft.
    pub others: Vec<f64>,
}

/// Which button of the set a button is, judged by where it is among the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The aft-most button.
    Aft,
    /// The forward-most button.
    Forward,
    /// A button between two others.
    Middle,
}

/// What to tell the builder about a button's place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Within the guidance.
    Good,
    /// Further from the aft end than it need be, or (forward button) well ahead of the CG: move it aft.
    MoveAft,
    /// The forward button is behind the CG: move it forward.
    MoveForward,
    /// Closer to another button than the guidance allows.
    TooClose,
}

/// A button's place against the guidance (see [`advise`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Advice {
    /// Which button it is.
    pub role: Role,
    /// Distance from the aft end of the airframe, metres (forward is positive).
    pub from_aft: f64,
    /// Distance behind the CG, metres (aft of the CG is positive); `None` when the CG is not known.
    pub from_cg: Option<f64>,
    /// Distance to the nearest other button, metres; `None` for the only button.
    pub spacing: Option<f64>,
    /// What to do.
    pub verdict: Verdict,
}

impl Site {
    /// The site of `rocket` with its CG at launch `cg`: the buttons of the core other than group `skip` (the one being placed
    /// or moved, when it is already in the rocket) are the others. `None` for a rocket with no body.
    pub fn of(rocket: &Rocket, cg: Option<f64>, skip: Option<PartId>) -> Option<Site> {
        let (aft_end, calibre) = (rocket.length(), rocket.reference_diameter()?);
        if aft_end <= 0.0 || calibre <= 0.0 {
            return None;
        }
        let mut others: Vec<f64> = rocket
            .radials()
            .iter()
            .filter(|r| Some(r.id) != skip)
            .filter_map(|r| match r.kind {
                RadialKind::RailButton { diameter, .. } => Some(rocket.radial_station(r)? + diameter / 2.0),
                _ => None,
            })
            .collect();
        others.sort_by(f64::total_cmp);
        Some(Site { aft_end, cg, calibre, others })
    }

    /// The station the aft button should be at.
    pub fn aft_aim(&self) -> f64 {
        (self.aft_end - AFT_AIM).max(0.0)
    }

    /// The least distance between buttons here.
    pub fn min_spacing(&self) -> f64 {
        MIN_SPACING.max(MIN_SPACING_CAL * self.calibre)
    }

    /// The stations worth marking while a button is placed: the aft aim and, when the CG is known, the forward aim (the CG).
    pub fn aims(&self) -> Vec<f64> {
        std::iter::once(self.aft_aim()).chain(self.cg).collect()
    }
}

/// Judges a button whose centre is at station `centre` against the guidance for `site`.
///
/// Its role comes from the others: aft of all of them it is the aft button, forward of all of them the forward one, between
/// two a middle one. Alone, it is whichever of the two aims (the aft one, the CG) it is nearer to. The aft button is judged on
/// its distance from the aft end, the forward one on its distance from the CG, and every button on its distance to the nearest
/// other.
pub fn advise(site: &Site, centre: f64) -> Advice {
    let others: Vec<f64> = site.others.iter().copied().filter(|o| (o - centre).abs() >= SAME).collect();
    let role = if others.is_empty() {
        match site.cg {
            Some(cg) if (centre - cg).abs() < (centre - site.aft_aim()).abs() => Role::Forward,
            _ => Role::Aft,
        }
    } else if others.iter().all(|&o| o < centre) {
        Role::Aft
    } else if others.iter().all(|&o| o > centre) {
        Role::Forward
    } else {
        Role::Middle
    };
    let from_aft = (site.aft_end - centre).max(0.0);
    let from_cg = site.cg.map(|cg| centre - cg);
    let spacing = others.iter().map(|o| (o - centre).abs()).min_by(f64::total_cmp);
    let behind = (CG_BEHIND * site.calibre).max(CG_BEHIND_MIN);
    let placed = match (role, from_cg) {
        (Role::Aft, _) if from_aft > AFT_LIMIT => Verdict::MoveAft,
        (Role::Forward, Some(d)) if d > behind => Verdict::MoveForward,
        (Role::Forward, Some(d)) if -d > CG_AHEAD * site.calibre => Verdict::MoveAft,
        _ => Verdict::Good,
    };
    let verdict = match (placed, spacing) {
        (Verdict::Good, Some(s)) if s < site.min_spacing() => Verdict::TooClose,
        (v, _) => v,
    };
    Advice { role, from_aft, from_cg, spacing, verdict }
}

/// The words for one button: a verdict line and the stations to aim at, in the display unit set.
#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    /// Which button it is and where it stands (`Forward button · 120.0 mm aft of CG`).
    pub place: String,
    /// What to do about it (`move forward`, `good`).
    pub say: String,
    /// The recommended station(s) and the spacing (`aim at CG 412.0 mm · 280.0 mm to next`).
    pub detail: String,
    /// Whether the placement is within the guidance.
    pub good: bool,
}

impl Tip {
    /// The place and the verdict on one line (`Forward button · 120.0 mm aft of CG · move forward`).
    pub fn headline(&self) -> String {
        format!("{} · {}", self.place, self.say)
    }

    /// The tip for the button whose centre is at station `centre` on `site`.
    pub fn new(site: &Site, centre: f64, units: UnitSystem) -> Tip {
        let a = advise(site, centre);
        let d = |m: f64| format!("{} {}", len(m, units), len_unit(units));
        let from_end = format!("{} from aft end", d(a.from_aft));
        let cg_side = |c: f64| if c >= 0.0 { format!("{} aft of CG", d(c)) } else { format!("{} ahead of CG", d(-c)) };
        let (name, place) = match (a.role, a.from_cg) {
            (Role::Aft, _) => ("Aft button", from_end),
            (Role::Forward, Some(c)) => ("Forward button", cg_side(c)),
            (Role::Forward, None) => ("Forward button", from_end),
            (Role::Middle, _) => ("Middle button", from_end),
        };
        let say = match a.verdict {
            Verdict::Good => "good".to_string(),
            Verdict::MoveAft if a.role == Role::Forward => "move aft, to the CG".to_string(),
            Verdict::MoveAft => "move aft".to_string(),
            Verdict::MoveForward => "move forward".to_string(),
            Verdict::TooClose => format!("too close, keep {} apart", d(site.min_spacing())),
        };
        let aim = match (a.role, site.cg) {
            (Role::Aft, _) => format!("aim {}", d(site.aft_aim())),
            (Role::Forward, Some(cg)) => format!("aim at CG {}", d(cg)),
            (Role::Forward, None) => "aim at CG".to_string(),
            (Role::Middle, _) => format!("anywhere between, {} apart or more", d(site.min_spacing())),
        };
        let detail = match a.spacing {
            Some(s) => format!("{aim} · {} to next", d(s)),
            None => aim,
        };
        Tip { place: format!("{name} · {place}"), say, detail, good: a.verdict == Verdict::Good }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 76 mm rocket, 1 m long, its CG at 0.60 m.
    fn site(others: &[f64]) -> Site {
        Site { aft_end: 1.0, cg: Some(0.60), calibre: 0.076, others: others.to_vec() }
    }

    #[test]
    fn a_lone_button_near_the_aft_end_is_the_aft_button_and_is_good() {
        let a = advise(&site(&[]), 0.975);
        assert_eq!((a.role, a.verdict), (Role::Aft, Verdict::Good));
        assert!((a.from_aft - 0.025).abs() < 1e-9);
        assert_eq!(a.spacing, None);
    }

    #[test]
    fn a_lone_button_nearer_the_cg_is_the_forward_button() {
        let a = advise(&site(&[]), 0.62);
        assert_eq!(a.role, Role::Forward);
        assert_eq!(a.verdict, Verdict::Good);
    }

    #[test]
    fn an_aft_button_far_from_the_end_is_told_to_move_aft() {
        let a = advise(&site(&[0.6]), 0.88);
        assert_eq!((a.role, a.verdict), (Role::Aft, Verdict::MoveAft));
    }

    #[test]
    fn a_forward_button_behind_the_cg_is_told_to_move_forward() {
        let a = advise(&site(&[0.975]), 0.72);
        assert_eq!((a.role, a.verdict), (Role::Forward, Verdict::MoveForward));
        assert!((a.from_cg.unwrap() - 0.12).abs() < 1e-9);
    }

    #[test]
    fn a_forward_button_at_or_just_ahead_of_the_cg_is_good_and_one_far_ahead_is_not() {
        assert_eq!(advise(&site(&[0.975]), 0.60).verdict, Verdict::Good);
        assert_eq!(advise(&site(&[0.975]), 0.55).verdict, Verdict::Good);
        assert_eq!(advise(&site(&[0.975]), 0.30).verdict, Verdict::MoveAft);
    }

    #[test]
    fn buttons_closer_than_the_minimum_are_too_close() {
        // 0.975 and 0.92 are 55 mm apart: under 4 in and under two calibres (152 mm).
        let near = Site { cg: Some(0.93), ..site(&[0.975]) };
        let a = advise(&near, 0.92);
        assert_eq!((a.role, a.verdict), (Role::Forward, Verdict::TooClose));
        assert!((a.spacing.unwrap() - 0.055).abs() < 1e-9);
        assert_eq!(advise(&site(&[0.975]), 0.60).verdict, Verdict::Good);
    }

    #[test]
    fn a_button_between_two_others_is_the_middle_one_judged_on_spacing_only() {
        let s = site(&[0.60, 0.975]);
        assert_eq!(advise(&s, 0.80).role, Role::Middle);
        assert_eq!(advise(&s, 0.80).verdict, Verdict::Good);
        assert_eq!(advise(&s, 0.93).verdict, Verdict::TooClose);
    }

    #[test]
    fn copies_at_the_same_station_are_not_a_neighbour() {
        let a = advise(&site(&[0.975]), 0.975);
        assert_eq!((a.spacing, a.verdict), (None, Verdict::Good));
    }

    #[test]
    fn without_a_cg_the_forward_button_is_judged_on_spacing_alone() {
        let s = Site { cg: None, ..site(&[0.975]) };
        let a = advise(&s, 0.70);
        assert_eq!((a.role, a.from_cg, a.verdict), (Role::Forward, None, Verdict::Good));
        assert_eq!(s.aims(), vec![0.975]);
    }

    #[test]
    fn the_aims_are_the_aft_station_and_the_cg() {
        assert_eq!(site(&[]).aims(), vec![0.975, 0.60]);
        assert!((site(&[]).min_spacing() - 0.152).abs() < 1e-9);
    }

    #[test]
    fn the_tip_says_where_it_is_and_what_to_do() {
        let tip = Tip::new(&site(&[0.975]), 0.72, UnitSystem::MM_G_S);
        assert_eq!(tip.headline(), "Forward button · 120.0 mm aft of CG · move forward");
        assert!(tip.detail.starts_with("aim at CG 600.0 mm"), "{}", tip.detail);
        assert!(!tip.good);
        let tip = Tip::new(&site(&[]), 0.965, UnitSystem::MM_G_S);
        assert_eq!(tip.headline(), "Aft button · 35.0 mm from aft end · good");
        assert!(tip.good);
    }

    #[test]
    fn the_site_of_a_rocket_lists_the_other_buttons_by_their_centres() {
        let rocket = Rocket::from_bytes(include_bytes!("../../../bowshock/assets/examples/hpr_l1_cert.bowshock")).expect("the example loads");
        let site = Site::of(&rocket, Some(0.9), None).expect("the example has a body");
        assert!(!site.others.is_empty(), "the example has rail buttons");
        assert!(site.others.windows(2).all(|w| w[0] <= w[1]));
        let skip = rocket.radials().iter().find(|r| matches!(r.kind, RadialKind::RailButton { .. })).unwrap().id;
        let fewer = Site::of(&rocket, Some(0.9), Some(skip)).unwrap();
        assert!(fewer.others.len() < site.others.len());
    }
}
