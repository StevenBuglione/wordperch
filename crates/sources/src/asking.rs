use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension as _, Row, params};
use wordperch_sources_api::records::{
    Identifier, KnownWork, PersonLookup, PersonQuery, PersonRecord, Question, RECORD_SHAPE,
};
use wordperch_sources_api::source::{Answer, Introduction};
use wordperch_sources_api::{Ask, Finding, Progress, SamePerson, SourceFacts, Subject, Who, Writer};
use wordperch_store::CachedReads as _;

use crate::matching::{self, Chosen};
use crate::{languages, licence, order};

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
    languages: Vec<String>,
    failed: bool,
}

impl Held {
    fn lacks(&self, wanted: &[String]) -> bool {
        lacks(&self.outcome, self.failed, &self.languages, wanted)
    }
}

fn lacks(outcome: &str, failed: bool, asked: &[String], wanted: &[String]) -> bool {
    outcome == "found" && !failed && wanted.iter().any(|one| !asked.contains(one))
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
            languages: languages::split(&r.get::<_, String>(4)?),
            failed: r.get(5)?,
        })
    };
    db.prepare_cached(
        "SELECT source, outcome, record, again_at, languages, attempts>0 FROM person_record
         WHERE connection_id=? AND person_id=? ORDER BY source",
    )?
    .query_map([who.connection, who.id], row)?
    .collect()
}

fn keep(
    db: &Connection,
    who: Who<'_>,
    source: &str,
    outcome: Outcome,
    record: Option<(&PersonRecord, &[String])>,
    now: i64,
) -> rusqlite::Result<()> {
    let languages = record.map_or_else(String::new, |(_, asked)| asked.join(" "));
    let record = record.map(|(record, _)| record);
    let text = record.and_then(|record| serde_json::to_string(record).ok());
    let pictured = record.is_some_and(|record| usable_portrait(record).is_some()) && outcome == Outcome::Found;
    db.prepare_cached(
        "INSERT INTO person_record(connection_id, person_id, source, outcome, record, languages, shape, asked_at, again_at,
            portrait)
         VALUES(?,?,?,?,?,?,?,?,?,CASE WHEN ? THEN 'waiting' END)
         ON CONFLICT DO UPDATE SET outcome=excluded.outcome, shape=excluded.shape, asked_at=excluded.asked_at,
            again_at=excluded.again_at, attempts=0, record=excluded.record, languages=excluded.languages,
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
        languages,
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

struct Stand {
    again_at: i64,
    picture_waits: bool,
    picture_again_at: i64,
    outcome: String,
    languages: Vec<String>,
    failed: bool,
}

impl Stand {
    fn waits(&self, wanted: &[String], now: i64) -> bool {
        self.again_at <= now || lacks(&self.outcome, self.failed, &self.languages, wanted)
    }
}

type Stands = HashMap<(String, String), HashMap<String, Stand>>;

fn stands(db: &Connection) -> rusqlite::Result<Stands> {
    let mut stands: Stands = HashMap::new();
    let mut statement = db.prepare_cached(
        "SELECT connection_id, person_id, source, again_at, portrait='waiting', portrait_again_at, outcome, languages,
            attempts>0 FROM person_record",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let stand = Stand {
            again_at: row.get(3)?,
            picture_waits: row.get::<_, Option<bool>>(4)?.unwrap_or(false),
            picture_again_at: row.get(5)?,
            outcome: row.get(6)?,
            languages: languages::split(&row.get::<_, String>(7)?),
            failed: row.get(8)?,
        };
        stands
            .entry((row.get(0)?, row.get(1)?))
            .or_default()
            .insert(row.get(2)?, stand);
    }
    Ok(stands)
}

type Wanted<'a> = (&'a Introduction, Vec<String>);

fn wanted<'a>(db: &Connection, sources: &[&'a Introduction], now: i64) -> rusqlite::Result<Vec<Wanted<'a>>> {
    let used = languages::used(db, now)?;
    let sources = sources.iter().filter(|source| source.people.is_some());
    Ok(sources
        .map(|source| (*source, languages::wanted(source, &used)))
        .collect())
}

