use std::{borrow::Cow, fmt, fmt::Write, str::FromStr};

use schemars::{json_schema, JsonSchema, Schema, SchemaGenerator};
use serde::{de::Error as _, Deserialize, Deserializer, Serialize, Serializer};
use time::{macros::utc_datetime, UtcDateTime};

mod parse;

const FIRST_SECOND: i64 = utc_datetime!(-262143-01-01 0:00).unix_timestamp();
const LAST_SECOND: i64 = utc_datetime!(+262142-12-31 23:59:59).unix_timestamp();
const NANOS_PER_SECOND: u32 = 1_000_000_000;

/// A UTC instant in the range of the existing ReasonBraid wire timestamps.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct UtcTimestamp {
    unix_second: i64,
    nanosecond: u32,
}

impl UtcTimestamp {
    /// Sample the system's UTC wall clock.
    pub fn now() -> Self {
        let utc = UtcDateTime::now();
        Self::from_unix_parts(utc.unix_timestamp(), utc.nanosecond())
            .expect("system clock is outside the ReasonBraid timestamp range")
    }

    /// Construct a timestamp from Unix seconds and the nonnegative fraction.
    /// A leap second uses 1,000,000,000 through 1,999,999,999 nanoseconds
    /// in the preceding minute's last second.
    pub fn from_unix_parts(unix_second: i64, nanosecond: u32) -> Option<Self> {
        if !(FIRST_SECOND..=LAST_SECOND).contains(&unix_second)
            || nanosecond >= 2 * NANOS_PER_SECOND
            || (nanosecond >= NANOS_PER_SECOND && unix_second.rem_euclid(60) != 59)
        {
            return None;
        }
        Some(Self {
            unix_second,
            nanosecond,
        })
    }

    /// Format UTC with a `+00:00` suffix and the existing 0, 3, 6, or 9
    /// fractional digits. Extended years retain their explicit sign.
    pub fn to_rfc3339(self) -> String {
        self.format_utc("+00:00")
    }

    fn format_utc(self, suffix: &str) -> String {
        let utc = UtcDateTime::from_unix_timestamp(self.unix_second)
            .expect("UtcTimestamp constructor checks the calendar range");
        let leap = u8::from(self.nanosecond >= NANOS_PER_SECOND);
        let second = utc.second() + leap;
        let nanosecond = self.nanosecond % NANOS_PER_SECOND;
        let mut wire = format!(
            "{}T{:02}:{:02}:{second:02}",
            utc.date(),
            utc.hour(),
            utc.minute()
        );
        if nanosecond != 0 {
            let (fraction, width) = if nanosecond.is_multiple_of(1_000_000) {
                (nanosecond / 1_000_000, 3)
            } else if nanosecond.is_multiple_of(1_000) {
                (nanosecond / 1_000, 6)
            } else {
                (nanosecond, 9)
            };
            write!(wire, ".{fraction:0width$}").expect("writing to String is infallible");
        }
        wire.push_str(suffix);
        wire
    }
}

/// A timestamp with invalid calendar fields, UTC offset or range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidUtcTimestamp;

impl fmt::Display for InvalidUtcTimestamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid UTC timestamp")
    }
}

impl std::error::Error for InvalidUtcTimestamp {}

impl FromStr for UtcTimestamp {
    type Err = InvalidUtcTimestamp;

    fn from_str(wire: &str) -> Result<Self, Self::Err> {
        parse::utc_timestamp(wire).ok_or(InvalidUtcTimestamp)
    }
}

impl Serialize for UtcTimestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.format_utc("Z"))
    }
}

impl<'de> Deserialize<'de> for UtcTimestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}

impl JsonSchema for UtcTimestamp {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "DateTime".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"type": "string", "format": "date-time"})
    }
}

/// Use the new wire codec at fields that still expose the previous Rust type.
pub(crate) mod chrono_fields {
    use super::*;
    use chrono::{DateTime, Utc};
    use serde::ser::Error as _;

