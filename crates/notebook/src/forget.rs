use std::collections::{BTreeMap, HashSet};

use rusqlite::params;
use serde_json::Value;
use wordperch_contract::types::NoteAuthor;
use wordperch_notebook_api::Ports;
use wordperch_store::{Connection, Result, Sqlite};

use crate::model::{self, Block, Page, blocks, json, kept_page, written};
use crate::plan::{Before, chapter};
use crate::{pairs, quiet, record, way, whole};

#[derive(Default)]
struct Traces {
    steps: Vec<(String, Before)>,
    added: HashSet<String>,
}

struct Tidied<'a> {
    book: &'a str,
    changes: &'a HashSet<String>,
    traces: &'a Traces,
}

fn retitle(page: &mut Page, before: &Before) {
    if let Some(was) = &before.title {
        page.title.clone_from(&was.title);
        page.title_by = was.by;
        page.title_places.clone_from(&was.places);
        page.title_change.clone_from(&was.change);
    } else {
        page.title.clear();
        page.title_places.clear();
    }
    page.title_revision = page.revision + 1;
}

fn put_back(held: &mut [Block], change: &str, before: &Before, back: &mut Vec<String>) {
    for was in &before.changed {
        let left = |block: &&mut Block| block.id == was.id && block.content_change == change;
        if let Some(block) = held.iter_mut().find(left) {
            block.content = was.content.clone();
            block.content_change.clone_from(&was.content_change);
            back.push(was.id.clone());
        }
    }
}

impl Tidied<'_> {
    fn met(&self, block: &Block) -> bool {
        let field = |name: &str| block.content.fields.get(name).and_then(Value::as_str);
        field(whole::PART) == Some(whole::MEETS) && field("book") == Some(self.book)
    }

    fn wrote(&self, block: &Block) -> bool {
        block.content.author == NoteAuthor::Agent
            && (self.met(block)
                || self.changes.contains(&block.content_change)
                || self.traces.added.contains(&block.id))
    }

    fn unwind(&self, page: &mut Page, held: &mut Vec<Block>) -> Vec<Block> {
        let mut back = Vec::new();
        for (change, before) in &self.traces.steps {
            put_back(held, change, before, &mut back);
            if page.title_change == *change {
                retitle(page, before);
            }
        }
        let gone: Vec<String> = held
            .iter()
            .filter(|block| self.wrote(block))
            .map(|block| block.id.clone())
            .collect();
        held.retain(|block| !gone.contains(&block.id));
        page.revision += 1;
        page.chapter = chapter(held);
        let mut returned = Vec::new();
        for block in held.iter_mut().filter(|block| back.contains(&block.id)) {
            block.revision = page.revision;
            returned.push(block.clone());
        }
        returned
    }

    fn scrub(&self, before: &mut Before) {
        before.removed.retain(|block| !self.wrote(block));
        before.changed.retain(|block| !self.wrote(block));
        if before
            .title
            .as_ref()
            .is_some_and(|was| self.changes.contains(&was.change))
        {
            before.title = None;
        }
    }
}

pub(crate) fn forget_tidied<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: &str,
    now: i64,
) -> Result<Vec<(String, i64)>> {
    let work = P::work(db, book)?;
    way::forget(db, reader, &work)?;
    quiet::forget(db, reader, &work)?;
    pairs::forget(db, reader, &work)?;
    let written = record::tidied(db, reader, &work)?;
    let met = record::meeting(db, reader, &work)?;
    without(db, reader, (&work, written, met), now)
}

pub(crate) fn forget_diary<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    book: &str,
    now: i64,
) -> Result<Vec<(String, i64)>> {
    let work = P::work(db, book)?;
    let written = record::helped(db, reader, &work)?;
    without(db, reader, (&work, written, Vec::new()), now)
}

fn without(
    db: &Connection,
    reader: &str,
    (work, newest_first, met): (&str, Vec<String>, Vec<String>),
    now: i64,
) -> Result<Vec<(String, i64)>> {
    let changes: HashSet<String> = newest_first.iter().cloned().collect();
    let mut pages: BTreeMap<String, Traces> = BTreeMap::new();
    for change in newest_first {
        for touch in record::touches(db, &change)? {
            let traces = pages.entry(touch.page).or_default();
            traces.added.extend(touch.before.added.iter().cloned());
            traces.steps.push((change.clone(), touch.before));
        }
    }
    for page in met {
        pages.entry(page).or_default();
    }
    let mut touched = Vec::new();
    for (id, traces) in &pages {
        let tidied = Tidied {
            book: work,
            changes: &changes,
            traces,
        };
        if let Some(page) = kept_page(db, reader, id)? {
            touched.push((id.clone(), forget_on(db, reader, page, &tidied, now)?));
        }
        scrub_history(db, id, &tidied)?;
    }
    for change in &changes {
        db.prepare_cached("DELETE FROM notebook_change WHERE id=? AND principal_id=?")?
            .execute([change.as_str(), reader])?;
    }
    Ok(touched)
}

fn forget_on(db: &Connection, reader: &str, mut page: Page, tidied: &Tidied<'_>, now: i64) -> Result<i64> {
    let mut held = blocks(db, &page.id)?;
    let before: Vec<String> = held.iter().map(|block| block.id.clone()).collect();
    let returned = tidied.unwind(&mut page, &mut held);
    let made = tidied.traces.steps.iter().any(|(_, before)| before.made);
    if made && held.is_empty() && page.title.is_empty() {
        db.prepare_cached("DELETE FROM notebook_page WHERE id=? AND principal_id=?")?
            .execute([page.id.as_str(), reader])?;
        return Ok(page.revision);
    }
    page.updated_at = now;
    model::save_page(db, reader, &page)?;
    for id in before.iter().filter(|id| !held.iter().any(|block| block.id == **id)) {
        model::remove_block(db, &page.id, id)?;
    }
    for block in &returned {
        model::save_block(db, &page.id, block)?;
    }
    Ok(page.revision)
}

fn scrub_history(db: &Connection, page: &str, tidied: &Tidied<'_>) -> Result<()> {
    let steps: Vec<(String, Before)> = db
        .prepare_cached("SELECT change_id, before FROM notebook_change_page WHERE page_id=?")?
        .query_map([page], |r| Ok((r.get(0)?, json(r, 1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (change, was) in steps {
        let mut left = was.clone();
        tidied.scrub(&mut left);
        if left != was {
            db.prepare_cached("UPDATE notebook_change_page SET before=? WHERE change_id=? AND page_id=?")?
                .execute(params![written(&left)?, change, page])?;
        }
        let kept = record::kept(db, &change)?;
        let others: Vec<_> = kept.iter().filter(|kept| kept.page != page).cloned().collect();
        if others.len() != kept.len() {
            db.prepare_cached("UPDATE notebook_change SET kept=? WHERE id=?")?
                .execute([written(&others)?, change])?;
        }
    }
    Ok(())
}
