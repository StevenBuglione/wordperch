//! Kavita's account creation time, read as Java's `ISO_DATE_TIME.parseBest(Instant, LocalDateTime)` reads it and
//! written as `Instant.toString()` writes it, so it compares with what Kotlin stored.

/// `KavitaAccount.creation()`: the instant, or `None` for anything Kotlin refuses (`upstream_contract`).
pub(crate) fn creation(text: &str) -> Option<String> {
    let (seconds, nanos) = parse(text)?;
    if seconds < 0 {
        return None;
    }
    Some(format(seconds, nanos))
}

fn digits(s: &str, n: usize) -> Option<(i64, &str)> {
    let head = s.get(..n)?;
    if !head.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((head.parse().ok()?, &s[n..]))
}

fn expect(s: &str, c: char) -> Option<&str> {
    s.strip_prefix(c)
}

fn leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn month_days(y: i64, m: i64) -> i64 {
    match m {
        2 if leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from 1970-01-01 (Howard Hinnant's `days_from_civil`).
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

/// `yyyy-MM-ddTHH:mm[:ss[.f{1,9}]][Z|±HH:MM[:SS]]`, strictly; no offset means UTC.
fn parse(text: &str) -> Option<(i64, u32)> {
    let (year, s) = digits(text, 4)?;
    let (month, s) = digits(expect(s, '-')?, 2)?;
    let (day, s) = digits(expect(s, '-')?, 2)?;
    let s = expect(s, 'T')?;
    let (hour, s) = digits(s, 2)?;
    let (minute, mut s) = digits(expect(s, ':')?, 2)?;
    let (mut second, mut nanos) = (0, 0u32);
    if let Some(rest) = s.strip_prefix(':') {
        let (sec, rest) = digits(rest, 2)?;
        second = sec;
        s = rest;
        if let Some(rest) = s.strip_prefix('.') {
            let n = rest.bytes().take_while(u8::is_ascii_digit).count();
            if !(1..=9).contains(&n) {
                return None;
            }
            let fraction = &rest[..n];
            nanos = format!("{fraction:0<9}").parse().ok()?;
            s = &rest[n..];
        }
    }
    if !(1..=12).contains(&month) || day < 1 || day > month_days(year, month) || hour > 23 || minute > 59 || second > 59
    {
        return None;
    }
    let offset = match s {
        "" | "Z" => 0,
        _ => {
            let sign = match s.as_bytes()[0] {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let (h, rest) = digits(&s[1..], 2)?;
            let (m, rest) = digits(expect(rest, ':')?, 2)?;
            let sec = if rest.is_empty() {
                0
            } else {
                let (sec, rest) = digits(expect(rest, ':')?, 2)?;
                if !rest.is_empty() {
                    return None;
                }
                sec
            };
            if h > 18 || m > 59 || sec > 59 {
                return None;
            }
            sign * (h * 3600 + m * 60 + sec)
        }
    };
    Some((
        days(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second - offset,
        nanos,
    ))
}

/// `Instant.toString()`: seconds always, the fraction in groups of three digits.
fn format(seconds: i64, nanos: u32) -> String {
    let (year, month, day) = civil(seconds.div_euclid(86_400));
    let time = seconds.rem_euclid(86_400);
    let fraction = match nanos {
        0 => String::new(),
        n if n % 1_000_000 == 0 => format!(".{:03}", n / 1_000_000),
        n if n % 1_000 == 0 => format!(".{:06}", n / 1_000),
        n => format!(".{n:09}"),
    };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}{fraction}Z",
        time / 3600,
        time / 60 % 60,
        time % 60
    )
}

#[cfg(test)]
mod tests {
    use super::creation;

    #[test]
    fn reads_and_writes_like_java() {
        assert_eq!(
            creation("2024-05-01T12:34:56.1234567").as_deref(),
            Some("2024-05-01T12:34:56.123456700Z")
        );
        assert_eq!(
            creation("2024-05-01T12:34:56.120").as_deref(),
            Some("2024-05-01T12:34:56.120Z")
        );
        assert_eq!(
            creation("2024-05-01T12:34:56.000001Z").as_deref(),
            Some("2024-05-01T12:34:56.000001Z")
        );
        assert_eq!(creation("2024-05-01T12:34").as_deref(), Some("2024-05-01T12:34:00Z"));
        assert_eq!(
            creation("2024-05-01T00:30:00+01:00").as_deref(),
            Some("2024-04-30T23:30:00Z")
        );
        assert_eq!(creation("2024-02-29T00:00:00").as_deref(), Some("2024-02-29T00:00:00Z"));
        assert_eq!(creation("2023-02-29T00:00:00"), None);
        assert_eq!(creation("1969-12-31T23:59:59Z"), None);
        assert_eq!(creation("2024-05-01 12:34:56"), None);
        assert_eq!(creation("0001-01-01T00:00:00"), None);
    }
}
