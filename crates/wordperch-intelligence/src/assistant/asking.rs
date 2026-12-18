//! What Ask, Word and X-Ray's person view read and write around their answers (Kotlin `Library.modelChoice`,
//! `checkScope` and `ReaderAccountStore.recordAsk`), where no model answers: this server runs none and the reader
//! has no AI account.

use rusqlite::{Connection, params};
use wordperch_accounts::{Error, Result};
use wordperch_domain::intelligence::scope::Scope;
use wordperch_library::notes;

use super::read_scope;
use crate::preferences;
use crate::threads::ACCOUNT_PREFIX;

/// The tasks a reader picks a model for (`IntelligenceTask`).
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

/// `Intelligence.resolve` with no model of this server's and no account of the reader's: `Ok` is no model. A reader
/// whose settings or request name an account is refused, as is one that asks for a model by name.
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

/// `checkScope`: the reader's edition of `book` and their scope in it are still the ones the answer was made from,
/// and so is `note` when it is about one.
pub fn check_scope(
    db: &Connection,
    reader: &str,
    book: &str,
    edition: &str,
    expected: &Scope,
    note: Option<&str>,
) -> Result<()> {
    let now = notes::edition_for(db, reader, book)?.ok_or(Error::Failure("invalid_question"))?;
    let scope = read_scope(db, reader, &now, book)?;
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

/// `recordAsk`: the question (its first 500 characters) and how far the answer could read, for Your data; then
/// questions older than the reader keeps them go.
pub fn record_ask(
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
            wordperch_accounts::uuid()?,
            reader,
            book,
            wordperch_domain::kotlin::take(question, 500).as_ref(),
            up_to,
            now
        ],
    )?;
    wordperch_reading::account::prune(db, reader, now)?;
    Ok(())
}
