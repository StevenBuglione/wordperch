use std::collections::BTreeSet;

use rusqlite::{Connection, OptionalExtension as _, named_params, params};
use wordperch_core::utf16;
use wordperch_intelligence_api::projects::{
    BOOKS, LONGEST_GOAL, LONGEST_NAME, MOVABLE, Moved, PROJECTS, Project, ProjectBook, Shape, Standing,
};
use wordperch_intelligence_api::spaces::{Shut, Space};
use wordperch_store::{CachedReads as _, Error, Result};

use crate::spaces;

const fn invalid() -> Error {
    Error::Failure("invalid_ai_project")
}

fn line(text: &str, longest: usize) -> Result<String> {
    let line: String = utf16::trim(text)
        .chars()
        .map(|c| if utf16::is_iso_control(c) { ' ' } else { c })
        .collect();
    if utf16::utf16_len(&line) > longest {
        return Err(invalid());
    }
    Ok(line)
}

fn named(name: &str) -> Result<String> {
    let name = line(name, LONGEST_NAME)?;
    if name.is_empty() { Err(invalid()) } else { Ok(name) }
}

fn chosen(books: &[(String, String)]) -> Result<()> {
    let distinct: BTreeSet<&str> = books.iter().map(|(id, _)| id.as_str()).collect();
    let lengths = distinct.iter().all(|id| (1..=128).contains(&utf16::utf16_len(id)));
    if distinct.len() != books.len() || !lengths {
        return Err(invalid());
    }
    if books.len() > BOOKS {
        return Err(Error::Failure("ai_project_full"));
    }
    Ok(())
}

