use std::collections::BTreeMap;

use rusqlite::{OptionalExtension as _, params};
use serde_json::json;
use wordperch_contract::types::{
    NoteBlock, NoteChangeBlock, NoteOperation, NotePage, NotePageChangeOrigin, NoteRemoveBlock, NoteTrial,
};
use wordperch_notebook_api::{
    Applied, Edits, Eyes, Goal, Keeper, Operation, Outcome, PageEdit, Place, Ports, Reworked, Step, Tidied, Trying,
};
use wordperch_store::{CachedReads as _, Connection, Error, Result, Sqlite};

use super::{CUE, NAME, NO_RULE, choose, followed, layout, rules, seen};
use crate::model::{clip, json as from_json, kept_page, live_page, written};
use crate::read::same_books;
use crate::record::Weighed;
use crate::tidy::draft::{Steps, Target, Words, linked};
use crate::{apply, fence, tidy};

const NOTHING: Error = Error::Failure("notebook_nothing_to_show");
const NO_TRIAL: Error = Error::Failure("notebook_no_trial");
const CHANGED: &str = "notebook_changed";
const PRIVATE: &str = "intelligence_book_private";
const MOVED_BACK: &str = "notebook_reader_moved_back";
const NAMED: usize = 160;

struct Waiting {
    id: String,
    page: String,
    revision: i64,
    book: String,
    rule: Option<String>,
    layout: Option<String>,
    lines: Vec<Reworked>,
    place: Option<Place>,
    turn: Option<String>,
}

pub(crate) fn trying<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    page: &str,
    goal: &Goal,
    operation: &str,
) -> Result<Trying> {
    let held = live_page(db, reader, page)?;
    let book = held.book.ok_or(NOTHING)?;
    if !["page", "idea", "person"].contains(&held.kind.as_str()) {
        return Err(NOTHING);
    }
    let shown = tidy::known(fence::readable::<P>(db, reader, page)?).page;
    if !shown.blocks.iter().any(tidy::may_be_replaced) {
        return Err(NOTHING);
    }
    let work = P::work(db, &book)?;
    let place = P::here(db, reader, &work)?.ok_or(NOTHING)?;
    let mut books = same_books::<P>(db, reader, &work)?;
    books.push(work.clone());
    let here = followed(db, reader, &books)?;
    let rule = match goal {
        Goal::Rule(id) => Some(here.iter().find(|rule| rule.id == *id).cloned().ok_or(NO_RULE)?),
        Goal::Layout(_) => None,
    };
    let target = match goal {
        Goal::Rule(_) => layout(db, reader)?,
        Goal::Layout(chosen) => chosen.clone(),
    };
    if !wordperch_notebook_api::LAYOUTS.contains(&target.as_str()) {
        return Err(crate::check::INVALID);
    }
    Ok(Trying {
        operation: operation.to_owned(),
        title: P::title(db, &work)?,
        reading: P::reading(db, reader, &work, &[])?,
        page: shown,
        goal: goal.clone(),
        layout: target,
        rule,
        rules: here,
        book: work,
        place,
    })
}

fn put(
    db: &Connection,
    reader: &str,
    trying: &Trying,
    lines: Option<&[Reworked]>,
    turn: Option<&str>,
    now: i64,
) -> Result<()> {
    let (rule, chosen) = match &trying.goal {
        Goal::Rule(id) => (Some(id), None),
        Goal::Layout(layout) => (None, Some(layout)),
    };
    db.prepare_cached(
        "INSERT OR REPLACE INTO notebook_trial(principal_id, id, page_id, revision, book_id, rule_id, layout, lines,
            place, turn, created_at) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
    )?
    .execute(params![
        reader,
        trying.operation,
        trying.page.id,
        trying.page.revision,
        trying.book,
        rule,
        chosen,
        lines.map(written).transpose()?,
        written(&trying.place)?,
        turn,
        now
    ])?;
    Ok(())
}

pub(crate) fn begin(db: &Connection, reader: &str, trying: &Trying, now: i64) -> Result<()> {
    put(db, reader, trying, None, None, now)
}

pub(crate) fn begun(db: &Connection, reader: &str, operation: &str) -> Result<Option<(String, Goal)>> {
    Ok(db
        .query_row_cached(
            "SELECT page_id, rule_id, coalesce(layout,'') FROM notebook_trial
             WHERE principal_id=? AND id=? AND lines IS NULL",
            [reader, operation],
            |r| {
                let rule: Option<String> = r.get(1)?;
                let layout = r.get(2)?;
                Ok((r.get(0)?, rule.map_or(Goal::Layout(layout), Goal::Rule)))
            },
        )
        .optional()?)
}

