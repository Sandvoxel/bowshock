//! The rope and cloth simulations of the shown flights: which ones the replay has, needs and is waiting for, and their frames at the time shown.

use std::sync::Arc;

use bowshock_sim::FlightResult;

use super::rigged::{spread, spread_frame};
use super::{Replay, ShownFlight};
use crate::simulate::rig::Rig;
use crate::simulate::ropesim::{Baked, Cursor, SimFrame};

/// Which rig simulation a flight needs: its result (by identity: the bake holds the result, so the address is not reused while
/// the key is in use), the document revision the rig comes from and the ground it lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BakeKey {
    /// `Arc::as_ptr` of the result.
    result: usize,
    /// The document revision of the rig.
    revision: u64,
    /// The rig's ground (`Ground::id`).
    ground: u64,
}

/// A flight's rope and cloth simulation and its playback.
#[derive(Debug)]
pub(super) struct Bake {
    /// What it simulates.
    pub(super) key: BakeKey,
    /// The simulation.
    pub(super) baked: Arc<Baked>,
    /// The live state played through.
    cursor: Cursor,
    /// The time (s) `life` and `drawn` show.
    time: Option<f64>,
    /// The frame at that time, life size: what following frames.
    pub(super) life: Option<SimFrame>,
    /// The frame at that time at the display scale it holds: what is drawn.
    pub(super) drawn: Option<(f32, SimFrame)>,
}

impl Bake {
    /// A bake of `baked` for `key`, not yet played to any time.
    pub(super) fn new(key: BakeKey, baked: Arc<Baked>) -> Self {
        Bake { key, baked, cursor: Cursor::default(), time: None, life: None, drawn: None }
    }
}

impl Replay {
    /// The key of `result`'s rope and cloth simulation for the current rig; `None` before the rig is built.
    pub(super) fn key_of(&self, result: &Arc<FlightResult>) -> Option<BakeKey> {
        Some(BakeKey { result: Arc::as_ptr(result) as usize, revision: self.mesh_rev?, ground: self.rig.ground.id() })
    }

    /// `result`'s rope and cloth simulation for the current rig, if it is baked.
    pub(super) fn bake_of(&self, result: &Arc<FlightResult>) -> Option<&Bake> {
        let key = self.key_of(result)?;
        self.bakes.iter().find(|b| b.key == key)
    }

    /// The bakes the shown flights need and lack, marked as on their way: key, rig and flight. Stale bakes are dropped; empty when nothing is missing, so
    /// calling it after every message starts each bake once.
    pub fn bake_requests(&mut self, flights: &[ShownFlight]) -> Vec<(BakeKey, Rig, Arc<FlightResult>)> {
        let wanted: Vec<(BakeKey, &Arc<FlightResult>)> = flights.iter().filter_map(|f| Some((self.key_of(f.result)?, f.result))).collect();
        self.bakes.retain(|b| wanted.iter().any(|(k, _)| *k == b.key));
        let mut requests = Vec::new();
        for (key, result) in wanted {
            if self.bakes.iter().any(|b| b.key == key) || self.baking.contains(&key) {
                continue;
            }
            self.baking.push(key);
            requests.push((key, self.rig.clone(), Arc::clone(result)));
        }
        requests
    }

    /// Brings the shown flights' simulation frames to the time shown, life size (what following frames) and at the display scale (what is drawn): stepped
    /// on while playing, from the snapshot before `t` when paused. Cheap when nothing moved; call after any change of time, camera or flights.
    pub fn refresh(&mut self, flights: &[ShownFlight], reference: usize) {
        let shown: Vec<(BakeKey, &Arc<FlightResult>)> = flights.iter().filter_map(|f| Some((self.key_of(f.result)?, f.result))).collect();
        let keys: Vec<BakeKey> = shown.iter().map(|(k, _)| *k).collect();
        let (t, playing) = (self.t, self.playing);
        let frame = |b: &mut Bake, scale: f64| if playing { b.cursor.advance_to(&b.baked, t, scale) } else { b.baked.frame_at(t, scale) };
        for b in self.bakes.iter_mut().filter(|b| keys.contains(&b.key)) {
            if b.time != Some(t) {
                b.life = Some(frame(b, 1.0));
                b.drawn = None;
                b.time = Some(t);
            }
        }
        let (_, _, scale) = self.cameras(flights, reference);
        for b in self.bakes.iter_mut() {
            let Some(&(_, result)) = shown.iter().find(|(k, _)| *k == b.key) else { continue };
            let Some(life) = &b.life else { continue };
            if b.drawn.as_ref().is_none_or(|(s, _)| *s != scale) {
                let mut drawn = if scale == 1.0 { life.clone() } else { frame(b, f64::from(scale)) };
                spread_frame(&mut drawn, &spread(result, t, f64::from(scale)));
                b.drawn = Some((scale, drawn));
            }
        }
    }
}