fn awake<'a>(db: &Connection, sources: &[&'a Introduction], now: i64) -> rusqlite::Result<Vec<Wanted<'a>>> {
    let mut awake = Vec::new();
    for (source, wanted) in wanted(db, sources, now)? {
        if order::allowance(db, source, now)? > 0 {
            awake.push((source, wanted));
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
        awake.iter().any(|(source, wanted)| {
            known.and_then(|known| known.get(&source.id)).is_none_or(|stand| {
                let picture = stand.picture_waits && !writer.pictured && stand.picture_again_at <= now;
                picture || stand.waits(wanted, now)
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

fn lookup(source: &Introduction, identifier: Identifier, wanted: &[String], fresh: Option<&Held>) -> PersonLookup {
    let known = fresh.map_or(&[][..], |row| &row.languages);
    let languages: Vec<String> = wanted.iter().filter(|one| !known.contains(one)).cloned().collect();
    PersonLookup {
        otherwise: languages::otherwise(source, &languages, known),
        identifier,
        languages,
    }
}

pub(crate) fn next(
    db: &Connection,
    writer: &Writer,
    works: &[KnownWork],
    sources: &[&Introduction],
    now: i64,
) -> rusqlite::Result<Option<Ask>> {
    for (source, wanted) in wanted(db, sources, now)? {
        settle(db, writer, source, &wanted, now)?;
    }
    let rows = held(db, writer.who())?;
    let row = |source: &Introduction| rows.iter().find(|row| row.source == source.id);
    let awake = awake(db, sources, now)?;
    let pending =
        |(source, wanted): &&Wanted<'_>| row(source).is_none_or(|row| row.again_at <= now || row.lacks(wanted));
    let waiting: Vec<&Wanted<'_>> = awake.iter().filter(pending).collect();
    let read = waiting.iter().find_map(|(source, wanted)| {
        let known = way(source, &rows)?;
        let lookup = lookup(source, known, wanted, row(source).filter(|row| row.again_at > now));
        Some((*source, Question::ReadPerson(lookup)))
    });
    let find = || {
        let finds = |(source, _): &&&Wanted<'_>| source.people.as_ref().is_some_and(|about| about.finds);
        let (source, _) = waiting.iter().find(finds).filter(|_| !works.is_empty())?;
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
    for (source, _) in waiting {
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
    let mut asked_in = Vec::new();
    let (outcome, record) = match &ask.question {
        Question::FindPeople(_) => match matching::choose(&writer.name, works, records) {
            Chosen::One(record) => (Outcome::Candidate, Some(*record)),
            Chosen::Several => (Outcome::Ambiguous, None),
            Chosen::Nobody => (Outcome::Nothing, None),
        },
        Question::ReadPerson(lookup) => match read_as(writer, &lookup.identifier, source, &rows, records) {
            Some(mut record) => {
                languages::only_asked(&mut record, lookup);
                asked_in = languages::answered(&record, lookup);
                let earlier = rows.into_iter().find(|row| row.source == source && row.again_at > now);
                go_with(&mut record, &mut asked_in, earlier);
                (Outcome::Found, Some(record))
            }
            None => (Outcome::Nothing, None),
        },
        Question::ReadBook(_) | Question::FindBooks(_) => (Outcome::Nothing, None),
    };
    let record = record.as_ref().map(|record| (record, asked_in.as_slice()));
    keep(db, who, source, outcome, record, now)?;
    if outcome == Outcome::Found {
        db.prepare_cached(
            "UPDATE person_record SET again_at=?3 WHERE connection_id=?1 AND person_id=?2 AND outcome='no_way'",
        )?
        .execute(params![who.connection, who.id, now])?;
    }
    Ok(())
}

fn go_with(record: &mut PersonRecord, asked_in: &mut Vec<String>, earlier: Option<Held>) {
    let Some(Held {
        record: Some(earlier),
        languages,
        ..
    }) = earlier.filter(|row| row.outcome == "found")
    else {
        return;
    };
    for text in earlier.biographies {
        if record.biographies.iter().all(|known| known.language != text.language) {
            record.biographies.push(text);
        }
    }
    asked_in.extend(
        languages
            .into_iter()
            .filter(|one| !asked_in.contains(one))
            .collect::<Vec<_>>(),
    );
}

fn settle(
    db: &Connection,
    writer: &Writer,
    source: &Introduction,
    wanted: &[String],
    now: i64,
) -> rusqlite::Result<()> {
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
        (Outcome::Found, Some((record, wanted)))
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
    let enabled = order::enabled(db, Subject::People)?;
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
        record.biographies.retain(|text| licence::may_be_shown(&text.credit));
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

pub(crate) fn same_people(db: &Connection) -> rusqlite::Result<Vec<SamePerson>> {
    db.prepare_cached(
        "SELECT p.connection_id, p.person_id, p.source, s.name, json_extract(p.record,'$.id')
         FROM person_record p JOIN source_state s ON s.source=p.source
         WHERE p.outcome='found' AND s.enabled=1 AND json_extract(p.record,'$.id') IS NOT NULL",
    )?
    .query_map([], |r| {
        Ok(SamePerson {
            connection: r.get(0)?,
            person: r.get(1)?,
            source: r.get(2)?,
            name: r.get(3)?,
            record: r.get(4)?,
        })
    })?
    .collect()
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
    let asking = wanted(db, sources, now)?;
    let waits = |writer: &&Writer| {
        let known = stands.get(&(writer.connection.clone(), writer.id.clone()));
        asking.iter().any(|(source, wanted)| {
            let stand = known.and_then(|known| known.get(&source.id));
            stand.is_none_or(|stand| stand.waits(wanted, now))
        })
    };
    let has = |writer: &&Writer| found.contains(&(writer.connection.clone(), writer.id.clone()));
    Ok(Progress {
        writers: writers.len(),
        waiting: writers.iter().filter(waits).count(),
        found: writers.iter().filter(has).count(),
    })
}
