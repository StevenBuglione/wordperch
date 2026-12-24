use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_sources_api::records::{Identifier, KnownWork, PersonQuery, PersonRecord, Question, RECORD_SHAPE};
use wordperch_sources_api::source::{Answer, Introduction};
use wordperch_sources_api::{Ask, Finding, Progress, SourceFacts, Who, Writer};
use wordperch_store::CachedReads as _;

use crate::matching::{self, Chosen};
use crate::{licence, order};

const DAY: i64 = 24 * 60 * 60;
const FOUND_AGAIN: i64 = 180 * DAY;
const NOTHING_AGAIN: i64 = 90 * DAY;
const LONGEST_BACKOFF: i64 = 30 * DAY;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Found,
    Candidate,
    Nothing,
    Ambiguous,
    NoWay,
}

impl Outcome {
    const fn name(self) -> &'static str {
        match self {
            Self::Found => "found",
            Self::Candidate => "candidate",
            Self::Nothing => "nothing",
            Self::Ambiguous => "ambiguous",
            Self::NoWay => "no_way",
        }
    }

    const fn again(self) -> i64 {
        match self {
            Self::Found => FOUND_AGAIN,
            Self::Candidate => 0,
            Self::Nothing | Self::Ambiguous | Self::NoWay => NOTHING_AGAIN,
        }
    }
}

struct Held {
    source: String,
    outcome: String,
    record: Option<PersonRecord>,
    again_at: i64,
}

fn read(raw: Option<String>) -> Option<PersonRecord> {
    serde_json::from_str(&raw?).ok()
}

fn held(db: &Connection, who: Who<'_>) -> rusqlite::Result<Vec<Held>> {
    let row = |r: &Row<'_>| {
        Ok(Held {
            source: r.get(0)?,
            outcome: r.get(1)?,
            record: read(r.get(2)?),
            again_at: r.get(3)?,
        })
    };
    db.prepare_cached(
        "SELECT source, outcome, record, again_at FROM person_record WHERE connection_id=? AND person_id=? ORDER BY source",
    )?
    .query_map([who.connection, who.id], row)?
    .collect()
}

fn keep(
    db: &Connection,
    who: Who<'_>,
    source: &str,
    outcome: Outcome,
    record: Option<&PersonRecord>,
    now: i64,
) -> rusqlite::Result<()> {
    let text = record.and_then(|record| serde_json::to_string(record).ok());
    let pictured = record.is_some_and(|record| usable_portrait(record).is_some()) && outcome == Outcome::Found;
    db.prepare_cached(
        "INSERT INTO person_record(connection_id, person_id, source, outcome, record, shape, asked_at, again_at, portrait)
         VALUES(?,?,?,?,?,?,?,?,CASE WHEN ? THEN 'waiting' END)
         ON CONFLICT DO UPDATE SET outcome=excluded.outcome, shape=excluded.shape, asked_at=excluded.asked_at,
            again_at=excluded.again_at, attempts=0, record=excluded.record,
            portrait=CASE WHEN excluded.portrait IS NOT NULL AND portrait IS NOT NULL
                AND json_extract(record,'$.portrait.address')=json_extract(excluded.record,'$.portrait.address')
                THEN portrait ELSE excluded.portrait END",
    )?
    .execute(params![
        who.connection,
        who.id,
        source,
        outcome.name(),
        text,
        RECORD_SHAPE,
        now,
        now + outcome.again(),
        pictured
    ])?;
    Ok(())
}

pub(crate) fn usable_portrait(record: &PersonRecord) -> Option<&wordperch_sources_api::records::PictureLink> {
    record
        .portrait
        .as_ref()
        .filter(|picture| licence::may_be_shown(&picture.credit))
}

type Stands = HashMap<(String, String), HashMap<String, (i64, bool, i64)>>;

fn stands(db: &Connection) -> rusqlite::Result<Stands> {
    let mut stands: Stands = HashMap::new();
    let mut statement = db.prepare_cached(
        "SELECT connection_id, person_id, source, again_at, portrait='waiting', portrait_again_at FROM person_record",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let waiting = row.get::<_, Option<bool>>(4)?.unwrap_or(false);
        stands
            .entry((row.get(0)?, row.get(1)?))
            .or_default()
            .insert(row.get(2)?, (row.get(3)?, waiting, row.get(5)?));
    }
    Ok(stands)
}

fn awake<'a>(db: &Connection, sources: &[&'a Introduction], now: i64) -> rusqlite::Result<Vec<&'a Introduction>> {
    let mut awake = Vec::new();
    for source in sources.iter().filter(|source| source.people.is_some()) {
        if order::allowance(db, source, now)? > 0 {
            awake.push(*source);
        }
    }
    Ok(awake)
}

