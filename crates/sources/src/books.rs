mod advised;
mod judging;
mod offers;
mod service;

use rusqlite::{Connection, Result, Row, params};
use wordperch_sources_api::books::{Book, BookFinding, Heard, MOST_OFFERED, Said};
use wordperch_sources_api::records::{BookQuery, BookRecord, Identifier, Level, Question, RECORD_SHAPE};
use wordperch_sources_api::source::{Answer, Introduction};
use wordperch_sources_api::{Ask, Subject};

use crate::{licence, order};
use judging::Picked;

const DAY: i64 = 24 * 60 * 60;
const FOUND_AGAIN: i64 = 180 * DAY;
const NOTHING_AGAIN: i64 = 90 * DAY;
const LONGEST_BACKOFF: i64 = 30 * DAY;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Found,
    Candidate,
    Unsure,
    Nothing,
    NoWay,
    Failed,
}

impl Outcome {
    const ALL: [Self; 6] = [
        Self::Found,
        Self::Candidate,
        Self::Unsure,
        Self::Nothing,
        Self::NoWay,
        Self::Failed,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Found => "found",
            Self::Candidate => "candidate",
            Self::Unsure => "unsure",
            Self::Nothing => "nothing",
            Self::NoWay => "no_way",
            Self::Failed => "failed",
        }
    }

    const fn again(self) -> i64 {
        match self {
            Self::Found => FOUND_AGAIN,
            Self::Candidate => 0,
            Self::Unsure | Self::Nothing | Self::NoWay | Self::Failed => NOTHING_AGAIN,
        }
    }
}

struct Held {
    source: String,
    outcome: Outcome,
    records: Vec<BookRecord>,
    chosen: bool,
    again_at: i64,
    tried: bool,
    version: String,
    attempts: i64,
}

impl Held {
    fn about_it(&self) -> Option<&BookRecord> {
        let known = self.outcome == Outcome::Found || (self.chosen && self.outcome == Outcome::Candidate);
        self.records.first().filter(|_| known)
    }
}

fn held(db: &Connection, book: Book<'_>) -> Result<Vec<Held>> {
    let row = |r: &Row<'_>| {
        let outcome: String = r.get(1)?;
        Ok(Held {
            source: r.get(0)?,
            outcome: Outcome::ALL
                .into_iter()
                .find(|known| known.name() == outcome)
                .unwrap_or(Outcome::Failed),
            records: serde_json::from_str(&r.get::<_, String>(2)?).unwrap_or_default(),
            chosen: r.get(3)?,
            again_at: r.get(4)?,
            version: r.get(5)?,
            attempts: r.get(6)?,
            tried: r.get(7)?,
        })
    };
    db.prepare_cached(
        "SELECT source, outcome, records, chosen, again_at, source_version, attempts, tried
         FROM book_answer
         WHERE connection_id=? AND book=? ORDER BY source",
    )?
    .query_map([book.connection, book.id], row)?
    .collect()
}

struct Kept<'a> {
    source: &'a str,
    version: &'a str,
    outcome: Outcome,
    records: &'a [BookRecord],
    chosen: bool,
    tried: bool,
    again_at: i64,
}

fn keep(db: &Connection, book: Book<'_>, kept: &Kept<'_>, now: i64) -> Result<()> {
    let records = serde_json::to_string(kept.records).unwrap_or_else(|_| "[]".to_owned());
    db.prepare_cached(
        "INSERT INTO book_answer(connection_id, book, source, outcome, records, chosen, tried, source_version, shape,
            asked_at, again_at) VALUES(?,?,?,?,?,?,?,?,?,?,?)
         ON CONFLICT DO UPDATE SET outcome=excluded.outcome, records=excluded.records, chosen=excluded.chosen,
            tried=excluded.tried, source_version=excluded.source_version, shape=excluded.shape, asked_at=excluded.asked_at,
            again_at=excluded.again_at, attempts=0",
    )?
    .execute(params![
        book.connection,
        book.id,
        kept.source,
        kept.outcome.name(),
        records,
        kept.chosen,
        kept.tried,
        kept.version,
        RECORD_SHAPE,
        now,
        kept.again_at,
    ])?;
    Ok(())
}

fn awake<'a>(db: &Connection, sources: &[&'a Introduction], now: i64) -> Result<Vec<&'a Introduction>> {
    let mut awake = Vec::new();
    for source in sources.iter().filter(|source| source.books.is_some()) {
        if order::allowance(db, source, now)? > 0 {
            awake.push(*source);
        }
    }
    Ok(awake)
}

fn to_ask<'a>(rows: &[Held], awake: &[&'a Introduction], now: i64) -> Vec<&'a Introduction> {
    let waits = |source: &&&Introduction| {
        let row = rows.iter().find(|row| row.source == source.id);
        row.is_none_or(|row| row.again_at <= now)
    };
    awake.iter().filter(waits).copied().collect()
}

fn numbers(record: &BookRecord, level: Level) -> impl Iterator<Item = Identifier> + '_ {
    let numbers = record.identifiers.iter().filter(move |number| number.level == level);
    numbers.map(|number| Identifier {
        kind: number.kind.clone(),
        value: number.value.clone(),
    })
}

