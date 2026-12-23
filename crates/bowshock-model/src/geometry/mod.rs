//! Airframe geometry: axial parts (nose, tube, transition) and radial parts (fins, lugs, rail buttons, pods).

mod axial;
mod fin;
mod pod_body;
mod radial;

pub(crate) use axial::{nose_radius, stack_stations};
pub use axial::{NoseShape, Part, PartKind, Shoulder};
pub use fin::{FilletShape, FinPlanform, FinSection, FinTab, TipToTipCloth, TipToTipLayup, TipToTipWeave};
pub use pod_body::PodBody;
#[cfg(test)]
pub(crate) use radial::polygon_area_centroid;
pub(crate) use radial::sees_edge_radius;
pub(crate) use radial::MAX_COUNT;
pub use radial::{Anchor, RadialKind, RadialPart};
