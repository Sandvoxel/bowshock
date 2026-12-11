//! What ties the 3D replay to the screen: the flights it shows, its keys, its clock, its rope and cloth bakes and the shared crosshair.

use std::sync::Arc;
use std::time::Instant;

use iced::{keyboard, Task};

use bowshock_app_core::flight::FlightId;
use bowshock_app_core::{Action, Ctx};
use bowshock_model::PlotX;
use bowshock_ui::widgets::plot::SeriesColor;

use super::flight::Flight;
use super::{replay, ropesim, CentreView, Message, Shown, State};

impl State {
    /// While the 3D view shows: keeps the replay's mesh and rig in step with the document, lands the rig on the site's terrain,
    /// frames flights not shown yet and brings the rope and cloth frames to the time shown.
    pub(super) fn sync_replay(&mut self, ctx: &Ctx) {
        if self.view == CentreView::ThreeD {
            self.replay.sync_mesh(ctx.doc.rocket(), ctx.doc.revision());
            self.replay.set_ground(self.replay_terrain(ctx));
            let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
            self.replay.refit_if_new(&flights, reference);
            self.replay.refresh(&flights, reference);
        }
    }

    /// Starts the background work the screen lacks (after every message): map tiles, terrain and, in the 3D view, the rope and
    /// cloth bake of each shown flight lacking one for its current rig, each on a worker thread.
    pub fn refresh(&mut self, ctx: &Ctx) -> Task<Action<Message>> {
        let maps = self.fetch_maps(ctx);
        if self.view != CentreView::ThreeD {
            return maps;
        }
        let (flights, _) = replayed(&self.flights, &self.shown, self.primary());
        let requests = self.replay.bake_requests(&flights);
        let bakes = requests.into_iter().map(|(key, rig, result)| {
            bowshock_app_core::worker::perform(
                move || ropesim::RigSim::bake(&rig, &result),
                move |baked| Action::Own(Message::Replay(replay::ReplayMsg::Baked(key, baked.map(Arc::new)))),
            )
        });
        Task::batch(bakes.chain([maps]))
    }

    /// A paused replay follows the plots' crosshair while the plots are against time.
    pub(super) fn replay_follows_crosshair(&mut self) {
        // Only while the replay shows: a cursor left on the plots earlier must not set the time the 3D view opens at.
        let time_x = self.layout.x == PlotX::Time && self.layout.x_key.is_none();
        if self.view != CentreView::ThreeD {
            return;
        }
        if let (false, true, Some(t)) = (self.replay.playing, time_x, self.plot.hover_x()) {
            self.replay.set_time(t);
        }
    }

    /// The 3D replay's keys, while it shows: Space plays or pauses, ←/→ step 0.1 s (1 s with Shift), Page Up/Down jump to the
    /// previous/next event, Home/End go to the launch/the end.
    pub(super) fn replay_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Option<replay::ReplayMsg> {
        use keyboard::key::Named;
        use replay::ReplayMsg;
        if self.view != CentreView::ThreeD || modifiers.command() || modifiers.alt() || modifiers.control() {
            return None;
        }
        let step = if modifiers.shift() { 1.0 } else { 0.1 };
        let keyboard::Key::Named(named) = key else { return None };
        Some(match named {
            Named::Space => ReplayMsg::Play(!self.replay.playing),
            Named::ArrowLeft => ReplayMsg::Step(-step),
            Named::ArrowRight => ReplayMsg::Step(step),
            Named::PageUp => ReplayMsg::Event(false),
            Named::PageDown => ReplayMsg::Event(true),
            Named::Home => ReplayMsg::Seek(0.0),
            Named::End => ReplayMsg::Seek(f64::MAX),
            _ => return None,
        })
    }

    /// Advances animations (called on frame ticks while [`animating`](Self::animating)): the replay's playback, which carries
    /// the plots' crosshair and the map's marker with it.
    pub fn tick(&mut self, now: Instant) {
        if self.view != CentreView::ThreeD {
            return;
        }
        let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
        if let Some(t) = self.replay.tick(now, &flights, reference) {
            self.plot.set_hover(Some(t));
        }
    }

    /// Whether the screen needs frame ticks: while the replay plays.
    pub fn animating(&self) -> bool {
        self.view == CentreView::ThreeD && self.replay.playing
    }
}

/// The flights the 3D replay shows and the index of the one its camera follows: comparing, every ticked flight with a run in slot
/// order (the reference followed), else the selected flight (`primary`) when it has run.
pub(super) fn replayed<'a>(flights: &'a [Flight], shown: &Shown, primary: FlightId) -> (Vec<replay::ShownFlight<'a>>, usize) {
    let of = |f: &'a Flight| {
        let run = f.run.as_ref()?;
        Some(replay::ShownFlight { name: &f.name, color: SeriesColor::Series(f.slot.unwrap_or(1)), result: &run.result })
    };
    let find = |id: FlightId| flights.iter().find(|f| f.id == id);
    if !shown.compare {
        let flight = find(primary).or(flights.first());
        return (flight.and_then(of).into_iter().collect(), 0);
    }
    let mut out = Vec::with_capacity(shown.ids.len());
    let mut reference = 0;
    for (i, id) in shown.ids.iter().enumerate() {
        let Some(flight) = find(*id).and_then(of) else { continue };
        if i == shown.reference {
            reference = out.len();
        }
        out.push(flight);
    }
    (out, reference)
}