pub(crate) fn due<'a>(
    db: &Connection,
    writers: &'a [Writer],
    sources: &[&Introduction],
    now: i64,
) -> rusqlite::Result<Vec<&'a Writer>> {
    let awake = awake(db, sources, now)?;
    let stands = stands(db)?;
    let waits = |writer: &&Writer| {
        let known = stands.get(&(writer.connection.clone(), writer.id.clone()));
        awake.iter().any(|source| {
            known
                .and_then(|known| known.get(&source.id))
                .is_none_or(|(again, waiting, picture_again)| {
                    *again <= now || (*waiting && !writer.pictured && *picture_again <= now)
                })
        })
    };
    Ok(writers.iter().filter(waits).collect())
}

fn way(source: &Introduction, rows: &[Held]) -> Option<Identifier> {
    let reads = &source.people.as_ref()?.reads;
    let usable = |row: &&Held| row.outcome == "found" || (row.source == source.id && row.outcome == "candidate");
    let mut known: Vec<&Identifier> = rows
        .iter()
        .filter(usable)
        .filter_map(|row| row.record.as_ref())
        .flat_map(|record| &record.identifiers)
        .collect();
    known.sort();
    reads
        .iter()
        .find_map(|kind| known.iter().find(|one| one.kind == *kind).map(|one| (*one).clone()))
}

pub(crate) fn next(
    db: &Connection,
    writer: &Writer,
    works: &[KnownWork],
    sources: &[&Introduction],
    now: i64,
) -> rusqlite::Result<Option<Ask>> {
    for source in sources {
        settle(db, writer, source, now)?;
    }
    let rows = held(db, writer.who())?;
    let pending = |source: &&&Introduction| {
        let row = rows.iter().find(|row| row.source == source.id);
        row.is_none_or(|row| row.again_at <= now)
    };
    let awake = awake(db, sources, now)?;
    let waiting: Vec<&Introduction> = awake.iter().filter(pending).copied().collect();
    let read = waiting
        .iter()
        .find_map(|source| way(source, &rows).map(|known| (*source, Question::ReadPerson(known))));
    let find = || {
        let finds = |source: &&&Introduction| source.people.as_ref().is_some_and(|about| about.finds);
        let source = waiting.iter().find(finds).filter(|_| !works.is_empty())?;
        let query = PersonQuery {
            names: vec![writer.name.clone()],
            works: works.to_vec(),
        };
        Some((*source, Question::FindPeople(query)))
    };
    if let Some((source, question)) = read.or_else(find) {
        return Ok(Some(Ask {
            source: source.id.clone(),
            question,
            allowance: order::allowance(db, source, now)?,
        }));
    }
    for source in waiting {
        keep(db, writer.who(), &source.id, Outcome::NoWay, None, now)?;
    }
    Ok(None)
}

pub(crate) fn answered(
    db: &Connection,
    writer: &Writer,
    works: &[KnownWork],
    ask: &Ask,
    answer: Answer<Vec<PersonRecord>>,
    now: i64,
) -> rusqlite::Result<()> {
    let who = writer.who();
    let source = ask.source.as_str();
    let records = match answer {
        Answer::Busy { wait_seconds } => return order::rest(db, source, now + i64::from(wait_seconds)),
        Answer::Failed(_) => return failed(db, who, source, now),
        Answer::Nothing => Vec::new(),
        Answer::Found(records) => records,
    };
    order::worked(db, source)?;
    let rows = held(db, who)?;
    let (outcome, record) = match &ask.question {
        Question::FindPeople(_) => match matching::choose(&writer.name, works, records) {
            Chosen::One(record) => (Outcome::Candidate, Some(*record)),
            Chosen::Several => (Outcome::Ambiguous, None),
            Chosen::Nobody => (Outcome::Nothing, None),
        },
        Question::ReadPerson(asked) => match read_as(writer, asked, source, &rows, records) {
            Some(record) => (Outcome::Found, Some(record)),
            None => (Outcome::Nothing, None),
        },
        Question::ReadBook(_) | Question::FindBooks(_) => (Outcome::Nothing, None),
    };
    keep(db, who, source, outcome, record.as_ref(), now)?;
    if outcome == Outcome::Found {
        db.prepare_cached(
            "UPDATE person_record SET again_at=?3 WHERE connection_id=?1 AND person_id=?2 AND outcome='no_way'",
        )?
        .execute(params![who.connection, who.id, now])?;
    }
    Ok(())
}

fn settle(db: &Connection, writer: &Writer, source: &Introduction, now: i64) -> rusqlite::Result<()> {
    let rows = held(db, writer.who())?;
    let candidate = rows
        .iter()
        .find(|row| row.source == source.id && row.outcome == "candidate");
    let Some(record) = candidate.and_then(|row| row.record.as_ref()) else {
        return Ok(());
    };
    if way(source, &rows).is_some() {
        return Ok(());
    }
    let fits = fits(writer, &source.id, &rows, record);
    let (outcome, record) = if fits {
        (Outcome::Found, Some(record))
    } else {
        (Outcome::Nothing, None)
    };
    keep(db, writer.who(), &source.id, outcome, record, now)
}

