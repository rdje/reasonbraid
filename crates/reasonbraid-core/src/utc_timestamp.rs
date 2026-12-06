use std::time::Duration;
use std::{borrow::Cow, fmt, fmt::Write, str::FromStr};

use schemars::{json_schema, JsonSchema, Schema, SchemaGenerator};
use serde::{de::Error as _, Deserialize, Deserializer, Serialize, Serializer};
use time::{macros::utc_datetime, UtcDateTime};

mod parse;

const FIRST_SECOND: i64 = utc_datetime!(-262143-01-01 0:00).unix_timestamp();
const LAST_SECOND: i64 = utc_datetime!(+262142-12-31 23:59:59).unix_timestamp();
const NANOS_PER_SECOND: u32 = 1_000_000_000;
const NANOS_PER_MILLISECOND: i128 = 1_000_000;

/// A UTC instant in the range of the existing ReasonBraid wire timestamps.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct UtcTimestamp {
    unix_second: i64,
    nanosecond: u32,
}

enum FractionPrecision {
    Automatic,
    Milliseconds,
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

    /// Decode milliseconds since the Unix epoch, including instants before it.
    pub fn from_unix_millis(millis: i64) -> Option<Self> {
        Self::from_unix_parts(
            millis.div_euclid(1_000),
            millis.rem_euclid(1_000) as u32 * 1_000_000,
        )
    }

    /// Return Unix seconds, with a leap second using the preceding second's count.
    pub fn unix_seconds(self) -> i64 {
        self.unix_second
    }

    /// Return milliseconds since the Unix epoch, rounded toward the past.
    pub fn unix_millis(self) -> i64 {
        self.unix_second * 1_000 + i64::from(self.nanosecond / 1_000_000)
    }

    /// Return the Unix count with the full fractional precision.
    /// An encoded leap second can share this count with the following second.
    pub fn unix_nanoseconds(self) -> i128 {
        i128::from(self.unix_second) * i128::from(NANOS_PER_SECOND) + i128::from(self.nanosecond)
    }

    /// Shift by whole milliseconds while preserving the original subsecond
    /// precision and calendar range. A leap second participates only when it
    /// is present in the starting instant.
    pub fn checked_add_millis(self, milliseconds: i64) -> Option<Self> {
        self.checked_add_nanoseconds(i128::from(milliseconds) * NANOS_PER_MILLISECOND)
    }

    /// Add a duration without rounding its fractional seconds.
    pub fn checked_add_duration(self, duration: Duration) -> Option<Self> {
        let duration = time::Duration::try_from(duration).ok()?;
        self.checked_add_nanoseconds(duration.whole_nanoseconds())
    }

    /// Subtract a duration without rounding its fractional seconds.
    pub fn checked_sub_duration(self, duration: Duration) -> Option<Self> {
        let duration = time::Duration::try_from(duration).ok()?;
        self.checked_add_nanoseconds(-duration.whole_nanoseconds())
    }

    /// Find the midpoint with another endpoint, rounding down to a nanosecond.
    pub fn checked_midpoint(self, other: Self) -> Option<Self> {
        self.checked_add_nanoseconds(other.signed_nanoseconds_since(self).div_euclid(2))
    }

    /// Return the signed whole milliseconds since another instant. A partial
    /// millisecond truncates toward zero.
    pub fn signed_millis_since(self, other: Self) -> i64 {
        // Even the full supported calendar span fits in i64 milliseconds.
        (self.signed_nanoseconds_since(other) / NANOS_PER_MILLISECOND) as i64
    }

    /// Return the exact duration between the two instants when this instant
    /// equals or follows the earlier one.
    pub fn checked_duration_since(self, earlier: Self) -> Option<Duration> {
        let nanoseconds = self.signed_nanoseconds_since(earlier);
        let nanos_per_second = i128::from(NANOS_PER_SECOND);
        let seconds = u64::try_from(nanoseconds.div_euclid(nanos_per_second)).ok()?;
        Some(Duration::new(
            seconds,
            nanoseconds.rem_euclid(nanos_per_second) as u32,
        ))
    }

