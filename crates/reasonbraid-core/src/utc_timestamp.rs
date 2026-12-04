use std::fmt::Write;

use time::{macros::utc_datetime, UtcDateTime};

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
        wire.push_str("+00:00");
        wire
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
}
