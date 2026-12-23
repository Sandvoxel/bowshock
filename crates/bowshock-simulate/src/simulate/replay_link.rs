//! What ties the 3D replay to the screen: the flights it shows, its keys, its clock, its rope and cloth bakes and the shared crosshair.

use std::sync::Arc;
use std::time::Instant;

use iced::{keyboard, Task};

use bowshock_app_core::flight::FlightId;
use bowshock_app_core::{Action, Ctx};
use bowshock_sim::Sample;
use bowshock_ui::widgets::plot::SeriesColor;

use super::flight::Flight;
use super::{plots, replay, ropesim, CentreView, Message, Shown, State};

impl State {
    pub(super) fn replay_problem(&self, ctx: &Ctx) -> Option<&'static str> {
        let mut runs = self.shown_runs();
        let first = runs.next()?;
        let revision = self.revision(ctx);
        let ground = &first.terrain;
        for run in std::iter::once(first).chain(runs) {
            if run.vehicle_revision != revision {
                return Some("The rocket changed since these flights ran. Run them again to replay.");
            }
            if &run.terrain != ground {
                return Some("These flights ran over different terrain. Compare matching runs or replay one flight.");
            }
        }
        None
    }

    /// While the 3D view shows: keeps the replay's mesh and rig in step with the document, lands the rig on the site's terrain,
    /// frames flights not shown yet and brings the rope and cloth frames to the time shown.
    pub(super) fn sync_replay(&mut self, ctx: &Ctx) {
        if self.view != CentreView::ThreeD {
            return;
        }
        if self.shown.ids.is_empty() || self.replay_problem(ctx).is_some() {
            self.replay.pause();
            return;
        }
        self.replay.sync_mesh(ctx.doc.rocket(), self.revision(ctx));
        self.replay.set_ground(self.replay_terrain());
        let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
        self.replay.refit_if_new(&flights, reference);
        self.replay.refresh(&flights, reference);
    }

    /// Starts the background work the screen lacks (after every message): map tiles, terrain and, in the 3D view, the rope and
    /// cloth bake of each shown flight lacking one for its current rig, each on a worker thread.
    pub fn refresh(&mut self, ctx: &Ctx) -> Task<Action<Message>> {
        // A flight takes milliseconds, so a result the rocket or its conditions have outdated is flown again, never shown old.
        // A recorded flight with no run yet is flown too: the correction from past flights needs what the model says of it.
        let due = |f: &Flight| f.run.is_none() && f.measured.is_some() || f.is_stale(self.stamp(ctx, &f.spec));
        let stale: Vec<_> = self.flights.iter().filter(|f| !f.running && f.error.is_none() && due(f)).map(|f| f.id).collect();
        let reruns: Vec<_> = stale.into_iter().map(|id| self.launch(id, ctx)).collect();
        let maps = Task::batch(reruns.into_iter().chain([self.fetch_maps(ctx)]));
        if self.view != CentreView::ThreeD || self.replay_problem(ctx).is_some() {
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

    fn cursor_samples(&self, branch: Option<(u64, usize)>) -> &[Sample] {
        let Some(run) = self.reference_flight().and_then(|f| f.run.as_ref()) else { return &[] };
        let branch = branch.filter(|&(ticket, _)| ticket == run.ticket).map(|(_, i)| i);
        replay::path_of(&run.result, branch)
    }

    pub(super) fn project_cursor(&mut self) {
        let x = self.cursor_time.and_then(|t| plots::plot_x_at(self.cursor_samples(self.cursor_branch), &self.layout, self.units, t));
        self.plot.set_hover(x);
    }

    pub(super) fn set_cursor_time(&mut self, time: Option<f64>, branch: Option<usize>) {
        self.cursor_time = time.filter(|t| t.is_finite());
        self.cursor_branch = branch.and_then(|i| self.reference_flight()?.run.as_ref().map(|r| (r.ticket, i)));
        self.project_cursor();
    }

    pub(super) fn plot_hover(&mut self, x: Option<f64>) {
        self.plot.set_hover(x);
        self.cursor_time = self.plot.hover_x().and_then(|x| plots::flight_time_at(self.cursor_samples(None), &self.layout, self.units, x));
        self.cursor_branch = None;
    }

    pub(super) fn seek_cursor(&mut self, t: f64, branch: Option<usize>, ctx: &Ctx) {
        self.set_cursor_time(Some(t), branch);
        if matches!(self.view, CentreView::Table | CentreView::ThreeD) && !self.replay.playing && self.replay_problem(ctx).is_none() {
            self.replay.set_time(t);
        }
    }

    fn project_replay_time(&mut self, t: f64) {
        let branch = self.reference_flight().and_then(|f| self.replay.followed_branch(&f.run.as_ref()?.result));
        self.set_cursor_time(Some(t), branch);
    }

    pub(super) fn update_replay(&mut self, message: replay::ReplayMsg, ctx: &Ctx) {
        if self.replay_problem(ctx).is_some() {
            if matches!(message, replay::ReplayMsg::Baked(..)) {
                self.replay.update(message, &[], 0);
            }
            return;
        }
        let (flights, reference) = replayed(&self.flights, &self.shown, self.primary());
        if let Some(t) = self.replay.update(message, &flights, reference) {
            self.project_replay_time(t);
        }
    }

    /// The 3D replay's keys, while it shows: Space plays or pauses, ←/→ step 0.1 s (1 s with Shift), Page Up/Down jump to the
    /// previous/next event, Home/End go to the launch/the end.
    pub(super) fn replay_key(&self, key: &keyboard::Key, modifiers: keyboard::Modifiers, ctx: &Ctx) -> Option<replay::ReplayMsg> {
        use keyboard::key::Named;
        use replay::ReplayMsg;
        if self.view != CentreView::ThreeD
            || self.shown.ids.is_empty()
            || self.replay_problem(ctx).is_some()
            || modifiers.command()
            || modifiers.alt()
            || modifiers.control()
        {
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
            self.project_replay_time(t);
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