struct Way {
    number: Identifier,
    sure: bool,
}

fn ways(source: &str, rows: &[Held], said: &Said) -> Vec<Way> {
    let way = |sure: bool| move |number| Way { number, sure };
    let own = rows.iter().find(|row| row.source == source);
    if own.is_some_and(|row| row.tried) {
        return Vec::new();
    }
    let known: Vec<&BookRecord> = rows.iter().filter_map(Held::about_it).collect();
    let at = |level: Level| known.iter().flat_map(move |record| numbers(record, level));
    own.filter(|row| row.outcome == Outcome::Candidate)
        .into_iter()
        .flat_map(|row| row.records.iter().map(move |record| (row.chosen, record)))
        .flat_map(|(chosen, record)| {
            numbers(record, Level::Edition)
                .chain(numbers(record, Level::Work))
                .map(way(chosen))
        })
        .chain(at(Level::Edition).map(way(true)))
        .chain(said.identifiers.iter().cloned().map(way(false)))
        .chain(at(Level::Work).map(way(true)))
        .collect()
}

fn way(source: &Introduction, rows: &[Held], said: &Said) -> Option<Way> {
    let reads = &source.books.as_ref()?.reads;
    ways(&source.id, rows, said)
        .into_iter()
        .find(|way| reads.contains(&way.number.kind))
}

fn known_as(rows: &[Held], said: &Said) -> Said {
    let Some(record) = rows.iter().find_map(Held::about_it) else {
        return said.clone();
    };
    let Some(title) = record.title.clone() else {
        return said.clone();
    };
    let place = record.series.first();
    Said {
        title: record
            .subtitle
            .as_ref()
            .map_or_else(|| title.clone(), |subtitle| format!("{title}: {subtitle}")),
        named_after_file: false,
        authors: record.authors.iter().map(|author| author.name.clone()).collect(),
        identifiers: Vec::new(),
        language: record.language.clone().or_else(|| said.language.clone()),
        published: record.published.clone().or_else(|| said.published.clone()),
        series: place.map(|place| place.name.clone()),
        number: place.and_then(|place| place.number.as_deref()?.trim().parse().ok()),
    }
}

fn query(said: Said) -> BookQuery {
    BookQuery {
        title: said.title,
        authors: said.authors,
        language: said.language,
        published: said.published,
        series: said.series,
    }
}

fn next(db: &Connection, book: Book<'_>, said: &Said, sources: &[&Introduction], now: i64) -> Result<Option<Ask>> {
    if offers::left(db, book)? {
        return Ok(None);
    }
    let awake = awake(db, sources, now)?;
    let mut rows = held(db, book)?;
    for source in &awake {
        let Some(row) = rows
            .iter_mut()
            .find(|row| row.source == source.id && row.outcome == Outcome::Candidate)
        else {
            continue;
        };
        let reads = source.books.as_ref().map_or(&[][..], |about| &about.reads);
        let readable = |record: &BookRecord| record.identifiers.iter().any(|number| reads.contains(&number.kind));
        if !row.records.first().is_some_and(readable) {
            row.outcome = Outcome::Found;
            row.again_at = now + FOUND_AGAIN;
            let kept = Kept {
                source: &source.id,
                version: &source.version,
                outcome: Outcome::Found,
                records: &row.records,
                chosen: row.chosen,
                tried: row.tried,
                again_at: row.again_at,
            };
            keep(db, book, &kept, now)?;
        }
    }
    let waiting = to_ask(&rows, &awake, now);
    let read = waiting
        .iter()
        .find_map(|source| Some((*source, Question::ReadBook(way(source, &rows, said)?.number))));
    let search = || {
        let as_known = known_as(&rows, said);
        let finds = |source: &&&Introduction| source.books.as_ref().is_some_and(|about| about.finds);
        let source = waiting
            .iter()
            .find(finds)
            .filter(|_| !as_known.title.trim().is_empty())?;
        Some((*source, Question::FindBooks(query(as_known))))
    };
    if let Some((source, question)) = read.or_else(search) {
        return Ok(Some(Ask {
            source: source.id.clone(),
            question,
            allowance: order::allowance(db, source, now)?,
        }));
    }
    for source in waiting {
        let kept = Kept {
            source: &source.id,
            version: &source.version,
            outcome: Outcome::NoWay,
            records: &[],
            chosen: false,
            tried: false,
            again_at: now + Outcome::NoWay.again(),
        };
        keep(db, book, &kept, now)?;
    }
    Ok(None)
}

