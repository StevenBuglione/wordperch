//! Number and time rules of the JVM the Kotlin server runs on, so both servers write the same text.
//!
//! - [`double_to_string`] is `Double.toString`, which kotlinx.serialization writes for a `Double`.
//! - [`zone`] is the part of `ZoneId.of` that needs no time-zone database: `Z`, offsets such as `+01:00`, and
//!   `UTC`, `GMT` or `UT` with or without an offset. A region such as `Europe/Paris` is [`Zone::Region`].
//! - [`civil`] and [`epoch_day`] convert epoch days as `LocalDate` does.

/// Java's `Double.toString`: plain decimals from 10⁻³ up to 10⁷, `1.0E-4` style outside, always with a fraction.
///
/// Digits are the shortest that read back as the same number, as JDK 19 and later choose them. JDK 17 and older
/// sometimes wrote one digit more for a few values (JDK-4511638).
pub fn double_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0.0" } else { "0.0" }.into();
    }
    // Rust's `{:e}` writes the shortest digits that round-trip: `1.2345e10`, `1e-4`.
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let sign = if value < 0.0 { "-" } else { "" };
    if (-3..7).contains(&exponent) {
        let point = exponent + 1;
        let text = if point <= 0 {
            format!("0.{}{digits}", "0".repeat(point.unsigned_abs() as usize))
        } else {
            let point = point.unsigned_abs() as usize;
            if digits.len() > point {
                format!("{}.{}", &digits[..point], &digits[point..])
            } else {
                format!("{digits}{}.0", "0".repeat(point - digits.len()))
            }
        };
        return format!("{sign}{text}");
    }
    let (first, rest) = digits.split_at(1);
    let rest = if rest.is_empty() { "0" } else { rest };
    format!("{sign}{first}.{rest}E{exponent}")
}

/// A time zone as `ZoneId.of` reads a name, where that needs no time-zone database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Zone {
    /// A fixed offset from UTC, in seconds, with the ID Java gives it (`Z`, `+01:00`, `UTC`, `GMT-05:30`).
    Fixed { id: String, offset: i32 },
    /// A region (`Europe/Paris`) or anything else only the time-zone database can answer.
    Region,
}

impl Zone {
    fn utc() -> Self {
        Self::Fixed {
            id: "Z".into(),
            offset: 0,
        }
    }
}

/// The zone a reader's statistics follow (Kotlin `ReadingStatsStore.zone`): blank, longer than 64 characters or
/// not a zone at all is UTC (`Z`).
pub fn zone(name: Option<&str>) -> Zone {
    let Some(name) = name else { return Zone::utc() };
    if name.chars().all(crate::kotlin::is_whitespace) || crate::kotlin::utf16_len(name) > 64 {
        return Zone::utc();
    }
    zone_of(name)
}

/// `ZoneId.of(name)`, with every `DateTimeException` read as UTC.
fn zone_of(name: &str) -> Zone {
    if crate::kotlin::utf16_len(name) <= 1 || name.starts_with('+') || name.starts_with('-') {
        return offset(name).map_or_else(Zone::utc, |seconds| Zone::Fixed {
            id: offset_id(seconds),
            offset: seconds,
        });
    }
    if name.starts_with("UTC") || name.starts_with("GMT") {
        return prefixed(name, 3);
    }
    if name.starts_with("UT") {
        return prefixed(name, 2);
    }
    Zone::Region
}

/// `ZoneId.ofWithPrefix`.
fn prefixed(name: &str, length: usize) -> Zone {
    let (prefix, rest) = name.split_at(length);
    if rest.is_empty() {
        return Zone::Fixed {
            id: prefix.into(),
            offset: 0,
        };
    }
    if !rest.starts_with('+') && !rest.starts_with('-') {
        return Zone::Region;
    }
    match offset(rest) {
        None => Zone::utc(),
        Some(0) => Zone::Fixed {
            id: prefix.into(),
            offset: 0,
        },
        Some(seconds) => Zone::Fixed {
            id: format!("{prefix}{}", offset_id(seconds)),
            offset: seconds,
        },
    }
}

