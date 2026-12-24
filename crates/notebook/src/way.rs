use std::collections::HashSet;

use rusqlite::{OptionalExtension as _, params};
use wordperch_contract::types::{NewerNoteRule, NotePage, NoteRule, NotebookWay};
use wordperch_core::utf16;
use wordperch_notebook_api::{Eyes, KeptRule, LAYOUTS, PLAIN, Ports, RuleWish, Trying};
use wordperch_store::{CachedReads as _, Connection, Error, Result, Sqlite};

use crate::check::{self, INVALID};
use crate::model::{author, author_of, clip};
use crate::read::{self, same_books};

mod archive;
mod ask;
mod clash;
mod judge;
mod trial;

pub(crate) use archive::{Kept, export, restore};
pub(crate) use ask::asking;
pub(crate) use judge::{cue, judged, name};
pub(crate) use trial::{begin, begun, forget, keep, leave, save, trying};

pub(crate) const CUE: &str = "cue";
pub(crate) const NAME: &str = "name";
pub(crate) const RULES: i64 = 20;
pub(crate) const RULE: usize = 240;
const NO_RULE: Error = Error::Failure("notebook_rule_not_found");
const FULL: Error = Error::Failure("notebook_rules_full");
const TITLE: usize = 200;

struct Rule {
    id: String,
    words: String,
    book: Option<String>,
    by: String,
}

struct Clash {
    older: String,
    newer: String,
}

pub(crate) fn layout(db: &Connection, reader: &str) -> Result<String> {
    let kept = db
        .query_row_cached("SELECT layout FROM notebook_way WHERE principal_id=?", [reader], |r| {
            r.get(0)
        })
        .optional()?;
    Ok(kept.unwrap_or_else(|| PLAIN.to_owned()))
}

pub(crate) fn choose(db: &Connection, reader: &str, layout: &str, now: i64) -> Result<()> {
    if !LAYOUTS.contains(&layout) {
        return Err(INVALID);
    }
    if layout == PLAIN {
        db.prepare_cached("DELETE FROM notebook_way WHERE principal_id=?")?
            .execute([reader])?;
        return Ok(());
    }
    db.prepare_cached(
        "INSERT INTO notebook_way(principal_id, layout, updated_at) VALUES(?,?,?)
         ON CONFLICT(principal_id) DO UPDATE SET layout=excluded.layout, updated_at=excluded.updated_at",
    )?
    .execute(params![reader, layout, now])?;
    Ok(())
}

pub(crate) fn drawn_as(db: &Connection, reader: &str, kind: &str, own: &str) -> Result<Option<String>> {
    if own != PLAIN || !["page", "idea", "person", "question"].contains(&kind) {
        return Ok(None);
    }
    Ok(Some(layout(db, reader)?).filter(|layout| layout != PLAIN))
}