    /// Return the exact signed duration between instants in nanoseconds.
    pub fn signed_nanoseconds_since(self, other: Self) -> i128 {
        const SECONDS_PER_DAY: i64 = 86_400;
        let mut seconds = i128::from(self.unix_second) - i128::from(other.unix_second);
        let time_of_day = self.unix_second.rem_euclid(SECONDS_PER_DAY);
        let other_time_of_day = other.unix_second.rem_euclid(SECONDS_PER_DAY);
        // The established subtraction accounts for an encoded leap second in
        // the time-of-day difference, then adds the difference between dates.
        if time_of_day > other_time_of_day && other.nanosecond >= NANOS_PER_SECOND {
            seconds += 1;
        } else if time_of_day < other_time_of_day && self.nanosecond >= NANOS_PER_SECOND {
            seconds -= 1;
        }
        seconds * i128::from(NANOS_PER_SECOND) + i128::from(self.nanosecond)
            - i128::from(other.nanosecond)
    }

    fn checked_add_nanoseconds(self, nanoseconds: i128) -> Option<Self> {
        let second = i128::from(NANOS_PER_SECOND);
        let mut fraction = i128::from(self.nanosecond).checked_add(nanoseconds)?;
        if self.nanosecond >= NANOS_PER_SECOND {
            if fraction >= 2 * second {
                // The leap second has elapsed. Remove its extra second before
                // carrying the fraction into ordinary Unix seconds.
                fraction -= second;
            } else if fraction >= second {
                return Self::from_unix_parts(self.unix_second, fraction as u32);
            }
        }
        let unix_second = i128::from(self.unix_second) + fraction.div_euclid(second);
        Self::from_unix_parts(
            i64::try_from(unix_second).ok()?,
            fraction.rem_euclid(second) as u32,
        )
    }

    /// Parse an RFC 3339 timestamp using the existing strict CLI grammar.
    pub fn parse_rfc3339(wire: &str) -> Result<Self, InvalidUtcTimestamp> {
        parse::rfc3339(wire).ok_or(InvalidUtcTimestamp)
    }

    /// Format UTC with a `+00:00` suffix and the existing 0, 3, 6, or 9
    /// fractional digits. Extended years retain their explicit sign.
    pub fn to_rfc3339(self) -> String {
        self.format_utc('T', "+00:00", FractionPrecision::Automatic)
    }

    /// Render UTC with exactly three fractional digits and a `Z` suffix.
    pub fn to_rfc3339_millis_utc(self) -> String {
        self.format_utc('T', "Z", FractionPrecision::Milliseconds)
    }

    fn format_utc(self, separator: char, suffix: &str, precision: FractionPrecision) -> String {
        let utc = UtcDateTime::from_unix_timestamp(self.unix_second)
            .expect("UtcTimestamp constructor checks the calendar range");
        let leap = u8::from(self.nanosecond >= NANOS_PER_SECOND);
        let second = utc.second() + leap;
        let nanosecond = self.nanosecond % NANOS_PER_SECOND;
        let mut wire = format!(
            "{}{separator}{:02}:{:02}:{second:02}",
            utc.date(),
            utc.hour(),
            utc.minute()
        );
        let fraction = match precision {
            FractionPrecision::Milliseconds => Some((nanosecond / 1_000_000, 3)),
            FractionPrecision::Automatic if nanosecond == 0 => None,
            FractionPrecision::Automatic if nanosecond.is_multiple_of(1_000_000) => {
                Some((nanosecond / 1_000_000, 3))
            }
            FractionPrecision::Automatic if nanosecond.is_multiple_of(1_000) => {
                Some((nanosecond / 1_000, 6))
            }
            FractionPrecision::Automatic => Some((nanosecond, 9)),
        };
        if let Some((fraction, width)) = fraction {
            write!(wire, ".{fraction:0width$}").expect("writing to String is infallible");
        }
        wire.push_str(suffix);
        wire
    }
}

