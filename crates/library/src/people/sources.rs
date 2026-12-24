use rusqlite::{Connection, params};
use wordperch_content::naming::isbn13;
use wordperch_library_api::people::{
    Person, Picture, SourceCredit, SourcePortrait, SourceSaid, SourceText, Writer, WriterBook,
};

use super::translations;

const READ_LATELY_SECONDS: i64 = 90 * 24 * 60 * 60;
const MOST_BOOKS: usize = 20;
const FIELDS: [&str; 3] = ["biography", "years", "sort_name"];

const OPEN_BOOK: &str =
    "NOT EXISTS (SELECT 1 FROM library_copy c JOIN ai_private_book p ON p.book_id=c.work_id WHERE c.id=b.copy_id)
    AND NOT EXISTS (SELECT 1 FROM library_member m WHERE m.connection_id=b.connection_id AND m.enabled=0)";

fn origin(source: &str) -> String {
    format!("source:{source}")
}

pub fn writers(db: &Connection, now: i64) -> rusqlite::Result<Vec<Writer>> {
    db.prepare_cached(&format!(
        "WITH lately(work) AS (
            SELECT DISTINCT coalesce(a.work_id, e.series_id) FROM reading_checkpoint r
                JOIN reading_edition e ON e.id=r.edition_id LEFT JOIN work_alias a ON a.alias=e.series_id
            WHERE r.saved_at > ?1
         ), written AS (
            SELECT w.connection_id, w.person_id, min(w.name) AS name, count(*) AS books,
                max(EXISTS (SELECT 1 FROM library_copy c JOIN lately ON lately.work=c.work_id WHERE c.id=b.copy_id)) AS lately
            FROM catalog_writer w JOIN catalog_book b ON b.connection_id=w.connection_id
                AND b.upstream_series=w.upstream_series AND b.upstream_chapter=w.upstream_chapter
            WHERE {OPEN_BOOK} GROUP BY w.connection_id, w.person_id
         )
         SELECT connection_id, person_id, name, EXISTS (SELECT 1 FROM person_detail d
                WHERE d.connection_id=written.connection_id AND d.person_id=written.person_id AND d.field='portrait'
                    AND d.origin IN ('admin', 'library') AND d.outcome<>'nothing')
         FROM written ORDER BY lately DESC, books DESC, name, connection_id, person_id"
    ))?
    .query_map([now - READ_LATELY_SECONDS], |r| {
        Ok(Writer {
            connection: r.get(0)?,
            id: r.get(1)?,
            name: r.get(2)?,
            pictured: r.get(3)?,
        })
    })?
    .collect()
}