    pub(crate) fn serialize<S: Serializer>(
        date: &DateTime<Utc>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        UtcTimestamp::from_unix_parts(date.timestamp(), date.timestamp_subsec_nanos())
            .ok_or_else(|| S::Error::custom(InvalidUtcTimestamp))?
            .serialize(serializer)
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<DateTime<Utc>, D::Error> {
        let timestamp = UtcTimestamp::deserialize(deserializer)?;
        DateTime::from_timestamp(timestamp.unix_second, timestamp.nanosecond)
            .ok_or_else(|| D::Error::custom(InvalidUtcTimestamp))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{DateTime, Utc};

    #[test]
    fn utc_timestamp_output_matches_the_previous_clock() {
        let leap_second = utc_datetime!(2016-12-31 23:59:59).unix_timestamp();
        let cases = [
            (FIRST_SECOND - 1, 0),
            (FIRST_SECOND, 0),
            (utc_datetime!(-1-01-01 0:00).unix_timestamp(), 0),
            (-1, 1_000_000_001),
            (0, 1_000_000_000),
            (0, 0),
            (0, 1),
            (0, 1_000),
            (0, 1_000_000),
            (leap_second, 999_999_999),
            (leap_second, 1_001_000_000),
            (leap_second, 2_000_000_000),
            (LAST_SECOND, 999_999_999),
            (LAST_SECOND, 1_999_999_999),
            (LAST_SECOND + 1, 0),
        ];
        for (seconds, nanos) in cases {
            assert_eq!(
                UtcTimestamp::from_unix_parts(seconds, nanos).map(UtcTimestamp::to_rfc3339),
                DateTime::<Utc>::from_timestamp(seconds, nanos).map(|date| date.to_rfc3339()),
                "{seconds}s {nanos}ns"
            );
        }

        let last = UtcTimestamp::from_unix_parts(leap_second, 999_999_999).unwrap();
        let during = UtcTimestamp::from_unix_parts(leap_second, 1_000_000_000).unwrap();
        let next = UtcTimestamp::from_unix_parts(leap_second + 1, 0).unwrap();
        assert!(last < during && during < next);
    }

    #[test]
    fn utc_timestamp_input_and_schema_match_the_previous_wire() {
        use serde_json::json;

        let cases = [
            json!("2026-12-04T10:30:00Z"),
            json!("2026-12-04T11:30:00.1+01:00"),
            json!(" 2026-12- 4 11: 30:00.123456789987 +01 00 "),
            json!("2026-12-04t10:30:00z"),
            json!("2026-12-4T10:30:0 utc"),
            json!("2026-12-04T10:30:00-0000"),
            json!("2026-12-04T10:30:00−01:30"),
            json!("+262142-12-31T23:59:59.999999999Z"),
            json!("-262143-01-01T00:00:00Z"),
            json!("+262142-12-31T23:59:60.999999999Z"),
            json!("+262142-12-31T23:59:59-00:01"),
            json!("-262143-01-01T00:00:00+00:01"),
            json!("2016-12-31T18:59:60.000001-05:00"),
            json!("2017-01-01T00:30:60+00:30"),
            json!("-0001-01-01T00:00:00+00:30"),
            json!("2026-02-29T10:30:00Z"),
            json!("2026-12-04T10:30:61Z"),
            json!("2026-12-04T24:00:00Z"),
            json!("2026-12-04T10:30:00+24:00"),
            json!("2026-12-04T10:30:00-00:60"),
            json!("2026-12-04T10:30:00. Z"),
            json!("2026-12-04T10:30:00"),
            json!("2026-12-04T10:30:00Zextra"),
            json!(null),
            json!(42),
        ];
        for wire in cases {
            let original = serde_json::from_value::<DateTime<Utc>>(wire.clone())
                .ok()
                .map(|timestamp| json!(timestamp));
            let current = serde_json::from_value::<UtcTimestamp>(wire.clone())
                .ok()
                .map(|timestamp| json!(timestamp));
            assert_eq!(current, original, "{wire}");
        }

        assert_eq!(
            json!(schemars::schema_for!(UtcTimestamp)),
            json!(schemars::schema_for!(DateTime<Utc>))
        );
        let reservation = json!(schemars::schema_for!(crate::MailboxReservationParts));
        for field in ["issued_at", "expires_at"] {
            assert_eq!(
                reservation["properties"][field],
                json!({"type": "string", "format": "date-time"})
            );
        }
    }
}