/// `ZoneOffset.of(id)`: `Z`, `+h`, `+hh`, `+hhmm`, `+hh:mm`, `+hhmmss` or `+hh:mm:ss`, at most 18 hours. The total in
/// seconds, or `None` where Java throws.
pub fn offset(id: &str) -> Option<i32> {
    if id == "Z" {
        return Some(0);
    }
    if !id.is_ascii() {
        return None;
    }
    let bytes = id.as_bytes();
    // `+h` is read as `+0h`.
    let padded;
    let bytes = if bytes.len() == 2 {
        padded = [bytes[0], b'0', bytes[1]];
        &padded[..]
    } else {
        bytes
    };
    let number = |at: usize, colon: bool| -> Option<i32> {
        if colon && bytes[at - 1] != b':' {
            return None;
        }
        let (a, b) = (bytes[at], bytes[at + 1]);
        (a.is_ascii_digit() && b.is_ascii_digit()).then(|| i32::from(a - b'0') * 10 + i32::from(b - b'0'))
    };
    let (hours, minutes, seconds) = match bytes.len() {
        3 => (number(1, false)?, 0, 0),
        5 => (number(1, false)?, number(3, false)?, 0),
        6 => (number(1, false)?, number(4, true)?, 0),
        7 => (number(1, false)?, number(3, false)?, number(5, false)?),
        9 => (number(1, false)?, number(4, true)?, number(7, true)?),
        _ => return None,
    };
    let sign = match bytes[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    if hours > 18 || minutes > 59 || seconds > 59 || (hours == 18 && (minutes | seconds) != 0) {
        return None;
    }
    Some(sign * (hours * 3600 + minutes * 60 + seconds))
}

/// `ZoneOffset.getId()`: `Z`, `+01:00`, or `-05:30:15` with seconds.
pub fn offset_id(total: i32) -> String {
    if total == 0 {
        return "Z".into();
    }
    let all = total.unsigned_abs();
    let (hours, minutes, seconds) = (all / 3600, all / 60 % 60, all % 60);
    let mut id = format!("{}{hours:02}:{minutes:02}", if total < 0 { '-' } else { '+' });
    if seconds != 0 {
        use std::fmt::Write as _;
        let _ = write!(id, ":{seconds:02}");
    }
    id
}

/// The epoch day of an instant in epoch seconds at a fixed offset (`Instant.atZone(zone).toLocalDate()`).
pub fn day_of(seconds: i64, offset: i32) -> i64 {
    (seconds + i64::from(offset)).div_euclid(86_400)
}

/// `LocalDate.ofEpochDay(day)` as year, month (1 to 12) and day of the month.
pub fn civil(day: i64) -> (i64, u32, u32) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, u32::try_from(m).unwrap_or(1), u32::try_from(d).unwrap_or(1))
}

/// `LocalDate.of(year, month, day).toEpochDay()`.
pub fn epoch_day(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = i64::from(month);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `DayOfWeek.getValue()`: Monday is 1 and Sunday 7.
pub fn day_of_week(day: i64) -> i64 {
    (day + 3).rem_euclid(7) + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubles_read_as_java_writes_them() {
        for (value, text) in [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (2.5, "2.5"),
            (10_000.0, "10000.0"),
            (0.001, "0.001"),
            (0.0001, "1.0E-4"),
            (0.000_15, "1.5E-4"),
            (1e7, "1.0E7"),
            (1.234_5e10, "1.2345E10"),
            (9_999_999.0, "9999999.0"),
            (123.456, "123.456"),
            (-0.5, "-0.5"),
            (0.1 + 0.2, "0.30000000000000004"),
        ] {
            assert_eq!(double_to_string(value), text, "{value}");
        }
    }

    fn fixed(id: &str, offset: i32) -> Zone {
        Zone::Fixed { id: id.into(), offset }
    }

    #[test]
    fn zones_read_as_zone_id_of() {
        for (name, zone) in [
            (None, fixed("Z", 0)),
            (Some(""), fixed("Z", 0)),
            (Some(" \u{3000}"), fixed("Z", 0)),
            (Some("Z"), fixed("Z", 0)),
            (Some("z"), fixed("Z", 0)),
            (Some("+01:00"), fixed("+01:00", 3600)),
            (Some("+1"), fixed("+01:00", 3600)),
            (Some("-0530"), fixed("-05:30", -19_800)),
            (Some("+05:30:15"), fixed("+05:30:15", 19_815)),
            (Some("+00:00"), fixed("Z", 0)),
            (Some("+18:00"), fixed("+18:00", 64_800)),
            (Some("+18:01"), fixed("Z", 0)),
            (Some("+1:00"), fixed("Z", 0)),
            (Some("UTC"), fixed("UTC", 0)),
            (Some("GMT+1"), fixed("GMT+01:00", 3600)),
            (Some("UT-02:00"), fixed("UT-02:00", -7200)),
            (Some("UTC+0"), fixed("UTC", 0)),
            (Some("UTC+x"), fixed("Z", 0)),
            (Some("GMT0"), Zone::Region),
            (Some("Europe/Paris"), Zone::Region),
            (Some(&"+".repeat(65)), fixed("Z", 0)),
        ] {
            assert_eq!(super::zone(name), zone, "{name:?}");
        }
    }

    #[test]
    fn dates_match_local_date() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(-1), (1969, 12, 31));
        assert_eq!(civil(19_723), (2024, 1, 1));
        assert_eq!(epoch_day(2024, 1, 1), 19_723);
        assert_eq!(epoch_day(2000, 2, 29), 11_016);
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(day_of_week(0), 4);
        assert_eq!(day_of_week(19_723), 1);
        assert_eq!(day_of(-1, 0), -1);
        assert_eq!(day_of(86_399, 1), 1);
    }
}
