use bowshock_parts::store::{self, MAGIC, VERSION};
use bowshock_parts::{Catalog, CatalogError};

const JSON: &[u8] = include_bytes!("fixtures/mini_catalog.json");
const BIN: &[u8] = include_bytes!("fixtures/mini_catalog.bin");

#[test]
fn fixture_parses() {
    assert_eq!(Catalog::from_json(JSON).unwrap().parts.len(), 30);
}

#[test]
fn round_trip_is_equal() {
    let catalog = Catalog::from_json(JSON).unwrap();
    assert_eq!(store::from_bytes(&store::to_bytes(&catalog)).unwrap(), catalog);
}

#[test]
fn committed_bin_matches_json() {
    assert_eq!(store::from_bytes(BIN).unwrap(), Catalog::from_json(JSON).unwrap());
}

#[test]
fn wrong_magic() {
    let mut bytes = BIN.to_vec();
    bytes[0] = b'X';
    assert_eq!(store::from_bytes(&bytes), Err(CatalogError::Magic));
    assert_eq!(store::from_bytes(b"BS"), Err(CatalogError::Magic));
}

#[test]
fn wrong_version() {
    let mut bytes = MAGIC.to_vec();
    bytes.extend_from_slice(&(VERSION + 1).to_le_bytes());
    assert_eq!(store::from_bytes(&bytes), Err(CatalogError::Version(VERSION + 1)));
}

#[test]
fn truncated_is_decode_error() {
    assert!(matches!(store::from_bytes(&BIN[..BIN.len() / 2]), Err(CatalogError::Decode(_))));
}

#[test]
fn write_read_file() {
    let catalog = Catalog::from_json(JSON).unwrap();
    let path = std::env::temp_dir().join(format!("bowshock-parts-store-{}.bin", std::process::id()));
    store::write(&path, &catalog).unwrap();
    assert_eq!(store::read(&path).unwrap(), catalog);
    std::fs::remove_file(&path).unwrap();
}
