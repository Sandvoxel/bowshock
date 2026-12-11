//! RASAero II's surface finish for a rocket.

use super::{IN, M};
use crate::material::Finish;
use crate::rocket::Rocket;

/// The sand roughness of each surface finish RASAero II offers (inches), from Table 1 of its Users Manual.
const FINISHES: [(&str, f64); 8] = [
    ("Smooth (Zero Roughness)", 0.0),
    ("Polished", 0.00005),
    ("Sheet Metal", 0.00016),
    ("Smooth Paint", 0.00025),
    ("Camouflage Paint", 0.0004),
    ("Rough Camouflage Paint", 0.0012),
    ("Galvanized Metal", 0.006),
    ("Cast Iron (Very Rough)", 0.01),
];

/// RASAero II's surface finish for the rocket: the finish covering most of the airframe, at the nearest roughness it offers.
pub(super) fn surface(rocket: &Rocket, warnings: &mut Vec<String>) -> (&'static str, f64) {
    // Airframe area under each finish in use (a custom finish is one finish per roughness), roughest first.
    let mut area: Vec<(Finish, f64)> = Vec::new();
    for p in rocket.parts() {
        let (d0, d1) = (p.kind.fore_diameter(), p.kind.aft_diameter());
        let a = (std::f64::consts::PI * (d0 + d1) / 2.0 * p.kind.length()).max(1e-12);
        match area.iter_mut().find(|(f, _)| *f == p.finish) {
            Some((_, total)) => *total += a,
            None => area.push((p.finish, a)),
        }
    }
    area.sort_by(|a, b| b.0.roughness().total_cmp(&a.0.roughness()));
    // The largest area; of equal areas the roughest.
    let finish = area
        .iter()
        .fold(None::<(Finish, f64)>, |best, &(f, a)| if best.is_none_or(|(_, b)| a > b) { Some((f, a)) } else { best })
        .map_or(Finish::ALL[0], |(f, _)| f);
    if area.len() > 1 {
        warnings.push(format!(
            "RASAero II has one surface finish for the whole rocket; {} (most of the airframe) is used, the others ({}) are not",
            finish.label(),
            area.iter().filter(|(f, _)| *f != finish).map(|(f, _)| f.label()).collect::<Vec<_>>().join(", ")
        ));
    }
    let want = finish.roughness() * IN;
    if want <= 0.0 {
        return (FINISHES[0].0, FINISHES[0].1 * M);
    }
    let (name, rough) = FINISHES.iter().skip(1).min_by(|a, b| (a.1 / want).ln().abs().total_cmp(&(b.1 / want).ln().abs())).copied().unwrap_or(FINISHES[0]);
    let ratio = rough / want;
    if !(0.8..=1.25).contains(&ratio) {
        warnings.push(format!(
            "the {} finish ({:.0} um) is written as RASAero II's {name} ({:.1} um), the nearest roughness it offers",
            finish.label(),
            finish.roughness() * 1e6,
            rough * 25_400.0
        ));
    }
    (name, rough * M)
}
