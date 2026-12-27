use std::collections::BTreeMap;

use rusqlite::types::Type;
use rusqlite::{Connection, OptionalExtension as _, Row, named_params, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wordperch_contract::types::{NoteAuthor, NoteBlock, NoteSource, NoteSpan};
use wordperch_core::utf16;
use wordperch_notebook_api::{PAGE_LINK, Place};
use wordperch_store::{CachedReads as _, Error, Result};

const PAGE: &str = "p.id, p.book_id, p.kind, p.author, p.title, p.title_by, p.title_places, p.title_revision, p.title_change, p.layout, p.layout_by, p.layout_change, (SELECT min((SELECT c.number FROM reading_chapter c WHERE c.edition_id=s.value->>'$.edition'
                AND c.href=s.value->>'$.href' AND c.utf16_offset<=s.value->>'$.start'
                ORDER BY c.utf16_offset DESC LIMIT 1))
              FROM notebook_block k, json_each(k.sources) s WHERE k.page_id=p.id), p.revision, p.created_at, p.updated_at, p.deleted_at, p.state_change";
pub(crate) const BLOCK: &str = "b.id, b.sort, b.kind, b.text, b.depth, b.fields, b.spans, b.sources, b.author, b.places, \
    b.revision, b.content_change, b.order_change";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Page {
    pub(crate) id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) book: Option<String>,
    pub(crate) kind: String,
    pub(crate) author: NoteAuthor,
    pub(crate) title: String,
    pub(crate) title_by: NoteAuthor,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) title_places: Vec<Place>,
    pub(crate) title_revision: i64,
    pub(crate) title_change: String,
    pub(crate) layout: String,
    pub(crate) layout_by: NoteAuthor,
    pub(crate) layout_change: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chapter: Option<i64>,
    pub(crate) revision: i64,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) deleted_at: Option<i64>,
    pub(crate) state_change: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Block {
    pub(crate) id: String,
    pub(crate) sort: String,
    #[serde(flatten)]
    pub(crate) content: Content,
    pub(crate) revision: i64,
    pub(crate) content_change: String,
    pub(crate) order_change: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Content {
    pub(crate) kind: String,
    pub(crate) text: String,
    #[serde(default)]
    pub(crate) depth: i64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) fields: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) spans: Vec<NoteSpan>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) sources: Vec<NoteSource>,
    pub(crate) author: NoteAuthor,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) places: Vec<Place>,
}

impl Content {
    pub(crate) fn chapter(&self) -> Option<i64> {
        self.sources.iter().filter_map(|source| source.chapter).min()
    }

    fn links(&self) -> Vec<&str> {
        let named = ["link", "character"]
            .contains(&self.kind.as_str())
            .then(|| self.fields.get("id").and_then(Value::as_str))
            .flatten();
        let mut found: Vec<&str> = named.into_iter().collect();
        found.extend(self.spans.iter().filter_map(linked));
        found.sort_unstable();
        found.dedup();
        found
    }
}

pub(crate) fn linked(span: &NoteSpan) -> Option<&str> {
    let marks = span.marks.as_ref()?;
    marks.get("href")?.as_str()?.strip_prefix(PAGE_LINK)
}

impl Block {
    pub(crate) fn wire(&self) -> NoteBlock {
        let content = &self.content;
        NoteBlock {
            id: self.id.clone(),
            kind: content.kind.clone(),
            text: content.text.clone(),
            depth: Some(content.depth).filter(|depth| *depth > 0),
            fields: Some(content.fields.clone()).filter(|fields| !fields.is_empty()),
            spans: Some(content.spans.clone()).filter(|spans| !spans.is_empty()),
            sources: Some(content.sources.clone()).filter(|sources| !sources.is_empty()),
            author: content.author,
            revision: self.revision,
        }
    }
}

pub(crate) const fn author(author: NoteAuthor) -> &'static str {
    match author {
        NoteAuthor::Reader => "reader",
        NoteAuthor::Agent => "agent",
    }
}

pub(crate) fn author_of(name: &str) -> NoteAuthor {
    if name == "reader" {
        NoteAuthor::Reader
    } else {
        NoteAuthor::Agent
    }
}

fn unreadable(at: usize, error: serde_json::Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(at, Type::Text, Box::new(error))
}

pub(crate) fn json<T: DeserializeOwned + Default>(r: &Row<'_>, at: usize) -> rusqlite::Result<T> {
    r.get::<_, Option<String>>(at)?.map_or_else(
        || Ok(T::default()),
        |text| serde_json::from_str(&text).map_err(|error| unreadable(at, error)),
    )
}

