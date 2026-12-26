mod service;

use crate::notes;
use rusqlite::Connection;
use wordperch_core::utf16;
use wordperch_store::Sqlite;
use wordperch_store::{Error, Result};
use wordperch_study_api::reading::Reading;
pub use wordperch_study_api::search::NoteSearchHit;

const LIMIT: usize = 25;
const RANKED: i64 = 100;

fn match_expression(query: &str) -> Option<String> {
    let mut tokens: Vec<String> = Vec::new();
    for run in utf16::trim(query).split(|c: char| !c.is_ascii_alphanumeric()) {
        let token = format!("\"{run}\"*");
        if run.len() >= 2 && !tokens.contains(&token) {
            tokens.push(token);
        }
    }
    (!tokens.is_empty()).then(|| tokens.join(" AND "))
}

fn covered<R: Reading<Sqlite>>(db: &Connection, principal: &str, edition: &str, href: &str, end: i32) -> Result<bool> {
    if href.is_empty() || end <= 0 {
        return Ok(true);
    }
    Ok(R::confirmed_reach(db, principal, edition)?.prefix(href) >= end)
}

fn ranked(
    db: &Connection,
    principal: &str,
    expression: &str,
    editions: Option<&[String]>,
) -> rusqlite::Result<Vec<(String, String)>> {
    let kept = editions.map(|editions| serde_json::Value::from(editions).to_string());
    db.prepare(
        "SELECT f.note_id, f.edition_id
        FROM note_search_fts f
        WHERE f.principal_id=?1 AND note_search_fts MATCH ?2
            AND (?4 IS NULL OR f.edition_id IN (SELECT value FROM json_each(?4)))
        ORDER BY bm25(note_search_fts)
        LIMIT ?3",
    )?
    .query_map(rusqlite::params![principal, expression, RANKED, kept], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })?
    .collect()
}

pub fn search_notes<R: Reading<Sqlite>>(
    db: &Connection,
    principal: &str,
    query: &str,
    editions: Option<&[String]>,
) -> Result<Vec<NoteSearchHit>> {
    let Some(expression) = match_expression(query) else {
        return Ok(Vec::new());
    };
    let found = ranked(db, principal, &expression, editions)?;
    let mut hits = Vec::new();
    for (id, edition) in found {
        let note = match notes::read(db, principal, &edition, &id) {
            Ok(note) => note,
            Err(Error::Failure(_)) => continue,
            Err(other) => return Err(other),
        };
        if !covered::<R>(db, principal, &edition, &note.href, note.end)? {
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
        ranked(db, "reader", &expression, None)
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
        assert_eq!(ids(&db, "orange not"), ["n2"]);
        assert_eq!(ids(&db, "lantern stay"), ["n1"]);
        assert_eq!(ids(&db, "lantern zz"), Vec::<String>::new());
    }
}
