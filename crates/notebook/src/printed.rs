use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::{Value, json};
use wordperch_contract::types::{NoteBlockChapter, NoteSource};
use wordperch_store::{CachedReads as _, Result};

use crate::model::{Block, Content};

const CHAPTER: &str = "chapter";
const ANSWERED: &str = "answered";

pub(crate) const OF_PAGE: &str =
    "(SELECT min((SELECT c.number FROM reading_chapter c WHERE c.edition_id=s.value->>'$.edition'
                AND c.href=s.value->>'$.href' AND c.utf16_offset<=s.value->>'$.start'
                ORDER BY c.utf16_offset DESC LIMIT 1))
              FROM notebook_block k, json_each(k.sources) s WHERE k.page_id=p.id)";
pub(crate) const OF_BLOCK: &str =
    "(SELECT min((SELECT c.number FROM reading_chapter c WHERE c.edition_id=s.value->>'$.edition'
                AND c.href=s.value->>'$.href' AND c.utf16_offset<=s.value->>'$.start'
                ORDER BY c.utf16_offset DESC LIMIT 1))
              FROM notebook_block k, json_each(k.sources) s WHERE k.page_id=b.page_id AND k.id=b.id)";

pub(crate) const TITLE_OF_PAGE: &str =
    "(SELECT c.title FROM notebook_block k, json_each(k.sources) s JOIN reading_chapter c
        ON c.edition_id=s.value->>'$.edition' AND c.href=s.value->>'$.href' AND c.utf16_offset=
            (SELECT max(o.utf16_offset) FROM reading_chapter o WHERE o.edition_id=c.edition_id AND o.href=c.href
                AND o.utf16_offset<=s.value->>'$.start')
        WHERE k.page_id=p.id
        ORDER BY c.number IS NULL, c.number, c.title IS NULL, k.sort, k.id, s.key LIMIT 1)";
pub(crate) const TITLE_OF_BLOCK: &str =
    "(SELECT c.title FROM notebook_block k, json_each(k.sources) s JOIN reading_chapter c
        ON c.edition_id=s.value->>'$.edition' AND c.href=s.value->>'$.href' AND c.utf16_offset=
            (SELECT max(o.utf16_offset) FROM reading_chapter o WHERE o.edition_id=c.edition_id AND o.href=c.href
                AND o.utf16_offset<=s.value->>'$.start')
        WHERE k.page_id=b.page_id AND k.id=b.id
        ORDER BY c.number IS NULL, c.number, c.title IS NULL, k.sort, k.id, s.key LIMIT 1)";

type Called = (Option<i64>, Option<String>);

pub(crate) fn chapter(db: &Connection, edition: &str, href: &str, start: i64) -> Result<Called> {
    let found = db
        .query_row_cached(
            "SELECT number, title FROM reading_chapter WHERE edition_id=? AND href=? AND utf16_offset<=?
             ORDER BY utf16_offset DESC LIMIT 1",
            params![edition, href, start],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    Ok(found.unwrap_or_default())
}

fn called(db: &Connection, sources: &[NoteSource]) -> Result<Vec<Called>> {
    let placed = sources
        .iter()
        .filter_map(|source| Some((source.edition.as_ref()?, source.href.as_ref()?, source.start?)));
    placed
        .map(|(edition, href, start)| chapter(db, edition, href, start))
        .collect()
}

pub(crate) fn title<'a>(db: &Connection, blocks: impl Iterator<Item = &'a Content>) -> Result<Option<String>> {
    let mut found = Vec::new();
    for block in blocks {
        found.extend(called(db, &block.sources)?);
    }
    let first = found
        .into_iter()
        .min_by_key(|(number, title)| (number.is_none(), *number, title.is_none()));
    Ok(first.and_then(|(_, title)| title))
}

pub(crate) fn titles(db: &Connection, blocks: &[Block]) -> Result<Vec<NoteBlockChapter>> {
    let mut titles = Vec::new();
    for block in blocks {
        let found = called(db, &block.content.sources)?.into_iter();
        let newest = found.rev().max_by_key(|(number, title)| (*number, title.is_some()));
        if let Some(title) = newest.and_then(|(_, title)| title) {
            titles.push(NoteBlockChapter {
                block: block.id.clone(),
                title,
            });
        }
    }
    Ok(titles)
}

pub(crate) fn number(db: &Connection, edition: &str, href: &str, start: i64) -> Result<Option<i64>> {
    let number = db
        .query_row_cached(
            "SELECT number FROM reading_chapter WHERE edition_id=? AND href=? AND utf16_offset<=?
             ORDER BY utf16_offset DESC LIMIT 1",
            params![edition, href, start],
            |r| r.get(0),
        )
        .optional()?;
    Ok(number.flatten())
}

fn at(db: &Connection, source: &NoteSource) -> Result<Option<i64>> {
    let (Some(edition), Some(href), Some(start)) = (&source.edition, &source.href, source.start) else {
        return Ok(None);
    };
    number(db, edition, href, start)
}

pub(crate) fn sources(db: &Connection, sources: &mut [NoteSource]) -> Result<()> {
    for source in sources {
        source.chapter = at(db, source)?;
    }
    Ok(())
}

fn newest(sources: &[NoteSource]) -> Option<i64> {
    sources.iter().filter_map(|source| source.chapter).max()
}

fn put(fields: &mut BTreeMap<String, Value>, chapter: Option<i64>) {
    if !fields.get(CHAPTER).is_some_and(Value::is_number) {
        return;
    }
    match chapter {
        Some(chapter) => fields.insert(CHAPTER.to_owned(), json!(chapter)),
        None => fields.remove(CHAPTER),
    };
}

fn answered(db: &Connection, answered: &mut Value) -> Result<()> {
    let Some(given) = answered.get("sources").cloned() else {
        return Ok(());
    };
    let Ok(mut found) = serde_json::from_value::<Vec<NoteSource>>(given) else {
        return Ok(());
    };
    sources(db, &mut found)?;
    if let Some(answered) = answered.as_object_mut() {
        answered.insert(CHAPTER.to_owned(), json!(newest(&found)));
        answered.insert("sources".to_owned(), json!(found));
    }
    Ok(())
}

pub(crate) fn content(db: &Connection, content: &mut Content) -> Result<()> {
    sources(db, &mut content.sources)?;
    put(&mut content.fields, newest(&content.sources));
    content
        .fields
        .get_mut(ANSWERED)
        .map_or(Ok(()), |given| answered(db, given))
}