pub(crate) fn written<T: Serialize + ?Sized>(value: &T) -> Result<String> {
    serde_json::to_string(value).map_err(|_| Error::Internal("a notebook page could not be written"))
}

fn filled<T: Serialize + ?Sized>(value: &T, empty: bool) -> Result<Option<String>> {
    (!empty).then(|| written(value)).transpose()
}

fn page_row(r: &Row<'_>) -> rusqlite::Result<Page> {
    Ok(Page {
        id: r.get(0)?,
        book: r.get(1)?,
        kind: r.get(2)?,
        author: author_of(&r.get::<_, String>(3)?),
        title: r.get(4)?,
        title_by: author_of(&r.get::<_, String>(5)?),
        title_places: json(r, 6)?,
        title_revision: r.get(7)?,
        title_change: r.get(8)?,
        layout: r.get(9)?,
        layout_by: author_of(&r.get::<_, String>(10)?),
        layout_change: r.get(11)?,
        chapter: r.get(12)?,
        revision: r.get(13)?,
        created_at: r.get(14)?,
        updated_at: r.get(15)?,
        deleted_at: r.get(16)?,
        state_change: r.get(17)?,
    })
}

pub(crate) fn block_row(r: &Row<'_>) -> rusqlite::Result<Block> {
    Ok(Block {
        id: r.get(0)?,
        sort: r.get(1)?,
        content: Content {
            kind: r.get(2)?,
            text: r.get(3)?,
            depth: r.get(4)?,
            fields: json(r, 5)?,
            spans: json(r, 6)?,
            sources: json(r, 7)?,
            author: author_of(&r.get::<_, String>(8)?),
            places: json(r, 9)?,
        },
        revision: r.get(10)?,
        content_change: r.get(11)?,
        order_change: r.get(12)?,
    })
}

pub(crate) fn kept_page(db: &Connection, reader: &str, id: &str) -> Result<Option<Page>> {
    Ok(db
        .query_row_cached(
            &format!("SELECT {PAGE} FROM notebook_page p WHERE p.id=? AND p.principal_id=?"),
            [id, reader],
            page_row,
        )
        .optional()?)
}

pub(crate) fn live_page(db: &Connection, reader: &str, id: &str) -> Result<Page> {
    kept_page(db, reader, id)?
        .filter(|page| page.deleted_at.is_none())
        .ok_or(Error::Failure("notebook_page_not_found"))
}

pub(crate) fn all_pages(db: &Connection, reader: &str) -> Result<Vec<Page>> {
    Ok(db
        .prepare_cached(&format!(
            "SELECT {PAGE} FROM notebook_page p WHERE p.principal_id=? AND p.deleted_at IS NULL
             ORDER BY p.updated_at DESC, p.id DESC"
        ))?
        .query_map([reader], page_row)?
        .collect::<rusqlite::Result<_>>()?)
}

fn numbered(db: &Connection, mut blocks: Vec<Block>) -> Result<Vec<Block>> {
    for block in &mut blocks {
        crate::printed::content(db, &mut block.content)?;
    }
    Ok(blocks)
}

pub(crate) fn blocks(db: &Connection, page: &str) -> Result<Vec<Block>> {
    let blocks = db
        .prepare_cached(&format!(
            "SELECT {BLOCK} FROM notebook_block b WHERE b.page_id=? ORDER BY b.sort, b.id"
        ))?
        .query_map([page], block_row)?
        .collect::<rusqlite::Result<_>>()?;
    numbered(db, blocks)
}

pub(crate) fn touched_blocks(db: &Connection, page: &str, change: &str) -> Result<Vec<Block>> {
    let blocks = db
        .prepare_cached(&format!(
            "SELECT {BLOCK} FROM notebook_block b WHERE b.page_id=?1 AND (b.content_change=?2 OR b.order_change=?2)
             ORDER BY b.sort, b.id"
        ))?
        .query_map([page, change], block_row)?
        .collect::<rusqlite::Result<_>>()?;
    numbered(db, blocks)
}

