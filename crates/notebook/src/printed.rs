use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::{Value, json};
use wordperch_contract::types::NoteSource;
use wordperch_store::{CachedReads as _, Result};

use crate::model::Content;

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