impl fmt::Display for UtcTimestamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.format_utc(' ', " UTC", FractionPrecision::Automatic))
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

// Compatibility conversions for the remaining Chrono consumers during the
// workspace migration. Both types use the same second and fractional range.
impl From<chrono::DateTime<chrono::Utc>> for UtcTimestamp {
    fn from(date: chrono::DateTime<chrono::Utc>) -> Self {
        Self::from_unix_parts(date.timestamp(), date.timestamp_subsec_nanos())
            .expect("a Chrono UTC instant fits the existing wire range")
    }
}

impl From<UtcTimestamp> for chrono::DateTime<chrono::Utc> {
    fn from(timestamp: UtcTimestamp) -> Self {
        Self::from_timestamp(timestamp.unix_second, timestamp.nanosecond)
            .expect("a validated UTC timestamp fits the existing Chrono range")
    }
}

impl FromStr for UtcTimestamp {
    type Err = InvalidUtcTimestamp;

    fn from_str(wire: &str) -> Result<Self, Self::Err> {
        parse::utc_timestamp(wire).ok_or(InvalidUtcTimestamp)
    }
}

impl Serialize for UtcTimestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.format_utc('T', "Z", FractionPrecision::Automatic))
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

#[cfg(test)]
mod tests {
    use super::*;

    const LEAP_SECOND: i64 = utc_datetime!(2016-12-31 23:59:59).unix_timestamp();

    fn fixture_timestamp(seconds: i64, nanos: u32) -> UtcTimestamp {
        UtcTimestamp::from_unix_parts(seconds, nanos).expect("fixture instant in range")
    }

    fn timestamp_from_utc(date: UtcDateTime) -> Option<UtcTimestamp> {
        UtcTimestamp::from_unix_parts(date.unix_timestamp(), date.nanosecond())
    }

    // Before comparing with the checked clock, use Time's calendar arithmetic
    // on an ordinary second as a stand-in for an encoded extra leap second.
    fn shifted_fixture(seconds: i64, nanos: u32, shift: time::Duration) -> Option<UtcTimestamp> {
        let start = UtcDateTime::from_unix_timestamp(seconds)
            .unwrap()
            .replace_nanosecond(nanos % NANOS_PER_SECOND)
            .unwrap();
        let shifted = start.checked_add(shift)?;
        if nanos < NANOS_PER_SECOND {
            return timestamp_from_utc(shifted);
        }

        match shifted.unix_timestamp().cmp(&seconds) {
            std::cmp::Ordering::Less => {
                timestamp_from_utc(shifted.checked_add(time::Duration::SECOND)?)
            }
            std::cmp::Ordering::Equal => {
                UtcTimestamp::from_unix_parts(seconds, shifted.nanosecond() + NANOS_PER_SECOND)
            }
            std::cmp::Ordering::Greater => timestamp_from_utc(shifted),
        }
    }

    #[test]
    fn utc_timestamp_preserves_checked_duration_shifts() {
        let instants = [
            (FIRST_SECOND, 0),
            (-1, 999_999_999),
            (0, 0),
            (LEAP_SECOND, 999_999_999),
            (LEAP_SECOND, 1_234_567_890),
            (LEAP_SECOND, 1_999_999_999),
            (LAST_SECOND, 999_999_999),
        ];
        let durations = [
            Duration::ZERO,
            Duration::from_nanos(1),
            Duration::from_nanos(123_456_789),
            Duration::new(1, 999_999_999),
            Duration::from_secs(86_400),
            Duration::MAX,
        ];
        for (seconds, nanos) in instants {
            let at = fixture_timestamp(seconds, nanos);
            for duration in durations {
                let shift = time::Duration::try_from(duration).ok();
                assert_eq!(
                    at.checked_add_duration(duration),
                    shift.and_then(|shift| shifted_fixture(seconds, nanos, shift)),
                    "{at} plus {duration:?}"
                );
                assert_eq!(
                    at.checked_sub_duration(duration),
                    shift.and_then(|shift| shifted_fixture(seconds, nanos, -shift)),
                    "{at} minus {duration:?}"
                );
            }
        }
    }

