use std::fs;
use std::io;
use std::path::Path;

use wordperch_core::java::{civil, epoch_day};
use wordperch_jobs_api::backup::{Clock, Origin, Saved};
use wordperch_store::snapshot::{self, STAGING_PREFIX};

const NIGHTLIES: usize = 7;
const WEEKS: usize = 4;
const BEFORE_RESTORES: usize = 3;
const HOUR: i64 = 3_600;
const NIGHT: std::ops::RangeInclusive<i64> = 2..=5;
const NIGHTLY_AGE: i64 = 20 * HOUR;
const OVERDUE_AGE: i64 = 36 * HOUR;
const FIRST_AFTER: i64 = HOUR;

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

pub fn surplus(saved: &[Saved]) -> Vec<String> {
    let of = |origin: Origin| saved.iter().filter(move |found| found.origin == origin);
    let mut weeks = Vec::new();
    let mut surplus = Vec::new();
    for old in of(Origin::Nightly).skip(NIGHTLIES) {
        let week = (old.at.div_euclid(86_400) + 3).div_euclid(7);
        if weeks.len() < WEEKS && !weeks.contains(&week) {
            weeks.push(week);
        } else {
            surplus.push(old.name.clone());
        }
    }
    surplus.extend(
        of(Origin::BeforeRestore)
            .skip(BEFORE_RESTORES)
            .map(|old| old.name.clone()),
    );
    surplus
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
