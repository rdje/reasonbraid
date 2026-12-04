// SPDX-License-Identifier: Apache-2.0

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use time::{OffsetDateTime, UtcDateTime, format_description::well_known::Rfc3339};

/// Keep the SDK's existing fraction widths of 0, 3, 6, or 9 digits.
pub(crate) fn format_utc(timestamp: UtcDateTime, suffix: &str) -> String {
    let seconds = format!(
        "{}T{:02}:{:02}:{:02}",
        timestamp.date(),
        timestamp.hour(),
        timestamp.minute(),
        timestamp.second()
    );
    let nanoseconds = timestamp.nanosecond();
    if nanoseconds == 0 {
        return format!("{seconds}{suffix}");
    }
    let (fraction, width) = if nanoseconds % 1_000_000 == 0 {
        (nanoseconds / 1_000_000, 3)
    } else if nanoseconds % 1_000 == 0 {
        (nanoseconds / 1_000, 6)
    } else {
        (nanoseconds, 9)
    };
    format!("{seconds}.{fraction:0width$}{suffix}")
}

pub(crate) fn serialize<S: Serializer>(
    timestamp: &Option<UtcDateTime>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    timestamp
        .map(|date| format_utc(date, "Z"))
        .serialize(serializer)
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<UtcDateTime>, D::Error> {
    Option::<String>::deserialize(deserializer)?
        .map(|wire| {
            // Time's RFC 3339 reader consumes one arbitrary separator byte.
            if !matches!(wire.as_bytes().get(10), Some(b'T' | b't' | b' ')) {
                return Err(D::Error::custom("invalid date and time separator"));
            }
            let date = OffsetDateTime::parse(&wire, &Rfc3339).map_err(D::Error::custom)?;
            date.checked_to_utc()
                .ok_or_else(|| D::Error::custom("timestamp is outside the UTC range"))
        })
        .transpose()
}
