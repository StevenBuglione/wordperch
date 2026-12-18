//! The calendar dates Home works in, as `java.time.LocalDate` reads, writes and counts them: an epoch day within
//! `LocalDate`'s years (±999,999,999), parsed as `LocalDate.parse` does and written as `toString` does.

use wordperch_domain::java;

/// `LocalDate.MIN` and `LocalDate.MAX` as epoch days.
const MIN: i64 = -365_243_219_162;
const MAX: i64 = 365_241_780_471;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A `LocalDate`, as its epoch day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date(i64);

impl Date {
    /// The date of epoch day `day`, when `LocalDate` has it.
    pub fn of_epoch_day(day: i64) -> Option<Self> {
        (MIN..=MAX).contains(&day).then_some(Self(day))
    }

    /// `LocalDate.of(year, month, day)` for a date the calendar names, which is always valid.
    pub fn of(year: i64, month: u32, day: u32) -> Self {
        Self(java::epoch_day(year, month, day))
    }

    /// The date at `seconds` since the epoch, `offset` seconds east of UTC.
    pub fn at(seconds: i64, offset: i32) -> Self {
        Self(java::day_of(seconds, offset))
    }

    pub fn epoch_day(self) -> i64 {
        self.0
    }

    pub fn year(self) -> i64 {
        java::civil(self.0).0
    }

    /// `plusDays`: `None` past `LocalDate`'s range, where Java throws.
    pub fn plus(self, days: i64) -> Option<Self> {
        self.0.checked_add(days).and_then(Self::of_epoch_day)
    }

    /// `plusDays` as Java answers it for more than a month's days: the date, or the message of the
    /// `DateTimeException` `LocalDate.ofEpochDay` throws past the range.
    pub fn plus_or_thrown(self, days: i64) -> Result<Self, String> {
        self.plus(days).ok_or_else(|| {
            format!(
                "Invalid value for EpochDay (valid values {MIN} - {MAX}): {}",
                self.0.saturating_add(days)
            )
        })
    }

    /// `plusDays` within the calendar's years, which never leave the range.
    #[must_use]
    pub fn after(self, days: i64) -> Self {
        Self(self.0 + days)
    }

    /// `DayOfWeek.getValue()`: Monday is 1 and Sunday 7.
    pub fn day_of_week(self) -> i64 {
        java::day_of_week(self.0)
    }

    /// `DateTimeFormatter.ofPattern("MMMM d", Locale.US)`: `October 31`.
    pub fn month_day(self) -> String {
        let (_, month, day) = java::civil(self.0);
        format!("{} {day}", MONTHS[month as usize - 1])
    }

    /// `DateTimeFormatter.ofPattern("MMM d", Locale.US)`: `Oct 31`.
    pub fn short_month_day(self) -> String {
        let (_, month, day) = java::civil(self.0);
        format!("{} {day}", &MONTHS[month as usize - 1][..3])
    }

    /// `LocalDate.parse` (`ISO_LOCAL_DATE`, strict): a year of four digits, or more after a sign; a two-digit month
    /// and day; only real dates.
    pub fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let (negative, positive, start) = match bytes.first()? {
            b'-' => (true, false, 1),
            b'+' => (false, true, 1),
            _ => (false, false, 0),
        };
        let digits = bytes[start..]
            .iter()
            .take(10)
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digits < 4 || (positive && digits <= 4) || (!negative && !positive && digits > 4) {
            return None;
        }
        let year: i64 = text[start..start + digits].parse().ok()?;
        if (negative && year == 0) || year > 999_999_999 {
            return None;
        }
        let year = if negative { -year } else { year };
        let rest = &bytes[start + digits..];
        let [b'-', m1, m2, b'-', d1, d2] = *rest else {
            return None;
        };
        let two =
            |a: u8, b: u8| (a.is_ascii_digit() && b.is_ascii_digit()).then(|| u32::from((a - b'0') * 10 + (b - b'0')));
        let (month, day) = (two(m1, m2)?, two(d1, d2)?);
        if !(1..=12).contains(&month) || day < 1 || day > days_in_month(year, month) {
            return None;
        }
        Some(Self::of(year, month, day))
    }
}

impl std::fmt::Display for Date {
    /// `LocalDate.toString()`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&java::local_date(self.0))
    }
}

fn days_in_month(year: i64, month: u32) -> u32 {
    match month {
        2 if year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_as_local_date_does() {
        let ok = |t: &str| Date::parse(t).map(|d| d.to_string());
        assert_eq!(ok("2026-12-18").as_deref(), Some("2026-12-18"));
        assert_eq!(ok("2024-02-29").as_deref(), Some("2024-02-29"));
        assert_eq!(ok("+10000-01-01").as_deref(), Some("+10000-01-01"));
        assert_eq!(ok("-0001-03-01").as_deref(), Some("-0001-03-01"));
        assert_eq!(ok("0000-01-01").as_deref(), Some("0000-01-01"));
        for bad in [
            "2023-02-29",
            "+2026-01-01",
            "02026-01-01",
            "-0000-01-01",
            "2026-1-01",
            "2026-01-1",
            "2026-13-01",
            "2026-00-10",
            "2026-01-32",
            " 2026-01-01",
            "2026-01-01 ",
            "2026/01/01",
            "",
            "+1000000000-01-01",
            "2026-01-0１",
        ] {
            assert_eq!(Date::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn writes_and_counts_as_java() {
        let day = Date::parse("2026-11-26").unwrap_or(Date(0));
        assert_eq!(day.day_of_week(), 4);
        assert_eq!(day.month_day(), "November 26");
        assert_eq!(day.short_month_day(), "Nov 26");
        assert_eq!(Date::of_epoch_day(MAX).and_then(|d| d.plus(1)), None);
    }
}