fn judged(said: &Said, rows: &[Held], ask: &Ask, records: Vec<BookRecord>) -> (Outcome, Vec<BookRecord>) {
    let (picked, one) = match &ask.question {
        Question::ReadBook(asked) => (
            judging::read(said, asked, is_sure(&ask.source, rows, said, asked), records),
            Outcome::Found,
        ),
        Question::FindBooks(_) => (judging::pick(&known_as(rows, said), records), Outcome::Candidate),
        Question::ReadPerson(_) | Question::FindPeople(_) => (Picked::Nothing, Outcome::Nothing),
    };
    let mut doubtful = match picked {
        Picked::One(record) => return (one, vec![*record]),
        Picked::Several(records) => records,
        Picked::Nothing => Vec::new(),
    };
    if rows.iter().any(|row| row.about_it().is_some()) {
        return (Outcome::Nothing, Vec::new());
    }
    let earlier = rows
        .iter()
        .filter(|row| row.source == ask.source && row.outcome == Outcome::Unsure)
        .flat_map(|row| &row.records);
    for record in earlier {
        if doubtful.iter().all(|known| known.id != record.id) {
            doubtful.push(record.clone());
        }
    }
    doubtful.truncate(MOST_OFFERED);
    if doubtful.is_empty() {
        (Outcome::Nothing, doubtful)
    } else {
        (Outcome::Unsure, doubtful)
    }
}

fn is_sure(source: &str, rows: &[Held], said: &Said, asked: &Identifier) -> bool {
    ways(source, rows, said)
        .into_iter()
        .any(|way| way.sure && way.number == *asked)
}

fn answered(db: &Connection, book: Book<'_>, said: &Said, heard: Heard<'_>, now: i64) -> Result<()> {
    let Heard { ask, source, answer } = heard;
    let records = match answer {
        Answer::Busy { wait_seconds } => return order::rest(db, &source.id, now + i64::from(wait_seconds)),
        Answer::Failed(_) => return failed(db, book, &source.id, now),
        Answer::Nothing => Vec::new(),
        Answer::Found(records) => records,
    };
    order::worked(db, &source.id)?;
    let rows = held(db, book)?;
    let own = rows.iter().find(|row| row.source == source.id);
    let (mut outcome, mut records) = judged(said, &rows, ask, records);
    let by_person = own.is_some_and(|row| row.chosen);
    if let Some(row) = own.filter(|_| by_person && outcome != Outcome::Found) {
        outcome = Outcome::Found;
        records.clone_from(&row.records);
    }
    let finds = source.books.as_ref().is_some_and(|about| about.finds);
    let settled = matches!(outcome, Outcome::Found | Outcome::Candidate);
    let searched = own.is_some_and(|row| row.outcome == Outcome::Candidate);
    let title_next = finds && !settled && !searched && matches!(ask.question, Question::ReadBook(_));
    let kept = Kept {
        source: &source.id,
        version: &source.version,
        outcome,
        records: &records,
        chosen: by_person,
        tried: title_next,
        again_at: if title_next { now } else { now + outcome.again() },
    };
    keep(db, book, &kept, now)?;
    if outcome == Outcome::Found {
        ask_the_others(db, book, now)?;
    }
    Ok(())
}

fn ask_the_others(db: &Connection, book: Book<'_>, now: i64) -> Result<()> {
    db.prepare_cached(
        "UPDATE book_answer SET again_at=?3 WHERE connection_id=?1 AND book=?2 AND outcome IN ('no_way', 'unsure')",
    )?
    .execute(params![book.connection, book.id, now])?;
    Ok(())
}

fn failed(db: &Connection, book: Book<'_>, source: &str, now: i64) -> Result<()> {
    order::failed(db, source, now)?;
    let rows = held(db, book)?;
    let attempts = rows
        .iter()
        .find(|row| row.source == source)
        .map_or(0, |row| row.attempts);
    let doublings = u32::try_from(attempts.clamp(0, 5)).unwrap_or(0);
    let again = now + (DAY << doublings).min(LONGEST_BACKOFF);
    db.prepare_cached(
        "INSERT INTO book_answer(connection_id, book, source, outcome, records, source_version, shape, asked_at, again_at,
            attempts) VALUES(?,?,?,'failed','[]','',?,?,?,1)
         ON CONFLICT DO UPDATE SET asked_at=excluded.asked_at, again_at=excluded.again_at, attempts=attempts+1,
            outcome=CASE WHEN outcome='found' OR chosen=1 THEN 'found' ELSE 'failed' END,
            records=CASE WHEN outcome='found' OR chosen=1 THEN records ELSE '[]' END",
    )?
    .execute(params![book.connection, book.id, source, RECORD_SHAPE, now, again])?;
    Ok(())
}

fn findings(db: &Connection, book: Book<'_>) -> Result<Vec<BookFinding>> {
    let order = order::enabled(db, Subject::Books)?;
    let mut found: Vec<(usize, BookFinding)> = held(db, book)?
        .into_iter()
        .filter_map(|row| {
            let place = order.iter().position(|id| *id == row.source)?;
            let mut record = row.about_it()?.clone();
            record.description = record
                .description
                .take()
                .filter(|text| licence::may_be_shown(&text.credit));
            record.covers.retain(|cover| licence::may_be_shown(&cover.credit));
            let finding = BookFinding {
                source: row.source,
                version: row.version,
                record,
            };
            Some((place, finding))
        })
        .collect();
    found.sort_by_key(|(place, _)| *place);
    Ok(found.into_iter().map(|(_, finding)| finding).collect())
}