pub fn writer_books(db: &Connection, person: Person<'_>) -> rusqlite::Result<Vec<WriterBook>> {
    let mut books: Vec<WriterBook> = db
        .prepare_cached(&format!(
            "SELECT DISTINCT b.title, b.isbn FROM catalog_writer w JOIN catalog_book b ON b.connection_id=w.connection_id
                AND b.upstream_series=w.upstream_series AND b.upstream_chapter=w.upstream_chapter
             WHERE w.connection_id=? AND w.person_id=? AND {OPEN_BOOK} ORDER BY b.title, b.isbn"
        ))?
        .query_map([person.connection, person.id], |r| {
            Ok(WriterBook {
                title: r.get(0)?,
                isbn: isbn13(r.get::<_, Option<String>>(1)?.as_deref()),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    books.sort_by_key(|book| book.isbn.is_none());
    books.truncate(MOST_BOOKS);
    Ok(books)
}

fn say(
    db: &Connection,
    person: Person<'_>,
    (field, place): (&str, i64),
    said: &SourceSaid,
    texts: &[SourceText],
    now: i64,
) -> rusqlite::Result<()> {
    let (text, others) = texts.split_first().unzip();
    let credit = text.map_or(&said.credit, |text| &text.credit);
    let years = field == "years";
    db.prepare_cached(
        "INSERT INTO person_detail(connection_id, person_id, field, origin, outcome, text, language, born, died,
            source_name, link, licence, licence_link, creator, checked_at, place, translations)
         VALUES(?,?,?,?,'value',?,?,?,?,?,?,?,?,?,?,?,?)
         ON CONFLICT DO UPDATE SET outcome='value', text=excluded.text, language=excluded.language, born=excluded.born,
            died=excluded.died, source_name=excluded.source_name, link=excluded.link, licence=excluded.licence,
            licence_link=excluded.licence_link, creator=excluded.creator, checked_at=excluded.checked_at,
            place=excluded.place, translations=excluded.translations
            WHERE (outcome, text, language, born, died, source_name, link, licence, licence_link, creator, place,
                translations) IS NOT
                ('value', excluded.text, excluded.language, excluded.born, excluded.died, excluded.source_name,
                    excluded.link, excluded.licence, excluded.licence_link, excluded.creator, excluded.place,
                    excluded.translations)",
    )?
    .execute(params![
        person.connection,
        person.id,
        field,
        origin(&said.source),
        text.map(|text| &text.text),
        text.and_then(|text| text.language.as_ref()),
        said.born.filter(|_| years),
        said.died.filter(|_| years),
        credit.name,
        credit.link,
        credit.licence,
        credit.licence_link,
        credit.creator,
        now,
        place,
        others.and_then(translations::write)
    ])?;
    Ok(())
}

pub fn sources_said(db: &Connection, person: Person<'_>, said: &[SourceSaid], now: i64) -> rusqlite::Result<()> {
    let mut kept: Vec<(String, String)> = Vec::new();
    for (place, one) in (0_i64..).zip(said) {
        let sorted = one.sort_name.as_ref().map(|name| SourceText {
            text: name.clone(),
            language: None,
            credit: one.credit.clone(),
        });
        let years = one.born.is_some() || one.died.is_some();
        let texts = [one.biographies.as_slice(), &[], sorted.as_slice()];
        for (field, texts) in FIELDS.iter().zip(texts) {
            if !texts.is_empty() || (*field == "years" && years) {
                say(db, person, (field, place), one, texts, now)?;
                kept.push(((*field).to_owned(), origin(&one.source)));
            }
        }
        if one.pictured {
            kept.push(("portrait".to_owned(), origin(&one.source)));
            db.prepare_cached(
                "UPDATE person_detail SET place=?1 WHERE connection_id=?2 AND person_id=?3 AND field='portrait'
                    AND origin=?4 AND place<>?1",
            )?
            .execute(params![place, person.connection, person.id, origin(&one.source)])?;
        }
    }
    let had: Vec<(String, String)> = db
        .prepare_cached(
            "SELECT field, origin FROM person_detail
             WHERE connection_id=? AND person_id=? AND origin NOT IN ('admin', 'library')",
        )?
        .query_map([person.connection, person.id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (field, origin) in had.iter().filter(|one| !kept.contains(one)) {
        forget(db, person, field, origin)?;
    }
    Ok(())
}

fn forget(db: &Connection, person: Person<'_>, field: &str, origin: &str) -> rusqlite::Result<()> {
    db.prepare_cached("DELETE FROM person_detail WHERE connection_id=? AND person_id=? AND field=? AND origin=?")?
        .execute([person.connection, person.id, field, origin])?;
    Ok(())
}

pub fn forget_source_portrait(db: &Connection, person: Person<'_>, source: &str) -> rusqlite::Result<()> {
    forget(db, person, "portrait", &origin(source))
}

pub fn keep_source_portrait(
    db: &Connection,
    person: Person<'_>,
    source: &str,
    credit: &SourceCredit,
    picture: &Picture,
    now: i64,
) -> rusqlite::Result<()> {
    db.prepare_cached(
        "INSERT OR REPLACE INTO person_detail(connection_id, person_id, field, origin, outcome, version, width, height,
            source_name, link, licence, licence_link, creator, checked_at)
         VALUES(?,?,'portrait',?,'value',?,?,?,?,?,?,?,?,?)",
    )?
    .execute(params![
        person.connection,
        person.id,
        origin(source),
        picture.version,
        picture.width,
        picture.height,
        credit.name,
        credit.link,
        credit.licence,
        credit.licence_link,
        credit.creator,
        now
    ])?;
    Ok(())
}

pub fn source_values(db: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    db.prepare_cached(
        "SELECT DISTINCT connection_id, person_id FROM person_detail WHERE origin GLOB 'source:*'
         ORDER BY connection_id, person_id",
    )?
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
    .collect()
}

pub fn source_portraits(db: &Connection) -> rusqlite::Result<Vec<SourcePortrait>> {
    db.prepare_cached(
        "SELECT connection_id, person_id, substr(origin, length('source:')+1), version FROM person_detail
         WHERE field='portrait' AND origin GLOB 'source:*' AND version IS NOT NULL",
    )?
    .query_map([], |r| {
        Ok(SourcePortrait {
            connection: r.get(0)?,
            person: r.get(1)?,
            source: r.get(2)?,
            version: r.get(3)?,
        })
    })?
    .collect()
}