    #[test]
    fn utc_timestamp_preserves_checked_millisecond_shifts() {
        let instants = [
            (FIRST_SECOND, 0),
            (-1, 999_999_999),
            (0, 0),
            (LEAP_SECOND, 999_999_999),
            (LEAP_SECOND, 1_000_000_000),
            (LEAP_SECOND, 1_234_567_890),
            (LEAP_SECOND, 1_999_999_999),
            (LAST_SECOND, 999_999_999),
            (LAST_SECOND, 1_999_999_999),
        ];
        let offsets = [
            i64::MIN,
            -86_400_000,
            -1_001,
            -1_000,
            -999,
            -235,
            -1,
            0,
            1,
            766,
            999,
            1_000,
            1_001,
            86_400_000,
            i64::MAX,
        ];
        for (seconds, nanos) in instants {
            let at = fixture_timestamp(seconds, nanos);
            for milliseconds in offsets {
                let shift = time::Duration::milliseconds(milliseconds);
                assert_eq!(
                    at.checked_add_millis(milliseconds),
                    shifted_fixture(seconds, nanos, shift),
                    "{at} shifted by {milliseconds}ms"
                );
            }
        }
    }

    #[test]
    fn utc_timestamp_preserves_midpoints_and_signed_elapsed_time() {
        let instants = [
            utc_datetime!(-262143-01-01 0:00),
            utc_datetime!(1969-12-31 23:59:59.998999999),
            utc_datetime!(1970-01-01 0:00),
            utc_datetime!(1970-01-01 0:00:00.000000001),
            utc_datetime!(1970-01-01 0:00:00.001),
            utc_datetime!(2016-12-31 23:59:00),
            utc_datetime!(2017-01-01 0:00),
            utc_datetime!(+262142-12-31 23:59:59.999999999),
        ];
        for ordinary_start in instants {
            let start = timestamp_from_utc(ordinary_start).unwrap();
            for ordinary_end in instants {
                let end = timestamp_from_utc(ordinary_end).unwrap();
                let elapsed = ordinary_end - ordinary_start;
                assert_eq!(
                    end.checked_duration_since(start),
                    (!elapsed.is_negative()).then_some(elapsed.unsigned_abs()),
                    "{start} to {end}"
                );
                assert_eq!(
                    end.signed_millis_since(start),
                    i64::try_from(elapsed.whole_milliseconds()).unwrap()
                );
                let average = UtcDateTime::from_unix_timestamp_nanos(
                    (ordinary_start.unix_timestamp_nanos() + ordinary_end.unix_timestamp_nanos())
                        .div_euclid(2),
                )
                .unwrap();
                assert_eq!(start.checked_midpoint(end), timestamp_from_utc(average));
            }
        }

        let earlier_leap = fixture_timestamp(LEAP_SECOND - 60, 1_000_000_000);
        let minute = fixture_timestamp(LEAP_SECOND - 59, 0);
        let leap = fixture_timestamp(LEAP_SECOND, 1_234_567_890);
        let midnight = fixture_timestamp(LEAP_SECOND + 1, 0);
        let last = fixture_timestamp(LAST_SECOND, 1_999_999_999);
        for (start, end, elapsed_nanos, midpoint) in [
            (
                earlier_leap,
                minute,
                1_000_000_000,
                fixture_timestamp(LEAP_SECOND - 60, 1_500_000_000),
            ),
            (
                minute,
                earlier_leap,
                -1_000_000_000,
                fixture_timestamp(LEAP_SECOND - 60, 500_000_000),
            ),
            (
                leap,
                midnight,
                -234_567_890,
                fixture_timestamp(LEAP_SECOND, 1_117_283_945),
            ),
            (
                midnight,
                leap,
                234_567_890,
                fixture_timestamp(LEAP_SECOND + 1, 117_283_945),
            ),
            (leap, leap, 0, leap),
            (last, last, 0, last),
        ] {
            assert_eq!(end.signed_nanoseconds_since(start), elapsed_nanos);
            assert_eq!(
                end.signed_millis_since(start),
                (elapsed_nanos / 1_000_000) as i64
            );
            assert_eq!(
                end.checked_duration_since(start),
                u64::try_from(elapsed_nanos).ok().map(Duration::from_nanos)
            );
            assert_eq!(start.checked_midpoint(end), Some(midpoint));
        }
    }

