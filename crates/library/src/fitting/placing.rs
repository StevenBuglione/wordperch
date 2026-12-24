use std::collections::{BTreeMap, HashMap};

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wordperch_library_api::catalog::query::{View, resolve, scoped};
use wordperch_library_api::fitting::{
    About, Candidate, Copy, Fit, Joined, Known, Placed, Placement, Placing, Question, Refused, Renamed, Shelf,
    ShelfBook, ShelfSeries,
};
use wordperch_store::{Error, Result, Sqlite};

use crate::catalog::query::{JOINED, view_visible};
use crate::{Library, works};

const UNREADABLE: Error = Error::Internal("a placement could not be read");
const PLACED: &str = "LEFT JOIN copy_series p ON p.copy_id=b.copy_id
    LEFT JOIN catalog_series t ON t.connection_id=p.connection_id AND t.upstream_id=p.upstream_series";

impl Placing<Sqlite> for Library {
    #[inline]
    fn shelf(db: &Connection, view: &View, copy: Copy<'_>) -> Result<Shelf> {
        shelf(db, view, copy)
    }
    #[inline]
    fn refused(db: &Connection, copy: &str) -> Result<Refused> {
        refused(db, copy)
    }
    #[inline]
    fn placed(db: &Connection, copy: &str) -> Result<Option<Placed>> {
        placed(db, copy)
    }
    #[inline]
    fn place(db: &Connection, copy: Copy<'_>, fit: &Fit) -> Result<Placement> {
        place(db, copy, fit)
    }
    #[inline]
    fn answer(db: &Connection, copy: Copy<'_>, question: &str, chosen: Option<&Candidate>) -> Result<Placement> {
        answer(db, copy, question, chosen)
    }
    #[inline]
    fn undo(db: &Connection, copy: Copy<'_>) -> Result<Placement> {
        undo(db, copy)
    }
}

fn written(value: &impl Serialize) -> Result<String> {
    serde_json::to_string(value).map_err(|_| UNREADABLE)
}

fn read<T: DeserializeOwned>(text: Option<String>) -> Result<Option<T>> {
    text.map(|text| serde_json::from_str(&text).map_err(|_| UNREADABLE))
        .transpose()
}

fn writers(db: &Connection, visible: &str) -> rusqlite::Result<HashMap<String, Vec<String>>> {
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    let mut query = db.prepare(&format!(
        "SELECT b.copy_id,w.name {JOINED} JOIN catalog_writer w ON w.connection_id=b.connection_id
            AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
         WHERE {visible} ORDER BY b.copy_id,w.position"
    ))?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        found.entry(row.get(0)?).or_default().push(row.get(1)?);
    }
    Ok(found)
}

fn identifiers(db: &Connection) -> rusqlite::Result<HashMap<String, Vec<Known>>> {
    let mut found: HashMap<String, Vec<Known>> = HashMap::new();
    let mut query = db.prepare_cached(
        "SELECT c.id,i.kind,i.value FROM book_identifier i JOIN book_record r ON r.id=i.record_id
         JOIN library_copy c ON c.connection_id=r.connection_id AND c.upstream_chapter=r.book
         WHERE i.level='edition'",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        found.entry(row.get(0)?).or_default().push(Known {
            kind: row.get(1)?,
            value: row.get(2)?,
        });
    }
    Ok(found)
}

