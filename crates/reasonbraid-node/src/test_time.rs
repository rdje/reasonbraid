use reasonbraid_core::UtcTimestamp;

// These are the old ordinary UTC range endpoints as stored in SQLite.
// The upper endpoint uses the final ordinary second of the day.
pub(crate) const EARLIEST_SQLITE_DATE: &str = "-262143-01-01T00:00:00+00:00";
pub(crate) const LATEST_SQLITE_DATE: &str = "+262142-12-31T23:59:59.999999999+00:00";

pub(crate) fn earliest_date() -> UtcTimestamp {
    EARLIEST_SQLITE_DATE.parse().expect("valid historical UTC")
}

pub(crate) fn latest_ordinary_date() -> UtcTimestamp {
    LATEST_SQLITE_DATE.parse().expect("valid historical UTC")
}