fn rules(db: &Connection, reader: &str) -> Result<Vec<Rule>> {
    Ok(db
        .prepare_cached("SELECT id, words, book_id, author FROM notebook_rule WHERE principal_id=? ORDER BY sort, id")?
        .query_map([reader], |r| {
            Ok(Rule {
                id: r.get(0)?,
                words: r.get(1)?,
                book: r.get(2)?,
                by: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn clashes(db: &Connection, reader: &str) -> Result<Vec<Clash>> {
    Ok(db
        .prepare_cached(
            "SELECT c.older_id, c.newer_id FROM notebook_rule_clash c JOIN notebook_rule n ON n.id=c.newer_id
             WHERE n.principal_id=? ORDER BY n.sort DESC",
        )?
        .query_map([reader], |r| {
            Ok(Clash {
                older: r.get(0)?,
                newer: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn meets(one: Option<&str>, other: Option<&str>) -> bool {
    one.is_none() || other.is_none() || one == other
}

pub(crate) fn followed(db: &Connection, reader: &str, books: &[String]) -> Result<Vec<KeptRule>> {
    let mut here = rules(db, reader)?;
    here.retain(|rule| rule.book.as_ref().is_none_or(|book| books.contains(book)));
    let ids: HashSet<String> = here.iter().map(|rule| rule.id.clone()).collect();
    let clashes = clashes(db, reader)?;
    let set_aside = |rule: &Rule| {
        clashes
            .iter()
            .any(|clash| clash.older == rule.id && ids.contains(&clash.newer))
    };
    here.retain(|rule| !set_aside(rule));
    let kept = here.into_iter().map(|Rule { id, words, .. }| KeptRule { id, words });
    Ok(kept.collect())
}

fn titled<P: Ports<Sqlite>>(db: &Connection, book: &str) -> Result<Option<String>> {
    match P::title(db, book) {
        Ok(title) => Ok(Some(clip(&title, TITLE))),
        Err(Error::Failure(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

fn told<P: Ports<Sqlite>>(db: &Connection, reader: &str, eyes: Eyes) -> Result<Vec<NoteRule>> {
    let mut all = rules(db, reader)?;
    if eyes == Eyes::Agent {
        let mut open = Vec::with_capacity(all.len());
        for rule in all {
            let hidden = rule.book.as_ref().map(|book| P::private(db, reader, book));
            if !hidden.transpose()?.unwrap_or(false) {
                open.push(rule);
            }
        }
        all = open;
    }
    let titled = |book: &Option<String>| book.as_ref().map_or(Ok(None), |book| titled::<P>(db, book));
    let clashes = clashes(db, reader)?;
    let mut out = Vec::with_capacity(all.len());
    for rule in &all {
        let newer = clashes.iter().filter(|clash| clash.older == rule.id);
        let newer = newer.filter_map(|clash| all.iter().find(|newer| newer.id == clash.newer));
        let everywhere = |newer: &&Rule| newer.book.is_none() || newer.book == rule.book;
        let mut newer: Vec<&Rule> = newer.collect();
        newer.sort_by_key(|newer| !everywhere(newer));
        let set_aside_by = match newer.first() {
            None => None,
            Some(newer) => Some(NewerNoteRule {
                rule: newer.id.clone(),
                words: newer.words.clone(),
                only_in: titled(&newer.book)?.filter(|_| !everywhere(newer)),
            }),
        };
        out.push(NoteRule {
            id: rule.id.clone(),
            words: rule.words.clone(),
            book: rule.book.clone(),
            book_title: titled(&rule.book)?,
            author: author_of(&rule.by),
            set_aside_by,
        });
    }
    Ok(out)
}

fn picked<P: Ports<Sqlite>>(db: &Connection, reader: &str, eyes: Eyes) -> Result<Option<NotePage>> {
    let found = db
        .prepare_cached(
            "SELECT p.id, p.book_id, p.title FROM notebook_page p
             WHERE p.principal_id=? AND p.deleted_at IS NULL AND p.kind IN ('page','idea','person')
                AND p.book_id IS NOT NULL AND (SELECT count(*) FROM notebook_block b
                    WHERE b.page_id=p.id AND b.kind='paragraph' AND trim(b.text)<>'')>1
             ORDER BY NOT EXISTS (SELECT 1 FROM notebook_block b WHERE b.page_id=p.id AND b.kind='paragraph'
                AND b.author='agent'), p.updated_at DESC, p.id LIMIT 30",
        )?
        .query_map([reader], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<(String, String, String)>>>()?;
    let mut closed = None;
    for (id, book, title) in found {
        if !P::private(db, reader, &book)? && !title.is_empty() {
            return seen::<P>(db, reader, &id, eyes).map(Some);
        }
        closed = closed.or(Some(id));
    }
    match closed.filter(|_| eyes == Eyes::Reader) {
        Some(id) => read::page(db, reader, &id).map(Some),
        None => Ok(None),
    }
}

fn seen<P: Ports<Sqlite>>(db: &Connection, reader: &str, id: &str, eyes: Eyes) -> Result<NotePage> {
    match eyes {
        Eyes::Reader => read::page(db, reader, id),
        Eyes::Agent => crate::fence::readable::<P>(db, reader, id),
    }
}

pub(crate) fn way<P: Ports<Sqlite>>(db: &Connection, reader: &str, eyes: Eyes) -> Result<NotebookWay> {
    let waiting = trial::waiting::<P>(db, reader, eyes)?;
    let (page, trial) = match waiting {
        Some((page, trial)) => (Some(page), Some(trial)),
        None => (picked::<P>(db, reader, eyes)?, None),
    };
    let book = page.as_ref().and_then(|page| page.page.book.as_deref());
    let book_title = book.map_or(Ok(None), |book| titled::<P>(db, book))?;
    Ok(NotebookWay {
        layout: layout(db, reader)?,
        rules: told::<P>(db, reader, eyes)?,
        book_title,
        page,
        trial,
        can_try: None,
    })
}

pub(crate) fn lines(trying: &Trying) -> Vec<String> {
    ask::lines(trying).into_iter().map(|held| held.id.clone()).collect()
}

fn sentence(words: &str) -> Result<String> {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let long = utf16::utf16_len(&words) > RULE;
    if long || !words.chars().any(char::is_alphanumeric) {
        return Err(INVALID);
    }
    Ok(words)
}

fn owner(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT principal_id FROM notebook_rule WHERE id=?", [id], |r| r.get(0))
        .optional()?)
}

fn next(db: &Connection, reader: &str) -> Result<i64> {
    Ok(db.query_row_cached(
        "SELECT coalesce(max(sort), 0)+1 FROM notebook_rule WHERE principal_id=?",
        [reader],
        |r| r.get(0),
    )?)
}

fn write(db: &Connection, reader: &str, rule: &Rule, now: i64) -> Result<()> {
    let sort = next(db, reader)?;
    db.prepare_cached(
        "INSERT INTO notebook_rule(id, principal_id, book_id, words, author, sort, created_at, updated_at)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?7)
         ON CONFLICT(id) DO UPDATE SET book_id=excluded.book_id, words=excluded.words, author=excluded.author,
            sort=excluded.sort, updated_at=excluded.updated_at
         WHERE principal_id=excluded.principal_id",
    )?
    .execute(params![rule.id, reader, rule.book, rule.words, rule.by, sort, now])?;
    db.prepare_cached("DELETE FROM notebook_rule_clash WHERE older_id=?1 OR newer_id=?1")?
        .execute([&rule.id])?;
    db.prepare_cached("DELETE FROM notebook_trial WHERE principal_id=? AND rule_id=?")?
        .execute([reader, &rule.id])?;
    for older in rules(db, reader)?.iter().filter(|older| older.id != rule.id) {
        if clash::opposed(&older.words, &rule.words) {
            set_aside(db, reader, &older.id, &rule.id)?;
        }
    }
    Ok(())
}

pub(crate) fn set_aside(db: &Connection, reader: &str, older: &str, newer: &str) -> Result<()> {
    let all = rules(db, reader)?;
    let at = |id: &str| all.iter().position(|rule| rule.id == id);
    let (Some(first), Some(last)) = (at(older), at(newer)) else {
        return Ok(());
    };
    let scope = |at: usize| all.get(at).and_then(|rule| rule.book.as_deref());
    if first < last && meets(scope(first), scope(last)) {
        db.prepare_cached("INSERT OR IGNORE INTO notebook_rule_clash(older_id, newer_id) VALUES(?,?)")?
            .execute([older, newer])?;
    }
    Ok(())
}

fn wanted<P: Ports<Sqlite>>(db: &Connection, id: String, wish: &RuleWish) -> Result<Rule> {
    Ok(Rule {
        id,
        words: sentence(&wish.words)?,
        book: wish.book.as_ref().map(|book| P::work(db, book)).transpose()?,
        by: author(wish.by).to_owned(),
    })
}

pub(crate) fn add<P: Ports<Sqlite>>(db: &Connection, reader: &str, wish: &RuleWish, now: i64) -> Result<String> {
    let id = check::page_id(wish.id.as_deref())?;
    match owner(db, &id)? {
        Some(owner) if owner == reader => return Ok(id),
        Some(_) => return Err(INVALID),
        None => {}
    }
    let mut rule = wanted::<P>(db, id, wish)?;
    let held = rules(db, reader)?;
    let same = |held: &&Rule| held.book == rule.book && held.words.to_lowercase() == rule.words.to_lowercase();
    if let Some(known) = held.iter().find(same) {
        rule.id.clone_from(&known.id);
    } else if i64::try_from(held.len()).unwrap_or(i64::MAX) >= RULES {
        return Err(FULL);
    }
    write(db, reader, &rule, now)?;
    if let Some(older) = &wish.instead_of {
        set_aside(db, reader, older, &rule.id)?;
    }
    Ok(rule.id)
}

pub(crate) fn change<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    id: &str,
    wish: &RuleWish,
    now: i64,
) -> Result<()> {
    if owner(db, id)?.is_none_or(|owner| owner != reader) {
        return Err(NO_RULE);
    }
    let rule = wanted::<P>(db, id.to_owned(), wish)?;
    write(db, reader, &rule, now)
}

pub(crate) fn remove(db: &Connection, reader: &str, id: &str) -> Result<()> {
    let removed = db
        .prepare_cached("DELETE FROM notebook_rule WHERE id=? AND principal_id=?")?
        .execute([id, reader])?;
    if removed == 0 { Err(NO_RULE) } else { Ok(()) }
}

pub(crate) fn here<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: &str) -> Result<Vec<KeptRule>> {
    let mut books = same_books::<P>(db, reader, book)?;
    books.push(P::work(db, book)?);
    followed(db, reader, &books)
}
