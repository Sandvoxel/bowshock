//! The `Disc` section of a bulkhead's inspector: its hole (a ring where it has one), its step (a cap one size up), its cup (sides
//! that plug the fore end of a motor mount) and the hardware bolted through it, on one face (a cup's is on its fore face). The outer diameter and the thickness are in Geometry. Every number is a [`Dim`] field (scrubbed,
//! formulas, pick mode).

use bowshock_model::{Bulkhead, Cup, Dim, Face, Hardware, Hole, InternalKind, InternalPart, PartId, Rocket, Stepped, DEFAULT_CUP_DEPTH};
use bowshock_ui::theme;
use bowshock_ui::tokens::TEXT_LABEL;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::segmented::segmented_fill;
use iced::widget::text;
use iced::{Element, Fill, Widget};

use super::bay::hardware_choice;
use super::edit::Field;
use super::part::Params;
use super::Message;

/// What the hole of a bulkhead is set to, without its diameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoleChoice {
    /// The tube passing through it, else none.
    Auto,
    /// None: a solid disc.
    Solid,
    /// A diameter of its own.
    Custom,
}

impl HoleChoice {
    fn of(hole: Hole) -> HoleChoice {
        match hole {
            Hole::Auto => HoleChoice::Auto,
            Hole::Solid => HoleChoice::Solid,
            Hole::Custom(_) => HoleChoice::Custom,
        }
    }
}

/// What the cup of a bulkhead is set to, without its depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CupChoice {
    /// A cup where the disc is on the fore end of a motor mount.
    Auto,
    /// Never: a plain disc (shown as Plain, so a click on Off is the step's).
    Off,
    /// A depth of its own.
    Custom,
}

impl CupChoice {
    fn of(cup: Cup) -> CupChoice {
        match cup {
            Cup::Auto => CupChoice::Auto,
            Cup::Off => CupChoice::Off,
            Cup::Depth(_) => CupChoice::Custom,
        }
    }
}

/// One change to the disc settings of the selected bulkhead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiscEdit {
    /// The hole. Custom starts at the diameter the hole has now (half the disc, where it has none).
    Hole(HoleChoice),
    /// Whether it has a cap.
    Stepped(Stepped),
    /// Whether it is a cup. Custom starts at the depth it has now.
    Cup(CupChoice),
    /// What is bolted through it.
    Hardware(Hardware),
    /// The face the hardware stands on.
    Face(Face),
}

impl DiscEdit {
    /// The label of the undo step.
    pub fn undo_label(self) -> &'static str {
        match self {
            DiscEdit::Hole(_) => "Set hole",
            DiscEdit::Stepped(_) => "Set step",
            DiscEdit::Cup(_) => "Set cup",
            DiscEdit::Hardware(_) => "Set hardware",
            DiscEdit::Face(_) => "Set hardware face",
        }
    }

    /// Applies the change to bulkhead `id`; whether the rocket changed.
    pub fn apply(self, r: &mut Rocket, id: PartId) -> bool {
        let (Some(mut bulkhead), Some(size)) = (r.bulkhead(id).copied(), r.resolved(id)) else { return false };
        match self {
            DiscEdit::Hole(HoleChoice::Auto) => bulkhead.hole = Hole::Auto,
            DiscEdit::Hole(HoleChoice::Solid) => bulkhead.hole = Hole::Solid,
            DiscEdit::Hole(HoleChoice::Custom) => {
                let d = if size.inner_diameter > 0.0 { size.inner_diameter } else { size.outer_diameter / 2.0 };
                bulkhead.hole = Hole::Custom(d);
            }
            DiscEdit::Stepped(stepped) => bulkhead.disc.stepped = stepped,
            DiscEdit::Cup(CupChoice::Auto) => bulkhead.cup = Cup::Auto,
            DiscEdit::Cup(CupChoice::Off) => bulkhead.cup = Cup::Off,
            DiscEdit::Cup(CupChoice::Custom) => bulkhead.cup = Cup::Depth(r.bulkhead_cup(id).map_or(DEFAULT_CUP_DEPTH, |c| c.depth)),
            DiscEdit::Hardware(hardware) => bulkhead.disc.hardware = hardware,
            DiscEdit::Face(face) => bulkhead.face = face,
        }
        r.set_internal_kind(id, InternalKind::Bulkhead(bulkhead))
    }
}

/// The summary a closed `Disc` section shows: what it is, whether it steps, its hardware.
pub fn summary(rocket: &Rocket, id: PartId) -> String {
    let Some(b) = rocket.bulkhead(id) else { return String::new() };
    let cupped = rocket.bulkhead_cup(id).is_some();
    let face = if cupped { Face::Fore } else { b.face };
    let hole = if cupped {
        "Cup"
    } else if rocket.is_ring(id) {
        "Ring"
    } else {
        "Solid"
    };
    let step = if rocket.bulkhead_step(id).is_some() { "stepped" } else { "plain" };
    match b.disc.hardware {
        Hardware::None => format!("{hole} \u{00B7} {step}"),
        h => format!("{hole} \u{00B7} {step} \u{00B7} {} {}", if h == Hardware::Eyebolt { "eyebolt" } else { "U-bolt" }, face.name().to_lowercase()),
    }
}

