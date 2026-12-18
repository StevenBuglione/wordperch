//! The search of a reader's saved study notes (Kotlin `assistant/VaultSyncAndSearch.kt`'s `searchNotesFts`): their
//! own notes, ranked by FTS5, and only those inside what they've read.

use rusqlite::Connection;
use serde::Serialize;
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_reading::evidence;
use wordperch_study::notes;

/// How many hits a search answers.
const LIMIT: usize = 25;
/// How many rows FTS5 ranks before the notes outside what the reader has read are skipped.
const RANKED: i64 = 100;

/// `NoteSearchHit`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSearchHit {
    pub note_id: String,
    pub edition_id: String,
    pub href: String,
    pub question: String,
    pub quote: String,
    pub reflection: String,
    pub revision: i32,
}

/// `[A-Za-z0-9]{2,}` in `query`, each a prefix, every one required. Each word is a quoted string, so FTS5 reads
/// none as its own syntax: `OR`, `AND` and `NOT` are searched for as words (#272). A word holds only ASCII letters
/// and digits, never a quote, so quoting it is all FTS5 needs.
fn match_expression(query: &str) -> Option<String> {
    let mut tokens: Vec<String> = Vec::new();
    for run in kotlin::trim(query).split(|c: char| !c.is_ascii_alphanumeric()) {
        let token = format!("\"{run}\"*");
        if run.len() >= 2 && !tokens.contains(&token) {
            tokens.push(token);
        }
    }
    (!tokens.is_empty()).then(|| tokens.join(" AND "))
}

/// `coversInputScope`: whether the reader's confirmed prefix of `href` reaches `end`.
fn covered(db: &Connection, principal: &str, edition: &str, href: &str, end: i32) -> Result<bool> {
    if href.is_empty() || end <= 0 {
        return Ok(true);
    }
    Ok(evidence::confirmed_reach(db, principal, edition)?.prefix(href) >= end)
}

/// The reader's notes FTS5 ranks for `expression`, best first.
fn ranked(db: &Connection, principal: &str, expression: &str) -> rusqlite::Result<Vec<(String, String)>> {
    db.prepare(
        "SELECT f.note_id, f.edition_id
        FROM note_search_fts f
        WHERE f.principal_id=? AND note_search_fts MATCH ?
        ORDER BY bm25(note_search_fts)
        LIMIT ?",
    )?
    .query_map(rusqlite::params![principal, expression, RANKED], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })?
    .collect()
}

/// `searchNotesFts`: the reader's notes that match `query`, best first, at most 25.
pub fn search_notes(db: &Connection, principal: &str, query: &str) -> Result<Vec<NoteSearchHit>> {
    let Some(expression) = match_expression(query) else {
        return Ok(Vec::new());
    };
    let found = ranked(db, principal, &expression)?;
    let mut hits = Vec::new();
    for (id, edition) in found {
        let note = match notes::read(db, principal, &edition, &id) {
            Ok(note) => note,
            Err(Error::Failure(_)) => continue,
            Err(other) => return Err(other),
        };
        if !covered(db, principal, &edition, &note.href, note.end)? {
            continue;
        }
        hits.push(NoteSearchHit {
            note_id: note.id,
            edition_id: edition,
            href: note.href,
            question: note.question,
            quote: note.quote,
            reflection: note.reflection,
            revision: note.revision,
        });
        if hits.len() >= LIMIT {
            break;
        }
    }
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_is_a_quoted_prefix() {
        assert_eq!(
            match_expression(" Lantern lit, a b2 lantern é9x "),
            Some(r#""Lantern"* AND "lit"* AND "b2"* AND "lantern"* AND "9x"*"#.into())
        );
        assert_eq!(match_expression("a é"), None);
        assert_eq!(
            match_expression("\"OR\" (NOT) {AND}: NEAR^"),
            Some(r#""OR"* AND "NOT"* AND "AND"* AND "NEAR"*"#.into())
        );
    }

    /// The table as `V28__assistant_vault_dictation.sql` makes it, with one note each for two readers.
    fn notes() -> Connection {
        let db = Connection::open_in_memory().expect("an in-memory database");
        db.execute_batch(
            "CREATE VIRTUAL TABLE note_search_fts USING fts5(note_id UNINDEXED, principal_id UNINDEXED,
                edition_id UNINDEXED, href UNINDEXED, question, quote, reflection);
            INSERT INTO note_search_fts VALUES
                ('n1', 'reader', 'e1', 'c1.xhtml', 'Stay OR go?', 'NOT the lantern', 'AND then the night'),
                ('n2', 'reader', 'e1', 'c1.xhtml', 'Why the lantern?', 'oranges and notes', 'nothing more'),
                ('n3', 'other', 'e1', 'c1.xhtml', 'OR', 'NOT', 'AND');",
        )
        .expect("the notes");
        db
    }

    fn ids(db: &Connection, query: &str) -> Vec<String> {
        let expression = match_expression(query).expect("an expression");
        ranked(db, "reader", &expression)
            .expect("a search SQLite runs")
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    #[test]
    fn searches_for_words_fts5_reads_as_operators() {
        let db = notes();
        for word in ["OR", "or", "AND", "and", "NOT", "not", "NEAR"] {
            ids(&db, word);
        }
        assert_eq!(ids(&db, "OR go"), ["n1"]);
        let mut both = ids(&db, "NOT lantern");
        both.sort();
        assert_eq!(both, ["n1", "n2"]);
        assert_eq!(ids(&db, "AND night"), ["n1"]);
        // Still a prefix of each word, every one required.
        assert_eq!(ids(&db, "orange not"), ["n2"]);
        assert_eq!(ids(&db, "lantern stay"), ["n1"]);
        assert_eq!(ids(&db, "lantern zz"), Vec::<String>::new());
    }
}
