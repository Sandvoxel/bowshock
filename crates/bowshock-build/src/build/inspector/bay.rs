//! The `Bay` section of a bay coupler's inspector, and the plain coupler's way into one: the preset switch, the reach out of the
//! switch band, each end's disc (open or closed, its thickness, step and hardware), and the rods. Every number is a [`Dim`] field (scrubbed, formulas, pick mode) except
//! the band's length, which is the parent tube's.

use bowshock_model::{Bay, Dim, Face, Hardware, InternalKind, InternalPart, PartId, Rocket, Rods, Stepped};
use bowshock_ui::theme::{self, MONO};
use bowshock_ui::tokens::SPACE_2;
use bowshock_ui::units::Quantity;
use bowshock_ui::widgets::button::{button, Weight};
use bowshock_ui::widgets::field::labeled;
use bowshock_ui::widgets::segmented::segmented_fill;
use iced::widget::{container, text};
use iced::{Element, Widget};

use super::edit::Field;
use super::part::Params;
use super::Message;
use crate::build::parts_bin::items::BayPreset;

/// One change to the bay settings of the selected coupler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BayEdit {
    /// *Make avionics bay*: a plain coupler becomes a bay with a new bay's settings.
    Make,
    /// *Plain coupler*: the bay settings are dropped.
    Plain,
    /// The preset switch: which ends are closed.
    Preset(BayPreset),
    /// Whether an end is closed; its disc keeps its settings while it is open.
    Closed(Face, bool),
    /// Whether an end's disc has a cap.
    Stepped(Face, bool),
    /// The hardware of an end.
    Hardware(Face, Hardware),
}

impl BayEdit {
    /// The label of the undo step.
    pub fn undo_label(self) -> &'static str {
        match self {
            BayEdit::Make => "Make avionics bay",
            BayEdit::Plain => "Make plain coupler",
            BayEdit::Preset(_) => "Set bay ends",
            BayEdit::Closed(..) => "Set bay end",
            BayEdit::Stepped(..) => "Set bay cap",
            BayEdit::Hardware(..) => "Set bay hardware",
        }
    }

    /// Applies the change to coupler `id`; whether the rocket changed.
    pub fn apply(self, r: &mut Rocket, id: PartId) -> bool {
        let Some(bore) = r.resolved(id).map(|s| s.inner_diameter) else { return false };
        if self == BayEdit::Make {
            return r.bay(id).is_none() && r.set_bay(id, Bay::default_for(bore));
        }
        if self == BayEdit::Plain {
            return r.clear_bay(id);
        }
        let Some(mut bay) = r.bay(id).cloned() else { return false };
        match self {
            BayEdit::Preset(preset) => bay = preset.apply(bay),
            BayEdit::Closed(side, closed) => bay.end_mut(side).closed = closed,
            BayEdit::Stepped(side, on) => bay.end_mut(side).disc.stepped = if on { Stepped::On } else { Stepped::Off },
            BayEdit::Hardware(side, hardware) => bay.end_mut(side).disc.hardware = hardware,
            BayEdit::Make | BayEdit::Plain => unreachable!("handled above"),
        }
        r.set_bay(id, bay)
    }
}

/// The part a bay coupler sits in when that is a short switch band (a body tube no longer than it is wide), the one whose length the
/// `Band length` field edits.
pub fn band_of(rocket: &Rocket, id: PartId) -> Option<PartId> {
    rocket.bay_band(id)
}

/// The summary a closed `Bay` section shows: the preset and the rods.
pub fn summary(rocket: &Rocket, id: PartId) -> String {
    let Some(bay) = rocket.bay(id) else { return String::new() };
    let ends = BayPreset::of(bay).map_or("Open", BayPreset::label);
    match bay.rods {
        Some(Rods { count, .. }) => format!("{ends} \u{00B7} {count} rod{}", if count == 1 { "" } else { "s" }),
        None => format!("{ends} \u{00B7} no rods"),
    }
}

/// The None / U-bolt / Eyebolt switch of a disc.
pub fn hardware_choice<'a>(selected: Hardware, on: impl Fn(Hardware) -> Message + 'a) -> Element<'a, Message> {
    let hardware = [(Hardware::None, "None"), (Hardware::UBolt, "U-bolt"), (Hardware::Eyebolt, "Eyebolt")];
    segmented_fill(&hardware, selected, on)
}