/// A muted line under a row.
fn hint<'a>(words: &'static str) -> Element<'a, Message> {
    text(words).size(TEXT_LABEL).style(theme::muted).width(Fill).boxed()
}

/// The rows of the `Disc` section of bulkhead `part`.
pub fn rows<'a>(p: &Params<'a>, part: &InternalPart) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let (Some(b), Some(size)) = (p.rocket.bulkhead(part.id), p.rocket.resolved(part.id)) else { return Vec::new() };
    let edit = Message::Disc;
    let cup = p.rocket.bulkhead_cup(part.id);
    let cups = [(CupChoice::Auto, "Auto"), (CupChoice::Off, "Plain"), (CupChoice::Custom, "Custom")];
    let mut rows: Vec<Element<'a, Message>> = vec![labeled("Cup", segmented_fill(&cups, CupChoice::of(b.cup), move |c| edit(DiscEdit::Cup(c))))];
    match cup {
        Some(c) => {
            let depth = Field::Dim(Dim::CupDepth);
            rows.push(f.auto_or("Depth", c.depth, Quantity::Length, depth, b.cup == Cup::Auto, Message::ResetAuto(depth)));
        }
        None if b.cup != Cup::Off => rows.push(hint("Cups the fore end of a motor mount: sit it on the mount")),
        None => {}
    }
    // A cup's top is solid: it has no hole to set.
    if cup.is_none() {
        let holes = [(HoleChoice::Auto, "Auto"), (HoleChoice::Solid, "Solid"), (HoleChoice::Custom, "Custom")];
        rows.push(labeled("Hole", segmented_fill(&holes, HoleChoice::of(b.hole), move |c| edit(DiscEdit::Hole(c)))));
        let hole = Field::Dim(Dim::InnerDiameter);
        match b.hole {
            Hole::Custom(_) | Hole::Auto if size.inner_diameter > 0.0 => {
                rows.push(f.auto_or("Inner \u{00D8}", size.inner_diameter, Quantity::Length, hole, size.inner_auto, Message::ResetAuto(hole)));
            }
            Hole::Auto => rows.push(hint("No tube passes through it: a solid disc")),
            _ => {}
        }
    }
    let steps = [(Stepped::Auto, "Auto"), (Stepped::On, "On"), (Stepped::Off, "Off")];
    rows.push(labeled("Stepped", segmented_fill(&steps, b.disc.stepped, move |s| edit(DiscEdit::Stepped(s)))));
    if b.disc.stepped != Stepped::Off {
        rows.push(f.num("Cap", b.disc.cap, Quantity::Length, Field::Dim(Dim::Cap)));
        if b.disc.stepped == Stepped::Auto {
            rows.push(hint(if p.rocket.bulkhead_step(part.id).is_some() { "Stepped against the coupler's end" } else { "Steps at the end of a coupler" }));
        }
    }
    rows.push(labeled("Hardware", hardware_choice(b.disc.hardware, move |h| edit(DiscEdit::Hardware(h)))));
    if cup.is_some() {
        if b.disc.hardware != Hardware::None {
            rows.push(hint("On the fore face: its shaft and nut reach into the mount"));
        }
    } else if b.disc.hardware != Hardware::None || b.disc.stepped == Stepped::On {
        let faces = Face::ALL.map(|face| (face, face.name()));
        rows.push(labeled("Face", segmented_fill(&faces, b.face, move |face| edit(DiscEdit::Face(face)))));
    }
    rows
}

