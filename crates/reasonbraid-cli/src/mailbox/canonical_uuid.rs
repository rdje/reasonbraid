//! Encode a UUID as canonical text in private mailbox records.

use serde::{de::Error, Deserialize, Deserializer, Serializer};
use uuid::Uuid;

pub(super) fn serialize<S: Serializer>(value: &Uuid, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_str(value)
}

pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Uuid, D::Error> {
    let value = String::deserialize(deserializer)?;
    let id = Uuid::parse_str(&value).map_err(D::Error::custom)?;
    if id.to_string() != value {
        return Err(D::Error::custom("Expected a canonical UUID."));
    }
    Ok(id)
}