fn shelf(db: &Connection, view: &View, copy: Copy<'_>) -> Result<Shelf> {
    let mut visible = view_visible(view);
    if !copy.private {
        visible.push_str(" AND NOT EXISTS (SELECT 1 FROM private_copy own WHERE own.id=b.copy_id)");
    }
    let mut writers = writers(db, &visible)?;
    let mut identifiers = identifiers(db)?;
    let mut series = BTreeMap::new();
    let mut query = db.prepare(&format!(
        "SELECT b.copy_id,b.book_id,b.title,b.number,b.language,b.isbn13,
            COALESCE(t.connection_id,b.connection_id),COALESCE(t.upstream_id,b.upstream_series),
            COALESCE(t.name,s.name)
         {JOINED} {PLACED} WHERE {visible} AND b.copy_id<>? ORDER BY b.book_id,b.copy_id"
    ))?;
    let books = query
        .query_map([copy.id], |row| {
            let copy: String = row.get(0)?;
            let place = scoped(&row.get::<_, String>(6)?, &row.get::<_, String>(7)?);
            series.insert(place.clone(), row.get::<_, String>(8)?);
            let mut identifiers = identifiers.remove(&copy).unwrap_or_default();
            if let Some(value) = row.get::<_, Option<String>>(5)? {
                let kind = "isbn".to_owned();
                identifiers.push(Known { kind, value });
            }
            Ok(ShelfBook {
                id: row.get(1)?,
                title: row.get(2)?,
                authors: writers.remove(&copy).unwrap_or_default(),
                identifiers,
                series: Some(place),
                number: row.get(3)?,
                language: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let series = series.into_iter().map(|(id, name)| ShelfSeries { id, name }).collect();
    Ok(Shelf { books, series })
}

fn refused(db: &Connection, copy: &str) -> Result<Refused> {
    let rows = db
        .prepare_cached("SELECT about,target FROM copy_apart WHERE copy_id=?")?
        .query_map([copy], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(about, target)| Ok((About::named(&about).ok_or(UNREADABLE)?, target)))
        .collect()
}

fn placed(db: &Connection, copy: &str) -> Result<Option<Placed>> {
    let row = db
        .prepare_cached(
            "SELECT fitted,undone_at IS NOT NULL,question_id,CASE WHEN answered_at IS NULL THEN question END
             FROM copy_fit WHERE copy_id=?",
        )?
        .query_row([copy], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .optional()?;
    let Some((fitted, undone, id, question)) = row else {
        return Ok(None);
    };
    let id: Option<String> = id;
    Ok(Some(Placed {
        placement: read(fitted)?,
        question: id.zip(read::<Question>(question)?),
        undone,
    }))
}

fn place(db: &Connection, copy: Copy<'_>, fit: &Fit) -> Result<Placement> {
    if placed(db, copy.id)?.is_some() {
        return Err(Error::Failure("already_fitted"));
    }
    let mut placement = Placement {
        authors: fit.authors.clone(),
        ..Placement::default()
    };
    if let Some(edition) = &fit.edition {
        join_book(db, copy, edition, &mut placement)?;
    }
    if let Some(joined) = &fit.series {
        join_series(db, copy, joined, false, &mut placement)?;
    }
    let question = fit.question.as_ref().map(written).transpose()?;
    let id = question.is_some().then(wordperch_store::uuid).transpose()?;
    db.execute(
        "INSERT INTO copy_fit(copy_id,fitted,fitted_at,question_id,question) VALUES(?,?,?,?,?)",
        params![copy.id, kept(&placement)?, copy.now, id, question],
    )?;
    Ok(placement)
}

fn kept(placement: &Placement) -> Result<Option<String>> {
    (*placement != Placement::default())
        .then(|| written(placement))
        .transpose()
}

fn work(db: &Connection, copy: &str) -> Result<String> {
    db.query_row("SELECT work_id FROM library_copy WHERE id=?", [copy], |row| row.get(0))
        .optional()?
        .ok_or(Error::Failure("book_not_found"))
}

fn join_book(db: &Connection, copy: Copy<'_>, edition: &Candidate, placement: &mut Placement) -> Result<bool> {
    let first = works::canonical(db, &edition.id)?;
    let joined = works::put_together(db, &work(db, copy.id)?, &first)?;
    if joined {
        placement.edition = Some(Candidate {
            id: first,
            ..edition.clone()
        });
    }
    Ok(joined)
}

fn join_series(
    db: &Connection,
    copy: Copy<'_>,
    joined: &Joined,
    by_person: bool,
    placement: &mut Placement,
) -> Result<bool> {
    let (connection, series) = resolve(copy.main_library, &joined.series.id).ok_or(Error::Failure("invalid_answer"))?;
    let changed = db.execute(
        "INSERT INTO copy_series(copy_id,connection_id,upstream_series,by_person)
         SELECT ?1,?2,?3,?4 WHERE EXISTS(SELECT 1 FROM catalog_series WHERE connection_id=?2 AND upstream_id=?3)
         ON CONFLICT(copy_id) DO UPDATE SET connection_id=excluded.connection_id,
            upstream_series=excluded.upstream_series,by_person=excluded.by_person
            WHERE excluded.by_person>=copy_series.by_person",
        params![copy.id, connection, series, by_person],
    )?;
    if changed == 1 {
        placement.series = Some(joined.clone());
    }
    Ok(changed == 1)
}

fn answer(db: &Connection, copy: Copy<'_>, asked: &str, chosen: Option<&Candidate>) -> Result<Placement> {
    let known = placed(db, copy.id)?.unwrap_or_default();
    let Some((_, question)) = known.question.filter(|(id, _)| id == asked) else {
        return Err(Error::Failure("question_changed"));
    };
    let mut placement = known.placement.unwrap_or_default();
    let done = match (chosen, question.about) {
        (None, about) => {
            for candidate in &question.candidates {
                keep_apart(db, copy, about, &candidate.id)?;
            }
            true
        }
        (Some(book), About::Book) => join_book(db, copy, book, &mut placement)?,
        (Some(series), About::Series) => {
            let joined = Joined {
                series: series.clone(),
                number: series.number,
            };
            join_series(db, copy, &joined, true, &mut placement)?
        }
        (Some(author), About::Author) => {
            placement.authors.push(Renamed {
                from: question.subject,
                to: author.name.clone(),
            });
            true
        }
    };
    if !done {
        return Err(Error::Failure("invalid_answer"));
    }
    db.execute(
        "UPDATE copy_fit SET fitted=?,answered_at=? WHERE copy_id=? AND answered_at IS NULL",
        params![kept(&placement)?, copy.now, copy.id],
    )?;
    Ok(placement)
}

fn keep_apart(db: &Connection, copy: Copy<'_>, about: About, target: &str) -> Result<()> {
    db.execute(
        "INSERT INTO copy_apart(copy_id,about,target,at) VALUES(?,?,?,?)
         ON CONFLICT(copy_id,about,target) DO UPDATE SET at=excluded.at",
        params![copy.id, about.name(), target, copy.now],
    )?;
    Ok(())
}

fn undo(db: &Connection, copy: Copy<'_>) -> Result<Placement> {
    let placement = placed(db, copy.id)?
        .and_then(|known| known.placement)
        .ok_or(Error::Failure("nothing_to_undo"))?;
    if let Some(edition) = &placement.edition {
        works::take_apart(db, &work(db, copy.id)?, &edition.id)?;
        keep_apart(db, copy, About::Book, &edition.id)?;
    }
    if let Some(joined) = &placement.series {
        db.execute("DELETE FROM copy_series WHERE copy_id=?", [copy.id])?;
        keep_apart(db, copy, About::Series, &joined.series.id)?;
    }
    for renamed in &placement.authors {
        keep_apart(db, copy, About::Author, &renamed.to)?;
    }
    db.execute(
        "UPDATE copy_fit SET fitted=NULL,undone_at=?1,answered_at=CASE WHEN question IS NOT NULL
            THEN COALESCE(answered_at,?1) END WHERE copy_id=?2",
        params![copy.now, copy.id],
    )?;
    Ok(placement)
}
