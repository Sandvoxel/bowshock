//! What hovering a bar says and the letters of a group's remaining copies.

use bowshock_model::{Rocket, System};

use super::{Bar, BarKey};

/// What hovering a bar says: its name and what it is (its station and length are the Inspector's) (the canvas turns it into a tip).
#[derive(Clone, Debug, PartialEq)]
pub struct Description {
    /// `Body tube`, `Fins ×3`, `H128W`.
    pub name: String,
    /// Its lane and what kind of part it is, and the pod it is in: `Aero · fin set · in Pod ×2`.
    pub what: String,
}

/// The lane's name: what a hover calls a system.
fn system_name(system: System) -> &'static str {
    match system {
        System::Structure => "Structure",
        System::Aero => "Aero",
        System::Propulsion => "Propulsion",
        System::Recovery => "Recovery",
        System::Avionics => "Avionics",
    }
}

/// What `bar` is, for the hover tip.
pub fn describe(bar: &Bar, rocket: &Rocket) -> Description {
    let kind = match bar.key {
        BarKey::Part(id) => rocket.part_kind_label(id).unwrap_or(""),
        BarKey::Motor { .. } => "Motor",
    };
    let mut what = vec![system_name(bar.system).to_string()];
    if !kind.is_empty() && !bar.name.eq_ignore_ascii_case(kind) {
        what.push(kind.to_lowercase());
    }
    if let Some(pod) = &bar.pod {
        what.push(format!("in {}", pod.label));
    }
    Description { name: bar.name.clone(), what: what.join(" · ") }
}

/// The letters of the copies left in a group that lost one, as ` (B, C)`: each copy keeps the letter it had when the group was
/// whole ([`bowshock_model::RadialPart::letters`]). Empty for a group that never lost a copy.
pub(crate) fn remaining_copies(radial: &bowshock_model::RadialPart) -> String {
    if radial.letters.is_empty() || radial.letters.len() != usize::from(radial.count) {
        return String::new();
    }
    let letters: Vec<String> = (0..usize::from(radial.count)).map(|i| bowshock_model::instance_letter(radial.copy_index(i))).collect();
    format!(" ({})", letters.join(", "))
}
