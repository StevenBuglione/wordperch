use std::fmt::Write as _;

use rusqlite::params;
use sha2::{Digest as _, Sha256};
use wordperch_contract::types::{NoteBlock, NoteOperation, NotePageChanged, NotePageConflict};
use wordperch_notebook_api::{Applied, CHANGED, Edits, NewPage, Outcome, PageEdit, Ports, Step};
use wordperch_store::{CachedReads as _, Connection, Error, Result, Sqlite, uuid};

use crate::check::{self, INVALID};
use crate::model::{self, blocks, kept_page, live_page, touched_blocks, written};
use crate::plan::{Finished, Plan};
use crate::record::Weighed;
use crate::{read, record};

const HISTORY: i64 = 500;
const DELETED_FOR: i64 = 30 * 24 * 60 * 60 * 1_000;
const PURGED: i64 = 20;

fn digest(edits: &Edits) -> Result<String> {
    let mut text = String::with_capacity(64);
    for byte in Sha256::digest(written(edits)?) {
        let _ = write!(text, "{byte:02x}");
    }
    Ok(text)
}

pub(crate) fn apply<P: Ports<Sqlite>>(db: &Connection, reader: &str, edits: &Edits, now: i64) -> Result<Outcome> {
    weighed::<P>(db, reader, edits, Weighed::default(), now)
}

pub(crate) fn weighed<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    edits: &Edits,
    weighed: Weighed<'_>,
    now: i64,
) -> Result<Outcome> {
    check::edits(edits)?;
    let request = digest(edits)?;
    if let Some((change, asked)) = record::asked_before(db, reader, &edits.operation)? {
        if asked != request {
            return Err(Error::Failure("operation_reused"));
        }
        let change = record::one(db, reader, &change)?.ok_or(Error::Internal("a notebook change is missing"))?;
        return Ok(Outcome::Applied(Applied { change, repeated: true }));
    }
    let mut plans: Vec<Plan> = Vec::new();
    for step in &edits.steps {
        if check::by_agent(edits.origin) && !weighed.helped {
            check::open_to_agents::<P>(db, reader, &books(step))?;
        }
        let plan = planned::<P>(db, reader, edits, step, now)?;
        if plans.iter().any(|known| known.page.id == plan.page.id) {
            return Err(INVALID);
        }
        plans.push(plan);
    }
    if let Some(plan) = plans.iter().find(|plan| plan.clash.any()) {
        return Ok(Outcome::Conflict(Box::new(conflict(db, reader, plan)?)));
    }
    check_room(db, reader, edits)?;
    let change = uuid()?;
    let finished: Vec<Finished> = plans
        .into_iter()
        .map(|plan| plan.finish(&change, now))
        .collect::<Result<_>>()?;
    for done in &finished {
        save(db, reader, done)?;
    }
    let new = record::New {
        id: &change,
        reader,
        request: &request,
        weighed,
        now,
    };
    record::save(db, &new, edits, &finished)?;
    tidy_up(db, &finished, now)?;
    let change = record::one(db, reader, &change)?.ok_or(Error::Internal("a notebook change is missing"))?;
    Ok(Outcome::Applied(Applied {
        change,
        repeated: false,
    }))
}

fn planned<P: Ports<Sqlite>>(db: &Connection, reader: &str, edits: &Edits, step: &Step, now: i64) -> Result<Plan> {
    match step {
        Step::Make(page) => made::<P>(db, page, edits, now),
        Step::Edit(edit) => edited::<P>(db, reader, edit, edits),
        Step::Delete(id) => {
            let page = live_page(db, reader, id)?;
            own_book::<P>(db, reader, &page, edits)?;
            let (held, revision) = (blocks(db, id)?, page.revision);
            let mut plan = Plan::edit(page, held, revision, edits.origin)?;
            plan.delete(now)?;
            Ok(plan)
        }
    }
}

fn own_book<P: Ports<Sqlite>>(db: &Connection, reader: &str, page: &model::Page, edits: &Edits) -> Result<()> {
    match &page.book {
        Some(book) if check::by_agent(edits.origin) => check::open_to_agents::<P>(db, reader, &[book]),
        _ => Ok(()),
    }
}

fn books(step: &Step) -> Vec<&str> {
    let mut books: Vec<&str> = Vec::new();
    match step {
        Step::Make(page) => {
            books.extend(page.book.as_deref());
            books.extend(page.places.iter().map(|place| place.book.as_str()));
            for draft in &page.blocks {
                books.extend(draft.places.iter().map(|place| place.book.as_str()));
                books.extend(sourced(draft.block.sources.as_deref()));
            }
        }
        Step::Edit(edit) => {
            for operation in &edit.operations {
                books.extend(operation.places.iter().map(|place| place.book.as_str()));
                match &operation.operation {
                    NoteOperation::Insert(op) => books.extend(sourced(op.block.sources.as_deref())),
                    NoteOperation::Change(op) => books.extend(sourced(op.sources.as_deref())),
                    NoteOperation::Move(_)
                    | NoteOperation::Remove(_)
                    | NoteOperation::Title(_)
                    | NoteOperation::Layout(_)
                    | NoteOperation::Kind(_) => {}
                }
            }
        }
        Step::Delete(_) => {}
    }
    books.sort_unstable();
    books.dedup();
    books
}

