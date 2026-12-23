use std::collections::HashMap;

use rusqlite::{Connection, ToSql, named_params};
use serde_json::json;
use wordperch_core::utf16;
use wordperch_intelligence_api::rules::spaces::LATER_TITLE;
use wordperch_store::Result;

use super::{AccountsOf, Filter, ThreadList, Threads, preview};
use crate::tasks::model::Thread;

const FOUND_LINE: usize = 200;
const FENCE: &str = "fence(book,edition,section,spot) AS (SELECT value->>'$.book', value->>'$.edition',
    value->>'$.section', value->>'$.offset' FROM json_each(?))";
const PLACED: &str = "ai_place p JOIN fence f ON f.edition=p.edition_id AND f.book=t.book_id
    WHERE (p.section,p.utf16_offset)<=(f.section,f.spot)";

struct Seen {
    titled: bool,
    line: Option<String>,
}

fn guard(subject: &str, id: &str) -> String {
    format!(
        " AND (t.book_id IS NULL OR EXISTS (SELECT 1 FROM {PLACED} AND p.subject='{subject}' AND p.subject_id={id}))"
    )
}

fn line_of(text: &str) -> Option<String> {
    let first = utf16::lines(text)
        .into_iter()
        .map(utf16::trim)
        .find(|l| !l.is_empty())?;
    Some(utf16::take(first, 160).into_owned())
}

impl Threads {
    pub fn list(&self, db: &Connection, reader: &str, filter: &Filter, accounts: AccountsOf<'_>) -> Result<ThreadList> {
        let mut clause = String::from("t.principal_id=? AND t.archived=?");
        let archived = i64::from(filter.archived);
        let mut args: Vec<&dyn ToSql> = vec![&reader, &archived];
        if let Some(book) = &filter.book {
            clause.push_str(" AND t.book_id=?");
            args.push(book);
        }
        if let Some(mode) = &filter.mode {
            clause.push_str(" AND t.mode=?");
            args.push(mode);
        }
        let fences = filter.fences.as_ref().map(|fences| {
            let rows: Vec<_> = fences
                .iter()
                .map(|f| json!({"book": f.book, "edition": f.edition, "section": f.section, "offset": f.offset}))
                .collect();
            json!(rows).to_string()
        });
        let q = filter.q.as_deref().map(utf16::trim).filter(|q| !q.is_empty());
        let q = q.map(|q| utf16::take(q, 100).into_owned());
        let like = q.as_deref().map(|q| {
            let q = q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
            format!("%{q}%")
        });
        let phrase = q
            .as_deref()
            .filter(|q| q.chars().count() >= 3)
            .map(|q| format!("\"{}\"", q.replace('"', "\"\"")));
        if let Some(like) = &like {
            let guards = |subject, id| fences.as_ref().map_or_else(String::new, |_| guard(subject, id));
            clause.push_str(" AND (t.title LIKE ? ESCAPE '\\' ");
            clause.push_str(&guards("title", "t.id"));
            args.push(like);
            let said = if let Some(phrase) = &phrase {
                args.push(phrase);
                "m.rowid IN (SELECT rowid FROM ai_message_search WHERE ai_message_search MATCH ?)"
            } else {
                args.push(like);
                "m.text LIKE ? ESCAPE '\\'"
            };
            clause.push_str(" OR EXISTS (SELECT 1 FROM ai_message m WHERE m.thread_id=t.id AND ");
            clause.push_str(said);
            clause.push_str(&guards("message", "m.id"));
            clause.push_str("))");
        }
        clause.push_str(" ORDER BY t.pinned DESC, t.updated_at DESC LIMIT 200");
        let mut threads = match &fences {
            None => self.read(db, &clause, &args)?,
            Some(fences) => {
                args.insert(0, fences);
                self.fenced(db, &clause, &args)?
            }
        };
        if let Some(q) = &q {
            let mut lines = found(db, reader, fences.as_deref(), q, phrase.as_deref(), like.as_deref())?;
            for thread in threads.iter_mut().filter(|thread| !thread.later) {
                thread.found = lines.remove(&thread.id);
            }
        }
        Ok(ThreadList {
            threads: Self::resolved(db, reader, threads, accounts)?,
        })
    }

