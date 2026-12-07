//! The binary catalog container: the bundled snapshot (`data/parts/parts.bin`), cached downloads and server files.
//!
//! | bytes  | content |
//! |--------|---------|
//! | 0..8   | the magic `BSPARTS\0` ([`MAGIC`]) |
//! | 8..10  | the format version, `u16` little-endian ([`VERSION`]) |
//! | 10..   | the [`Catalog`] as CBOR, compressed as a raw deflate stream |

use crate::catalog::{Catalog, CatalogError};
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::LazyLock;

/// The first eight bytes of every catalog file.
pub const MAGIC: &[u8; 8] = b"BSPARTS\0";
/// The version [`to_bytes`] writes and [`from_bytes`] reads.
pub const VERSION: u16 = 1;

const HEADER_LEN: usize = MAGIC.len() + 2;
/// The most a load will inflate (a guard against a decompression bomb).
const MAX_INFLATED: u64 = 512 << 20;

/// The snapshot as compiled in, written by the `parts_catalog` generator.
static BUNDLED_BYTES: &[u8] = include_bytes!("../../../data/parts/parts.bin");

static BUNDLED: LazyLock<Catalog> = LazyLock::new(|| from_bytes(BUNDLED_BYTES).unwrap_or_else(|e| panic!("the bundled parts catalog is invalid: {e}")));

impl Catalog {
    /// The catalog compiled into the binary, decoded once per process.
    ///
    /// # Panics
    /// Never in practice: the bundled file is checked by the crate's tests.
    pub fn bundled() -> &'static Catalog {
        &BUNDLED
    }
}

/// Encodes `catalog` (see the module docs for the layout).
pub fn to_bytes(catalog: &Catalog) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_LEN + 1024);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    let mut encoder = DeflateEncoder::new(out, Compression::best());
    ciborium::into_writer(catalog, &mut encoder).expect("writing CBOR into memory cannot fail");
    encoder.finish().expect("deflating into memory cannot fail")
}

/// Decodes a catalog written by [`to_bytes`]: a wrong magic, an unknown version and a damaged stream are distinct errors.
pub fn from_bytes(bytes: &[u8]) -> Result<Catalog, CatalogError> {
    if bytes.len() < HEADER_LEN || &bytes[..MAGIC.len()] != MAGIC {
        return Err(CatalogError::Magic);
    }
    let version = u16::from_le_bytes([bytes[8], bytes[9]]);
    if version != VERSION {
        return Err(CatalogError::Version(version));
    }
    let mut cbor = Vec::new();
    DeflateDecoder::new(&bytes[HEADER_LEN..]).take(MAX_INFLATED).read_to_end(&mut cbor).map_err(|e| CatalogError::Decode(e.to_string()))?;
    ciborium::from_reader(cbor.as_slice()).map_err(|e| CatalogError::Decode(e.to_string()))
}

/// Reads a catalog file.
pub fn read(path: impl AsRef<Path>) -> Result<Catalog, CatalogError> {
    from_bytes(&std::fs::read(path).map_err(|e| CatalogError::Io(e.to_string()))?)
}

/// Writes `catalog` to `path` (atomically, see [`write_atomic`]).
pub fn write(path: impl AsRef<Path>, catalog: &Catalog) -> Result<(), CatalogError> {
    write_atomic(path, &to_bytes(catalog))
}

/// Writes `bytes` to `path` through a temporary sibling (`<path>.tmp`) and a rename, so a reader never sees half a file.
/// Creates the parent directory if needed.
pub fn write_atomic(path: impl AsRef<Path>, bytes: &[u8]) -> Result<(), CatalogError> {
    let io = |e: std::io::Error| CatalogError::Io(e.to_string());
    let path = path.as_ref();
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    {
        let mut file = std::fs::File::create(&tmp).map_err(io)?;
        file.write_all(bytes).map_err(io)?;
        file.sync_all().map_err(io)?;
    }
    std::fs::rename(&tmp, path).map_err(io)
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
