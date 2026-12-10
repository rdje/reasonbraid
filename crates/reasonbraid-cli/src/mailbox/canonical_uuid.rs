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

pub(super) mod optional {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use uuid::Uuid;

    #[derive(Deserialize, Serialize)]
    struct Canonical(#[serde(with = "super")] Uuid);

    pub(crate) fn serialize<S: Serializer>(
        value: &Option<Uuid>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.map(Canonical).serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Uuid>, D::Error> {
        Option::<Canonical>::deserialize(deserializer).map(|id| id.map(|id| id.0))
    }
}