fn sourced(sources: Option<&[wordperch_contract::types::NoteSource]>) -> impl Iterator<Item = &str> {
    sources
        .into_iter()
        .flatten()
        .filter_map(|source| source.book.as_deref())
}

fn made<P: Ports<Sqlite>>(db: &Connection, page: &NewPage, edits: &Edits, now: i64) -> Result<Plan> {
    let book = page.book.as_deref().map(|book| P::work(db, book)).transpose()?;
    let plan = Plan::make(db, page, book, edits.origin, now)?;
    let taken: bool = db.query_row_cached(
        "SELECT EXISTS (SELECT 1 FROM notebook_page WHERE id=?)",
        [&plan.page.id],
        |r| r.get(0),
    )?;
    if taken { Err(INVALID) } else { Ok(plan) }
}

fn edited<P: Ports<Sqlite>>(db: &Connection, reader: &str, edit: &PageEdit, edits: &Edits) -> Result<Plan> {
    let page = live_page(db, reader, &edit.page)?;
    own_book::<P>(db, reader, &page, edits)?;
    let mut plan = Plan::edit(page, blocks(db, &edit.page)?, edit.revision, edits.origin)?;
    for operation in &edit.operations {
        plan.run(db, operation)?;
    }
    Ok(plan)
}

fn check_room(db: &Connection, reader: &str, edits: &Edits) -> Result<()> {
    let more = edits.steps.iter().filter(|step| matches!(step, Step::Make(_))).count();
    if more == 0 || room(db, reader, more)? {
        Ok(())
    } else {
        Err(Error::Failure("notebook_full"))
    }
}

pub(crate) fn room(db: &Connection, reader: &str, more: usize) -> Result<bool> {
    let held: i64 = db.query_row_cached(
        "SELECT count(*) FROM notebook_page WHERE principal_id=? AND deleted_at IS NULL",
        [reader],
        |r| r.get(0),
    )?;
    Ok(held.saturating_add(i64::try_from(more).unwrap_or(i64::MAX)) <= check::PAGES)
}

fn conflict(db: &Connection, reader: &str, plan: &Plan) -> Result<NotePageConflict> {
    let page = live_page(db, reader, &plan.page.id)?;
    let held = blocks(db, &page.id)?;
    Ok(NotePageConflict {
        code: CHANGED.to_owned(),
        page: read::card(db, &page)?,
        blocks: held
            .iter()
            .filter(|block| plan.clash.blocks.contains(&block.id))
            .map(model::Block::wire)
            .collect(),
        gone: plan.clash.gone.clone(),
    })
}

fn save(db: &Connection, reader: &str, done: &Finished) -> Result<()> {
    model::save_page(db, reader, &done.page)?;
    for block in &done.before.removed {
        model::remove_block(db, &done.page.id, &block.id)?;
    }
    for block in &done.written {
        model::save_block(db, &done.page.id, block)?;
    }
    Ok(())
}

fn tidy_up(db: &Connection, finished: &[Finished], now: i64) -> Result<()> {
    for done in finished {
        db.prepare_cached(
            "DELETE FROM notebook_change WHERE id IN (SELECT change_id FROM notebook_change_page WHERE page_id=?
                ORDER BY revision DESC LIMIT -1 OFFSET ?) AND origin<>'tidy'",
        )?
        .execute(params![done.page.id, HISTORY])?;
    }
    db.prepare_cached(
        "DELETE FROM notebook_page WHERE row IN (SELECT row FROM notebook_page WHERE deleted_at<? LIMIT ?)",
    )?
    .execute([now - DELETED_FOR, PURGED])?;
    Ok(())
}

pub(crate) fn answer(db: &Connection, reader: &str, applied: &Applied) -> Result<NotePageChanged> {
    let missing = Error::Failure("notebook_page_not_found");
    let Some(asked) = applied.change.pages.first() else {
        return Err(missing);
    };
    let Some(page) = kept_page(db, reader, &asked.page)? else {
        return Err(missing);
    };
    let blocks: Vec<NoteBlock> = touched_blocks(db, &page.id, &applied.change.id)?
        .iter()
        .map(model::Block::wire)
        .collect();
    Ok(NotePageChanged {
        page: read::card(db, &page)?,
        change: applied.change.clone(),
        blocks,
    })
}
