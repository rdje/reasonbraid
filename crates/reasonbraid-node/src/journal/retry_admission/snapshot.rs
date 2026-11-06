//! Compare the delivered descriptor without treating an annotation as a clock proof.
use chrono::{DateTime, Utc};
use serde_json::{Map, Value};
use sqlx::{sqlite::SqliteRow, Row};

use super::super::{CommandInput, JournalError};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Snapshot {
    pub authz_ref: Option<String>,
    pub policy_digest: Option<String>,
    pub decided_at: Option<String>,
    pub revocation_epoch: Option<i64>,
    pub authorization: Value,
}

impl Snapshot {
    fn authorization(payload: &Value) -> Value {
        let mut selected = Map::new();
        for key in ["allow_possible_duplicate", "reservation"] {
            if let Some(value) = payload.get(key) {
                selected.insert(key.to_owned(), value.clone());
            }
        }
        Value::Object(selected)
    }

    pub fn input(cmd: &CommandInput<'_>) -> Self {
        Self {
            authz_ref: cmd.authz_ref.map(str::to_owned),
            policy_digest: cmd.policy_digest.map(str::to_owned),
            decided_at: cmd.decided_at.map(str::to_owned),
            revocation_epoch: cmd.revocation_epoch,
            authorization: Self::authorization(cmd.payload),
        }
    }

    pub fn effective(cmd: &CommandInput<'_>, payload: &Value) -> Self {
        let mut snapshot = Self::input(cmd);
        snapshot.authorization = Self::authorization(payload);
        snapshot
    }

    pub fn held(row: &SqliteRow, payload: &Value) -> Result<Self, JournalError> {
        Ok(Self {
            authz_ref: row.try_get("authz_ref")?,
            policy_digest: row.try_get("policy_digest")?,
            decided_at: row.try_get("decided_at")?,
            revocation_epoch: row.try_get("revocation_epoch")?,
            authorization: Self::authorization(payload),
        })
    }

    pub fn observation(row: &SqliteRow) -> Result<Self, JournalError> {
        let encoded: String = row.try_get("authorization_payload")?;
        let authorization: Value =
            serde_json::from_str(&encoded).map_err(|error| JournalError::CorruptState {
                key: "retry authorization payload",
                value: error.to_string(),
            })?;
        if !authorization.is_object() {
            return Err(JournalError::CorruptState {
                key: "retry authorization payload",
                value: "an object is required".to_owned(),
            });
        }
        Ok(Self {
            authz_ref: row.try_get("authz_ref")?,
            policy_digest: row.try_get("policy_digest")?,
            decided_at: row.try_get("decided_at")?,
            revocation_epoch: row.try_get("revocation_epoch")?,
            authorization,
        })
    }

    pub fn identity(&self) -> Option<(DateTime<Utc>, u64, &str)> {
        Some((
            DateTime::parse_from_rfc3339(self.decided_at.as_deref()?)
                .ok()?
                .with_timezone(&Utc),
            u64::try_from(self.revocation_epoch?).ok()?,
            self.policy_digest.as_deref()?,
        ))
    }

    pub fn same_facts(&self, other: &Self) -> bool {
        let same_decision = match (self.identity(), other.identity()) {
            (Some(left), Some(right)) => left == right,
            _ => {
                self.policy_digest == other.policy_digest
                    && self.decided_at == other.decided_at
                    && self.revocation_epoch == other.revocation_epoch
            }
        };
        same_decision
            && self.authz_ref == other.authz_ref
            && self.authorization == other.authorization
    }
}
