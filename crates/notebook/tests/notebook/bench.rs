use std::cell::Cell;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::{Value, json};
use wordperch_contract::types::{
    NoteBlock, NoteOperation, NotePage, NotePageChange, NotePageChangeOrigin, NotePageConflict, NotePageUndone,
};
use wordperch_library_api::notes::Note;
use wordperch_notebook::Notebook;
use wordperch_notebook_api::{
    Asked, Draft, Edits, NewPage, Notebook as _, NotedBook, Operation, Outcome, PageEdit, Passage, Place, Ports,
    Reading, Spot, Step,
};
use wordperch_store::{Error, Result, Sqlite, migrations};

pub(crate) const START: i64 = 1_800_000_000_000;

#[derive(Debug)]
pub(crate) struct Shelf;

fn told(db: &Connection, kind: &str, reader: &str, book: &str) -> Vec<Value> {
    db.prepare("SELECT value FROM told WHERE kind=? AND reader=? AND book=? ORDER BY rowid")
        .unwrap()
        .query_map([kind, reader, book], |r| r.get::<_, String>(0))
        .unwrap()
        .map(|text| serde_json::from_str(&text.unwrap()).unwrap())
        .collect()
}

impl Ports<Sqlite> for Shelf {
    fn work(db: &Connection, book: &str) -> Result<String> {
        let joined = db
            .query_row("SELECT value FROM told WHERE kind='same' AND book=?", [book], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(joined.unwrap_or_else(|| book.to_owned()))
    }

    fn title(_: &Connection, book: &str) -> Result<String> {
        Ok(format!("The {book} book"))
    }

    fn private(db: &Connection, reader: &str, book: &str) -> Result<bool> {
        Ok(!told(db, "private", reader, book).is_empty())
    }

    fn noted_books(db: &Connection, reader: &str) -> Result<Vec<NotedBook>> {
        Ok(db
            .prepare("SELECT book, count(*) FROM told WHERE kind='note' AND reader=? GROUP BY book")?
            .query_map([reader], |r| {
                Ok(NotedBook {
                    book: r.get(0)?,
                    notes: r.get(1)?,
                    updated_at: START,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    fn notes(db: &Connection, reader: &str, book: &str) -> Result<Vec<Note>> {
        let read = |value| serde_json::from_value(value).unwrap();
        Ok(told(db, "note", reader, book).into_iter().map(read).collect())
    }

    fn asked(db: &Connection, reader: &str, book: &str, by: Option<&Place>) -> Result<Vec<Asked>> {
        let asked = told(db, "asked", reader, book).into_iter().filter(|value| {
            let section = value["section"].as_i64().unwrap_or(0);
            by.is_none_or(|by| section <= i64::from(by.section))
        });
        let read = |value: Value| Asked {
            message: value["id"].as_str().unwrap().to_owned(),
            thread: "chat".to_owned(),
            text: value["text"].as_str().unwrap().to_owned(),
            href: None,
            start: None,
            chapter: value["section"].as_i64(),
            created_at: value["at"].as_i64().unwrap_or(START),
        };
        Ok(asked.map(read).collect())
    }

    fn here(db: &Connection, reader: &str, book: &str) -> Result<Option<Place>> {
        Ok(told(db, "here", reader, book)
            .pop()
            .map(|value| serde_json::from_value(value).unwrap()))
    }

    fn carried(_: &Connection, place: &Place, edition: &str) -> Result<Option<Spot>> {
        Ok((edition == "second").then_some((place.section + 1, place.offset)))
    }

    fn reading(db: &Connection, reader: &str, book: &str, questions: &[&str]) -> Result<Reading> {
        let here = Self::here(db, reader, book)?.map_or((0, 0), |here| here.spot());
        let mut reading = Reading::default();
        for value in told(db, "text", reader, book) {
            let (section, text) = (value["section"].as_i64().unwrap(), value["text"].as_str().unwrap());
            if section > i64::from(here.0) {
                reading.unread.push_str(text);
                continue;
            }
            let start = reading.read.iter().filter(|held| held.chapter == Some(section));
            let start = start.map(|held| held.end + 1).max().unwrap_or(0);
            reading.read.push(Passage {
                chapter: Some(section),
                href: format!("s{section}"),
                start,
                end: start + i64::try_from(text.encode_utf16().count()).unwrap(),
                text: text.to_owned(),
            });
        }
        let words = |text: &str| -> Vec<String> {
            let long = text.split(|c: char| !c.is_alphanumeric()).filter(|word| word.len() > 4);
            long.map(str::to_lowercase).collect()
        };
        let found = |question: &&str| {
            let wanted = words(question);
            let holds = |held: &Passage| words(&held.text).iter().any(|word| wanted.contains(word));
            (0..reading.read.len()).filter(|at| holds(&reading.read[*at])).collect()
        };
        reading.found = questions.iter().map(found).collect();
        Ok(reading)
    }

    fn passed(_: &Connection, here: &Place, ends: &[(String, i32)]) -> Result<Vec<bool>> {
        let section = |href: &str| href.trim_start_matches('s').parse::<i32>().unwrap();
        Ok(ends
            .iter()
            .map(|(href, end)| (section(href), *end) <= (here.section, here.offset))
            .collect())
    }
}

pub(crate) struct Bench {
    pub(crate) db: Connection,
    clock: Cell<i64>,
    asked: Cell<u32>,
}

impl Bench {
    pub(crate) fn new() -> Self {
        let db = Connection::open_in_memory().unwrap();
        for migration in migrations() {
            db.execute_batch(migration.sql).unwrap();
        }
        db.execute_batch(
            "PRAGMA foreign_keys=ON;
             INSERT INTO library_reader(id, name, key_ciphertext, active, key_in_vault)
                VALUES('ann', 'Ann', x'01', 1, 1), ('bob', 'Bob', x'01', 1, 1);
             INSERT INTO library_series(id) VALUES('tide');
             INSERT INTO reading_edition(id, series_id, source_sha256, text_version) VALUES('first', 'tide', 'x', 'v1');
             INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, starts, listed, words)
             SELECT 'first', 's' || value, 0, 9999, value, 1, 1, 0 FROM json_each('[1,2,3,4,5,6,7,8,9]');
             CREATE TABLE told(kind TEXT, reader TEXT, book TEXT, value TEXT);",
        )
        .unwrap();
        Self {
            db,
            clock: Cell::new(START),
            asked: Cell::new(0),
        }
    }

    pub(crate) fn prints(&self, section: &str, offset: i64, number: Option<i64>) {
        self.db
            .execute(
                "INSERT INTO reading_chapter(edition_id, href, utf16_offset, ends, number, starts, listed, words)
                 VALUES('first',?,?,9999,?,1,1,0)
                 ON CONFLICT(edition_id, href, utf16_offset) DO UPDATE SET number=excluded.number",
                params![section, offset, number],
            )
            .unwrap();
    }

    pub(crate) fn names(&self, section: &str, title: &str) {
        let named = "UPDATE reading_chapter SET title=? WHERE edition_id='first' AND href=?";
        self.db.execute(named, params![title, section]).unwrap();
    }

    pub(crate) fn tell(&self, kind: &str, book: &str, value: &Value) {
        self.db
            .execute(
                "INSERT INTO told VALUES(?,'ann',?,?)",
                params![kind, book, value.to_string()],
            )
            .unwrap();
    }

    pub(crate) fn reach(&self, book: &str, section: i32, offset: i32) {
        self.tell("here", book, &json!(at(book, section, offset)));
    }

    pub(crate) fn now(&self) -> i64 {
        self.clock.set(self.clock.get() + 1_000);
        self.clock.get()
    }

    pub(crate) fn wait(&self, ms: i64) {
        self.clock.set(self.clock.get() + ms);
    }

    pub(crate) fn operation(&self) -> String {
        self.asked.set(self.asked.get() + 1);
        format!("operation-{}", self.asked.get())
    }

    pub(crate) fn apply(&self, edits: &Edits) -> Result<Outcome> {
        Notebook::apply::<Shelf>(&self.db, "ann", edits, self.now())
    }

    pub(crate) fn by(&self, origin: NotePageChangeOrigin, steps: Vec<Step>) -> Result<Outcome> {
        self.apply(&Edits {
            operation: self.operation(),
            origin,
            summary: None,
            notice: None,
            steps,
        })
    }

    pub(crate) fn done(&self, origin: NotePageChangeOrigin, steps: Vec<Step>) -> NotePageChange {
        done(self.by(origin, steps).unwrap())
    }

    pub(crate) fn make(&self, id: &str, blocks: &[Value]) -> NotePageChange {
        self.done(NotePageChangeOrigin::Reader, vec![Step::Make(page(id, None, blocks))])
    }

    pub(crate) fn edit(&self, id: &str, operations: &[Value]) -> NotePageChange {
        let revision = self.page(id).page.revision;
        self.done(NotePageChangeOrigin::Reader, vec![edit(id, revision, operations, &[])])
    }

    pub(crate) fn conflict(&self, id: &str, revision: i64, operations: &[Value]) -> NotePageConflict {
        let steps = vec![edit(id, revision, operations, &[])];
        match self.by(NotePageChangeOrigin::Reader, steps).unwrap() {
            Outcome::Conflict(conflict) => *conflict,
            Outcome::Applied(applied) => panic!("applied {applied:?}"),
        }
    }

    pub(crate) fn undo(&self, change: &NotePageChange) -> NotePageUndone {
        Notebook::undo(&self.db, "ann", &change.id, self.now()).unwrap()
    }

    pub(crate) fn page(&self, id: &str) -> NotePage {
        Notebook::page(&self.db, "ann", id).unwrap()
    }

    pub(crate) fn texts(&self, id: &str) -> Vec<String> {
        self.page(id).blocks.into_iter().map(|block| block.text).collect()
    }

    pub(crate) fn block(&self, page: &str, id: &str) -> NoteBlock {
        let blocks = self.page(page).blocks;
        blocks.into_iter().find(|block| block.id == id).unwrap()
    }
}

pub(crate) fn done(outcome: Outcome) -> NotePageChange {
    match outcome {
        Outcome::Applied(applied) => applied.change,
        Outcome::Conflict(conflict) => panic!("a conflict {conflict:?}"),
    }
}

pub(crate) fn code<T: std::fmt::Debug>(result: Result<T>) -> &'static str {
    match result {
        Err(Error::Failure(code)) => code,
        other => panic!("not refused: {other:?}"),
    }
}

pub(crate) fn at(book: &str, section: i32, offset: i32) -> Place {
    Place {
        book: book.to_owned(),
        edition: "first".to_owned(),
        section,
        offset,
    }
}

pub(crate) fn page(id: &str, book: Option<&str>, blocks: &[Value]) -> NewPage {
    placed(id, book, blocks, &[])
}

pub(crate) fn placed(id: &str, book: Option<&str>, blocks: &[Value], places: &[Place]) -> NewPage {
    NewPage {
        id: Some(format!("my-page-{id}")),
        title: format!("Page {id}"),
        kind: None,
        book: book.map(str::to_owned),
        layout: None,
        blocks: blocks
            .iter()
            .map(|block| Draft {
                block: serde_json::from_value(block.clone()).unwrap(),
                places: places.to_vec(),
            })
            .collect(),
        places: places.to_vec(),
    }
}

pub(crate) fn edit(page: &str, revision: i64, operations: &[Value], places: &[Place]) -> Step {
    let read = |operation: &Value| Operation {
        operation: serde_json::from_value::<NoteOperation>(operation.clone()).unwrap(),
        places: places.to_vec(),
    };
    Step::Edit(PageEdit {
        page: page.to_owned(),
        revision,
        operations: operations.iter().map(read).collect(),
    })
}

pub(crate) fn words(id: &str, text: &str) -> Value {
    json!({"id": id, "kind": "paragraph", "text": text})
}

pub(crate) fn rewrite(id: &str, text: &str) -> Value {
    json!({"type": "change", "block": id, "text": text})
}
