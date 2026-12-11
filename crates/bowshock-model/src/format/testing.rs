//! Helpers for tests that inspect or edit a document as CBOR.

use ciborium::Value;

use super::body::to_cbor;
use super::{write_container, FormatError, FORMAT, MAGIC};
use crate::meta::Meta;
use crate::rocket::Rocket;

/// The uncompressed CBOR of `rocket` as lossy text: field names and strings are readable, so tests can check what a document
/// does (not) mention.
pub(crate) fn cbor_text(rocket: &Rocket) -> String {
    let mut cbor = Vec::new();
    ciborium::into_writer(rocket, &mut cbor).unwrap();
    String::from_utf8_lossy(&cbor).into_owned()
}

/// `rocket` as a loose CBOR value tree, for tests that edit a document the way an older or hand-edited file differs.
pub(crate) fn to_value(rocket: &Rocket) -> Value {
    Value::serialized(rocket).unwrap()
}

/// Loads a (possibly edited) value tree as if it were a file.
pub(crate) fn from_value(value: &Value) -> Result<Rocket, FormatError> {
    let body = Value::Map(vec![(Value::Text("rocket".to_string()), value.clone())]);
    Rocket::from_bytes(&write_container(MAGIC, FORMAT, &Meta::default(), None, &to_cbor(&body)))
}

/// The map entry `key` of a CBOR map value, for tests that edit a document value.
pub(crate) fn entry<'a>(map: &'a mut Value, key: &str) -> Option<&'a mut Value> {
    map.as_map_mut()?.iter_mut().find(|(k, _)| k.as_text() == Some(key)).map(|(_, v)| v)
}
