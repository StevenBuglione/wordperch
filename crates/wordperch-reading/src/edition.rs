//! A prepared edition's stored text (Kotlin `Library.manifest`, `block`, `publicationPackage` and `displaySection`):
//! its blocks, one block with its text, its publication metadata and one section's text, read as preparing stored
//! them. Nothing here opens a book's file: preparing writes an edition's rows once, in one transaction, so these
//! reads never see half an edition and still answer after the original was evicted.

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use serde_json::Value;
use wordperch_accounts::{Error, Result};
use wordperch_domain::kotlin;
use wordperch_domain::thrown::{self, Start};

/// One block of a section (`BlockDescriptor`): its ID, section, the section's place in reading order, its UTF-16
/// range and the SHA-256 of its text.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockDescriptor {
    pub id: String,
    pub href: String,
    pub spine_index: i32,
    pub start: i32,
    pub end: i32,
    pub sha256: String,
}

/// An edition's blocks in reading order (`ReadingManifest`).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub edition_id: String,
    pub source_sha256: String,
    pub text_version: String,
    pub blocks: Vec<BlockDescriptor>,
}

/// One block with its text (`TextBlock`).
#[derive(Debug, Serialize)]
pub struct TextBlock {
    pub descriptor: BlockDescriptor,
    pub text: String,
}

/// The book's own description of itself (`PublicationMetadata`), every field written.
#[derive(Debug, Serialize)]
pub struct Publication {
    pub title: Option<String>,
    pub creators: Vec<String>,
    pub languages: Vec<String>,
    pub publisher: Option<String>,
}

/// The metadata as a reader exports it (`PublicationMetadataExport`).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicationExport {
    pub format: &'static str,
    pub source_sha256: String,
    pub text_version: String,
    pub publication: Publication,
}

/// What a publication read found.
#[derive(Debug)]
pub enum Metadata {
    Found(PublicationExport),
    /// The edition has no metadata row: 204.
    None,
}

/// One section's text, for a TV (`DisplaySectionContent`).
#[derive(Debug, Serialize)]
pub struct Section {
    pub href: String,
    pub text: String,
    pub sha256: String,
}

/// JDBC's `getInt`: the low 32 bits of the stored integer.
#[expect(clippy::cast_possible_truncation, reason = "Kotlin reads the column as an Int")]
const fn int(value: i64) -> i32 {
    value as i32
}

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

/// `manifest`: the edition's blocks by section order and offset; 409 `edition_requires_prepare` when it has none.
pub fn manifest(db: &Connection, edition: &str) -> Result<Manifest> {
    let (source_sha256, text_version): (String, String) = db
        .query_row(
            "SELECT source_sha256,text_version FROM reading_edition WHERE id=?",
            [edition],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(Error::Internal("Check failed."))?;
    let blocks: Vec<BlockDescriptor> = db
        .prepare(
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

/// `block`: one block and its text, cut from its section in UTF-16 units and checked against its digest; 404
/// `book_not_found` for a block the edition doesn't have.
pub fn block(db: &Connection, edition: &str, id: &str) -> Result<TextBlock> {
    let found = db
        .query_row(
            "SELECT b.id,b.href,b.spine_index,b.start_utf16,b.end_utf16,b.sha256,r.text
             FROM reading_block b JOIN reading_resource r ON r.edition_id=b.edition_id AND r.href=b.href
             WHERE b.edition_id=? AND b.id=?",
            params![edition, id],
            |r| Ok((descriptor(r)?, r.get::<_, String>(6)?)),
        )
        .optional()?;
    let (descriptor, text) = found.ok_or(Error::Failure("book_not_found"))?;
    let units: Vec<u16> = text.encode_utf16().collect();
    // `substring` throws outside the text; half a surrogate pair at either end is written as `?`, so its digest fails.
    let range = usize::try_from(descriptor.start)
        .ok()
        .zip(usize::try_from(descriptor.end).ok())
        .filter(|&(start, end)| start <= end && end <= units.len());
    let Some((start, end)) = range else {
        let (start, end) = (descriptor.start.into(), descriptor.end.into());
        return Err(Error::Unhandled(thrown::substring(start, end, units.len())));
    };
    let text = kotlin::from_units(&units[start..end]);
    if wordperch_crypto::tokens::to_hex(&wordperch_crypto::tokens::verifier(&text)) != descriptor.sha256 {
        return Err(Error::Internal("Stored block digest mismatch."));
    }
    Ok(TextBlock { descriptor, text })
}

/// `publicationPackage`: the edition's identity with the metadata kept when it was prepared.
pub fn publication(db: &Connection, edition: &str) -> Result<Metadata> {
    let row: Option<(String, String, String)> = db
        .query_row(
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

/// The stored fields as Kotlin's plain `Json` decodes `PublicationMetadata`: every key present, none other, and the
/// last of a repeated key winning. Anything else is `None`.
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
        _ => None,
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

/// `displaySection`: one section's whole text for a TV; 404 `book_not_found` for a section the edition lacks.
pub fn section(db: &Connection, edition: &str, href: &str) -> Result<Section> {
    db.query_row(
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
        // Half a surrogate pair is written as `?`, so the digest fails; a range past the text throws.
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
    fn publication_metadata_is_read_as_kotlin_reads_it() {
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