pub(crate) fn save_page(db: &Connection, reader: &str, page: &Page) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO notebook_page(id, principal_id, book_id, kind, author, title, title_by, title_places,
            title_revision, title_change, layout, layout_by, layout_change, chapter, revision, created_at, updated_at,
            deleted_at, state_change)
         VALUES(:id, :reader, :book, :kind, :author, :title, :title_by, :title_places, :title_revision, :title_change,
            :layout, :layout_by, :layout_change, :chapter, :revision, :created_at, :updated_at, :deleted_at,
            :state_change)
         ON CONFLICT(id) DO UPDATE SET kind=excluded.kind, title=excluded.title, title_by=excluded.title_by,
            title_places=excluded.title_places, title_revision=excluded.title_revision,
            title_change=excluded.title_change, layout=excluded.layout, layout_by=excluded.layout_by,
            layout_change=excluded.layout_change, chapter=excluded.chapter, revision=excluded.revision,
            updated_at=excluded.updated_at, deleted_at=excluded.deleted_at, state_change=excluded.state_change
         WHERE principal_id=excluded.principal_id",
    )?
    .execute(named_params! {
        ":id": page.id,
        ":reader": reader,
        ":book": page.book,
        ":kind": page.kind,
        ":author": author(page.author),
        ":title": page.title,
        ":title_by": author(page.title_by),
        ":title_places": filled(&page.title_places, page.title_places.is_empty())?,
        ":title_revision": page.title_revision,
        ":title_change": page.title_change,
        ":layout": page.layout,
        ":layout_by": author(page.layout_by),
        ":layout_change": page.layout_change,
        ":chapter": page.chapter,
        ":revision": page.revision,
        ":created_at": page.created_at,
        ":updated_at": page.updated_at,
        ":deleted_at": page.deleted_at,
        ":state_change": page.state_change,
    })?;
    Ok(())
}

pub(crate) fn save_block(db: &Connection, page: &str, block: &Block) -> Result<()> {
    let content = &block.content;
    db.prepare_cached(
        "INSERT INTO notebook_block(page_id, id, sort, kind, text, depth, fields, spans, sources, author, places,
            revision, content_change, order_change)
         VALUES(:page, :id, :sort, :kind, :text, :depth, :fields, :spans, :sources, :author, :places, :revision,
            :content_change, :order_change)
         ON CONFLICT(page_id, id) DO UPDATE SET sort=excluded.sort, kind=excluded.kind, text=excluded.text,
            depth=excluded.depth, fields=excluded.fields, spans=excluded.spans, sources=excluded.sources,
            author=excluded.author, places=excluded.places, revision=excluded.revision,
            content_change=excluded.content_change, order_change=excluded.order_change",
    )?
    .execute(named_params! {
        ":page": page,
        ":id": block.id,
        ":sort": block.sort,
        ":kind": content.kind,
        ":text": content.text,
        ":depth": content.depth,
        ":fields": filled(&content.fields, content.fields.is_empty())?,
        ":spans": filled(&content.spans, content.spans.is_empty())?,
        ":sources": filled(&content.sources, content.sources.is_empty())?,
        ":author": author(content.author),
        ":places": filled(&content.places, content.places.is_empty())?,
        ":revision": block.revision,
        ":content_change": block.content_change,
        ":order_change": block.order_change,
    })?;
    save_links(db, page, block)
}

fn save_links(db: &Connection, page: &str, block: &Block) -> Result<()> {
    db.prepare_cached("DELETE FROM notebook_link WHERE page_id=? AND block_id=?")?
        .execute([page, &block.id])?;
    db.prepare_cached("DELETE FROM notebook_source WHERE page_id=? AND block_id=?")?
        .execute([page, &block.id])?;
    for target in block.content.links().into_iter().filter(|target| *target != page) {
        db.prepare_cached("INSERT INTO notebook_link(page_id, block_id, target_id) VALUES(?,?,?)")?
            .execute([page, &block.id, target])?;
    }
    for (position, source) in (0_i64..).zip(&block.content.sources) {
        db.prepare_cached(
            "INSERT INTO notebook_source(page_id, block_id, position, kind, source_id, chapter) VALUES(?,?,?,?,?,?)",
        )?
        .execute(params![
            page,
            block.id,
            position,
            source.kind,
            source.id,
            source.chapter
        ])?;
    }
    Ok(())
}

pub(crate) fn remove_block(db: &Connection, page: &str, block: &str) -> Result<()> {
    db.prepare_cached("DELETE FROM notebook_block WHERE page_id=? AND id=?")?
        .execute([page, block])?;
    Ok(())
}

pub(crate) fn clip(text: &str, most: usize) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    utf16::take(&words, most).into_owned()
}
