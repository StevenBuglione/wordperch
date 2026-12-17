//! Reading statistics and goals (Kotlin `reading/ReadingStatsStore.kt`, `wordperch.reader` `ReadingStats.kt`), from
//! what the reader's devices already send while they read.
//!
//! Days are epoch days in the reader's zone. Only zones with a fixed offset are worked out here; the HTTP layer gives
//! a request naming a region (`Europe/Paris`) to Kotlin, whose time-zone database decides its days.

use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::java;

/// Words per minute are shown once there are this many minutes to go on.
pub const SPEED_MINUTES: i64 = 10;

/// One stretch of time: this week (from Monday), month or year (`StatsPeriod`).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Period {
    pub minutes: i64,
    pub words: i64,
    pub books_finished: i64,
    pub active_days: i64,
}

/// Days in a row with some reading, forgiving one missed day at a time (`ReadingStreak`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Streak {
    pub days: i64,
    pub longest: i64,
    pub read_today: bool,
}

/// One day the reader read on (`ReadingDay`).
#[derive(Debug, Clone, Serialize)]
pub struct Day {
    pub day: i64,
    pub minutes: i64,
    pub chapters: i64,
    pub finished: i64,
}

/// One book's history (`BookHistory`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BookHistory {
    pub book_id: String,
    pub title: String,
    pub started: Option<i64>,
    pub finishes: Vec<i64>,
    pub minutes: i64,
    pub rating: Option<String>,
    pub last_read: Option<i64>,
    pub started_day: Option<i64>,
    pub finish_days: Vec<i64>,
}

/// The reader's optional goals (`ReadingGoals`).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goals {
    pub books_per_year: Option<i32>,
    pub minutes_per_day: Option<i32>,
    pub revision: i64,
}

/// Sets or clears the goals; `revision` is the one the reader saw (`GoalsChange`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GoalsChange {
    #[serde(default)]
    pub books_per_year: Option<i32>,
    #[serde(default)]
    pub minutes_per_day: Option<i32>,
    #[serde(default)]
    pub revision: i64,
}

impl GoalsChange {
    pub fn valid(&self) -> bool {
        self.books_per_year.is_none_or(|b| (1..=1000).contains(&b))
            && self.minutes_per_day.is_none_or(|m| (1..=1440).contains(&m))
    }
}

/// The reader's statistics for one zone (`ReadingStats`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub zone: String,
    pub today: i64,
    pub counting_since: Option<i64>,
    pub counting_since_day: Option<i64>,
    pub week: Period,
    pub month: Period,
    pub year: Period,
    pub streak: Streak,
    pub words_per_minute: Option<i64>,
    pub days: Vec<Day>,
    pub books: Vec<BookHistory>,
    pub goals: Goals,
    pub minutes_today: i64,
}

/// Kotlin's `Long.toInt()`, which keeps the low 32 bits.
#[expect(clippy::cast_possible_truncation, reason = "Kotlin's toInt() truncates the same way")]
fn to_int(value: i64) -> i64 {
    i64::from(value as i32)
}

/// `(millis + 30 000) / 60 000`, as `Int`.
fn minutes(millis: i64) -> i64 {
    to_int((millis + 30_000) / 60_000)
}

/// What the stats are worked out from, by day.
struct Days {
    millis: HashMap<i64, i64>,
    words: HashMap<i64, i64>,
    chapters: HashMap<i64, i64>,
    finished: HashMap<i64, i64>,
    since: Option<i64>,
    finishes: Vec<(String, i64)>,
}