    #[test]
    fn utc_timestamp_preserves_the_established_output() {
        let cases = [
            (FIRST_SECOND - 1, 0, None),
            (FIRST_SECOND, 0, Some("-262143-01-01T00:00:00")),
            (
                utc_datetime!(-1-01-01 0:00).unix_timestamp(),
                0,
                Some("-0001-01-01T00:00:00"),
            ),
            (-1, 1_000_000_001, Some("1969-12-31T23:59:60.000000001")),
            (0, 1_000_000_000, None),
            (0, 0, Some("1970-01-01T00:00:00")),
            (0, 1, Some("1970-01-01T00:00:00.000000001")),
            (0, 1_000, Some("1970-01-01T00:00:00.000001")),
            (0, 1_000_000, Some("1970-01-01T00:00:00.001")),
            (
                LEAP_SECOND,
                999_999_999,
                Some("2016-12-31T23:59:59.999999999"),
            ),
            (LEAP_SECOND, 1_001_000_000, Some("2016-12-31T23:59:60.001")),
            (LEAP_SECOND, 2_000_000_000, None),
            (
                LAST_SECOND,
                999_999_999,
                Some("+262142-12-31T23:59:59.999999999"),
            ),
            (
                LAST_SECOND,
                1_999_999_999,
                Some("+262142-12-31T23:59:60.999999999"),
            ),
            (LAST_SECOND + 1, 0, None),
        ];
        for (seconds, nanos, expected) in cases {
            let at = UtcTimestamp::from_unix_parts(seconds, nanos);
            assert_eq!(
                at.map(UtcTimestamp::to_rfc3339),
                expected.map(|wire| format!("{wire}+00:00"))
            );
            assert_eq!(
                at.map(|at| at.to_string()),
                expected.map(|wire| format!("{} UTC", wire.replace('T', " ")))
            );
            assert_eq!(
                at.map(UtcTimestamp::unix_nanoseconds),
                expected.map(|_| i128::from(seconds) * 1_000_000_000 + i128::from(nanos))
            );
        }

        let last = fixture_timestamp(LEAP_SECOND, 999_999_999);
        let leap = fixture_timestamp(LEAP_SECOND, 1_000_000_000);
        let following = fixture_timestamp(LEAP_SECOND + 1, 0);
        assert!(last < leap && leap < following);
    }

