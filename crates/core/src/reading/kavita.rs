use super::is_regex_space;
use crate::{java, utf16};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadPlace {
    pub href: String,
    pub offset: i32,
    pub at: i64,
    pub whole: bool,
}

impl ReadPlace {
    pub fn new(href: impl Into<String>, offset: i32, at: i64) -> Self {
        ReadPlace {
            href: href.into(),
            offset,
            at,
            whole: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KavitaProgress {
    pub pages_read: i32,
    pub pages: i32,
    pub last_read_at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgressLocator {
    pub section: Option<i32>,
    pub anchor: Option<String>,
    pub updated_at: Option<String>,
}

pub fn kavita_time(value: Option<&str>) -> i64 {
    let Some(value) = value.filter(|v| !utf16::is_blank(v)) else {
        return 0;
    };
    instant(value)
        .or_else(|| local(value.strip_suffix('Z').unwrap_or(value), false).map(|(seconds, _)| seconds))
        .unwrap_or(0)
}

fn instant(value: &str) -> Option<i64> {
    let split = value.rfind(['Z', 'z', '+', '-']).filter(|at| *at > 10)?;
    let (local_part, zone) = value.split_at(split);
    let (seconds, had_seconds) = local(local_part, true)?;
    if !had_seconds {
        return None;
    }
    Some(seconds - i64::from(offset_id(zone)?))
}

fn offset_id(zone: &str) -> Option<i32> {
    if zone.eq_ignore_ascii_case("z") {
        return Some(0);
    }
    let (sign, rest) = match zone.as_bytes().first()? {
        b'+' => (1, &zone[1..]),
        b'-' => (-1, &zone[1..]),
        _ => return None,
    };
    let mut parts = rest.split(':');
    let hours = digits(parts.next()?, 2)?;
    let minutes = digits(parts.next()?, 2)?;
    let seconds = parts.next().map_or(Some(0), |s| digits(s, 2))?;
    if parts.next().is_some() || minutes > 59 || seconds > 59 {
        return None;
    }
    let total = hours * 3600 + minutes * 60 + seconds;
    (total <= 18 * 3600).then(|| sign * i32::try_from(total).unwrap_or(0))
}

fn digits(text: &str, count: usize) -> Option<i64> {
    (text.len() == count && text.bytes().all(|b| b.is_ascii_digit())).then(|| text.parse().ok())?
}

fn days_in(year: i64, month: u32) -> u32 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn date(date: &str) -> Option<i64> {
    let mut parts = date.split('-');
    let (year, month, day) = (
        digits(parts.next()?, 4)?,
        digits(parts.next()?, 2)?,
        digits(parts.next()?, 2)?,
    );
    let month = u32::try_from(month).ok().filter(|m| (1..=12).contains(m))?;
    let day = u32::try_from(day).ok()?;
    if parts.next().is_some() || !(1..=days_in(year, month)).contains(&day) {
        return None;
    }
    Some(java::epoch_day(year, month, day))
}

fn local(value: &str, instant: bool) -> Option<(i64, bool)> {
    let (day, time) = value.split_once(['T', 't'])?;
    let day = date(day)?;
    let mut clock = time.splitn(3, ':');
    let hour = digits(clock.next()?, 2)?;
    let minute = digits(clock.next()?, 2)?;
    let (second, nanos) = match clock.next() {
        None => (None, false),
        Some(rest) => {
            let (whole, fraction) = rest.split_once('.').unwrap_or((rest, ""));
            if fraction.len() > 9 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (Some(digits(whole, 2)?), fraction.bytes().any(|b| b != b'0'))
        }
    };
    let (hour, second, day) = match (hour, minute, second) {
        (24, 0, Some(0)) if instant && !nanos => (0, Some(0), day + 1),
        (23, 59, Some(60)) if instant => (23, Some(59), day),
        _ => (hour, second, day),
    };
    if hour > 23 || minute > 59 || second.is_some_and(|s| s > 59) {
        return None;
    }
    Some((
        day * 86_400 + hour * 3600 + minute * 60 + second.unwrap_or(0),
        second.is_some(),
    ))
}

pub fn kavita_place(hrefs: &[String], progress: Option<&KavitaProgress>) -> Option<ReadPlace> {
    let progress = progress?;
    let last = hrefs.last()?;
    if progress.pages <= 0 || progress.pages_read <= 0 {
        return None;
    }
    let at = kavita_time(progress.last_read_at.as_deref());
    if progress.pages_read >= progress.pages {
        return Some(ReadPlace {
            href: last.clone(),
            offset: 0,
            at,
            whole: true,
        });
    }
    let count = i64::try_from(hrefs.len()).unwrap_or(i64::MAX);
    let index = if i64::from(progress.pages) == count {
        i64::from(progress.pages_read)
    } else {
        i64::from(progress.pages_read) * count / i64::from(progress.pages)
    };
    let index = usize::try_from(index.clamp(0, count - 1)).unwrap_or(0);
    Some(ReadPlace::new(hrefs.get(index)?.clone(), 0, at))
}

fn order(hrefs: &[String], place: &ReadPlace) -> (i64, i32) {
    let index = hrefs
        .iter()
        .position(|h| *h == place.href)
        .map_or(-1, |i| i64::try_from(i).unwrap_or(i64::MAX));
    (index, if place.whole { i32::MAX } else { place.offset })
}

pub fn latest_place(ours: Option<ReadPlace>, theirs: Option<ReadPlace>) -> Option<ReadPlace> {
    match (ours, theirs) {
        (Some(ours), Some(theirs)) if ours.href == theirs.href || theirs.at <= ours.at => Some(ours),
        (ours, theirs) => theirs.or(ours),
    }
}

pub fn furthest_place(hrefs: &[String], ours: Option<ReadPlace>, theirs: Option<ReadPlace>) -> Option<ReadPlace> {
    match (ours, theirs) {
        (ours, None) => ours,
        (None, theirs) => theirs,
        (Some(ours), Some(theirs)) => Some(if order(hrefs, &theirs) > order(hrefs, &ours) {
            theirs
        } else {
            ours
        }),
    }
}

fn anchor_number(scroll_id: &str) -> Option<i32> {
    let text = utf16::trim(scroll_id);
    let text = text.strip_suffix('\u{85}').unwrap_or(text);
    let text = text.trim_end_matches(|c: char| u16::try_from(u32::from(c)).is_ok_and(is_regex_space));
    let inner = text.strip_suffix(']')?;
    let digits = inner.len() - inner.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 || !inner[..inner.len() - digits].ends_with('[') {
        return None;
    }
    inner[inner.len() - digits..].parse().ok()
}

pub fn anchor_offset(text: &str, scroll_id: Option<&str>) -> i32 {
    let Some(n) = anchor_number(scroll_id.unwrap_or("")) else {
        return 0;
    };
    let mut starts = Vec::new();
    let mut at: i64 = 0;
    for part in text.split("\n\n") {
        let length = i64::try_from(utf16::utf16_len(part)).unwrap_or(i64::MAX);
        if !utf16::is_blank(part) {
            let indent = utf16::utf16_len(part) - utf16::utf16_len(part.trim_start_matches(utf16::is_whitespace));
            starts.push(at + i64::try_from(indent).unwrap_or(0));
        }
        at += length + 2;
    }
    let Some(last) = starts.len().checked_sub(1) else {
        return 0;
    };
    let index = usize::try_from(n.saturating_sub(2).max(0)).unwrap_or(0).min(last);
    i32::try_from(starts.get(index).copied().unwrap_or_default()).unwrap_or(i32::MAX)
}

pub fn kavita_place_from<E>(
    hrefs: &[String],
    stored: Option<&KavitaProgress>,
    live: Option<&ProgressLocator>,
    text: impl FnOnce(&str) -> Result<Option<String>, E>,
) -> Result<Option<ReadPlace>, E> {
    let page = live.and_then(|l| l.section).unwrap_or(0);
    let progress = match live {
        Some(live) if page > 0 => Some(KavitaProgress {
            pages_read: page,
            pages: stored.map_or_else(|| i32::try_from(hrefs.len()).unwrap_or(i32::MAX), |s| s.pages),
            last_read_at: live
                .updated_at
                .clone()
                .or_else(|| stored.and_then(|s| s.last_read_at.clone())),
        }),
        _ => stored.cloned(),
    };
    let Some(place) = kavita_place(hrefs, progress.as_ref()) else {
        return Ok(None);
    };
    let anchor = live.and_then(|l| l.anchor.as_deref()).filter(|a| !utf16::is_blank(a));
    let on_page = live.and_then(|l| l.section) == progress.as_ref().map(|p| p.pages_read);
    let (Some(anchor), false, true) = (anchor, place.whole, on_page) else {
        return Ok(Some(place));
    };
    Ok(Some(match text(&place.href)? {
        Some(body) => ReadPlace {
            offset: anchor_offset(&body, Some(anchor)),
            ..place
        },
        None => place,
    }))
}

pub fn our_place(href: &str, offset: i32, saved_at: i64) -> ReadPlace {
    ReadPlace::new(href, offset, saved_at)
}
