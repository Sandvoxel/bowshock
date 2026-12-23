use std::fmt;

use serde::{Deserialize, Serialize};

use crate::material::sees_custom_finish;

/// A file format version. `major` breaks older readers (migrate older majors in `Rocket::from_file`, one golden file per major);
/// `minor` is additive (a `#[serde(default)]` field), raising `Rocket::requires` only if an older reader would misread it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FormatVersion {
    /// Breaking revision.
    pub major: u16,
    /// Additive revision.
    pub minor: u16,
}

impl fmt::Display for FormatVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// The version this build writes and the newest it reads: 1.1 added `Finish::Custom` and `MotorCopy::listed_impulse`, 1.2 `MotorCluster`, 1.3 `Rocket::parked`, 1.4 `RadialPart::edge_radius`
/// (see [`required_by`] and `Rocket::requires`). `tests/data/v1_0_example.bowshock` is the golden file of major 1.
pub const FORMAT: FormatVersion = FormatVersion { major: 1, minor: 4 };

/// The version every document needs at least: a document that uses none of the additions in [`FORMAT`].
pub const FORMAT_BASE: FormatVersion = FormatVersion { major: 1, minor: 0 };

/// The version a reader needs for `document`: [`FORMAT_BASE`], raised to the minor of each addition it uses.
/// Found by serialising it and watching what it contains, so nothing hides in a nested definition.
pub(crate) fn required_by<T: Serialize>(document: &T) -> FormatVersion {
    let ((((), custom_finish), cluster), edge_radius) = crate::geometry::sees_edge_radius(|| {
        crate::cluster::sees_cluster(|| {
            sees_custom_finish(|| {
                ciborium::into_writer(document, std::io::sink()).expect("documents always serialise");
            })
        })
    });
    let mut needs = FORMAT_BASE;
    if custom_finish {
        // 1.1: `Finish::Custom`.
        needs = needs.max(FormatVersion { major: 1, minor: 1 });
    }
    if cluster {
        // 1.2: `MotorCluster`.
        needs = needs.max(FormatVersion { major: 1, minor: 2 });
    }
    if edge_radius {
        // 1.4: `RadialPart::edge_radius`, which an older reader would fly sharp.
        needs = needs.max(FormatVersion { major: 1, minor: 4 });
    }
    needs
}
