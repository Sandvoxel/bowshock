//! The Map view of the Simulate screen: the ground track at full size (every flight on show, the bodies they release, the wind arrow
//! and the field ring) over the site's satellite imagery when it has a location, and the link to Analyze's dispersion study. The
//! track carries no text the conditions already hold (the wind, the field radius), names a landing on hover and keeps one scale.

use iced::widget::{column, container, row, text, Space};
use iced::{Element, Fill, Widget};

use super::{Message, State};
use bowshock_app_core::Ctx;
use bowshock_ui::theme;
use bowshock_ui::tokens::{SPACE_2, SPACE_3, TEXT_LABEL};
use bowshock_ui::widgets::button::{button as push, Weight};
use bowshock_ui::widgets::ground_track::GroundTrackView;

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

/// The whole view: the imagery and dispersion buttons, the map filling the centre, then the imagery's credit.
pub fn view<'a>(state: &'a State, _ctx: &'a Ctx) -> Element<'a, Message> {
    let mut head: Vec<Element<'a, Message>> = vec![Space::new().width(Fill).boxed()];
    if state.imagery.is_on() {
        let tip = "Step the satellite imagery under the map: on, dimmed, off";
        head.push(push(state.backdrop.label(), Weight::Ghost).tooltip(tip).on_press(Message::Backdrop(state.backdrop.next())).into());
    }
    // The landing scatter is Analyze's study of the whole rocket, not of one flight: the map only links to it.
    let tip = "Fly the rocket many times with the wind, launch angle and thrust varied, and see where the landings scatter";
    head.push(push("Dispersion in Analyze →", Weight::Ghost).tooltip(tip).on_press(Message::OpenDispersion).into());
    let mut map = GroundTrackView::new(&state.shown.ground, state.plot.hover_x())
        .wind_note(false)
        .field_note(false)
        .ring_labels(false)
        .scale_bar(true)
        .names_on_hover(true);
    if let Some(scrim) = state.backdrop.scrim().filter(|_| state.imagery.is_on()) {
        map = map.imagery(state.imagery.map_tiles(), state.imagery.map_region(), scrim);
    }
    let ground = map.element().map(Message::Ground);
    let mut body: Vec<Element<'a, Message>> = vec![
        container(row(head).spacing(SPACE_2).align_y(iced::Center)).padding([0.0, SPACE_3]).boxed(),
        container(ground).width(Fill).height(Fill).padding([0.0, SPACE_3]).boxed(),
    ];
    if let Some(note) = state.imagery_note(None) {
        let note = text(note).size(TEXT_LABEL).style(theme::faint).width(Fill).align_x(iced::alignment::Horizontal::Right);
        body.push(container(note).padding([0.0, SPACE_3]).boxed());
    }
    container(column(body).spacing(SPACE_2)).padding([SPACE_2, 0.0]).width(Fill).height(Fill).boxed()
}
