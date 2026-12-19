use crate::rules::scope::Scope;
use rusqlite::{Connection, params};
use wordperch_store::{Error, Result};

use super::read_scope;
use crate::preferences;
use crate::threads::ACCOUNT_PREFIX;

const TASKS: [&str; 9] = [
    "explain",
    "ask",
    "recap",
    "quiz",
    "xray",
    "word",
    "study_prompt",
    "chapter_summary",
    "conversation",
];

pub fn no_model(db: &Connection, reader: &str, task: &str, requested: Option<&str>) -> Result<()> {
    let stored = preferences::read(db, reader)?;
    let selection = stored.settings.tasks.get(task).and_then(|v| v.as_str());
    let id = requested.or(selection).unwrap_or(&stored.settings.default_model);
    if id == "source" {
        return Ok(());
    }
    if !TASKS.contains(&task) {
        return Err(Error::Failure("invalid_question"));
    }
    if id.starts_with(ACCOUNT_PREFIX) {
        return Err(Error::Failure("intelligence_account_required"));
    }
    if requested.is_some_and(|r| r != "auto") {
        return Err(Error::Failure("provider_grant_required"));
    }
    Ok(())
}

pub fn check_scope<C: crate::Config>(
    db: &Connection,
    reader: &str,
    book: &str,
    edition: &str,
    expected: &Scope,
    note: Option<&str>,
) -> Result<()> {
    let now =
        <C::Notes as wordperch_library_api::notes::Notes<wordperch_store::Sqlite>>::edition_for(db, reader, book)?
            .ok_or(Error::Failure("invalid_question"))?;
    let scope = read_scope::<C>(db, reader, &now, book)?;
    let find = |s: &Scope, id: &str| s.notes.iter().find(|n| n.id == id).cloned();
    if now != edition
        || scope.passages != expected.passages
        || scope.up_to != expected.up_to
        || note.is_some_and(|id| find(&scope, id) != find(expected, id))
    {
        return Err(Error::Failure("invalid_question"));
    }
    Ok(())
}

pub fn record_ask<C: crate::Config>(
    db: &Connection,
    reader: &str,
    book: &str,
    question: &str,
    up_to: Option<i32>,
    now: i64,
) -> Result<()> {
    db.execute(
        "INSERT INTO ask_history(id, principal_id, book_id, question, up_to, created_at) VALUES(?,?,?,?,?,?)",
        params![
            wordperch_store::uuid()?,
            reader,
            book,
            wordperch_core::utf16::take(question, 500).as_ref(),
            up_to,
            now
        ],
    )?;
    <C::Account as wordperch_reading_api::account::Account<wordperch_store::Sqlite>>::prune(db, reader, now)?;
    Ok(())
}