/// A small mono head over a group of rows.
fn head<'a>(label: &'static str) -> Element<'a, Message> {
    container(text(label).font(MONO).size(9.5).style(theme::muted)).padding([SPACE_2, 0.0]).boxed()
}

/// The rows of the `Bay` section of bay coupler `part`.
pub fn rows<'a>(p: &Params<'a>, part: &InternalPart) -> Vec<Element<'a, Message>> {
    let f = &p.form;
    let Some(bay) = part.kind.bay() else { return Vec::new() };
    let edit = |change: BayEdit| Message::Bay(change);
    let options = BayPreset::ALL.map(|preset| (Some(preset), preset.label()));
    let mut rows: Vec<Element<'a, Message>> =
        vec![labeled("Ends", segmented_fill(&options, BayPreset::of(bay), move |preset| preset.map_or(Message::Noop, |preset| edit(BayEdit::Preset(preset)))))];
    // Band length and reach are measured against a switch band; a bay elsewhere (the nose joint) is placed by its Geometry and Position.
    if let Some(band) = band_of(p.rocket, part.id).and_then(|b| p.rocket.part(b)) {
        rows.push(f.num("Band length", band.kind.length(), Quantity::Length, Field::BandLength));
        let (reach_fore, reach_aft) = p.rocket.bay_reach(part.id).unwrap_or_default();
        rows.push(f.num("Reach fore", reach_fore, Quantity::Length, Field::Dim(Dim::BayReachFore)));
        rows.push(f.num("Reach aft", reach_aft, Quantity::Length, Field::Dim(Dim::BayReachAft)));
    }
    for side in Face::ALL {
        let fore = side == Face::Fore;
        let end = bay.end(side);
        rows.push(head(if fore { "FORE END" } else { "AFT END" }));
        let closed = [(true, "Closed"), (false, "Open")];
        rows.push(labeled("End", segmented_fill(&closed, end.closed, move |closed| edit(BayEdit::Closed(side, closed)))));
        let (plug_dim, cap_dim) = if fore { (Dim::BayForeThickness, Dim::BayForeCap) } else { (Dim::BayAftThickness, Dim::BayAftCap) };
        if end.closed {
            rows.push(f.num("Thickness", end.disc.thickness, Quantity::Length, Field::Dim(plug_dim)));
            let stepped = [(true, "On"), (false, "Off")];
            rows.push(labeled("Stepped", segmented_fill(&stepped, end.is_stepped(), move |on| edit(BayEdit::Stepped(side, on)))));
            if end.is_stepped() {
                rows.push(f.num("Cap", end.disc.cap, Quantity::Length, Field::Dim(cap_dim)));
            }
            rows.push(labeled("Hardware", hardware_choice(end.disc.hardware, move |h| edit(BayEdit::Hardware(side, h)))));
        }
    }
    rows.push(head("RODS"));
    let count = bay.rods.map_or(0.0, |r| f64::from(r.count));
    rows.push(f.num("Count", count, Quantity::Count, Field::Dim(Dim::BayRods)));
    if let Some(rods) = bay.rods {
        rows.push(f.num("Rod \u{00D8}", rods.diameter, Quantity::Length, Field::Dim(Dim::BayRodDiameter)));
    }
    rows.push(labeled(
        "Coupler",
        button("Plain coupler", Weight::Ghost)
            .small()
            .tooltip("Drop the bay settings: the end discs, hardware and rods go")
            .on_press(edit(BayEdit::Plain))
            .into(),
    ));
    rows
}

/// The row of a plain coupler that makes it an avionics bay.
pub fn make_row<'a>() -> Element<'a, Message> {
    labeled(
        "Avionics bay",
        button("Make avionics bay", Weight::Ghost)
            .small()
            .tooltip("End discs, hardware and rods at its ends, as the parts bin's bay")
            .on_press(Message::Bay(BayEdit::Make))
            .into(),
    )
}

/// Whether `kind` is a coupler that is a bay.
pub fn is_bay(kind: &InternalKind) -> bool {
    kind.bay().is_some()
}

/// The part the Bay section of selected part `id` edits: `id` itself, or the bay coupler in it when `id` is the airframe part
/// holding one (the switch band, which is what a click on the bay in the viewport selects).
pub fn target(rocket: &Rocket, id: PartId) -> PartId {
    if rocket.internal(id).is_some() {
        return id;
    }
    rocket.bay_in(id).unwrap_or(id)
}
