//! Bridge from the rocket document and motor database to the simulation inputs, the static balance and the health list.

use std::fmt;

mod balance;
mod geometry;
mod motors;
mod recovery;
mod stage_motor;
mod vehicle;
mod warnings;

pub use balance::{balance, Balance};
pub use geometry::fin_set_sources;
pub use motors::{find_motor, find_motor_index, motor_copy, motor_from_copy, motor_ref};
pub use recovery::{descent, recovery};
pub use vehicle::{sim_input, vehicle};
pub use warnings::{warnings, warnings_with, Check, Level, Limits, Target, Warning, COUPLER_DEPTH, FIT_TOL, MIN_THRUST_TO_WEIGHT};

/// Which part of the stack flies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Phase {
    /// The whole rocket from the pad.
    #[default]
    Full,
    /// Only the stack from model stage `k` upward (`Stage::index`, from 1) flies, as if lit on the pad. `UpperFrom(1)` (and
    /// `UpperFrom(0)`) is the same as [`Phase::Full`].
    UpperFrom(usize),
}

impl Phase {
    /// The first model stage index (from 1) that flies.
    pub fn first_stage(self) -> usize {
        match self {
            Phase::Full => 1,
            Phase::UpperFrom(k) => k.max(1),
        }
    }
}

/// Why the model could not be turned into a simulation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BridgeError {
    /// The rocket has no airframe parts.
    EmptyRocket,
    /// The phase names a stage the rocket does not have (its index from 1).
    NoSuchStage(usize),
    /// The active configuration names a motor that is not in the database (its designation).
    UnknownMotor(String),
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BridgeError::EmptyRocket => f.write_str("the rocket has no parts"),
            BridgeError::NoSuchStage(n) => write!(f, "the rocket has no stage {n}"),
            BridgeError::UnknownMotor(d) => write!(f, "motor {d} is not in the motor database"),
        }
    }
}

impl std::error::Error for BridgeError {}
