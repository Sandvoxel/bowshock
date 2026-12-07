//! The quick look: what the rocket does with each candidate motor, flown in the background at summary fidelity
//! ([`bowshock_sim::simulate_summary`]: no samples, no dropped stages, a few milliseconds a motor).
//!
//! A [`Batch`] is everything a worker thread needs (a copy of the rocket with the picks made so far, the few motors the rest of
//! the configuration flies, the launch conditions and the candidates), so nothing is borrowed across threads and typing never
//! waits. Every flight is **ballistic**: the candidate is flown plugged (no ejection charge), so its apogee is what the motor can
//! reach and does not depend on the delay chosen for it; the *optimum delay* comes from the same flight (apogee minus burnout).
//!
//! Answers are kept in a [`Cache`] keyed by [`Key`]: the document revision, the mount, the motor and what the other stages hold,
//! so a rocket that changed (another revision) or other picks above or below never reuse a stale number, and reopening the chooser
//! on an unchanged rocket shows every number at once.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use bowshock_model::{PartId, Rocket};
use bowshock_motors::{Motor, MotorDb};
use bowshock_sim::from_model::{self, Phase};
use bowshock_sim::{simulate_summary, Launch};

/// Most answers the cache keeps (a catalogue of a thousand motors fits a few times over).
const CACHE_LIMIT: usize = 4000;

/// What one answer is for: the document revision, the mount, the motor (its database id) and a digest of the picks of the other
/// mounts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Key {
    /// [`Document::revision`](bowshock_app_core::document::Document::revision) the rocket was at.
    pub revision: u64,
    /// The motor mount the candidate flew in.
    pub mount: PartId,
    /// The candidate's [`Motor::id`].
    pub motor: String,
    /// A digest of the other mounts' picks (see [`digest`]).
    pub others: u64,
}

/// A digest of `picks` (mount, motor id and delay of the other mounts), order-independent.
pub fn digest<'a>(picks: impl IntoIterator<Item = (PartId, &'a str, f64)>) -> u64 {
    let mut picks: Vec<(PartId, &str, u64)> = picks.into_iter().map(|(mount, id, delay)| (mount, id, delay.to_bits())).collect();
    picks.sort_unstable();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    picks.hash(&mut hasher);
    hasher.finish()
}

/// What the rocket does with one motor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quick {
    /// Apogee above the pad, m.
    pub apogee: f64,
    /// Fastest the rocket flies before apogee, m/s.
    pub max_velocity: f64,
    /// Speed at rail exit, m/s; 0 when the rocket never leaves the rail.
    pub rail_exit: f64,
    /// Static margin at rail exit, calibers.
    pub stability: f64,
    /// Burnout to apogee, s: the ejection delay that fires at the top.
    pub optimum_delay: f64,
}

/// One candidate to fly.
#[derive(Debug, Clone)]
pub struct Job {
    /// What the answer is filed under.
    pub key: Key,
    /// The motor to fly in the mount.
    pub motor: Motor,
}

/// The work of one worker thread: [`Job`]s flown in turn on copies of one rocket.
#[derive(Debug, Clone)]
pub struct Batch {
    /// The rocket with the picks of the other mounts applied.
    pub rocket: Rocket,
    /// The mount each candidate goes into.
    pub mount: PartId,
    /// The motors the rest of the configuration flies.
    pub others: MotorDb,
    /// The launch conditions.
    pub launch: Launch,
    /// The candidates.
    pub jobs: Vec<Job>,
}

impl Batch {
    /// The keys of the jobs (what to file as unavailable when the worker dies).
    pub fn keys(&self) -> Vec<Key> {
        self.jobs.iter().map(|j| j.key.clone()).collect()
    }
}

/// Flies every job of `batch`: `None` for a candidate the rocket cannot fly with.
pub fn fly(batch: Batch) -> Vec<(Key, Option<Quick>)> {
    let Batch { rocket, mount, others, launch, jobs } = batch;
    let config = rocket.active_config_id();
    jobs.into_iter()
        .map(|Job { key, motor }| {
            let mut flown = rocket.clone();
            let placed =
                flown.set_motor(config, mount, Some(from_model::motor_ref(&motor))).is_ok() && flown.set_motor_delay(config, mount, f64::INFINITY).is_ok();
            let quick = placed
                .then(|| {
                    let mut db = others.clone();
                    db.upsert(motor);
                    from_model::sim_input(&flown, &db, Phase::Full, launch.clone()).ok()
                })
                .flatten()
                .filter(|input| input.vehicle.stages.iter().any(|s| s.motor.is_some()))
                .map(|input| {
                    let s = simulate_summary(&input);
                    Quick {
                        apogee: s.apogee,
                        max_velocity: s.max_velocity,
                        rail_exit: s.rail_exit_velocity,
                        stability: s.stability_off_rail_cal,
                        optimum_delay: if s.time_to_apogee > 0.0 { s.optimum_delay } else { f64::NAN },
                    }
                })
                .filter(|q| q.apogee.is_finite() && q.stability.is_finite());
            (key, quick)
        })
        .collect()
}

/// The answers so far and the ones still being flown.
#[derive(Debug, Default)]
pub struct Cache {
    done: HashMap<Key, Option<Quick>>,
    pending: HashSet<Key>,
}

impl Cache {
    /// The answer for `key`: `None` while it is unknown, `Some(None)` for a motor the rocket cannot fly with.
    pub fn get(&self, key: &Key) -> Option<Option<Quick>> {
        self.done.get(key).copied()
    }

    /// Whether `key` is known or on its way.
    pub fn knows(&self, key: &Key) -> bool {
        self.done.contains_key(key) || self.pending.contains(key)
    }

    /// Whether anything is being flown.
    pub fn busy(&self) -> bool {
        !self.pending.is_empty()
    }

    /// How many flights are on their way.
    pub fn pending(&self) -> usize {
        self.pending.len()
    }

    /// Notes that `keys` are being flown.
    pub fn start(&mut self, keys: impl IntoIterator<Item = Key>) {
        self.pending.extend(keys);
    }

    /// Files the answers.
    pub fn store(&mut self, answers: impl IntoIterator<Item = (Key, Option<Quick>)>) {
        if self.done.len() > CACHE_LIMIT {
            self.done.clear();
        }
        for (key, answer) in answers {
            self.pending.remove(&key);
            self.done.insert(key, answer);
        }
    }

    /// Drops the answers about motor `id` (its curve was replaced by a download).
    pub fn forget(&mut self, id: &str) {
        self.done.retain(|k, _| k.motor != id);
    }

    /// Forgets what was on its way (the chooser was closed: those answers will be dropped on arrival).
    pub fn abandon(&mut self) {
        self.pending.clear();
    }
}
