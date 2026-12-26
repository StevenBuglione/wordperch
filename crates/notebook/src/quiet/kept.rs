use rusqlite::{OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_core::utf16;
use wordperch_notebook_api::{Choice, Passed, Place, Ports};
use wordperch_store::{CachedReads as _, Connection, Error, Result, Sqlite, uuid};

use crate::model::{json, written};

const INVALID: Error = Error::Failure("invalid_archive");
const LONGEST: usize = 1_000;
const MOST: usize = 5_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Kept {
    id: String,
    book: String,
    chapter: i64,
    text: String,
    choices: [Choice; 2],
    source: Passed,
    place: Place,
    created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shown_at: Option<i64>,
    #[serde(default)]
    counted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    answer: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    answered_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    settled: Option<KeptAnswer>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct KeptAnswer {
    text: String,
    source: Passed,
    place: Place,
    created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shown_at: Option<i64>,
}

impl Kept {
    fn is_whole(&self) -> bool {
        let settled = self.settled.iter().map(|settled| settled.text.as_str());
        let choices = self.choices.iter().flat_map(|choice| [&choice.text, &choice.thought]);
        let written = [&self.id, &self.text].into_iter().chain(choices).map(String::as_str);
        written
            .chain(settled)
            .all(|text| !utf16::is_blank(text) && utf16::utf16_len(text) <= LONGEST)
            && self.chapter >= 1
            && self.answer.is_none_or(|answer| answer <= 1)
            && self.answer.is_some() == self.answered_at.is_some()
    }
}

pub(crate) fn export<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: Option<&str>) -> Result<Vec<Kept>> {
    let only = book.map(|book| P::work(db, book)).transpose()?;
    let mut held = db.prepare_cached(
        "SELECT q.id, q.book_id, q.chapter, q.text, q.choices, q.source, q.place, q.created_at, q.shown_at, q.passed_by,
            q.answer, q.answered_at, s.text, s.source, s.place, s.created_at, s.shown_at
         FROM notebook_question q LEFT JOIN notebook_question_settled s ON s.question_id=q.id
         WHERE q.principal_id=? AND (?2 IS NULL OR q.book_id=?2) ORDER BY q.created_at, q.id",
    )?;
    let held = held.query_map(params![reader, only], |r| {
        let settled = r.get::<_, Option<String>>(12)?.map(|text| {
            Ok::<_, rusqlite::Error>(KeptAnswer {
                text,
                source: json(r, 13)?,
                place: json(r, 14)?,
                created_at: r.get(15)?,
                shown_at: r.get(16)?,
            })
        });
        Ok(Kept {
            id: r.get(0)?,
            book: r.get(1)?,
            chapter: r.get(2)?,
            text: r.get(3)?,
            choices: json(r, 4)?,
            source: json(r, 5)?,
            place: json(r, 6)?,
            created_at: r.get(7)?,
            shown_at: r.get(8)?,
            counted: r.get(9)?,
            answer: r.get(10)?,
            answered_at: r.get(11)?,
            settled: settled.transpose()?,
        })
    })?;
    Ok(held.collect::<rusqlite::Result<_>>()?)
}

fn owner(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT principal_id FROM notebook_question WHERE id=?", [id], |r| {
            r.get(0)
        })
        .optional()?)
}

pub(crate) fn restore(db: &Connection, reader: &str, kept: &[Kept]) -> Result<()> {
    if kept.len() > MOST || !kept.iter().all(Kept::is_whole) {
        return Err(INVALID);
    }
    for one in kept {
        let id = match owner(db, &one.id)? {
            Some(owner) if owner == reader => continue,
            Some(_) => uuid()?,
            None => one.id.clone(),
        };
        let added = db
            .prepare_cached(
                "INSERT INTO notebook_question(id, principal_id, book_id, chapter, text, choices, source, place,
                    created_at, shown_at, passed_by, answer, answered_at)
                 VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(principal_id, book_id, chapter) DO NOTHING",
            )?
            .execute(params![
                id,
                reader,
                one.book,
                one.chapter,
                one.text,
                written(&one.choices)?,
                written(&one.source)?,
                written(&one.place)?,
                one.created_at,
                one.shown_at,
                one.counted,
                one.answer,
                one.answered_at
            ])?;
        if let Some(settled) = one.settled.as_ref().filter(|_| added == 1) {
            db.prepare_cached(
                "INSERT INTO notebook_question_settled(question_id, text, source, place, created_at, shown_at)
                 VALUES(?,?,?,?,?,?)",
            )?
            .execute(params![
                id,
                settled.text,
                written(&settled.source)?,
                written(&settled.place)?,
                settled.created_at,
                settled.shown_at
            ])?;
        }
    }
    Ok(())
}
