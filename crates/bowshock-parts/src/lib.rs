//! Rocket parts sourcing for Bowshock: work backwards from a design to a parts list (catalog, fit, plans, orders, inventory).
//! SI throughout, prices in US dollars; `split_catalog` and `pack_parts` regenerate the bundled `data/parts` catalog.

pub mod apply;
mod bundled;
pub mod carry;
pub mod catalog;
pub mod cutting;
pub mod descent;
pub mod dxf;
pub mod fit;
pub mod inventory;
pub mod outline;
pub mod plan;
pub mod raw;
pub mod require;
pub mod search;
pub mod sheet;
pub mod split;
pub mod store;
#[cfg(feature = "server")]
pub mod update;

pub use bowshock_model::{Choice, Method};
pub use carry::{carried_product, carry_products, product_copy};
pub use catalog::{vendor_name, Catalog, CatalogError, CatalogPart, Category, Confidence, Dims};

/// The sourcing choice of every part that has one, by part id (stored in the document, see [`bowshock_model::Rocket`]).
pub type Choices = std::collections::BTreeMap<bowshock_model::PartId, Choice>;
