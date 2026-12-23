//! Model-rocket motor thrust curves (SI: m, kg, s, N): RASP/RSE parsing, a searchable [`MotorDb`] with the bundled ThrustCurve.org catalogue
//! (snapshot text in `data/motors`, credit with [`thrustcurve::CREDIT`]), the [`MotorFile`] container, [`raw`] text I/O and the [`thrustcurve`] API client.

mod db;
mod motor;
mod rasp;
pub mod raw;
mod rse;
pub mod search;
mod store;
pub mod thrustcurve;

pub use db::{same_motor_base_name, same_motor_name, CatalogueInfo, MotorDb, MotorError};
pub use motor::{impulse_to, Motor, Offer, ThrustCurveInfo, CERTIFIED_SCALE_LIMIT, DELIVERED_IMPULSE_BIAS, FILE_ID_PREFIX, THRUSTCURVE_ID_PREFIX};
pub use rasp::{parse_eng, ParseError};
pub use rse::{parse_rse, RseError, PLUGGED_DELAY};
pub use store::{
    cache_path, load_cached, now_utc, save_cached, today, MotorFile, StoreError, CACHE_EXTENSION, MOTOR_FILE_MAGIC, MOTOR_FILE_VERSION, THRUSTCURVE_ATTRIBUTION,
};
