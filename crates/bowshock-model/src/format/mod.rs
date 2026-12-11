//! The `.bowshock` file: a [`Rocket`] in a small binary container; an assembly (`.bowasm`) uses it with its own magic.

mod body;
mod container;
mod document;
mod error;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;
mod version;

pub(crate) use body::{body_with_materials, read_body};
pub use container::{peek, read_container, write_container, Container, Peek, MAGIC};
pub use document::Opened;
pub use error::FormatError;
pub(crate) use version::required_by;
pub use version::{FormatVersion, FORMAT, FORMAT_BASE};

#[cfg(test)]
pub(crate) use testing::{cbor_text, entry, from_value, to_value};