pub(crate) fn save<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    trying: &Trying,
    lines: &[Reworked],
    turn: Option<&str>,
    now: i64,
) -> Result<Tidied> {
    if P::private(db, reader, &trying.book)? {
        return Ok(Tidied::Refused(PRIVATE));
    }
    let reached = P::here(db, reader, &trying.book)?
        .is_some_and(|here| here.edition == trying.place.edition && here.spot() >= trying.place.spot());
    if !reached {
        return Ok(Tidied::Refused(MOVED_BACK));
    }
    let page = kept_page(db, reader, &trying.page.id)?;
    let same = page.is_some_and(|page| page.deleted_at.is_none() && page.revision == trying.page.revision);
    let held = rules(db, reader)?;
    let stands = trying
        .rule
        .as_ref()
        .is_none_or(|rule| held.iter().any(|held| held.id == rule.id && held.words == rule.words));
    if !same || !stands {
        return Ok(Tidied::Refused(CHANGED));
    }
    put(db, reader, trying, Some(lines), turn, now)?;
    Ok(Tidied::Shown)
}

fn held(db: &Connection, reader: &str) -> Result<Option<Waiting>> {
    Ok(db
        .query_row_cached(
            "SELECT t.id, t.page_id, t.revision, t.book_id, t.rule_id, t.layout, t.lines, t.place, t.turn
             FROM notebook_trial t JOIN notebook_page p ON p.id=t.page_id
             WHERE t.principal_id=? AND p.principal_id=t.principal_id AND p.deleted_at IS NULL
                AND p.revision=t.revision AND t.lines IS NOT NULL",
            [reader],
            |r| {
                Ok(Waiting {
                    id: r.get(0)?,
                    page: r.get(1)?,
                    revision: r.get(2)?,
                    book: r.get(3)?,
                    rule: r.get(4)?,
                    layout: r.get(5)?,
                    lines: from_json(r, 6)?,
                    place: from_json(r, 7)?,
                    turn: r.get(8)?,
                })
            },
        )
        .optional()?)
}

fn after(blocks: Vec<NoteBlock>, lines: &[Reworked]) -> Vec<NoteBlock> {
    let mut out = Vec::with_capacity(blocks.len());
    for mut block in blocks {
        let Some(new) = lines.iter().find(|new| new.block == block.id) else {
            out.push(block);
            continue;
        };
        if new.text.as_deref() == Some("") {
            continue;
        }
        if let Some(text) = &new.text {
            block.text.clone_from(text);
            block.spans = None;
        }
        let mut fields = block.fields.unwrap_or_default();
        for (field, value) in marks(new) {
            fields.insert(field.to_owned(), json!(value));
        }
        block.fields = Some(fields).filter(|fields| !fields.is_empty());
        out.push(block);
    }
    out
}

fn marks(new: &Reworked) -> impl Iterator<Item = (&'static str, &String)> {
    let cue = new.cue.as_ref().map(|cue| (CUE, cue));
    cue.into_iter().chain(new.name.as_ref().map(|name| (NAME, name)))
}

pub(super) fn waiting<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    eyes: Eyes,
) -> Result<Option<(NotePage, NoteTrial)>> {
    let Some(waiting) = held(db, reader)? else {
        return Ok(None);
    };
    if P::private(db, reader, &waiting.book)? {
        return Ok(None);
    }
    let page = seen::<P>(db, reader, &waiting.page, eyes)?;
    let trial = NoteTrial {
        id: waiting.id,
        page: waiting.page,
        rule: waiting.rule,
        layout: waiting.layout,
        blocks: after(page.blocks.clone(), &waiting.lines),
        changes: !waiting.lines.is_empty(),
    };
    Ok(Some((page, trial)))
}

fn removal(block: &str) -> Operation {
    Operation {
        operation: NoteOperation::Remove(NoteRemoveBlock {
            r#type: "remove".to_owned(),
            block: block.to_owned(),
        }),
        places: Vec::new(),
    }
}

