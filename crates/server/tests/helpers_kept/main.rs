#![expect(clippy::unwrap_used, reason = "a step that fails is the test failing")]

mod changing;
mod due;
mod examples;
mod noticing;
mod private;
mod running;

use rusqlite::Connection;
use wordperch_creations::Creations as Made;
use wordperch_creations_api::Creations as _;
use wordperch_creations_api::library::{Reached, Row, Value};
use wordperch_creations_api::run::{Change, Language};
use wordperch_helpers_api::{Cause, Clock, Due, Helper, Helpers as _, New, Outcome, Refused, Settle, Settled};
use wordperch_store::migrations;

pub(crate) type Kept = wordperch_helpers::Helpers<Made>;

pub(crate) const PICK: &str = include_str!("../../../../tests/fixtures/creations/sunday-pick.json");
pub(crate) const LINE: &str = include_str!("../../../../tests/fixtures/creations/morning-line.json");
pub(crate) const HOUR: i64 = 3_600;
pub(crate) const DAY: i64 = 86_400;
pub(crate) const FRIDAY_NOON: i64 = 20_448 * DAY + 17 * HOUR;
pub(crate) const NEW_YORK: &str = "America/New_York";

pub(crate) fn set_zone(db: &Connection, reader: &str, zone: &str, now: i64) -> bool {
    let clock = Clock {
        zone,
        language: Language::English,
        pace: None,
    };
    Kept::set_clock(db, reader, &clock, now).unwrap()
}

pub(crate) fn fresh() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    for migration in migrations() {
        db.execute_batch(migration.sql).unwrap();
    }
    db.execute_batch("PRAGMA foreign_keys=ON").unwrap();
    db.execute_batch(
        "INSERT INTO library_connection(id, base_url) VALUES('c1', 'https://library.invalid');
         INSERT INTO library_reader(id, connection_id, upstream_id, name, key_ciphertext, active) VALUES
            ('alice', 'c1', 1, 'Alice', x'01', 1), ('bob', 'c1', 2, 'Bob', x'01', 1), ('carol', 'c1', 3, 'Carol', x'01', 1);",
    )
    .unwrap();
    for reader in ["alice", "bob"] {
        assert!(set_zone(&db, reader, NEW_YORK, FRIDAY_NOON));
    }
    db
}

pub(crate) fn keep(db: &Connection, reader: &str, file: &str) -> Helper {
    let chosen = Made::starts(&Made::read(file).unwrap());
    let operation = wordperch_store::uuid().unwrap();
    let new = New {
        principal: reader,
        example: Some("example"),
        file,
        chosen: &chosen,
        on_tv: false,
        operation: &operation,
        now: FRIDAY_NOON,
    };
    Kept::keep(db, &new).unwrap().unwrap()
}

pub(crate) fn picked(book: &str) -> Outcome {
    let row = Row {
        values: [("book", Value::Book(book.to_owned())), ("day", Value::Day(20_449))]
            .map(|(name, value)| (name.to_owned(), value))
            .into(),
        reached: vec![Reached {
            book: book.to_owned(),
            at: 0,
        }],
    };
    let list = "picks".to_owned();
    Outcome::Ran(vec![
        Change::Put { list, row },
        Change::Message {
            text: format!("Today: {book}."),
            book: None,
        },
    ])
}

pub(crate) fn settle(
    db: &Connection,
    helper: &Helper,
    cause: &Cause,
    outcome: Outcome,
    now: i64,
) -> Result<Settled, Refused> {
    let settle = Settle {
        helper: &helper.id,
        principal: &helper.principal,
        version: helper.version,
        cause,
        outcome,
        took_ms: 12,
        now,
        wrote: None,
    };
    Kept::settle(db, &settle).unwrap()
}

pub(crate) fn press(operation: &str) -> Cause {
    Cause::Press {
        rule: "pick".to_owned(),
        operation: operation.to_owned(),
    }
}

pub(crate) fn next(db: &Connection, helper: &Helper) -> Due {
    Kept::next(db, &helper.id).unwrap().unwrap()
}

pub(crate) fn said(at: i64) -> String {
    let zone = wordperch_core::java::zone_of(NEW_YORK).unwrap();
    zone.date_time(at)[..16].to_owned()
}

pub(crate) fn books(db: &Connection, helper: &Helper) -> Vec<String> {
    let kept = Kept::kept(db, &helper.id).unwrap();
    let rows = kept.get("picks").cloned().unwrap_or_default();
    rows.into_iter()
        .filter_map(|row| match row.get("book") {
            Some(Value::Book(book)) => Some(book.clone()),
            _ => None,
        })
        .collect()
}
