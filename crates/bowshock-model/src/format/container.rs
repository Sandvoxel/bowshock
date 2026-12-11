use std::io::{Read, Write};

use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use flate2::Compression;

use super::body::to_cbor;
use super::{FormatError, FormatVersion, FORMAT};
use crate::meta::Meta;

/// The first eight bytes of every `.bowshock` file.
pub const MAGIC: &[u8; 8] = b"BOWSHOCK";

/// Bytes before the metadata.
pub(super) const HEADER_LEN: usize = 24;

/// The largest metadata block a load accepts.
const MAX_META_BYTES: u32 = 1 << 20;

/// The largest thumbnail a load accepts.
const MAX_THUMBNAIL_BYTES: u32 = 4 << 20;

/// The largest document a load will inflate (a guard against a decompression bomb).
const MAX_DOCUMENT_BYTES: u64 = 1 << 30;

/// A read container: its versions, metadata, thumbnail and the inflated body CBOR.
#[derive(Clone, Debug)]
pub struct Container {
    /// The version that wrote it.
    pub version: FormatVersion,
    /// The least version that reads it.
    pub requires: FormatVersion,
    /// Its metadata.
    pub meta: Meta,
    /// Its PNG thumbnail.
    pub thumbnail: Option<Vec<u8>>,
    /// The body, inflated CBOR.
    pub body: Vec<u8>,
}

/// Writes `magic`, versions, `meta`, the optional PNG `thumbnail`, then `body_cbor` deflated; byte layout in
/// `docs/file-format.md`. Metadata and thumbnail sit at fixed offsets so [`peek`] can read them without inflating.
pub fn write_container(magic: &[u8; 8], requires: FormatVersion, meta: &Meta, thumbnail: Option<&[u8]>, body_cbor: &[u8]) -> Vec<u8> {
    write_raw(magic, FORMAT, requires, &to_cbor(meta), thumbnail, body_cbor)
}

pub(super) fn write_raw(magic: &[u8; 8], version: FormatVersion, requires: FormatVersion, meta: &[u8], thumbnail: Option<&[u8]>, body_cbor: &[u8]) -> Vec<u8> {
    let thumbnail = thumbnail.unwrap_or_default();
    let mut out = Vec::with_capacity(HEADER_LEN + meta.len() + thumbnail.len() + body_cbor.len() / 4);
    out.extend_from_slice(magic);
    for n in [version.major, version.minor, requires.major, requires.minor] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    out.extend_from_slice(&(meta.len() as u32).to_le_bytes());
    out.extend_from_slice(&(thumbnail.len() as u32).to_le_bytes());
    out.extend_from_slice(meta);
    out.extend_from_slice(thumbnail);
    let mut deflate = DeflateEncoder::new(out, Compression::best());
    deflate.write_all(body_cbor).expect("writing to a Vec cannot fail");
    deflate.finish().expect("writing to a Vec cannot fail")
}

/// A header read without the body: versions, metadata, thumbnail and the still-compressed body.
struct Header<'a> {
    version: FormatVersion,
    requires: FormatVersion,
    meta: Meta,
    thumbnail: Option<Vec<u8>>,
    body: &'a [u8],
}

fn read_header<'a>(bytes: &'a [u8], magic: &[u8; 8]) -> Result<Header<'a>, FormatError> {
    if bytes.len() < 10 || &bytes[..8] != magic {
        return Err(FormatError::NotBowshock);
    }
    let u16_at = |i: usize| u16::from_le_bytes([bytes[i], bytes[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
    let major = u16_at(8);
    let corrupt = |why: &str| Err(FormatError::Corrupt(why.to_string()));
    if major == 0 {
        return corrupt("format version 0");
    }
    if bytes.len() < HEADER_LEN {
        return corrupt("the header is cut short");
    }
    let version = FormatVersion { major, minor: u16_at(10) };
    let requires = FormatVersion { major: u16_at(12), minor: u16_at(14) };
    let (meta_len, thumb_len) = (u32_at(16), u32_at(20));
    if meta_len > MAX_META_BYTES {
        return corrupt("the metadata is implausibly large");
    }
    if thumb_len > MAX_THUMBNAIL_BYTES {
        return corrupt("the thumbnail is implausibly large");
    }
    let meta_end = HEADER_LEN + meta_len as usize;
    let thumb_end = meta_end + thumb_len as usize;
    if thumb_end > bytes.len() {
        return corrupt("the metadata or thumbnail runs past the end of the file");
    }
    let meta: Meta = ciborium::from_reader(&bytes[HEADER_LEN..meta_end]).map_err(|e| FormatError::Corrupt(format!("metadata: {e}")))?;
    let thumbnail = (thumb_len > 0).then(|| bytes[meta_end..thumb_end].to_vec());
    Ok(Header { version, requires, meta, thumbnail, body: &bytes[thumb_end..] })
}

/// Reads a container with `magic` (layout: [`write_container`]) and inflates its body.
/// Fails with `NotBowshock` (other magic), `Corrupt` (damaged header, metadata or stream) or `NeedsNewer` (the file requires a newer reader).
pub fn read_container(bytes: &[u8], magic: &[u8; 8]) -> Result<Container, FormatError> {
    let h = read_header(bytes, magic)?;
    if h.requires > FORMAT {
        return Err(FormatError::NeedsNewer { requires: h.requires, written_with: h.meta.written_with });
    }
    let mut body = Vec::new();
    let mut inflate = DeflateDecoder::new(h.body).take(MAX_DOCUMENT_BYTES + 1);
    inflate.read_to_end(&mut body).map_err(|e| FormatError::Corrupt(e.to_string()))?;
    if body.len() as u64 > MAX_DOCUMENT_BYTES {
        return Err(FormatError::Corrupt("the document is implausibly large".to_string()));
    }
    Ok(Container { version: h.version, requires: h.requires, meta: h.meta, thumbnail: h.thumbnail, body })
}

/// What a file says about itself, read without inflating the document ([`peek`]).
#[derive(Clone, Debug)]
pub struct Peek {
    /// An assembly file (`.bowasm`) rather than a rocket.
    pub assembly: bool,
    /// The version that wrote it.
    pub version: FormatVersion,
    /// The least version that reads it.
    pub requires: FormatVersion,
    /// Its metadata.
    pub meta: Meta,
    /// Its PNG thumbnail.
    pub thumbnail: Option<Vec<u8>>,
}

/// The metadata and thumbnail of a rocket or assembly file without reading the document (for file browsers), even if it needs a newer reader.
/// Fails with `NotBowshock` (neither magic) or `Corrupt` (damaged header or metadata).
pub fn peek(bytes: &[u8]) -> Result<Peek, FormatError> {
    let assembly = bytes.starts_with(crate::assembly::ASSEMBLY_MAGIC);
    let h = read_header(bytes, if assembly { crate::assembly::ASSEMBLY_MAGIC } else { MAGIC })?;
    Ok(Peek { assembly, version: h.version, requires: h.requires, meta: h.meta, thumbnail: h.thumbnail })
}