fn reworded(page: &NotePage, block: &NoteBlock, new: &Reworked, place: &Place) -> (Operation, Vec<Target>) {
    let named = page.links.iter().filter(|link| link.block == block.id);
    let targets: Vec<Target> = named
        .map(|link| Target::new(link.page.clone(), link.title.clone()))
        .collect();
    let (mut spans, mut unsaid) = (None, Vec::new());
    if let Some(text) = &new.text {
        let (said, left) = linked(text, &targets.iter().collect::<Vec<_>>());
        spans = Some(said).filter(|said| !said.is_empty());
        unsaid = left.into_iter().cloned().collect();
    }
    let fields = marks(new).next().map(|_| {
        let mut fields: BTreeMap<_, _> = block.fields.clone().unwrap_or_default();
        fields.extend(marks(new).map(|(field, value)| (field.to_owned(), json!(value))));
        fields
    });
    let operation = Operation {
        operation: NoteOperation::Change(NoteChangeBlock {
            r#type: "change".to_owned(),
            block: block.id.clone(),
            kind: None,
            text: new.text.clone(),
            depth: None,
            fields,
            spans,
            sources: None,
        }),
        places: vec![place.clone()],
    };
    (operation, unsaid)
}

fn steps(page: &NotePage, waiting: &Waiting, place: &Place) -> Result<Vec<Step>> {
    let mut steps = Steps::new(place.clone());
    steps.open(&page.page.id, waiting.revision);
    let mut operations = Vec::new();
    for new in &waiting.lines {
        let block = page.blocks.iter().find(|block| block.id == new.block);
        let block = block.ok_or(Error::Failure(CHANGED))?;
        if new.text.as_deref() == Some("") {
            operations.push(removal(&block.id));
            continue;
        }
        let (operation, unsaid) = reworded(page, block, new, place);
        operations.push(operation);
        for target in unsaid {
            let link = wordperch_store::uuid()?;
            steps.add(&page.page.id, &link, Words::link(&target), Some(&block.id));
        }
    }
    let mut steps = steps.finish(None);
    if let Some(Step::Edit(PageEdit { operations: held, .. })) = steps.first_mut() {
        operations.append(held);
        *held = operations;
    }
    Ok(steps)
}

fn summary(rule: Option<&str>) -> String {
    rule.map_or_else(
        || "WordPerch wrote a question for each note.".to_owned(),
        |words| {
            let words = clip(words, NAMED);
            format!("WordPerch changed this page to follow \u{201c}{words}\u{201d}")
        },
    )
}

pub(crate) fn keep<P: Ports<Sqlite>>(
    db: &Connection,
    reader: &str,
    by: Keeper<'_>,
    now: i64,
) -> Result<Option<Applied>> {
    let waiting = held(db, reader)?.ok_or(NO_TRIAL)?;
    if P::private(db, reader, &waiting.book)? {
        return Err(NO_TRIAL);
    }
    let (origin, turn) = match by {
        Keeper::Reader => (NotePageChangeOrigin::Tidy, None),
        Keeper::Talk { turn } => (NotePageChangeOrigin::Talk, Some(turn)),
        Keeper::Chat { turn } => (NotePageChangeOrigin::Chat, Some(turn)),
    };
    if turn.is_some() && waiting.turn.as_deref() == turn {
        return Err(Error::Failure("notebook_not_seen_yet"));
    }
    let mut applied = None;
    if !waiting.lines.is_empty() {
        let place = waiting.place.clone().ok_or(NO_TRIAL)?;
        let page = crate::read::page(db, reader, &waiting.page)?;
        let held = rules(db, reader)?;
        let rule = held.iter().find(|rule| Some(&rule.id) == waiting.rule.as_ref());
        let edits = Edits {
            operation: waiting.id.clone(),
            origin,
            summary: Some(summary(rule.map(|rule| rule.words.as_str()))),
            notice: None,
            steps: steps(&page, &waiting, &place)?,
        };
        let weighed = Weighed {
            book: turn.is_none().then_some(waiting.book.as_str()),
            ..Weighed::default()
        };
        applied = match apply::weighed::<P>(db, reader, &edits, weighed, now)? {
            Outcome::Applied(applied) => Some(applied),
            Outcome::Conflict(_) => return Err(Error::Failure(CHANGED)),
        };
    }
    if let Some(chosen) = &waiting.layout {
        choose(db, reader, chosen, now)?;
    }
    leave(db, reader)?;
    Ok(applied)
}

pub(crate) fn leave(db: &Connection, reader: &str) -> Result<()> {
    db.prepare_cached("DELETE FROM notebook_trial WHERE principal_id=?")?
        .execute([reader])?;
    Ok(())
}

pub(crate) fn forget(db: &Connection, reader: &str, book: &str) -> Result<()> {
    db.prepare_cached("DELETE FROM notebook_trial WHERE principal_id=? AND book_id=?")?
        .execute([reader, book])?;
    Ok(())
}