    #[test]
    fn utc_timestamp_preserves_the_json_input_and_schema() {
        use serde_json::json;

        let accepted = [
            ("2026-12-04T10:30:00Z", "2026-12-04T10:30:00Z"),
            ("2026-12-04T11:30:00.1+01:00", "2026-12-04T10:30:00.100Z"),
            (
                " 2026-12- 4 11: 30:00.123456789987 +01 00 ",
                "2026-12-04T10:30:00.123456789Z",
            ),
            ("2026-12-04t10:30:00z", "2026-12-04T10:30:00Z"),
            ("2026-12-4T10:30:0 utc", "2026-12-04T10:30:00Z"),
            ("2026-12-04T10:30:00-0000", "2026-12-04T10:30:00Z"),
            ("2026-12-04T10:30:00−01:30", "2026-12-04T12:00:00Z"),
            (
                "+262142-12-31T23:59:59.999999999Z",
                "+262142-12-31T23:59:59.999999999Z",
            ),
            ("-262143-01-01T00:00:00Z", "-262143-01-01T00:00:00Z"),
            (
                "+262142-12-31T23:59:60.999999999Z",
                "+262142-12-31T23:59:60.999999999Z",
            ),
            (
                "2016-12-31T18:59:60.000001-05:00",
                "2016-12-31T23:59:60.000001Z",
            ),
            ("2017-01-01T00:30:60+00:30", "2017-01-01T00:00:60Z"),
            ("-0001-01-01T00:00:00+00:30", "-0002-12-31T23:30:00Z"),
        ];
        for (wire, expected) in accepted {
            let at = serde_json::from_value::<UtcTimestamp>(json!(wire)).unwrap();
            assert_eq!(json!(at), json!(expected), "{wire}");
        }
        let rejected = [
            json!("+262142-12-31T23:59:59-00:01"),
            json!("-262143-01-01T00:00:00+00:01"),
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
        for wire in rejected {
            assert!(
                serde_json::from_value::<UtcTimestamp>(wire.clone()).is_err(),
                "{wire}"
            );
        }

        let expected_schema = json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "title": "DateTime",
            "type": "string",
            "format": "date-time"
        });
        assert_eq!(json!(schemars::schema_for!(UtcTimestamp)), expected_schema);
        let reservation = json!(schemars::schema_for!(crate::MailboxReservationParts));
        for field in ["issued_at", "expires_at"] {
            assert_eq!(
                reservation["properties"][field],
                json!({"type": "string", "format": "date-time"})
            );
        }
    }

    #[test]
    fn utc_timestamp_preserves_strict_input_and_stored_milliseconds() {
        let utc = utc_datetime!(2026-12-04 10:30:00).unix_timestamp() * 1_000;
        let wire_values = [
            ("2026-12-04T10:30:00.123456789987Z", Some(utc + 123)),
            ("2026-12-04t10:30:00z", Some(utc)),
            ("2026-12-04 10:30:00+01:00", Some(utc - 3_600_000)),
            ("2026-12-04T10:30:00−01:30", Some(utc + 5_400_000)),
            ("2026-12-04T10:30:00+0100", None),
            ("2026-12-04T10:30:00 UTC", None),
            ("2026-12-04T10:30:00+24:00", None),
            ("2026-12-04X10:30:00Z", None),
            ("1969-12-31T23:59:59.999000001Z", Some(-1)),
            ("1969-12-31T23:59:60.999999Z", Some(999)),
            ("2026-12-04T10:30:00Z ", None),
            ("+262142-12-31T23:59:59.999999999Z", None),
        ];
        for (wire, expected) in wire_values {
            assert_eq!(
                UtcTimestamp::parse_rfc3339(wire)
                    .ok()
                    .map(UtcTimestamp::unix_millis),
                expected,
                "{wire}"
            );
        }

        let first = FIRST_SECOND * 1_000;
        let last = LAST_SECOND * 1_000 + 999;
        let stored_values = [
            (first - 1, None),
            (first, Some("-262143-01-01T00:00:00.000Z")),
            (-1001, Some("1969-12-31T23:59:58.999Z")),
            (-1, Some("1969-12-31T23:59:59.999Z")),
            (0, Some("1970-01-01T00:00:00.000Z")),
            (1, Some("1970-01-01T00:00:00.001Z")),
            (1001, Some("1970-01-01T00:00:01.001Z")),
            (last, Some("+262142-12-31T23:59:59.999Z")),
            (last + 1, None),
        ];
        for (millis, expected) in stored_values {
            let at = UtcTimestamp::from_unix_millis(millis).map(|at| {
                assert_eq!(at.unix_millis(), millis);
                at.to_rfc3339_millis_utc()
            });
            assert_eq!(at.as_deref(), expected, "{millis}");
        }
    }
}
