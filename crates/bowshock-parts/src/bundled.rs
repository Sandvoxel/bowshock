//! The catalog compiled into the binary: `data/parts` packed by `build.rs` into `$OUT_DIR/parts.bin`.

use crate::catalog::Catalog;
use crate::store;
use std::sync::LazyLock;

/// The snapshot as compiled in: the [`store`] container `build.rs` packs from the raw catalog.
static BUNDLED_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/parts.bin"));

static BUNDLED: LazyLock<Catalog> = LazyLock::new(|| store::from_bytes(BUNDLED_BYTES).unwrap_or_else(|e| panic!("the bundled parts catalog is invalid: {e}")));

impl Catalog {
    /// The catalog compiled into the binary, decoded once per process.
    ///
    /// # Panics
    /// Never in practice: the bundled file is checked by the crate's tests.
    pub fn bundled() -> &'static Catalog {
        &BUNDLED
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_catalog_decodes() {
        let catalog = Catalog::bundled();
        assert!(catalog.parts.len() > 1000);
        assert!(!catalog.generated.is_empty());
    }
}
