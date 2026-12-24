use jiff::Timestamp;
use jiff::tz::{AmbiguousOffset, TimeZone};

use super::{civil, day_of, day_of_week, epoch_day, local_date, offset_id};
use crate::utf16;

const NOT_IN_JDK: [&str; 7] = ["EST", "HST", "MST", "ROC", "Factory", "posixrules", "localtime"];

const JDK_LINKS: [(&str, &str); 4] = [
    ("EST5EDT", "America/New_York"),
    ("CST6CDT", "America/Chicago"),
    ("MST7MDT", "America/Denver"),
    ("PST8PDT", "America/Los_Angeles"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    id: String,
    rules: Rules,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Rules {
    Fixed(i32),
    Region(TimeZone),
    SystemV(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Invalid(String),
    Unknown(String),
}

impl Refusal {
    pub fn message(&self) -> &str {
        match self {
            Self::Invalid(message) | Self::Unknown(message) => message,
        }
    }
}

pub fn zone(name: Option<&str>) -> Zone {
    let Some(name) = name else { return Zone::utc() };
    if name.chars().all(utf16::is_whitespace) || utf16::utf16_len(name) > 64 {
        return Zone::utc();
    }
    zone_of(name).unwrap_or_else(|_| Zone::utc())
}

pub fn zone_of(name: &str) -> Result<Zone, Refusal> {
    if utf16::utf16_len(name) <= 1 || name.starts_with('+') || name.starts_with('-') {
        return offset(name).map(Zone::offset).map_err(Refusal::Invalid);
    }
    if name.starts_with("UTC") || name.starts_with("GMT") {
        return prefixed(name, 3);
    }
    if name.starts_with("UT") {
        return prefixed(name, 2);
    }
    region(name)
}

fn prefixed(name: &str, length: usize) -> Result<Zone, Refusal> {
    let (prefix, rest) = name.split_at(length);
    if rest.is_empty() {
        return Ok(Zone::fixed(prefix.into(), 0));
    }
    if !rest.starts_with('+') && !rest.starts_with('-') {
        return region(name);
    }
    let invalid = |_| Refusal::Invalid(format!("Invalid ID for offset-based ZoneId: {name}"));
    Ok(match offset(rest).map_err(invalid)? {
        0 => Zone::fixed(prefix.into(), 0),
        seconds => Zone::fixed(format!("{prefix}{}", offset_id(seconds)), seconds),
    })
}

fn region(name: &str) -> Result<Zone, Refusal> {
    let well_formed = name.char_indices().all(|(at, c)| {
        c.is_ascii_alphabetic() || (at > 0 && (c.is_ascii_digit() || matches!(c, '/' | '~' | '.' | '_' | '+' | '-')))
    });
    if !well_formed {
        return Err(Refusal::Invalid(format!(
            "Invalid ID for region-based ZoneId, invalid format: {name}"
        )));
    }
    let rules = system_v(name)
        .or_else(|| {
            let target = JDK_LINKS
                .iter()
                .find(|(link, _)| *link == name)
                .map_or(name, |(_, target)| *target);
            let tz = jiff::tz::db().get(target).ok()?;
            let known = tz.iana_name() == Some(target) && !tz.is_unknown() && !NOT_IN_JDK.contains(&name);
            known.then_some(Rules::Region(tz))
        })
        .ok_or_else(|| Refusal::Unknown(format!("Unknown time-zone ID: {name}")))?;
    Ok(Zone { id: name.into(), rules })
}

pub fn offset(id: &str) -> Result<i32, String> {
    if id == "Z" {
        return Ok(0);
    }
    let mut units: Vec<u16> = id.encode_utf16().collect();
    if units.len() == 2 {
        units.insert(1, u16::from(b'0'));
    }
    let invalid = |what: &str| {
        format!(
            "Invalid ID for ZoneOffset, {what}: {}",
            String::from_utf16_lossy(&units)
        )
    };
    let number = |at: usize, colon: bool| {
        if colon && units.get(at - 1) != Some(&u16::from(b':')) {
            return Err(invalid("colon not found when expected"));
        }
        let digit = |unit: u16| char::from_u32(u32::from(unit)).and_then(|c| c.to_digit(10));
        let digit_at = |i: usize| units.get(i).copied().and_then(digit);
        match (digit_at(at), digit_at(at + 1)) {
            (Some(tens), Some(ones)) => Ok(i32::try_from(tens * 10 + ones).unwrap_or_default()),
            _ => Err(invalid("non numeric characters found")),
        }
    };
    let (hours, minutes, seconds) = match units.len() {
        3 => (number(1, false)?, 0, 0),
        5 => (number(1, false)?, number(3, false)?, 0),
        6 => (number(1, false)?, number(4, true)?, 0),
        7 => (number(1, false)?, number(3, false)?, number(5, false)?),
        9 => (number(1, false)?, number(4, true)?, number(7, true)?),
        _ => return Err(invalid("invalid format")),
    };
    let sign = match units.first().and_then(|&unit| char::from_u32(u32::from(unit))) {
        Some('+') => 1,
        Some('-') => -1,
        _ => return Err(invalid("plus/minus not found when expected")),
    };
    let (hours, minutes, seconds) = (sign * hours, sign * minutes, sign * seconds);
    let range = |what: &str, value: i32, limit: i32| {
        format!("Zone offset {what} not in valid range: value {value} is not in the range -{limit} to {limit}")
    };
    if !(-18..=18).contains(&hours) {
        return Err(range("hours", hours, 18));
    }
    if !(-59..=59).contains(&minutes) {
        return Err(range("minutes", minutes, 59));
    }
    if !(-59..=59).contains(&seconds) {
        return Err(range("seconds", seconds, 59));
    }
    if hours.abs() == 18 && (minutes | seconds) != 0 {
        return Err("Zone offset not in valid range: -18:00 to +18:00".into());
    }
    Ok(hours * 3600 + minutes * 60 + seconds)
}

fn system_v(name: &str) -> Option<Rules> {
    let zones = [
        ("AST4", -4),
        ("EST5", -5),
        ("CST6", -6),
        ("MST7", -7),
        ("PST8", -8),
        ("YST9", -9),
        ("HST10", -10),
    ];
    let rest = name.strip_prefix("SystemV/")?;
    zones.iter().find_map(|&(standard, hours)| {
        let daylight = rest.strip_prefix(standard)?;
        let saving = format!("{}DT", &standard[..1]);
        match daylight {
            "" => Some(Rules::Fixed(hours * 3600)),
            _ if daylight == saving && standard != "HST10" => Some(Rules::SystemV(hours * 3600)),
            _ => None,
        }
    })
}

fn daylight(year: i64) -> Option<(i64, i64)> {
    let last_sunday = |month: u32, length: u32| {
        let day = epoch_day(year, month, length);
        day - day_of_week(day) % 7
    };
    let (start, end) = match year {
        ..1900 => return None,
        1974 => (epoch_day(1974, 1, 6), last_sunday(11, 30)),
        1975 => (epoch_day(1975, 2, 23), last_sunday(10, 31)),
        _ => (last_sunday(4, 30), last_sunday(10, 31)),
    };
    Some((start * 86_400 + 7_200, end * 86_400 + 3_600))
}

fn timestamp(seconds: i64) -> Timestamp {
    let held = seconds.clamp(Timestamp::MIN.as_second(), Timestamp::MAX.as_second());
    Timestamp::from_second(held).unwrap_or(Timestamp::UNIX_EPOCH)
}

pub fn system_zone() -> Option<String> {
    TimeZone::system().iana_name().map(str::to_owned)
}

pub fn system_offset(seconds: i64) -> i32 {
    TimeZone::system().to_offset(timestamp(seconds)).seconds()
}

impl Zone {
    pub fn utc() -> Self {
        Self::fixed("Z".into(), 0)
    }

    fn fixed(id: String, offset: i32) -> Self {
        Self {
            id,
            rules: Rules::Fixed(offset),
        }
    }

    fn offset(seconds: i32) -> Self {
        Self::fixed(offset_id(seconds), seconds)
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn normalized(&self) -> String {
        match &self.rules {
            Rules::Fixed(offset) => offset_id(*offset),
            Rules::Region(tz) => {
                let first = tz.to_offset(Timestamp::MIN);
                if tz.following(Timestamp::MIN).all(|t| t.offset() == first) {
                    offset_id(first.seconds())
                } else {
                    self.id.clone()
                }
            }
            Rules::SystemV(_) => self.id.clone(),
        }
    }

    pub fn offset_at(&self, seconds: i64) -> i32 {
        match &self.rules {
            Rules::Fixed(offset) => *offset,
            Rules::Region(tz) => tz.to_offset(timestamp(seconds)).seconds(),
            Rules::SystemV(standard) => {
                let local = seconds + i64::from(*standard);
                let year = civil(local.div_euclid(86_400)).0;
                let saving = daylight(year).is_some_and(|(start, end)| (start..end).contains(&local));
                standard + if saving { 3600 } else { 0 }
            }
        }
    }

    pub fn day_of(&self, seconds: i64) -> i64 {
        day_of(seconds, self.offset_at(seconds))
    }

    pub fn instant_of(&self, local: i64) -> Option<i64> {
        match &self.rules {
            Rules::Fixed(offset) => Some(local - i64::from(*offset)),
            Rules::Region(tz) => {
                let at = TimeZone::UTC.to_datetime(timestamp(local));
                match tz.to_ambiguous_timestamp(at).offset() {
                    AmbiguousOffset::Unambiguous { offset } => Some(local - i64::from(offset.seconds())),
                    AmbiguousOffset::Gap { .. } => None,
                    AmbiguousOffset::Fold { before, .. } => Some(local - i64::from(before.seconds())),
                }
            }
            Rules::SystemV(standard) => [standard + 3600, *standard].into_iter().find_map(|offset| {
                let at = local - i64::from(offset);
                (self.offset_at(at) == offset).then_some(at)
            }),
        }
    }

    pub fn date_time(&self, seconds: i64) -> String {
        use std::fmt::Write as _;
        let offset = self.offset_at(seconds);
        let local = seconds + i64::from(offset);
        let time = local.rem_euclid(86_400);
        let mut text = format!(
            "{}T{:02}:{:02}",
            local_date(local.div_euclid(86_400)),
            time / 3600,
            time % 3600 / 60
        );
        if time % 60 != 0 {
            let _ = write!(text, ":{:02}", time % 60);
        }
        let offset_id = offset_id(offset);
        text.push_str(&offset_id);
        if self.id != offset_id {
            let _ = write!(text, "[{}]", self.id);
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(id: &str, offset: i32) -> Zone {
        Zone::fixed(id.into(), offset)
    }

    #[test]
    fn statistics_zones_read_as_zone_id_of() {
        for (name, expected) in [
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
            (Some("SystemV/HST10"), fixed("SystemV/HST10", -36_000)),
            (Some("SystemV/HST10HDT"), fixed("Z", 0)),
            (Some(&"+".repeat(65)), fixed("Z", 0)),
        ] {
            assert_eq!(zone(name), expected, "{name:?}");
        }
        assert_eq!(zone(Some("Europe/Paris")).id(), "Europe/Paris");
        assert_eq!(zone(Some("Etc/Unknown")), Zone::utc());
    }

    fn assert_refusals(cases: &[(&str, Result<&str, &str>)]) {
        for &(name, expected) in cases {
            let found = zone_of(name);
            assert_eq!(
                found.as_ref().map(Zone::id).map_err(Refusal::message),
                expected,
                "{name:?}"
            );
        }
    }

    #[test]
    fn offset_refusals_carry_java_s_messages() {
        assert_refusals(&[
            (
                "+25:00",
                Err("Zone offset hours not in valid range: value 25 is not in the range -18 to 18"),
            ),
            (
                "-25:00",
                Err("Zone offset hours not in valid range: value -25 is not in the range -18 to 18"),
            ),
            (
                "+01:60",
                Err("Zone offset minutes not in valid range: value 60 is not in the range -59 to 59"),
            ),
            (
                "+0160",
                Err("Zone offset minutes not in valid range: value 60 is not in the range -59 to 59"),
            ),
            (
                "+01:00:60",
                Err("Zone offset seconds not in valid range: value 60 is not in the range -59 to 59"),
            ),
            ("-00:30", Ok("-00:30")),
            ("+18:30", Err("Zone offset not in valid range: -18:00 to +18:00")),
            ("-18:00:01", Err("Zone offset not in valid range: -18:00 to +18:00")),
            (
                "+x",
                Err("Invalid ID for ZoneOffset, non numeric characters found: +0x"),
            ),
            (
                "+1x",
                Err("Invalid ID for ZoneOffset, non numeric characters found: +1x"),
            ),
            (
                "+01:0x",
                Err("Invalid ID for ZoneOffset, non numeric characters found: +01:0x"),
            ),
            (
                "+01-00",
                Err("Invalid ID for ZoneOffset, colon not found when expected: +01-00"),
            ),
            ("+0100:00", Err("Invalid ID for ZoneOffset, invalid format: +0100:00")),
            (
                "+01:00-00",
                Err("Invalid ID for ZoneOffset, colon not found when expected: +01:00-00"),
            ),
        ]);
    }

    #[test]
    fn region_refusals_carry_java_s_messages() {
        assert_refusals(&[
            ("x1", Err("Unknown time-zone ID: x1")),
            (
                "+é",
                Err("Invalid ID for ZoneOffset, non numeric characters found: +0é"),
            ),
            (
                "*01:00",
                Err("Invalid ID for region-based ZoneId, invalid format: *01:00"),
            ),
            ("UTC+25", Err("Invalid ID for offset-based ZoneId: UTC+25")),
            ("GMT+1:00", Err("Invalid ID for offset-based ZoneId: GMT+1:00")),
            ("UT+", Err("Invalid ID for offset-based ZoneId: UT+")),
            ("UTC-", Err("Invalid ID for offset-based ZoneId: UTC-")),
            ("Etc/Unknown", Err("Unknown time-zone ID: Etc/Unknown")),
            ("Europe/../Paris", Err("Unknown time-zone ID: Europe/../Paris")),
            (
                "1Europe",
                Err("Invalid ID for region-based ZoneId, invalid format: 1Europe"),
            ),
            ("E", Err("Invalid ID for ZoneOffset, invalid format: E")),
            (
                "Europe/Paris\u{0}",
                Err("Invalid ID for region-based ZoneId, invalid format: Europe/Paris\u{0}"),
            ),
            ("SystemV/HST10HDT", Err("Unknown time-zone ID: SystemV/HST10HDT")),
            ("EST5EDT", Ok("EST5EDT")),
            ("zone.tab", Err("Unknown time-zone ID: zone.tab")),
            ("Factory", Err("Unknown time-zone ID: Factory")),
        ]);
    }

    #[test]
    fn the_server_s_offset_is_within_a_day() {
        for at in [-2_208_988_800, 0, 1_772_926_200, 4_102_444_800, i64::MAX] {
            assert!(system_offset(at).abs() <= 18 * 3600, "{at}");
        }
    }

    #[test]
    fn system_v_daylight_time_has_its_gaps_and_overlaps() {
        let zone = zone_of("SystemV/EST5EDT").unwrap();
        let start = epoch_day(1974, 1, 6) * 86_400 + 7_200;
        assert_eq!(zone.offset_at(start + 18_000 - 1), -18_000);
        assert_eq!(zone.offset_at(start + 18_000), -14_400);
        assert_eq!(zone.instant_of(start + 1_800), None);
        let fold = epoch_day(2026, 10, 25) * 86_400 + 5_400;
        assert_eq!(zone.instant_of(fold), Some(fold + 14_400));
        assert_eq!(zone.date_time(fold + 14_400), "2026-10-25T01:30-04:00[SystemV/EST5EDT]");
        assert_eq!(zone.date_time(fold + 18_000), "2026-10-25T01:30-05:00[SystemV/EST5EDT]");
        assert_eq!(zone.offset_at(-2_208_988_800), -18_000);
    }
}
