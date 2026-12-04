use time::{Date, Month, Time, UtcDateTime, UtcOffset};

use super::{UtcTimestamp, FIRST_SECOND, LAST_SECOND, NANOS_PER_SECOND};

/// Require the CLI spelling before applying the shared calendar checks.
pub(super) fn rfc3339(wire: &str) -> Option<UtcTimestamp> {
    let prefix = wire.as_bytes().get(..19)?;
    let valid_prefix = prefix
        .iter()
        .zip(b"0000-00-00T00:00:00")
        .all(|(byte, expected)| match expected {
            b'0' => byte.is_ascii_digit(),
            b'T' => matches!(byte, b'T' | b't' | b' '),
            _ => byte == expected,
        });
    if !valid_prefix {
        return None;
    }
    let mut suffix = &wire[19..];
    if let Some(fraction) = suffix.strip_prefix('.') {
        suffix = fraction;
        digits(&mut suffix, usize::MAX)?;
    }
    if !matches!(suffix, "Z" | "z") {
        let offset = suffix.strip_prefix(['+', '-', '−'])?;
        if !matches!(
            offset.as_bytes(),
            [b'0'..=b'9', b'0'..=b'9', b':', b'0'..=b'9', b'0'..=b'9']
        ) {
            return None;
        }
    }
    utc_timestamp(wire)
}

/// Read the historic JSON timestamp syntax and normalize its offset to UTC.
pub(super) fn utc_timestamp(wire: &str) -> Option<UtcTimestamp> {
    let wire = wire.trim_start();
    let (year_sign, year_width, mut wire) = match wire.as_bytes().first() {
        Some(b'+') => (1, usize::MAX, &wire[1..]),
        Some(b'-') => (-1, usize::MAX, &wire[1..]),
        _ => (1, 4, wire),
    };
    let year = year_sign * digits(&mut wire, year_width)?.parse::<i32>().ok()?;

    wire = wire.trim_start().strip_prefix('-')?;
    let month = component(&mut wire)?;
    wire = wire.trim_start().strip_prefix('-')?;
    let day = component(&mut wire)?;
    wire = wire.strip_prefix(['T', 't', ' '])?;
    let hour = component(&mut wire)?;
    wire = wire.trim_start().strip_prefix(':')?;
    let minute = component(&mut wire)?;
    wire = wire.trim_start().strip_prefix(':')?;
    let second = component(&mut wire)?;

    let mut nanos = 0;
    if let Some(after_point) = wire.strip_prefix('.') {
        wire = after_point;
        let fraction = digits(&mut wire, usize::MAX)?;
        let places = fraction.len().min(9);
        nanos = fraction[..places].parse::<u32>().ok()? * 10u32.pow(9 - places as u32);
    }

    let date = Date::from_calendar_date(year, Month::try_from(month).ok()?, day).ok()?;
    let last_second = if second == 60 {
        nanos += NANOS_PER_SECOND;
        59
    } else {
        second
    };
    let time = Time::from_hms(hour, minute, last_second).ok()?;
    let local_second = UtcDateTime::new(date, time).unix_timestamp();
    if !(FIRST_SECOND..=LAST_SECOND).contains(&local_second) {
        return None;
    }
    let unix_second = local_second - i64::from(offset(wire.trim())?.whole_seconds());
    UtcTimestamp::from_unix_parts(unix_second, nanos)
}

fn digits<'a>(wire: &mut &'a str, maximum: usize) -> Option<&'a str> {
    let width = wire
        .bytes()
        .take(maximum)
        .take_while(u8::is_ascii_digit)
        .count();
    if width == 0 {
        return None;
    }
    let (digits, rest) = wire.split_at(width);
    *wire = rest;
    Some(digits)
}

fn component(wire: &mut &str) -> Option<u8> {
    *wire = wire.trim_start();
    digits(wire, 2)?.parse().ok()
}

fn offset(wire: &str) -> Option<UtcOffset> {
    if wire.eq_ignore_ascii_case("Z") || wire.eq_ignore_ascii_case("UTC") {
        return Some(UtcOffset::UTC);
    }
    let (sign, mut wire) = match wire.chars().next()? {
        '+' => (1, &wire[1..]),
        '-' => (-1, &wire[1..]),
        '−' => (-1, &wire['−'.len_utf8()..]),
        _ => return None,
    };
    let hour = offset_part(&mut wire)?;
    wire = wire.trim_start_matches(|character: char| character == ':' || character.is_whitespace());
    let minute = offset_part(&mut wire)?;
    if !wire.is_empty() || hour > 23 || minute > 59 {
        return None;
    }
    UtcOffset::from_hms(sign * hour, sign * minute, 0).ok()
}

fn offset_part(wire: &mut &str) -> Option<i8> {
    let digits = digits(wire, 2)?;
    if digits.len() != 2 {
        return None;
    }
    digits.parse().ok()
}