fn days(db: &Connection, principal: &str, day_of: impl Fn(i64) -> i64) -> rusqlite::Result<Days> {
    let mut out = Days {
        millis: HashMap::new(),
        words: HashMap::new(),
        chapters: HashMap::new(),
        finished: HashMap::new(),
        since: None,
        finishes: Vec::new(),
    };
    let hours: Vec<(i64, i64, i64)> = db
        .prepare("SELECT hour, SUM(millis), SUM(words) FROM reader_reading_time WHERE principal_id=? GROUP BY hour ORDER BY hour")?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (hour, millis, words) in hours {
        out.since.get_or_insert(hour * 3600);
        let day = day_of(hour * 3600);
        *out.millis.entry(day).or_default() += millis;
        *out.words.entry(day).or_default() += words;
    }
    // Completed chapters count as reading on their day; ones backfilled from coverage have no real date.
    let completed: Vec<i64> = db
        .prepare("SELECT completed_at FROM reader_chapter_completion WHERE principal_id=? AND mode<>'coverage'")?
        .query_map([principal], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for at in completed {
        *out.chapters.entry(day_of(at)).or_default() += 1;
    }
    out.finishes = db
        .prepare("SELECT book_id, at FROM reader_finish_event WHERE principal_id=? ORDER BY at")?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (_, at) in &out.finishes {
        *out.finished.entry(day_of(*at)).or_default() += 1;
    }
    Ok(out)
}

/// The reader's statistics, with days at `offset` seconds from UTC, named `zone`.
pub fn stats(db: &Connection, principal: &str, zone: &str, offset: i32, now_millis: i64) -> Result<Stats> {
    let day_of = |seconds: i64| java::day_of(seconds, offset);
    let today = day_of(now_millis.div_euclid(1000));
    let (year, _, day_of_month) = java::civil(today);
    let d = days(db, principal, day_of)?;
    let active: HashSet<i64> = d
        .millis
        .iter()
        .filter(|(_, m)| **m >= 30_000)
        .map(|(day, _)| *day)
        .chain(d.chapters.keys().copied())
        .collect();
    let sum = |map: &HashMap<i64, i64>, from: i64| -> i64 {
        map.iter()
            .filter(|(day, _)| (from..=today).contains(*day))
            .map(|(_, v)| *v)
            .sum()
    };
    let period = |from: i64| Period {
        minutes: minutes(sum(&d.millis, from)),
        words: sum(&d.words, from),
        books_finished: to_int(sum(&d.finished, from)),
        active_days: i64::try_from(active.iter().filter(|day| (from..=today).contains(*day)).count()).unwrap_or(0),
    };
    let week_start = today - (java::day_of_week(today) - 1);
    let recent = today - 29;
    let recent_millis = sum(&d.millis, recent);
    let recent_words = sum(&d.words, recent);
    let speed = (recent_millis >= SPEED_MINUTES * 60_000).then(|| to_int(recent_words * 60_000 / recent_millis));
    let strip = (today - 364)..=today;
    let listed: BTreeSet<i64> = d
        .millis
        .keys()
        .chain(d.chapters.keys())
        .chain(d.finished.keys())
        .copied()
        .filter(|day| strip.contains(day))
        .collect();
    let days = listed
        .into_iter()
        .map(|day| Day {
            day,
            minutes: minutes(d.millis.get(&day).copied().unwrap_or(0)),
            chapters: d.chapters.get(&day).copied().unwrap_or(0),
            finished: d.finished.get(&day).copied().unwrap_or(0),
        })
        .collect();
    let books = books(db, principal, &d.finishes)?
        .into_iter()
        .map(|mut b| {
            b.started_day = b.started.map(day_of);
            b.finish_days = b.finishes.iter().map(|at| day_of(*at)).collect();
            b
        })
        .collect();
    Ok(Stats {
        zone: zone.to_owned(),
        today,
        counting_since: d.since,
        counting_since_day: d.since.map(day_of),
        week: period(week_start),
        month: period(today - i64::from(day_of_month) + 1),
        year: period(java::epoch_day(year, 1, 1)),
        streak: streak(&active, today),
        words_per_minute: speed,
        days,
        books,
        goals: goals(db, principal)?,
        minutes_today: minutes(d.millis.get(&today).copied().unwrap_or(0)),
    })
}

#[derive(Default)]
struct Book {
    started: Option<i64>,
    last: Option<i64>,
    millis: i64,
}

impl Book {
    fn saw(&mut self, at: i64) {
        self.started = Some(self.started.map_or(at, |s| s.min(at)));
        self.last = Some(self.last.map_or(at, |l| l.max(at)));
    }
}

/// Books in the order they were first seen, as Kotlin's `LinkedHashMap` keeps them.
#[derive(Default)]
struct Seen {
    books: Vec<(String, Book)>,
    at: HashMap<String, usize>,
}

impl Seen {
    fn entry(&mut self, id: &str) -> &mut Book {
        let index = if let Some(index) = self.at.get(id) {
            *index
        } else {
            self.books.push((id.to_owned(), Book::default()));
            self.at.insert(id.to_owned(), self.books.len() - 1);
            self.books.len() - 1
        };
        &mut self.books[index].1
    }
}

fn books(db: &Connection, principal: &str, finishes: &[(String, i64)]) -> rusqlite::Result<Vec<BookHistory>> {
    let mut seen = Seen::default();
    let times: Vec<(String, i64, i64, i64)> = db
        .prepare("SELECT book_id, MIN(hour), MAX(hour), SUM(millis) FROM reader_reading_time WHERE principal_id=? GROUP BY book_id")?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, first, last, millis) in times {
        let book = seen.entry(&id);
        book.saw(first * 3600);
        book.saw(last * 3600 + 3599);
        book.millis += millis;
    }
    let chapters: Vec<(String, i64, i64)> = db
        .prepare(
            "SELECT e.series_id, MIN(c.completed_at), MAX(c.completed_at) FROM reader_chapter_completion c
             JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=? AND c.mode<>'coverage' GROUP BY e.series_id",
        )?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (id, first, last) in chapters {
        let book = seen.entry(&id);
        book.saw(first);
        book.saw(last);
    }
    // Each book's finishes, oldest first; books seen only here follow in the order they first finished.
    let mut ended: HashMap<&str, Vec<i64>> = HashMap::new();
    for (id, when) in finishes {
        seen.entry(id);
        ended.entry(id.as_str()).or_default().push(*when);
    }
    let ratings: HashMap<String, String> = db
        .prepare("SELECT book_id, rating FROM reader_book_rating WHERE principal_id=?")?
        .query_map([principal], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut out = Vec::with_capacity(seen.books.len());
    for (id, b) in seen.books {
        let ends = ended.get(id.as_str()).cloned().unwrap_or_default();
        let last_read = [b.last, ends.iter().max().copied()].into_iter().flatten().max();
        out.push(BookHistory {
            title: wordperch_library::catalog::title(db, &id)?,
            rating: ratings.get(&id).cloned(),
            started: b.started,
            finishes: ends,
            minutes: minutes(b.millis),
            last_read,
            started_day: None,
            finish_days: Vec::new(),
            book_id: id,
        });
    }
    out.sort_by(|a, b| b.last_read.unwrap_or(i64::MIN).cmp(&a.last_read.unwrap_or(i64::MIN)));
    out.truncate(1000);
    Ok(out)
}

/// The streak for `active` days as of `today` (`readingStreak`). One missed day between two days read is forgiven;
/// two in a row end the streak.
pub fn streak<S: std::hash::BuildHasher>(active: &HashSet<i64, S>, today: i64) -> Streak {
    let days: BTreeSet<i64> = active.iter().copied().filter(|d| *d <= today).collect();
    let Some(last) = days.last().copied() else {
        return Streak::default();
    };
    let (mut longest, mut run, mut previous) = (0, 0, None::<i64>);
    for day in &days {
        run = if previous.is_some_and(|p| day - p <= 2) {
            run + 1
        } else {
            1
        };
        longest = longest.max(run);
        previous = Some(*day);
    }
    Streak {
        days: if today - last <= 2 { run } else { 0 },
        longest,
        read_today: days.contains(&today),
    }
}

pub fn goals(db: &Connection, principal: &str) -> rusqlite::Result<Goals> {
    Ok(db
        .query_row(
            "SELECT books_per_year, minutes_per_day, revision FROM reader_reading_goal WHERE principal_id=?",
            [principal],
            |r| {
                Ok(Goals {
                    books_per_year: r.get(0)?,
                    minutes_per_day: r.get(1)?,
                    revision: r.get(2)?,
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

/// The earliest finish a reader may enter: 1900-01-01 (`ReadingStatsStore.EARLIEST_FINISH`).
pub const EARLIEST_FINISH: i64 = -2_208_988_800;

/// `FinishChange`: a book's finish to add (`to`), move (`at` to `to`) or remove (`at`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FinishChange {
    pub book_id: String,
    #[serde(default)]
    pub at: Option<i64>,
    #[serde(default)]
    pub to: Option<i64>,
}

impl FinishChange {
    /// A book ID of 1 to 200 units, and a finish to change.
    pub fn valid(&self) -> bool {
        (1..=200).contains(&wordperch_domain::kotlin::utf16_len(&self.book_id))
            && (self.at.is_some() || self.to.is_some())
    }
}

/// Corrects one of a book's finish dates (`ReadingStatsStore.changeFinish`); the book's finishes after it, oldest
/// first. A date entered for today may be a little ahead of now: it counts as now.
pub fn change_finish(db: &Connection, principal: &str, change: &FinishChange, now: i64) -> Result<Vec<i64>> {
    let at = change.at;
    let to = change
        .to
        .map(|t| if (now..=now + 86_400).contains(&t) { now } else { t });
    if !change.valid() || to.is_some_and(|t| !(EARLIEST_FINISH..=now).contains(&t)) {
        return Err(Error::Failure("invalid_finish"));
    }
    let has = |at: i64| -> rusqlite::Result<bool> {
        Ok(db
            .query_row(
                "SELECT 1 FROM reader_finish_event WHERE principal_id=? AND book_id=? AND at=?",
                params![principal, change.book_id, at],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    };
    if let Some(at) = at
        && !has(at)?
    {
        return Err(Error::Failure("invalid_finish"));
    }
    if let Some(to) = to
        && Some(to) != at
        && has(to)?
    {
        return Err(Error::Failure("finish_exists"));
    }
    if let Some(at) = at {
        db.execute(
            "DELETE FROM reader_finish_event WHERE principal_id=? AND book_id=? AND at=?",
            params![principal, change.book_id, at],
        )?;
    }
    if let Some(to) = to {
        db.execute(
            "INSERT INTO reader_finish_event(principal_id, book_id, at, source) VALUES(?,?,?,'reader')",
            params![principal, change.book_id, to],
        )?;
    }
    Ok(db
        .prepare("SELECT at FROM reader_finish_event WHERE principal_id=? AND book_id=? ORDER BY at")?
        .query_map(params![principal, change.book_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

/// Sets or clears the reader's goals, if they are still the ones the reader saw.
pub fn set_goals(db: &Connection, principal: &str, change: &GoalsChange, now: i64) -> Result<Goals> {
    if !change.valid() {
        return Err(Error::Failure("invalid_goals"));
    }
    let current = goals(db, principal)?;
    if change.revision != current.revision {
        return Err(Error::Failure("reading_goals_changed"));
    }
    db.execute(
        "INSERT INTO reader_reading_goal(principal_id, books_per_year, minutes_per_day, revision, updated_at) VALUES(?,?,?,?,?)
         ON CONFLICT(principal_id) DO UPDATE SET books_per_year=excluded.books_per_year, minutes_per_day=excluded.minutes_per_day,
             revision=excluded.revision, updated_at=excluded.updated_at",
        params![principal, change.books_per_year, change.minutes_per_day, current.revision + 1, now],
    )?;
    Ok(goals(db, principal)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaks_forgive_one_day() {
        let active: HashSet<i64> = [1, 3, 4, 8, 9, 11].into_iter().collect();
        assert_eq!(
            streak(&active, 12),
            Streak {
                days: 3,
                longest: 3,
                read_today: false
            }
        );
        assert_eq!(streak(&active, 14).days, 0);
        assert_eq!(streak(&HashSet::new(), 1), Streak::default());
    }
}
