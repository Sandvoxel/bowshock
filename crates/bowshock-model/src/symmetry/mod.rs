//! Symmetry groups: a radial part is `count` linked copies around its parent, held as one [`crate::RadialPart`]; a copy may override single fields,
//! leave the group (detach, split) or rejoin it. Everything reads a copy's values through [`crate::RadialPart::effective`], never the group's own.

mod copies;
mod field;
mod instance;
#[cfg(test)]
mod tests;

pub use copies::Winner;
pub use field::{FieldOverride, RadialField};
pub use instance::{instance_letter, InstanceParams};
