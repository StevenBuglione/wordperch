//! A reader's saved study questions and their reflections (Kotlin `study/StudyNotes.kt`): saving a finished job's
//! question, the list for an edition, one note's history, a new reflection or a restored one, and the Markdown copy.
//! Each change is indexed for the reader's note search (`note_search_fts`), as Kotlin's `indexNoteInFts` does.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;

use crate::jobs;

/// `StudyNote`, as Ktor's `json()` writes it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub question: String,
    pub quote: String,
    pub href: String,
    pub start: i32,
    pub end: i32,
    pub created_at: i64,
    pub revision: i32,
    pub reflection: String,
}

/// `StudyNoteRevision`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    pub revision: i32,
    pub reflection: String,
    pub created_at: i64,
    pub restored_from: Option<i32>,
}

/// `StudyNoteChange`: a new reflection, or an earlier revision restored. Stored as Kotlin's `Json.encodeToString`
/// writes it, which leaves out a `null` it defaults to.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Change {
    pub revision: i32,
    pub operation_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflection: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_revision: Option<i32>,
}

impl Change {
    /// The route's own checks: a UUID operation, a revision, and either a reflection (at most 1800 UTF-16 units, no
    /// NUL) or a revision to restore.
    pub fn valid(&self) -> bool {
        crate::is_uuid(&self.operation_id)
            && self.revision >= 1
            && self.reflection.is_some() != self.restore_revision.is_some()
            && self
                .reflection
                .as_deref()
                .is_none_or(|r| kotlin::utf16_len(r) <= 1800 && !r.contains('\0'))
    }
}

fn note(id: String, content: &str, created_at: i64, revision: i32, reflection: String) -> Result<Note> {
    let prompt = jobs::prompt(content)?;
    Ok(Note {
        id,
        question: prompt.question,
        quote: prompt.quote,
        href: prompt.href,
        start: prompt.start,
        end: prompt.end,
        created_at,
        revision,
        reflection,
    })
}

/// A note's latest revision and reflection, as the projection reads them.
const PROJECTION: &str = "SELECT n.id,n.content,n.created_at,r.revision,coalesce(r.reflection,n.original_reflection)
    FROM saved_study_note n LEFT JOIN study_note_revision r ON r.note_id=n.id AND r.revision=(
        SELECT MAX(revision) FROM study_note_revision WHERE note_id=n.id
    ) WHERE n.principal_id=? AND n.edition_id=?";

type Row = (String, String, i64, Option<i32>, Option<String>);

fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Row> {
    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
}

fn from_row((id, content, created_at, revision, reflection): Row) -> Result<Note> {
    note(
        id,
        &content,
        created_at,
        revision.unwrap_or(0).max(1),
        reflection.unwrap_or_default(),
    )
}

/// `listStudyNotes`: the reader's newest hundred notes in the edition.
pub fn list(db: &Connection, reader: &str, edition: &str) -> Result<Vec<Note>> {
    let rows: Vec<Row> = db
        .prepare(&format!("{PROJECTION} ORDER BY n.created_at DESC,n.id LIMIT 100"))?
        .query_map([reader, edition], row)?
        .collect::<rusqlite::Result<_>>()?;
    rows.into_iter().map(from_row).collect()
}

/// `readStudyNote`.
pub fn read(db: &Connection, reader: &str, edition: &str, id: &str) -> Result<Note> {
    let found = db
        .query_row(&format!("{PROJECTION} AND n.id=?"), [reader, edition, id], row)
        .optional()?
        .ok_or(Error::Failure("study_note_not_found"))?;
    from_row(found)
}