    fn fenced(&self, db: &Connection, clause: &str, args: &[&dyn ToSql]) -> Result<Vec<Thread>> {
        let columns = format!(
            ", t.book_id IS NULL OR NOT EXISTS (SELECT 1 FROM ai_message m WHERE m.thread_id=t.id)
                OR EXISTS (SELECT 1 FROM {PLACED} AND p.subject='title' AND p.subject_id=t.id),
            CASE WHEN t.book_id IS NULL OR EXISTS (SELECT 1 FROM {PLACED} AND p.subject='message' AND p.subject_id=
                (SELECT m.id FROM ai_message m WHERE m.thread_id=t.id ORDER BY m.seq DESC LIMIT 1)) THEN t.last_line
            ELSE (SELECT substr(m.text,1,400) FROM ai_message m WHERE m.thread_id=t.id
                AND EXISTS (SELECT 1 FROM {PLACED} AND p.subject='message' AND p.subject_id=m.id)
                ORDER BY m.seq DESC LIMIT 1) END"
        );
        self.rows(db, (&["WITH", FENCE, ""].join(" "), &columns), clause, args, |r| {
            Ok(Seen {
                titled: r.get(12)?,
                line: r.get::<_, Option<String>>(13)?.as_deref().and_then(line_of),
            })
        })
        .map(|found| found.into_iter().map(|(thread, seen)| masked(thread, &seen)).collect())
    }
}

fn found(
    db: &Connection,
    reader: &str,
    fences: Option<&str>,
    q: &str,
    phrase: Option<&str>,
    like: Option<&str>,
) -> Result<HashMap<String, String>> {
    let said = if phrase.is_some() {
        "m.rowid IN (SELECT rowid FROM ai_message_search WHERE ai_message_search MATCH :said)"
    } else {
        "m.text LIKE :said ESCAPE '\\'"
    };
    let mut statement = db.prepare(&format!(
        "WITH fence(book,edition,section,spot) AS (SELECT value->>'$.book', value->>'$.edition',
            value->>'$.section', value->>'$.offset' FROM json_each(coalesce(:fences,'[]')))
         SELECT m.thread_id, m.text, max(m.seq) FROM ai_message m JOIN ai_thread t ON t.id=m.thread_id
            WHERE t.principal_id=:reader AND {said} AND (:fences IS NULL OR t.book_id IS NULL
                OR EXISTS (SELECT 1 FROM {PLACED} AND p.subject='message' AND p.subject_id=m.id))
            GROUP BY m.thread_id"
    ))?;
    let mut rows = statement.query(named_params! {":fences": fences, ":reader": reader, ":said": phrase.or(like)})?;
    let mut lines = HashMap::new();
    while let Some(r) = rows.next()? {
        if let Some(line) = matching(&r.get::<_, String>(1)?, q) {
            lines.insert(r.get(0)?, line);
        }
    }
    Ok(lines)
}

fn matching(text: &str, q: &str) -> Option<String> {
    let wanted = q.to_lowercase();
    let line = utf16::lines(text)
        .into_iter()
        .map(utf16::trim)
        .find(|line| line.to_lowercase().contains(&wanted))?;
    let low = line.to_lowercase();
    let at = low
        .find(&wanted)
        .and_then(|at| low.get(..at))
        .map_or(0, |b| b.chars().count());
    if at + wanted.chars().count() <= FOUND_LINE {
        return Some(utf16::take(line, FOUND_LINE).into_owned());
    }
    let rest: String = line.chars().skip(at.saturating_sub(60)).collect();
    Some(format!("…{}", utf16::take(rest.trim_start(), FOUND_LINE - 1)))
}

fn masked(thread: Thread, seen: &Seen) -> Thread {
    let writing = thread.live_task.is_some();
    if !seen.titled {
        return Thread {
            title: LATER_TITLE.to_owned(),
            preview: Some(preview(&thread.mode, writing, None)),
            later: true,
            ..thread
        };
    }
    Thread {
        preview: Some(preview(&thread.mode, writing, seen.line.as_deref())),
        ..thread
    }
}
