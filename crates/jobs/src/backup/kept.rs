use std::fs;
use std::io;
use std::path::Path;

use wordperch_core::java::{civil, epoch_day};
use wordperch_jobs_api::backup::{Clock, Origin, Saved};
use wordperch_store::snapshot::{self, STAGING_PREFIX};

const HOUR: i64 = 3_600;
const NIGHT: std::ops::RangeInclusive<i64> = 2..=5;
const NIGHTLY_AGE: i64 = 20 * HOUR;
const OVERDUE_AGE: i64 = 36 * HOUR;
const FIRST_AFTER: i64 = HOUR;
const DAY: i64 = 24 * HOUR;
const MINUTE: i64 = 60;
const MOST_NIGHTS: i64 = 365;

pub(super) const fn suffix(origin: Origin) -> &'static str {
    match origin {
        Origin::Manual => "",
        Origin::Nightly => "-nightly",
        Origin::BeforeRestore => "-before-restore",
    }
}

fn parse(name: &str) -> Option<(Origin, i64)> {
    let rest = name.strip_prefix("wordperch-")?;
    let (date, rest) = rest.split_at_checked(8)?;
    let (time, rest) = rest.strip_prefix('-')?.split_at_checked(6)?;
    let number = |text: &str| -> Option<i64> {
        text.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| text.parse().ok())
            .flatten()
    };
    let origin = [Origin::Nightly, Origin::BeforeRestore, Origin::Manual]
        .into_iter()
        .find(|origin| {
            rest.strip_prefix(suffix(*origin)).is_some_and(|copy| {
                copy.is_empty() || copy.strip_prefix('-').and_then(number).is_some_and(|copy| copy > 1)
            })
        })?;
    let (year, month, day) = (number(&date[..4])?, number(&date[4..6])?, number(&date[6..])?);
    let (month, day) = (u32::try_from(month).ok()?, u32::try_from(day).ok()?);
    let (hour, minute, second) = (number(&time[..2])?, number(&time[2..4])?, number(&time[4..])?);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    let days = epoch_day(year, month, day);
    (civil(days) == (year, month, day)).then_some((origin, days * 86_400 + hour * HOUR + minute * 60 + second))
}

pub fn list(directory: &Path) -> Vec<Saved> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut saved: Vec<Saved> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let (origin, at) = parse(&name)?;
            let manifest = snapshot::read_manifest(&entry.path()).ok()?;
            let bytes = manifest
                .originals
                .iter()
                .fold(manifest.bytes, |total, original| total.saturating_add(original.bytes));
            Some(Saved {
                name,
                origin,
                at,
                bytes,
            })
        })
        .collect();
    saved.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.name.cmp(&a.name)));
    saved
}

pub fn remove(directory: &Path, name: &str) -> io::Result<bool> {
    if !list(directory).iter().any(|saved| saved.name == name) {
        return Ok(false);
    }
    let going = directory.join(format!("{STAGING_PREFIX}removed-{name}"));
    if going.exists() {
        fs::remove_dir_all(&going)?;
    }
    fs::rename(directory.join(name), &going)?;
    super::gone(fs::remove_dir_all(&going))?;
    Ok(true)
}

pub fn due(saved: &[Saved], clock: Clock) -> bool {
    let night = NIGHT.contains(&clock.hour);
    let newest = saved
        .iter()
        .filter(|found| found.origin != Origin::BeforeRestore && found.at <= clock.now + HOUR)
        .map(|found| found.at)
        .max();
    match newest {
        None => night || clock.up >= FIRST_AFTER,
        Some(at) => {
            let age = clock.now - at;
            age > OVERDUE_AGE || (night && age > NIGHTLY_AGE)
        }
    }
}

pub fn next_due(saved: &[Saved], from: Clock, offset: &dyn Fn(i64) -> i64) -> i64 {
    let at = |now: i64| Clock {
        now,
        hour: (now + offset(now)).rem_euclid(DAY) / HOUR,
        up: from.up + now - from.now,
    };
    let latest = from.now + OVERDUE_AGE + HOUR;
    let mut now = from.now;
    while now < latest && !due(saved, at(now)) {
        now = (now.div_euclid(MINUTE) + 1) * MINUTE;
    }
    now
}

pub fn missed_nights(last: i64, now: i64, offset: &dyn Fn(i64) -> i64) -> i64 {
    let today = (now + offset(now)).div_euclid(DAY);
    let first = (last + offset(last)).div_euclid(DAY).max(today - MOST_NIGHTS + 1);
    let missed = (first..=today).filter(|day| {
        let local = day * DAY + (NIGHT.end() + 1) * HOUR;
        let over = local - offset(local - offset(local));
        over <= now && over - last > NIGHTLY_AGE
    });
    i64::try_from(missed.count()).unwrap_or(MOST_NIGHTS)
}