/// `saveStudyNote`: the job's question kept as a note, once per job.
pub fn save(db: &Connection, reader: &str, edition: &str, job: &str, now: i64) -> Result<Note> {
    let kept: Option<String> = db
        .query_row(
            "SELECT id FROM saved_study_note WHERE principal_id=? AND edition_id=? AND source_job=?",
            [reader, edition, job],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = kept {
        return read(db, reader, edition, &id);
    }
    let prompt = jobs::job(db, reader, edition, job, now)?
        .result
        .ok_or(Error::Failure("study_note_needs_result"))?;
    let id = wordperch_accounts::uuid()?;
    let content = serde_json::to_string(&prompt).map_err(|_| Error::Internal("a study prompt didn't write"))?;
    db.execute(
        "INSERT INTO saved_study_note(id,principal_id,edition_id,href,source_job,content,created_at) VALUES(?,?,?,?,?,?,?)",
        params![id, reader, edition, prompt.href, job, content, now],
    )?;
    let created = note(id, &content, now, 1, String::new())?;
    index(db, reader, edition, &created)?;
    Ok(created)
}

fn original_reflection(db: &Connection, id: &str) -> Result<String> {
    db.query_row(
        "SELECT original_reflection FROM saved_study_note WHERE id=?",
        [id],
        |r| r.get(0),
    )
    .optional()?
    .ok_or(Error::Internal("Check failed."))
}

/// `studyNoteHistory`: the note's last hundred revisions, newest first, then the first.
pub fn history(db: &Connection, reader: &str, edition: &str, id: &str) -> Result<Vec<Revision>> {
    let base = read(db, reader, edition, id)?;
    let original = original_reflection(db, id)?;
    let mut out: Vec<Revision> = db
        .prepare(
            "SELECT revision,reflection,created_at,undone_from FROM study_note_revision
            WHERE note_id=? ORDER BY revision DESC LIMIT 100",
        )?
        .query_map([id], |r| {
            Ok(Revision {
                revision: r.get(0)?,
                reflection: r.get(1)?,
                created_at: r.get(2)?,
                restored_from: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    out.push(Revision {
        revision: 1,
        reflection: original,
        created_at: base.created_at,
        restored_from: None,
    });
    Ok(out)
}

/// `changeStudyNote`: a new revision with the reflection given or restored. The same operation again answers the
/// revision it made; with another request it is `operation_reused`.
pub fn change(db: &Connection, reader: &str, edition: &str, id: &str, change: &Change, now: i64) -> Result<Note> {
    let mut current = read(db, reader, edition, id)?;
    let input = serde_json::to_string(change).map_err(|_| Error::Internal("a change didn't write"))?;
    let replay = db
        .query_row(
            "SELECT revision,reflection,request FROM study_note_revision WHERE note_id=? AND operation=?",
            [id, change.operation_id.as_str()],
            |r| Ok((r.get::<_, i32>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)),
        )
        .optional()?;
    if let Some((revision, reflection, request)) = replay {
        if request != input {
            return Err(Error::Failure("operation_reused"));
        }
        current.revision = revision;
        current.reflection = reflection;
        return Ok(current);
    }
    if change.revision != current.revision || change.revision == i32::MAX {
        return Err(Error::Failure("study_note_changed"));
    }
    let value = match change.restore_revision {
        None => kotlin::trim(change.reflection.as_deref().unwrap_or_default()).to_owned(),
        Some(1) => original_reflection(db, id)?,
        Some(n) if (2..current.revision).contains(&n) => db
            .query_row(
                "SELECT reflection FROM study_note_revision WHERE note_id=? AND revision=?",
                params![id, n],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::Failure("study_note_revision_not_found"))?,
        Some(_) => return Err(Error::Failure("study_note_revision_not_found")),
    };
    if change.restore_revision.is_some_and(|n| n >= current.revision) {
        return Err(Error::Failure("study_note_revision_not_found"));
    }
    let next = current.revision + 1;
    db.execute(
        "INSERT INTO study_note_revision VALUES(?,?,?,?,?,?,?)",
        params![
            id,
            next,
            value,
            change.operation_id,
            input,
            now,
            change.restore_revision
        ],
    )?;
    current.revision = next;
    current.reflection = value;
    index(db, reader, edition, &current)?;
    Ok(current)
}

/// `indexNoteInFts`: the note as the reader's note search finds it.
fn index(db: &Connection, principal: &str, edition: &str, note: &Note) -> Result<()> {
    db.execute("DELETE FROM note_search_fts WHERE note_id=?", [note.id.as_str()])?;
    db.execute(
        "INSERT INTO note_search_fts(note_id, principal_id, edition_id, href, question, quote, reflection)
        VALUES(?,?,?,?,?,?,?)",
        params![
            note.id,
            principal,
            edition,
            note.href,
            note.question,
            note.quote,
            note.reflection
        ],
    )?;
    Ok(())
}

/// `studyNoteMarkdown`: front matter naming the note and its revision, the question, the quote and the reflection.
pub fn markdown(note: &Note) -> String {
    let mut out = format!(
        "---\nwordperch_id: {}\nwordperch_revision: {}\n---\n\n# Study note\n\n{}\n\n",
        note.id, note.revision, note.question
    );
    for line in kotlin::lines(&note.quote) {
        out.push_str("> ");
        out.push_str(line);
        out.push('\n');
    }
    if !note.reflection.is_empty() {
        out.push_str("\n## Reflection\n\n");
        out.push_str(&note.reflection);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(reflection: &str) -> Note {
        Note {
            id: "n".into(),
            question: "Why?".into(),
            quote: "one\r\ntwo".into(),
            href: "c.xhtml".into(),
            start: 0,
            end: 8,
            created_at: 1,
            revision: 2,
            reflection: reflection.into(),
        }
    }

    #[test]
    fn markdown_reads_as_kotlin_writes_it() {
        assert_eq!(
            markdown(&sample("")),
            "---\nwordperch_id: n\nwordperch_revision: 2\n---\n\n# Study note\n\nWhy?\n\n> one\n> two\n"
        );
        assert!(markdown(&sample("Because.")).ends_with("> two\n\n## Reflection\n\nBecause.\n"));
    }

    #[test]
    fn a_change_is_stored_without_its_defaults() {
        let change = Change {
            revision: 2,
            operation_id: "op".into(),
            reflection: Some("x".into()),
            restore_revision: None,
        };
        assert_eq!(
            serde_json::to_string(&change).unwrap(),
            r#"{"revision":2,"operationId":"op","reflection":"x"}"#
        );
    }
}