fn fits(writer: &Writer, source: &str, rows: &[Held], record: &PersonRecord) -> bool {
    let mut others = rows.iter().filter(|row| row.source != source && row.outcome == "found");
    matching::goes_by(record, &writer.name)
        && !others.any(|row| {
            row.record
                .as_ref()
                .is_some_and(|other| matching::contradict(record, other))
        })
}

fn read_as(
    writer: &Writer,
    asked: &Identifier,
    source: &str,
    rows: &[Held],
    records: Vec<PersonRecord>,
) -> Option<PersonRecord> {
    let mut records = records.into_iter().filter(|record| record.identifiers.contains(asked));
    let record = records.next()?;
    (records.next().is_none() && fits(writer, source, rows, &record)).then_some(record)
}

fn failed(db: &Connection, who: Who<'_>, source: &str, now: i64) -> rusqlite::Result<()> {
    order::failed(db, source, now)?;
    let attempts: Option<i64> = db
        .query_row_cached(
            "SELECT attempts FROM person_record WHERE connection_id=? AND person_id=? AND source=?",
            [who.connection, who.id, source],
            |r| r.get(0),
        )
        .optional()?;
    let doublings = u32::try_from(attempts.unwrap_or(0).clamp(0, 5)).unwrap_or(0);
    let again = now + (DAY << doublings).min(LONGEST_BACKOFF);
    db.prepare_cached(
        "INSERT INTO person_record(connection_id, person_id, source, outcome, shape, asked_at, again_at, attempts)
         VALUES(?,?,?,'failed',?,?,?,1)
         ON CONFLICT DO UPDATE SET asked_at=excluded.asked_at, again_at=excluded.again_at, attempts=attempts+1,
            outcome=CASE outcome WHEN 'found' THEN outcome ELSE 'failed' END,
            record=CASE outcome WHEN 'found' THEN record END",
    )?
    .execute(params![who.connection, who.id, source, RECORD_SHAPE, now, again])?;
    Ok(())
}

pub(crate) fn findings(db: &Connection, who: Who<'_>) -> rusqlite::Result<Vec<Finding>> {
    let enabled = order::enabled(db)?;
    let row = |r: &Row<'_>| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, read(r.get(2)?)));
    let mut findings: Vec<Finding> = db
        .prepare_cached(
            "SELECT p.source, s.name, p.record FROM person_record p JOIN source_state s ON s.source=p.source
             WHERE p.connection_id=? AND p.person_id=? AND p.outcome='found' AND s.enabled=1",
        )?
        .query_map([who.connection, who.id], row)?
        .filter_map(|row| match row {
            Ok((source, name, record)) => record.map(|record| Ok(Finding { source, name, record })),
            Err(error) => Some(Err(error)),
        })
        .collect::<rusqlite::Result<_>>()?;
    findings.sort_by_key(|one| enabled.iter().position(|id| *id == one.source));
    for finding in &mut findings {
        let record = &mut finding.record;
        record.biography = record
            .biography
            .take()
            .filter(|text| licence::may_be_shown(&text.credit));
        record.portrait = record
            .portrait
            .take()
            .filter(|picture| licence::may_be_shown(&picture.credit));
    }
    Ok(findings)
}

pub(crate) fn facts(db: &Connection, who: Who<'_>) -> rusqlite::Result<Vec<SourceFacts>> {
    let findings = findings(db, who)?
        .into_iter()
        .filter(|one| !one.record.facts.is_empty());
    Ok(findings
        .map(|one| SourceFacts {
            name: one.name,
            link: one.record.link,
            facts: one.record.facts,
        })
        .collect())
}

pub(crate) fn known(db: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    db.prepare_cached("SELECT DISTINCT connection_id, person_id FROM person_record ORDER BY connection_id, person_id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

pub(crate) fn progress(
    db: &Connection,
    writers: &[Writer],
    sources: &[&Introduction],
    now: i64,
) -> rusqlite::Result<Progress> {
    let found: HashSet<(String, String)> = db
        .prepare_cached(
            "SELECT DISTINCT p.connection_id, p.person_id FROM person_record p JOIN source_state s ON s.source=p.source
             WHERE p.outcome='found' AND s.enabled=1",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let stands = stands(db)?;
    let asking: Vec<&&Introduction> = sources.iter().filter(|source| source.people.is_some()).collect();
    let waits = |writer: &&Writer| {
        let known = stands.get(&(writer.connection.clone(), writer.id.clone()));
        asking.iter().any(|source| {
            let stand = known.and_then(|known| known.get(&source.id));
            stand.is_none_or(|(again, _, _)| *again <= now)
        })
    };
    let has = |writer: &&Writer| found.contains(&(writer.connection.clone(), writer.id.clone()));
    Ok(Progress {
        writers: writers.len(),
        waiting: writers.iter().filter(waits).count(),
        found: writers.iter().filter(has).count(),
    })
}