/// Whether `kind` is a bulkhead (a disc with the `Disc` section).
pub fn is_disc(kind: &InternalKind) -> bool {
    matches!(kind, InternalKind::Bulkhead(Bulkhead { .. }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bowshock_model::{NoseShape, PartKind};

    fn rocket() -> (Rocket, PartId, PartId) {
        let mut r = Rocket::default();
        r.insert(0, PartKind::NoseCone { shape: NoseShape::TangentOgive, length: 0.2, diameter: 0.0762, tip_radius: 0.0 }).unwrap();
        let tube = r.insert(1, PartKind::BodyTube { length: 0.6, diameter: 0.0762 }).unwrap();
        let id = r.attach_internal(tube, 0.1, InternalKind::Bulkhead(Bulkhead::new(0.006))).unwrap();
        (r, tube, id)
    }

    #[test]
    fn each_edit_changes_one_setting_and_custom_starts_at_the_hole_it_has() {
        let (mut r, tube, id) = rocket();
        assert_eq!(summary(&r, id), "Solid \u{b7} plain");
        // A custom hole on a disc with none starts at half its diameter; from a tube's hole it starts at that.
        assert!(DiscEdit::Hole(HoleChoice::Custom).apply(&mut r, id));
        let outer = r.resolved(id).unwrap().outer_diameter;
        assert!(matches!(r.bulkhead(id).unwrap().hole, Hole::Custom(d) if (d - outer / 2.0).abs() < 1e-12));
        assert_eq!(summary(&r, id), "Ring \u{b7} plain");
        assert!(DiscEdit::Hole(HoleChoice::Solid).apply(&mut r, id) && r.bulkhead(id).unwrap().hole == Hole::Solid);
        r.attach_internal(tube, 0.3, InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 })
            .unwrap();
        r.move_internal(id, tube, 0.4).unwrap();
        assert!(DiscEdit::Hole(HoleChoice::Auto).apply(&mut r, id) && r.is_ring(id));
        assert!(DiscEdit::Hole(HoleChoice::Custom).apply(&mut r, id));
        assert_eq!(r.bulkhead(id).unwrap().hole, Hole::Custom(0.054));
        // Step, hardware and face.
        assert!(DiscEdit::Stepped(Stepped::On).apply(&mut r, id) && r.bulkhead_step(id).is_some());
        assert!(DiscEdit::Stepped(Stepped::Off).apply(&mut r, id) && r.bulkhead_step(id).is_none());
        assert!(DiscEdit::Hardware(Hardware::UBolt).apply(&mut r, id) && DiscEdit::Face(Face::Fore).apply(&mut r, id));
        let b = r.bulkhead(id).unwrap();
        assert_eq!((b.disc.hardware, b.face), (Hardware::UBolt, Face::Fore));
        assert_eq!(summary(&r, id), "Ring \u{b7} plain \u{b7} U-bolt fore");
        // The reset badge puts the hole back to automatic.
        assert!(crate::build::inspector::edit::reset_inner_diameter(&mut r, id) && r.bulkhead(id).unwrap().hole == Hole::Auto);
        // Anything that is no bulkhead takes no edit.
        assert!(!DiscEdit::Face(Face::Aft).apply(&mut r, tube));
    }

    #[test]
    fn a_cup_is_set_auto_off_or_custom_and_its_depth_resets_to_auto() {
        let (mut r, tube, id) = rocket();
        let mount = InternalKind::InnerTube { outer_diameter: 0.054, thickness: 0.0016, length: 0.3, motor_mount: true, overhang: 0.0 };
        r.attach_internal(tube, 0.3, mount).unwrap();
        // Away from the mount's fore end a disc is plain, Custom or not, and has no depth to show.
        assert!(r.bulkhead_cup(id).is_none() && summary(&r, id) == "Solid \u{b7} plain");
        assert!(DiscEdit::Cup(CupChoice::Custom).apply(&mut r, id));
        assert_eq!(r.bulkhead(id).unwrap().cup, Cup::Depth(DEFAULT_CUP_DEPTH));
        assert!(r.bulkhead_cup(id).is_none() && DiscEdit::Cup(CupChoice::Auto).apply(&mut r, id));
        // On the mount it is a cup by Auto; Off makes it a plain disc, Custom starts at the depth it had.
        r.move_internal(id, tube, 0.3 - 0.006).unwrap();
        assert!(r.bulkhead_cup(id).is_some_and(|c| (c.depth - 0.054).abs() < 1e-12));
        assert_eq!(summary(&r, id), "Cup \u{b7} plain");
        assert!(DiscEdit::Cup(CupChoice::Off).apply(&mut r, id) && r.bulkhead_cup(id).is_none() && summary(&r, id) == "Solid \u{b7} plain");
        assert!(DiscEdit::Cup(CupChoice::Auto).apply(&mut r, id) && DiscEdit::Cup(CupChoice::Custom).apply(&mut r, id));
        assert_eq!(r.bulkhead(id).unwrap().cup, Cup::Depth(0.054));
        // The depth is a field; its reset badge puts it back to auto.
        assert!(crate::build::inspector::edit::apply(&mut r, id, Field::Dim(Dim::CupDepth), 0.03).done);
        assert_eq!(r.bulkhead(id).unwrap().cup, Cup::Depth(0.03));
        assert!(crate::build::inspector::edit::reset_cup_depth(&mut r, id) && r.bulkhead(id).unwrap().cup == Cup::Auto);
        // The hardware of a cup is on its fore face whatever its setting says.
        assert!(DiscEdit::Hardware(Hardware::Eyebolt).apply(&mut r, id) && r.bulkhead_pieces(id).last().is_some_and(|p| p.side == Some(Face::Fore)));
        assert_eq!(summary(&r, id), "Cup \u{b7} plain \u{b7} eyebolt fore");
    }
}
