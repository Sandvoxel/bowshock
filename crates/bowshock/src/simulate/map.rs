//! The Map view of the Simulate screen: the ground track at full size (every flight on show, the bodies they release, the
//! dispersion ellipses, the wind and the field) over the site's satellite imagery when it has a location, the Run dispersion
//! button, the study's caption and the imagery's credit.

use iced::widget::{column, container, row, text, Space};
use iced::{Element, Fill, Widget};

use super::flight::{Flight, DISPERSION_RUNS};
use super::{Message, State};
use crate::app::Ctx;
use crate::theme::{self, MONO};
use crate::tokens::{SPACE_2, SPACE_3, TEXT_BODY, TEXT_LABEL};
use crate::units::{self, Quantity};
use crate::widgets::button::{button as push, Weight};
use crate::widgets::chip::{chip, Severity};
use crate::widgets::ground_track::GroundTrackView;
use crate::widgets::spinner::spinner;

/// How much of the satellite imagery the map shows: the photograph under a light scrim, under a heavy one, or not at all. A
/// session setting; the Map view's button steps through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Backdrop {
    /// The imagery under a light scrim.
    #[default]
    On,
    /// The imagery mostly hidden, for the busiest ground.
    Dim,
    /// No imagery: the plain ground.
    Off,
}

impl Backdrop {
    /// The next setting in the cycle On, Dim, Off.
    fn next(self) -> Self {
        match self {
            Backdrop::On => Backdrop::Dim,
            Backdrop::Dim => Backdrop::Off,
            Backdrop::Off => Backdrop::On,
        }
    }

    /// The opacity of the ground colour laid over the imagery, `None` when there is no imagery.
    fn scrim(self) -> Option<f32> {
        match self {
            Backdrop::On => Some(0.5),
            Backdrop::Dim => Some(0.8),
            Backdrop::Off => None,
        }
    }

    /// The setting's name, as the button shows it.
    fn label(self) -> &'static str {
        match self {
            Backdrop::On => "Imagery: On",
            Backdrop::Dim => "Imagery: Dim",
            Backdrop::Off => "Imagery: Off",
        }
    }
}

/// The whole view: the dispersion button, the map filling the centre, then the study's caption, the imagery's credit and the
/// comparison's legend.
pub(super) fn view<'a>(state: &'a State, ctx: &'a Ctx) -> Element<'a, Message> {
    // The study varies the flight the map shows: the button appears with its first run, and turns into a spinner and
    // `Running dispersion…` until the study lands.
    let mut head: Vec<Element<'a, Message>> = vec![Space::new().width(Fill).boxed()];
    if state.imagery.is_on() {
        let tip = "Step the satellite imagery under the map: on, dimmed, off";
        head.push(push(state.backdrop.label(), Weight::Ghost).tooltip(tip).on_press(Message::Backdrop(state.backdrop.next())).into());
    }
    let flight = state.map_flight();
    match flight {
        Some(f) if f.dispersing => {
            head.push(spinner(14.0));
            head.push(push("Running dispersion…", Weight::Ghost).disabled("Dispersion is running").into());
        }
        Some(f) => {
            let tip = format!("Fly {} {DISPERSION_RUNS} times with wind, launch angle and thrust varied", f.name);
            head.push(push("Run dispersion", Weight::Ghost).tooltip(tip).on_press(Message::Disperse).into());
        }
        None => {}
    }
    let mut map = GroundTrackView::new(&state.shown.ground, state.plot.hover_x());
    if let Some(scrim) = state.backdrop.scrim().filter(|_| state.imagery.is_on()) {
        map = map.imagery(state.imagery.map_tiles(), state.imagery.map_region(), scrim);
    }
    let ground = map.element().map(Message::Ground);
    let mut body: Vec<Element<'a, Message>> = vec![
        container(row(head).spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_3]).boxed(),
        container(ground).width(Fill).height(Fill).padding([0.0, SPACE_3]).boxed(),
    ];
    if let Some(caption) = flight.and_then(|f| dispersion_caption(state, ctx, f)) {
        body.push(container(caption).padding([0.0, SPACE_3]).boxed());
    }
    if let Some(note) = state.imagery_note(None) {
        let note = text(note).size(TEXT_LABEL).style(theme::faint).width(Fill).align_x(iced::alignment::Horizontal::Right);
        body.push(container(note).padding([0.0, SPACE_3]).boxed());
    }
    body.extend(state.compare_legend());
    container(column(body).spacing(SPACE_2)).padding([SPACE_2, 0.0]).width(Fill).height(Fill).boxed()
}

/// `Windy · 100 runs`, `95 % land in 281 × 132 m` and whether they stay in the field, for the selected flight's current study.
fn dispersion_caption<'a>(state: &'a State, ctx: &'a Ctx, flight: &'a Flight) -> Option<Element<'a, Message>> {
    let study = flight.dispersion_of_run()?;
    let track = state.shown.ids.iter().position(|id| *id == flight.id).and_then(|i| state.shown.ground.tracks.get(i))?;
    let ellipse = track.ellipse?;
    let size = |semi: f64| units::num_scaled(2.0 * semi, Quantity::Altitude, ctx.units, 0).0;
    let unit = Quantity::Altitude.unit_for(ctx.units).symbol;
    let (n, outside) = (study.landings.len(), study.outside(study.spec.field_radius));
    let verdict: Element<'a, Message> = if outside == 0 {
        chip(Severity::Ok, "all in field").into()
    } else {
        chip(Severity::Warn, format!("{:.0} % outside", 100.0 * outside as f64 / n as f64)).into()
    };
    let mut lines = column![
        text(format!("{} · {n} runs", flight.name)).size(TEXT_BODY).style(theme::muted),
        text(format!("95 % land in {} × {} {unit}", size(ellipse.semi_major), size(ellipse.semi_minor))).font(MONO).size(TEXT_LABEL).style(theme::faint),
    ]
    .spacing(2);
    // The dropped stages and the bodies released under recovery have their own ellipses.
    let at = state.shown.ids.iter().position(|id| *id == flight.id)?;
    for body in state.shown.ground.tracks.iter().filter(|t| t.dropped.as_ref().is_some_and(|d| d.of == at)) {
        if let (Some(e), Some(d)) = (body.ellipse, &body.dropped) {
            let line: Element<'a, Message> =
                text(format!("{}: {} × {} {unit}", d.name, size(e.semi_major), size(e.semi_minor))).font(MONO).size(TEXT_LABEL).style(theme::faint).boxed();
            lines = lines.push(line);
        }
    }
    Some(row![lines, Space::new().width(Fill), verdict].align_y(iced::Center).boxed())
}
