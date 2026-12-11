use std::fmt;

use ciborium::Value;
use serde::de::DeserializeOwned;
use serde::Serialize;

use super::{Container, FormatError};
use crate::material::{collect_used, register_carried, MaterialCopy};

/// `value` as CBOR.
pub(super) fn to_cbor<T: Serialize + ?Sized>(value: &T) -> Vec<u8> {
    let mut cbor = Vec::new();
    // Every value is a plain number, string or enum and the sink is a Vec; serialising cannot fail.
    ciborium::into_writer(value, &mut cbor).expect("documents always serialise");
    cbor
}

/// The body map `{key: value, "materials": [...]}` of `value`, with a copy of every material it uses.
pub(crate) fn body_with_materials<T: Serialize>(key: &str, value: &T) -> Vec<u8> {
    let (value, materials) = collect_used(|| Value::serialized(value).expect("documents always serialise"));
    let materials = Value::serialized(&materials).expect("materials always serialise");
    to_cbor(&Value::Map(vec![(Value::Text(key.to_string()), value), (Value::Text("materials".to_string()), materials)]))
}

/// Reads a body: the map of [`body_with_materials`], whose carried materials
/// are registered before `T` is read.
pub(crate) fn read_body<T: DeserializeOwned>(c: &Container, key: &str) -> Result<T, FormatError> {
    let corrupt = |e: &dyn fmt::Display| FormatError::Corrupt(e.to_string());
    let body: Value = ciborium::from_reader(c.body.as_slice()).map_err(|e| corrupt(&e))?;
    let Value::Map(entries) = body else {
        return Err(FormatError::Corrupt("the body is not a map".to_string()));
    };
    let get = |k: &str| entries.iter().find(|(name, _)| name.as_text() == Some(k)).map(|(_, v)| v);
    if let Some(materials) = get("materials") {
        let materials: Vec<MaterialCopy> = materials.deserialized().map_err(|e| corrupt(&e))?;
        materials.iter().for_each(register_carried);
    }
    get(key).ok_or_else(|| FormatError::Corrupt(format!("the body has no `{key}`")))?.deserialized().map_err(|e| corrupt(&e))
}
