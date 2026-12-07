//! The `Bay` section of a bay coupler's inspector, and the plain coupler's way into one: the preset switch, the reach out of the
//! switch band, each end's closure and hardware, and the rods. Every number is a [`Dim`] field (scrubbed, formulas, pick mode) except
//! the band's length, which is the parent tube's.

use bowshock_model::{Bay, BaySide, Closure, Dim, Hardware, InternalKind, InternalPart, PartId, PartKind, Rocket, Rods, DEFAULT_CAP, DEFAULT_PLUG};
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

/// What an end's closure is, without its thicknesses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClosureKind {
    /// Nothing closes it.
    Open,
    /// One disc inside the end.
    Flat,
    /// A plug inside the end and a cap outside it.
    Stepped,
}

impl ClosureKind {
    fn of(closure: Closure) -> ClosureKind {
        match closure {
            Closure::Open => ClosureKind::Open,
            Closure::Flat { .. } => ClosureKind::Flat,
            Closure::Stepped { .. } => ClosureKind::Stepped,
        }
    }
}

/// One change to the bay settings of the selected coupler.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BayEdit {
    /// *Make avionics bay*: a plain coupler becomes a bay with a new bay's settings.
    Make,
    /// *Plain coupler*: the bay settings are dropped.
    Plain,
    /// The preset switch: which ends are closed.
    Preset(BayPreset),
    /// The closure of an end, keeping the thicknesses the end already has (a new bay's where it had none).
    Closure(BaySide, ClosureKind),
    /// The hardware of an end.
    Hardware(BaySide, Hardware),
}

impl BayEdit {
    /// The label of the undo step.
    pub fn undo_label(self) -> &'static str {
        match self {
            BayEdit::Make => "Make avionics bay",
            BayEdit::Plain => "Make plain coupler",
            BayEdit::Preset(_) => "Set bay ends",
            BayEdit::Closure(..) => "Set bay closure",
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
            BayEdit::Preset(preset) => bay = preset.apply(bay, bore),
            BayEdit::Closure(side, kind) => {
                let old = bay.end(side).closure;
                let plug = if old.is_closed() { old.plug() } else { DEFAULT_PLUG };
                bay.end_mut(side).closure = match kind {
                    ClosureKind::Open => Closure::Open,
                    ClosureKind::Flat => Closure::Flat { thickness: plug },
                    ClosureKind::Stepped => Closure::Stepped { plug, cap: if old.cap() > 0.0 { old.cap() } else { DEFAULT_CAP } },
                };
            }
            BayEdit::Hardware(side, hardware) => bay.end_mut(side).hardware = hardware,
            BayEdit::Make | BayEdit::Plain => unreachable!("handled above"),
        }
        r.set_bay(id, bay)
    }
}

/// The part a bay coupler sits in when that is a short switch band (a body tube no longer than it is wide), the one whose length the
/// `Band length` field edits.
pub fn band_of(rocket: &Rocket, id: PartId) -> Option<PartId> {
    let parent = rocket.internal(id)?.parent;
    let part = rocket.part(parent)?;
    matches!(part.kind, PartKind::BodyTube { length, diameter } if length <= diameter).then_some(parent)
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
    for side in [BaySide::Fore, BaySide::Aft] {
        let fore = side == BaySide::Fore;
        let end = bay.end(side);
        rows.push(head(if fore { "FORE END" } else { "AFT END" }));
        let closures = [(ClosureKind::Open, "Open"), (ClosureKind::Flat, "Flat"), (ClosureKind::Stepped, "Stepped")];
        rows.push(labeled("Closure", segmented_fill(&closures, ClosureKind::of(end.closure), move |kind| edit(BayEdit::Closure(side, kind)))));
        let (plug_dim, cap_dim) = if fore { (Dim::BayForeThickness, Dim::BayForeCap) } else { (Dim::BayAftThickness, Dim::BayAftCap) };
        match end.closure {
            Closure::Open => {}
            Closure::Flat { thickness } => rows.push(f.num("Thickness", thickness, Quantity::Length, Field::Dim(plug_dim))),
            Closure::Stepped { plug, cap } => {
                rows.push(f.num("Plug", plug, Quantity::Length, Field::Dim(plug_dim)));
                rows.push(f.num("Cap", cap, Quantity::Length, Field::Dim(cap_dim)));
            }
        }
        if end.closure.is_closed() {
            let hardware = [(Hardware::None, "None"), (Hardware::UBolt, "U-bolt"), (Hardware::Eyebolt, "Eyebolt")];
            rows.push(labeled("Hardware", segmented_fill(&hardware, end.hardware, move |h| edit(BayEdit::Hardware(side, h)))));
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
            .tooltip("Drop the bay settings: the closures, hardware and rods go")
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
            .tooltip("Closures, hardware and rods at its ends, as the parts bin's bay")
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