fn books(db: &Connection, project: &str) -> Result<Vec<ProjectBook>> {
    Ok(db
        .prepare_cached(
            "SELECT book_id, book_title, closed_at IS NOT NULL FROM ai_project_book
                WHERE project_id=? ORDER BY position, book_id",
        )?
        .query_map([project], |r| {
            Ok(ProjectBook {
                id: r.get(0)?,
                title: r.get(1)?,
                standing: if r.get(2)? { Standing::Closed } else { Standing::Open },
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn read(db: &Connection, reader: &str, id: Option<&str>) -> Result<Vec<Project>> {
    let mut projects = db
        .prepare_cached(
            "SELECT p.id, p.name, p.goal, count(t.id), max(p.updated_at, coalesce(max(t.updated_at),0)) AS latest
                FROM ai_project p LEFT JOIN ai_thread t ON t.project_id=p.id
                WHERE p.principal_id=?1 AND (?2 IS NULL OR p.id=?2) GROUP BY p.id ORDER BY latest DESC, p.id",
        )?
        .query_map(params![reader, id], |r| {
            Ok(Project {
                id: r.get(0)?,
                name: r.get(1)?,
                goal: r.get(2)?,
                books: Vec::new(),
                chats: r.get(3)?,
                updated_at: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for project in &mut projects {
        project.books = books(db, &project.id)?;
    }
    Ok(projects)
}

pub fn list(db: &Connection, reader: &str) -> Result<Vec<Project>> {
    read(db, reader, None)
}

pub fn one(db: &Connection, reader: &str, id: &str) -> Result<Project> {
    let found = read(db, reader, Some(id))?.into_iter().next();
    found.ok_or(Error::Failure("ai_project_not_found"))
}

fn add_book(db: &Connection, reader: &str, project: &str, book: (&str, &str), at: (i64, i64)) -> Result<()> {
    let ((id, title), (position, now)) = (book, at);
    db.execute(
        "INSERT INTO ai_project_book(project_id,principal_id,book_id,book_title,position) VALUES(?,?,?,?,?)
            ON CONFLICT DO UPDATE SET position=excluded.position,
            book_title=iif(excluded.book_title='',book_title,excluded.book_title)",
        params![project, reader, id, utf16::take(title, 200), position],
    )?;
    db.execute(
        "INSERT OR IGNORE INTO ai_chat_book(thread_id,principal_id,book_id,since)
            SELECT t.id, t.principal_id, ?2, ?3 FROM ai_thread t
                WHERE t.project_id=?1 AND t.book_id IS NOT ?2",
        params![project, id, now],
    )?;
    Ok(())
}

fn remove_book(db: &Connection, reader: &str, project: &str, book: &str, now: i64) -> Result<()> {
    let own: Vec<String> = db
        .prepare_cached("SELECT id FROM ai_thread WHERE project_id=? AND book_id=?")?
        .query_map([project, book], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for thread in own {
        place(db, reader, &thread, None, now)?;
    }
    db.execute(
        "DELETE FROM ai_memory WHERE space='project' AND space_id=:project AND by_reader=0 AND EXISTS (
            SELECT 1 FROM ai_memory_source l JOIN ai_message a ON a.id=l.message_id
                JOIN ai_message m ON m.thread_id=a.thread_id AND m.seq>=a.seq AND m.seq<coalesce(
                    (SELECT min(n.seq) FROM ai_message n
                        WHERE n.thread_id=a.thread_id AND n.seq>a.seq AND n.role='reader'), a.seq+1000000),
                json_each(m.context) c
                WHERE l.memory_id=ai_memory.id AND json_extract(c.value,'$.book')=:book)",
        named_params! {":project": project, ":book": book},
    )?;
    db.execute(
        "DELETE FROM ai_project_book WHERE project_id=? AND book_id=?",
        [project, book],
    )?;
    Ok(())
}

fn put_books(db: &Connection, reader: &str, project: &str, wanted: &[(String, String)], now: i64) -> Result<()> {
    chosen(wanted)?;
    for had in books(db, project)? {
        if !wanted.iter().any(|(id, _)| *id == had.id) {
            remove_book(db, reader, project, &had.id, now)?;
        }
    }
    for (position, (id, title)) in (0..).zip(wanted) {
        add_book(db, reader, project, (id, title), (position, now))?;
    }
    Ok(())
}

pub fn create(db: &Connection, reader: &str, id: &str, shape: &Shape, now: i64) -> Result<()> {
    let name = named(shape.name.as_deref().unwrap_or_default())?;
    let goal = line(shape.goal.as_deref().unwrap_or_default(), LONGEST_GOAL)?;
    let has: i64 = db.query_row_cached("SELECT count(*) FROM ai_project WHERE principal_id=?", [reader], |r| {
        r.get(0)
    })?;
    if usize::try_from(has).is_ok_and(|has| has >= PROJECTS) {
        return Err(Error::Failure("too_many_ai_projects"));
    }
    db.execute(
        "INSERT INTO ai_project(id,principal_id,name,goal,created_at,updated_at) VALUES(?1,?2,?3,?4,?5,?5)",
        params![id, reader, name, goal, now],
    )?;
    put_books(db, reader, id, shape.books.as_deref().unwrap_or_default(), now)
}

pub fn change(db: &Connection, reader: &str, id: &str, shape: &Shape, now: i64) -> Result<()> {
    one(db, reader, id)?;
    if let Some(name) = &shape.name {
        db.execute("UPDATE ai_project SET name=? WHERE id=?", params![named(name)?, id])?;
    }
    if let Some(goal) = &shape.goal {
        db.execute(
            "UPDATE ai_project SET goal=? WHERE id=?",
            params![line(goal, LONGEST_GOAL)?, id],
        )?;
    }
    if let Some(books) = &shape.books {
        put_books(db, reader, id, books, now)?;
    }
    touch(db, id, now)
}

fn touch(db: &Connection, id: &str, now: i64) -> Result<()> {
    db.execute("UPDATE ai_project SET updated_at=? WHERE id=?", params![now, id])?;
    Ok(())
}

pub fn chats(db: &Connection, reader: &str, id: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT id FROM ai_thread WHERE principal_id=? AND project_id=? ORDER BY created_at, id")?
        .query_map([reader, id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn delete(db: &Connection, reader: &str, id: &str, now: i64) -> Result<()> {
    one(db, reader, id)?;
    for thread in chats(db, reader, id)? {
        place(db, reader, &thread, None, now)?;
    }
    db.execute("DELETE FROM ai_memory WHERE space='project' AND space_id=?", [id])?;
    db.execute(
        "DELETE FROM ai_forgotten WHERE principal_id=? AND subject='project' AND subject_id=?",
        [reader, id],
    )?;
    db.execute("DELETE FROM ai_project WHERE id=? AND principal_id=?", [id, reader])?;
    Ok(())
}

struct Chat {
    mode: String,
    book: Option<String>,
    title: Option<String>,
    project: Option<String>,
}

fn home(project: Option<&str>, book: Option<&str>) -> Option<Space> {
    project
        .map(|id| Space::Project(id.to_owned()))
        .or_else(|| book.map(|id| Space::Book(id.to_owned())))
}

pub fn place(db: &Connection, reader: &str, thread: &str, project: Option<&str>, now: i64) -> Result<()> {
    let chat = db
        .query_row_cached(
            "SELECT mode, book_id, book_title, project_id FROM ai_thread WHERE id=? AND principal_id=?",
            [thread, reader],
            |r| {
                Ok(Chat {
                    mode: r.get(0)?,
                    book: r.get(1)?,
                    title: r.get(2)?,
                    project: r.get(3)?,
                })
            },
        )
        .optional()?
        .ok_or(Error::Failure("ai_thread_not_found"))?;
    if chat.project.as_deref() == project {
        return Ok(());
    }
    if let Some(project) = project {
        if !MOVABLE.contains(&chat.mode.as_str()) {
            return Err(Error::Failure("invalid_ai_thread"));
        }
        let team = one(db, reader, project)?.books;
        if let Some(book) = chat.book.as_deref().filter(|book| team.iter().all(|b| b.id != *book)) {
            if team.len() >= BOOKS {
                return Err(Error::Failure("ai_project_full"));
            }
            let last: i64 = db.query_row_cached(
                "SELECT coalesce(max(position),-1)+1 FROM ai_project_book WHERE project_id=?",
                [project],
                |r| r.get(0),
            )?;
            let title = chat.title.as_deref().unwrap_or_default();
            add_book(db, reader, project, (book, title), (last, now))?;
        }
        db.execute(
            "INSERT OR IGNORE INTO ai_chat_book(thread_id,principal_id,book_id,since)
                SELECT ?1, principal_id, book_id, ?3 FROM ai_project_book WHERE project_id=?2 AND book_id IS NOT ?4",
            params![thread, project, now, chat.book],
        )?;
    }
    let from = home(chat.project.as_deref(), chat.book.as_deref());
    let to = home(project, chat.book.as_deref());
    spaces::rehome(db, thread, from.as_ref(), to.as_ref())?;
    db.execute("UPDATE ai_thread SET project_id=? WHERE id=?", params![project, thread])?;
    for id in [chat.project.as_deref(), project].into_iter().flatten() {
        touch(db, id, now)?;
    }
    Ok(())
}

pub fn shut(db: &Connection, reader: &str, id: &str, closed: &[String], now: i64) -> Result<Vec<Shut>> {
    let mut shut = Vec::new();
    for book in books(db, id)?.into_iter().map(|book| book.id) {
        let lost = closed.contains(&book);
        db.execute(
            "UPDATE ai_project_book SET closed_at=iif(?3,coalesce(closed_at,?4),NULL)
                WHERE project_id=?1 AND book_id=?2 AND (closed_at IS NULL)=?3",
            params![id, book, lost, now],
        )?;
        let since: Option<i64> = db.query_row_cached(
            "SELECT max(since) FROM (SELECT closed_at AS since FROM ai_project_book WHERE project_id=?1 AND book_id=?2
                UNION ALL SELECT since FROM ai_private_book WHERE principal_id=?3 AND book_id=?2)",
            [id, &book, reader],
            |r| r.get(0),
        )?;
        shut.extend(since.map(|since| Shut { book, since }));
    }
    Ok(shut)
}

pub fn moved(db: &Connection, reader: &str, book: &str) -> Result<Vec<Moved>> {
    Ok(db
        .prepare_cached(
            "SELECT p.id, p.name, count(*) FROM ai_thread t JOIN ai_project p ON p.id=t.project_id
                WHERE t.principal_id=? AND t.book_id=? GROUP BY p.id ORDER BY p.name, p.id",
        )?
        .query_map([reader, book], |r| {
            Ok(Moved {
                project: r.get(0)?,
                name: r.get(1)?,
                chats: r.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}
