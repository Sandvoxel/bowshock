//! Rocket parts sourcing for Bowshock: work backwards from a design to a parts list.
//!
//! * [`catalog`]: one product row ([`CatalogPart`]) of the parts catalog and the whole [`Catalog`]; [`Catalog::bundled`] is the
//!   snapshot compiled into the binary.
//! * [`raw`]: the catalog as editable text (a `.jsonl` file per vendor) and how it is packed; [`store`]: the binary catalog
//!   container (`BSPARTS`). [`update`] (feature `server`) pulls newer snapshots from a user-run server.
//! * [`split`]: turns the catalog pipeline's `catalog.json` into the raw catalog and the motor catalogue's shop offers.
//! * [`require`]: what each design part needs ([`require::Need`]; a bulkhead is a ring need where it has a hole, else a bulkhead
//!   need, followed by its cap (a second disc need) and its hardware; an avionics bay reads as its components: its coupler tube,
//!   closure discs (bulkhead needs under [`bowshock_model::bay_closure_id`]), rods and hardware (under
//!   [`bowshock_model::bay_fitting_id`]), and the switch band it sits in); [`fit`]: which products meet it, ranked; [`descent`]:
//!   descent rates for recovery devices; [`apply`]: write a product's dimensions into the design.
//! * [`search`]: narrowing a product list by material (any number picked; none picked keeps everything).
//! * [`cutting`]: cut plans for tube stock; [`sheet`]: sheet layouts for flat parts; [`dxf`]: DXF export for cutting services.
//! * [`carry`]: the chosen products a document carries, so a choice still reads where the catalogue lacks the product.
//! * [`plan`]: the order (lines, totals per vendor, shipping) and the cheapest suggestion; [`inventory`]: parts the user owns.
//!
//! All lengths are metres, masses kilograms, prices US dollars.
//!
//! # Data source
//!
//! The catalog is built by the catalog pipeline (vendor store dumps → per-vendor parsers → `catalog.json`, see its
//! `SCHEMA.md`). `split_catalog` turns that file into the bundled data, `data/parts` in the `bowshock-data` submodule: a
//! `.jsonl` file per vendor ([`raw`]). `build.rs` packs it into `$OUT_DIR/parts.bin`, which [`Catalog::bundled`] embeds, so
//! editing a row is a normal rebuild.
//!
//! # Regenerating the bundled catalog
//!
//! ```text
//! cargo run -p bowshock-parts --bin split_catalog -- <catalog.json> data
//! cargo run -p bowshock-parts --bin pack_parts -- [data/parts] <out.bin>   # the packed file the build embeds, for other uses
//! ```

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
