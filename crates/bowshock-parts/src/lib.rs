//! Rocket parts sourcing for Bowshock: work backwards from a design to a parts list.
//!
//! * [`catalog`]: one product row ([`CatalogPart`]) of the parts catalog and the whole [`Catalog`]; [`Catalog::bundled`] is the
//!   snapshot compiled into the binary.
//! * [`store`]: the binary catalog container (`BSPARTS`). [`update`] (feature `server`) pulls newer snapshots from a
//!   user-run server.
//! * [`require`]: what each design part needs ([`require::Need`]; a bulkhead is a ring need where it has a hole, else a bulkhead
//!   need, followed by its cap (a second disc need) and its hardware; an avionics bay reads as its components: its coupler tube,
//!   closure discs (bulkhead needs under [`bowshock_model::bay_closure_id`]), rods and hardware (under
//!   [`bowshock_model::bay_fitting_id`]), and the switch band it sits in); [`fit`]: which products meet it, ranked; [`descent`]:
//!   descent rates for recovery devices; [`apply`]: write a product's dimensions into the design.
//! * [`cutting`]: cut plans for tube stock; [`sheet`]: sheet layouts for flat parts; [`dxf`]: DXF export for cutting services.
//! * [`plan`]: the order (lines, totals per vendor, shipping) and the cheapest suggestion; [`inventory`]: parts the user owns.
//!
//! All lengths are metres, masses kilograms, prices US dollars.
//!
//! # Data source
//!
//! The catalog is built by the catalog pipeline (vendor store dumps → per-vendor parsers → `catalog.json`, see its
//! `SCHEMA.md`); `data/parts/parts.bin` (the `bowshock-data` submodule) is that `catalog.json` in the binary container.
//!
//! # Regenerating the bundled catalog
//!
//! ```text
//! cargo run -p bowshock-parts --bin parts_catalog -- <catalog.json> data/parts/parts.bin
//! ```

pub mod apply;
pub mod catalog;
pub mod cutting;
pub mod descent;
pub mod dxf;
pub mod fit;
pub mod inventory;
pub mod plan;
pub mod require;
pub mod sheet;
pub mod store;
#[cfg(feature = "server")]
pub mod update;

pub use bowshock_model::{Choice, Method};
pub use catalog::{vendor_name, Catalog, CatalogError, CatalogPart, Category, Confidence, Dims};

/// The sourcing choice of every part that has one, by part id (stored in the document, see [`bowshock_model::Rocket`]).
pub type Choices = std::collections::BTreeMap<bowshock_model::PartId, Choice>;
