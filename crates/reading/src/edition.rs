mod service;

use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::Value;
use wordperch_core::thrown::{self, Start};
use wordperch_core::utf16;
pub use wordperch_reading_api::edition::{
    BlockDescriptor, Manifest, Metadata, Publication, PublicationExport, Section, TextBlock,
};
use wordperch_store::CachedReads as _;
use wordperch_store::{Error, Result};

use crate::archive::int;

fn descriptor(row: &rusqlite::Row<'_>) -> rusqlite::Result<BlockDescriptor> {
    Ok(BlockDescriptor {
        id: row.get(0)?,
        href: row.get(1)?,
        spine_index: int(row.get(2)?),
        start: int(row.get(3)?),
        end: int(row.get(4)?),
        sha256: row.get(5)?,
    })
}

pub fn manifest(db: &Connection, edition: &str) -> Result<Manifest> {
    let (source_sha256, text_version): (String, String) = db
        .query_row_cached(
            "SELECT source_sha256,text_version FROM reading_edition WHERE id=?",
            [edition],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(Error::Internal("Check failed."))?;
    let blocks: Vec<BlockDescriptor> = db
        .prepare_cached(
            "SELECT id,href,spine_index,start_utf16,end_utf16,sha256 FROM reading_block
             WHERE edition_id=? ORDER BY spine_index,start_utf16",
        )?
        .query_map([edition], descriptor)?
        .collect::<rusqlite::Result<_>>()?;
    if blocks.is_empty() {
        return Err(Error::Failure("edition_requires_prepare"));
    }
    Ok(Manifest {
        edition_id: edition.to_owned(),
        source_sha256,
        text_version,
        blocks,
    })
}

pub fn block(db: &Connection, edition: &str, id: &str) -> Result<TextBlock> {
    let found = db
        .query_row_cached(
            "SELECT b.id,b.href,b.spine_index,b.start_utf16,b.end_utf16,b.sha256,r.text
             FROM reading_block b JOIN reading_resource r ON r.edition_id=b.edition_id AND r.href=b.href
             WHERE b.edition_id=? AND b.id=?",
            params![edition, id],
            |r| Ok((descriptor(r)?, r.get::<_, String>(6)?)),
        )
        .optional()?;
    let (descriptor, text) = found.ok_or(Error::Failure("book_not_found"))?;
    let units: Vec<u16> = text.encode_utf16().collect();
    let block = usize::try_from(descriptor.start)
        .ok()
        .zip(usize::try_from(descriptor.end).ok())
        .and_then(|(start, end)| units.get(start..end));
    let Some(block) = block else {
        let (start, end) = (descriptor.start.into(), descriptor.end.into());
        return Err(Error::Unhandled(thrown::substring(start, end, units.len())));
    };
    let text = utf16::from_units(block);
    if wordperch_crypto::tokens::to_hex(&wordperch_crypto::tokens::verifier(&text)) != descriptor.sha256 {
        return Err(Error::Internal("Stored block digest mismatch."));
    }
    Ok(TextBlock { descriptor, text })
}

pub fn publication(db: &Connection, edition: &str) -> Result<Metadata> {
    let row: Option<(String, String, String)> = db
        .query_row_cached(
            "SELECT e.source_sha256,e.text_version,m.fields FROM reading_edition e
             JOIN edition_metadata m ON m.edition_id=e.id WHERE e.id=?",
            [edition],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let Some((source_sha256, text_version, fields)) = row else {
        return Ok(Metadata::None);
    };
    Ok(match read_publication(&fields) {
        Some(publication) => Metadata::Found(PublicationExport {
            format: "wordperch-publication-v1",
            source_sha256,
            text_version,
            publication,
        }),
        None => return Err(Error::Unhandled(thrown::unreadable_json(&fields, Start::Object))),
    })
}

fn read_publication(fields: &str) -> Option<Publication> {
    let Value::Object(map) = serde_json::from_str::<Value>(fields).ok()? else {
        return None;
    };
    if map.len() != 4 {
        return None;
    }
    let text = |key: &str| match map.get(key)? {
        Value::Null => Some(None),
        Value::String(s) => Some(Some(s.clone())),
        Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => None,
    };
    let list = |key: &str| -> Option<Vec<String>> {
        map.get(key)?
            .as_array()?
            .iter()
            .map(|v| v.as_str().map(str::to_owned))
            .collect()
    };
    Some(Publication {
        title: text("title")?,
        creators: list("creators")?,
        languages: list("languages")?,
        publisher: text("publisher")?,
    })
}

pub fn section(db: &Connection, edition: &str, href: &str) -> Result<Section> {
    db.query_row_cached(
        "SELECT text, sha256 FROM reading_resource WHERE edition_id=? AND href=?",
        params![edition, href],
        |r| {
            Ok(Section {
                href: href.to_owned(),
                text: r.get(0)?,
                sha256: r.get(1)?,
            })
        },
    )
    .optional()?
    .ok_or(Error::Failure("book_not_found"))
}

pub fn source(db: &Connection, edition: &str) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row_cached(
            "SELECT source_sha256, text_version FROM reading_edition WHERE id=?",
            [edition],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

pub fn series(db: &Connection, edition: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached("SELECT series_id FROM reading_edition WHERE id=?", [edition], |r| {
            r.get(0)
        })
        .optional()?)
}

pub fn series_with(db: &Connection, digest: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT DISTINCT series_id FROM reading_edition WHERE source_sha256=? ORDER BY series_id")?
        .query_map([digest], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn series_digests(db: &Connection, series: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached("SELECT DISTINCT source_sha256 FROM reading_edition WHERE series_id=?")?
        .query_map([series], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn fields(db: &Connection, edition: &str) -> Result<Option<String>> {
    Ok(db
        .query_row_cached(
            "SELECT fields FROM edition_metadata WHERE edition_id=?",
            [edition],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn resource_lengths(db: &Connection, edition: &str) -> Result<Vec<(String, i32)>> {
    Ok(db
        .prepare_cached("SELECT href, LENGTH(text) FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| Ok((r.get(0)?, r.get::<_, Option<i32>>(1)?.unwrap_or(0))))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn resource_beginnings(db: &Connection, edition: &str) -> Result<Vec<(String, String)>> {
    Ok(db
        .prepare_cached("SELECT href, substr(text, 1, 400) FROM reading_resource WHERE edition_id=? ORDER BY rowid")?
        .query_map([edition], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?)
}

pub fn resource(db: &Connection, edition: &str, href: &str) -> Result<Option<(String, String)>> {
    Ok(db
        .query_row_cached(
            "SELECT text, sha256 FROM reading_resource WHERE edition_id=? AND href=?",
            [edition, href],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE reading_edition(id TEXT, series_id TEXT, source_sha256 TEXT, text_version TEXT);
             CREATE TABLE reading_resource(edition_id TEXT, href TEXT, text TEXT, sha256 TEXT);
             CREATE TABLE reading_block(edition_id TEXT, id TEXT, href TEXT, spine_index INTEGER, start_utf16 INTEGER,
                 end_utf16 INTEGER, sha256 TEXT);
             CREATE TABLE edition_metadata(edition_id TEXT, fields TEXT);
             INSERT INTO reading_edition VALUES('e','b','abc','wp-epub-text-1');
             INSERT INTO reading_resource VALUES('e','c1.xhtml','A 😀 lantern','x');",
        )
        .unwrap();
        db
    }

    fn sha(text: &str) -> String {
        wordperch_crypto::tokens::to_hex(&wordperch_crypto::tokens::verifier(text))
    }

    #[test]
    fn a_block_is_cut_in_utf16_units_and_checked() {
        let db = db();
        let digest = sha("😀 lantern");
        db.execute(
            "INSERT INTO reading_block VALUES('e','b1','c1.xhtml',0,2,12,?), ('e','b2','c1.xhtml',0,3,12,?),
                 ('e','b3','c1.xhtml',0,0,1,'wrong'),
                 ('e','b4','c1.xhtml',0,5,20,'x')",
            [&digest, &digest],
        )
        .unwrap();
        assert_eq!(block(&db, "e", "b1").unwrap().text, "😀 lantern");
        assert!(matches!(
            block(&db, "e", "b2"),
            Err(Error::Internal("Stored block digest mismatch."))
        ));
        assert!(matches!(
            block(&db, "e", "b4"),
            Err(Error::Unhandled(m)) if m == "begin 5, end 20, length 12"
        ));
        assert!(matches!(
            block(&db, "e", "b3"),
            Err(Error::Internal("Stored block digest mismatch."))
        ));
        assert!(matches!(block(&db, "e", "b9"), Err(Error::Failure("book_not_found"))));
    }

    #[test]
    fn a_manifest_needs_blocks() {
        let db = db();
        assert!(matches!(
            manifest(&db, "e"),
            Err(Error::Failure("edition_requires_prepare"))
        ));
        db.execute(
            "INSERT INTO reading_block VALUES('e','b2','c1.xhtml',0,5,9,'y'), ('e','b1','c1.xhtml',0,0,5,'x')",
            [],
        )
        .unwrap();
        let found = manifest(&db, "e").unwrap();
        assert_eq!(
            found.blocks.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
            ["b1", "b2"]
        );
    }

    #[test]
    fn publication_metadata_is_read_strictly() {
        let read = |fields: &str| read_publication(fields).map(|p| serde_json::to_string(&p).unwrap_or_default());
        assert_eq!(
            read(r#"{"publisher":null,"title":"T","creators":["A"],"languages":[]}"#).as_deref(),
            Some(r#"{"title":"T","creators":["A"],"languages":[],"publisher":null}"#)
        );
        assert_eq!(read(r#"{"title":"T","creators":["A"],"languages":[]}"#), None);
        assert_eq!(
            read(r#"{"title":"T","creators":["A"],"languages":[],"publisher":null,"x":1}"#),
            None
        );
        assert_eq!(
            read(r#"{"title":1,"creators":[],"languages":[],"publisher":null}"#),
            None
        );
        assert_eq!(
            read(r#"{"title":null,"creators":[null],"languages":[],"publisher":null}"#),
            None
        );
        let db = db();
        assert!(matches!(publication(&db, "e"), Ok(Metadata::None)));
    }
}
