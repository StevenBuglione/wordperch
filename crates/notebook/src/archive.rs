use std::collections::{HashMap, HashSet};

use rusqlite::{OptionalExtension as _, named_params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wordperch_contract::types::NotePageKept;
use wordperch_notebook_api::{PAGE_LINK, Ports, Restored};
use wordperch_store::{CachedReads as _, Connection, Error, Result, Sqlite, now_millis, uuid};

use crate::model::{self, Block, Page, all_pages, blocks, json, written};
use crate::plan::{Before, chapter};
use crate::read::same_books;
use crate::record::{self, Did, touches};
use crate::{check, order, pairs, quiet, way};

const INVALID: Error = Error::Failure("invalid_archive");

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Archive {
    pages: Vec<Kept>,
    changes: Vec<Change>,
    #[serde(skip_serializing_if = "way::Kept::is_empty")]
    way: way::Kept,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    chapter_questions: Vec<quiet::Kept>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pairs: Vec<pairs::Kept>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    page: Page,
    blocks: Vec<Block>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Change {
    id: String,
    operation: String,
    request: String,
    origin: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    summary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    notice: Option<String>,
    did: Did,
    created_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    undone_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    kept: Vec<NotePageKept>,
    pages: Vec<Touched>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Touched {
    page: String,
    revision: i64,
    before: Before,
}

pub(crate) fn export<P: Ports<Sqlite>>(db: &Connection, reader: &str, book: Option<&str>) -> Result<Value> {
    let only = book.map(|book| same_books::<P>(db, reader, book)).transpose()?;
    let mut archive = Archive::default();
    for page in all_pages(db, reader)? {
        let wanted = only
            .as_ref()
            .is_none_or(|books| page.book.as_ref().is_some_and(|book| books.contains(book)));
        if wanted {
            let blocks = blocks(db, &page.id)?;
            archive.pages.push(Kept { page, blocks });
        }
    }
    let exported: HashSet<&str> = archive.pages.iter().map(|kept| kept.page.id.as_str()).collect();
    let pairs = pairs::export(db, reader, &exported)?;
    let mut changes = changes(db, reader)?;
    for change in &mut changes {
        change.pages = touches(db, &change.id)?
            .into_iter()
            .filter(|touch| exported.contains(touch.page.as_str()))
            .map(|touch| Touched {
                page: touch.page,
                revision: touch.revision,
                before: touch.before,
            })
            .collect();
    }
    changes.retain(|change| !change.pages.is_empty());
    archive.changes = changes;
    archive.pairs = pairs;
    archive.way = way::export(db, reader, only.as_deref())?;
    archive.chapter_questions = quiet::export::<P>(db, reader, book)?;
    serde_json::to_value(archive).map_err(|_| Error::Internal("the notebook could not be exported"))
}

fn changes(db: &Connection, reader: &str) -> Result<Vec<Change>> {
    Ok(db
        .prepare_cached(
            "SELECT id, operation, request, origin, summary, notice, did, created_at, undone_at, kept
             FROM notebook_change WHERE principal_id=? ORDER BY created_at, id",
        )?
        .query_map([reader], |r| {
            Ok(Change {
                id: r.get(0)?,
                operation: r.get(1)?,
                request: r.get(2)?,
                origin: r.get(3)?,
                summary: r.get(4)?,
                notice: r.get(5)?,
                did: json(r, 6)?,
                created_at: r.get(7)?,
                undone_at: r.get(8)?,
                kept: json(r, 9)?,
                pages: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn page_owner(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT principal_id FROM notebook_page WHERE id=?", [id], |r| r.get(0))
        .optional()?)
}

fn change_owner(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT principal_id FROM notebook_change WHERE id=?", [id], |r| {
            r.get(0)
        })
        .optional()?)
}

fn renamed(value: &mut Value, ids: &HashMap<String, String>) {
    match value {
        Value::String(text) => {
            if let Some(id) = ids.get(text.as_str()) {
                id.clone_into(text);
            } else if let Some(id) = text.strip_prefix(PAGE_LINK).and_then(|page| ids.get(page)) {
                *text = format!("{PAGE_LINK}{id}");
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| renamed(item, ids)),
        Value::Object(fields) => fields.values_mut().for_each(|item| renamed(item, ids)),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

fn read(value: &Value) -> Result<Archive> {
    serde_json::from_value(value.clone()).map_err(|_| INVALID)
}

fn own_ids(db: &Connection, reader: &str, exported: &Value) -> Result<Archive> {
    let archive = read(exported)?;
    let mut ids = HashMap::new();
    let others = |owner: Option<String>| owner.is_some_and(|owner| owner != reader);
    for kept in &archive.pages {
        if others(page_owner(db, &kept.page.id)?) {
            ids.insert(kept.page.id.clone(), uuid()?);
        }
    }
    for change in &archive.changes {
        if others(change_owner(db, &change.id)?) {
            ids.insert(change.id.clone(), uuid()?);
        }
    }
    if ids.is_empty() {
        return Ok(archive);
    }
    let mut exported = exported.clone();
    renamed(&mut exported, &ids);
    read(&exported)
}

fn checked(block: &mut Block) -> Result<()> {
    check::block_id(Some(&block.id)).map_err(|_| INVALID)?;
    if !order::valid(&block.sort) {
        return Err(INVALID);
    }
    block.content = check::settled(block.content.clone()).map_err(|_| INVALID)?;
    Ok(())
}

fn check_page(kept: &mut Kept) -> Result<()> {
    let page = &mut kept.page;
    let invalid = |_| INVALID;
    check::page_id(Some(&page.id)).map_err(invalid)?;
    check::kind(Some(&page.kind)).map_err(invalid)?;
    check::layout(&page.layout).map_err(invalid)?;
    page.title = check::title(&page.title).map_err(invalid)?;
    page.deleted_at = None;
    page.chapter = chapter(&kept.blocks);
    let ids: HashSet<&str> = kept.blocks.iter().map(|block| block.id.as_str()).collect();
    let sorts: HashSet<&str> = kept.blocks.iter().map(|block| block.sort.as_str()).collect();
    let distinct = ids.len() == kept.blocks.len() && sorts.len() == kept.blocks.len();
    if !distinct || kept.blocks.len() > check::BLOCKS || page.revision < 1 {
        return Err(INVALID);
    }
    kept.blocks.iter_mut().try_for_each(checked)
}

fn check_before(before: &mut Before) -> Result<()> {
    before
        .removed
        .iter_mut()
        .chain(&mut before.changed)
        .try_for_each(checked)?;
    if before.moved.iter().all(|moved| order::valid(&moved.sort)) {
        Ok(())
    } else {
        Err(INVALID)
    }
}

pub(crate) fn restore(db: &Connection, reader: &str, exported: &Value) -> Result<Restored> {
    let mut archive = own_ids(db, reader, exported)?;
    let mut restored = Restored::default();
    let mut added: HashSet<String> = HashSet::new();
    for kept in &mut archive.pages {
        check_page(kept)?;
        let page = &kept.page;
        if model::live_page(db, reader, &page.id).is_ok() {
            restored.already_here += 1;
            continue;
        }
        db.execute(
            "DELETE FROM notebook_page WHERE id=? AND principal_id=?",
            [&page.id, reader],
        )?;
        model::save_page(db, reader, page)?;
        for block in &kept.blocks {
            model::save_block(db, &page.id, block)?;
        }
        restored.added += 1;
        added.insert(page.id.clone());
    }
    let held: i64 = db.query_row_cached(
        "SELECT count(*) FROM notebook_page WHERE principal_id=? AND deleted_at IS NULL",
        [reader],
        |r| r.get(0),
    )?;
    if held > check::PAGES {
        return Err(Error::Failure("notebook_full"));
    }
    for change in &mut archive.changes {
        restore_change(db, reader, change, &added)?;
    }
    way::restore(db, reader, &archive.way, now_millis())?;
    quiet::restore(db, reader, &archive.chapter_questions)?;
    pairs::restore(db, reader, &archive.pairs)?;
    Ok(restored)
}

fn restore_change(db: &Connection, reader: &str, change: &mut Change, added: &HashSet<String>) -> Result<()> {
    change.pages.retain(|touched| added.contains(&touched.page));
    if change.pages.is_empty() {
        return Ok(());
    }
    if change_owner(db, &change.id)?.is_none() {
        let used = record::asked_before(db, reader, &change.operation)?.is_some();
        let operation = if used { uuid()? } else { change.operation.clone() };
        db.execute(
            "INSERT INTO notebook_change(id, principal_id, operation, request, origin, summary, notice, did,
                created_at, undone_at, kept)
             VALUES(:id, :reader, :operation, :request, :origin, :summary, :notice, :did, :created_at, :undone_at,
                :kept)",
            named_params! {
                ":id": change.id,
                ":reader": reader,
                ":operation": operation,
                ":request": change.request,
                ":origin": record::origin(record::origin_of(&change.origin)),
                ":summary": change.summary,
                ":notice": change.notice,
                ":did": written(&change.did)?,
                ":created_at": change.created_at,
                ":undone_at": change.undone_at,
                ":kept": written(&change.kept)?,
            },
        )?;
    }
    for (position, touched) in (0_i64..).zip(&mut change.pages) {
        check_before(&mut touched.before)?;
        record::save_before(
            db,
            &change.id,
            position,
            &touched.page,
            touched.revision,
            &touched.before,
        )?;
    }
    Ok(())
}
