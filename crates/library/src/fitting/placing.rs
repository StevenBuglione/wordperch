use std::collections::{BTreeMap, HashMap};

use rusqlite::{Connection, OptionalExtension as _, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use wordperch_library_api::catalog::query::{View, resolve, scoped};
use wordperch_library_api::fitting::{
    About, Candidate, Copy, Fit, Joined, Known, Lifted, Numbers, Placed, Placement, Placing, Question, Refused,
    Renamed, Shelf, ShelfBook, ShelfSeries,
};
use wordperch_store::{CachedReads as _, Error, Result, Sqlite};

use super::numbers;
use crate::catalog::query::{JOINED, view_visible};
use crate::{Library, works};

const UNREADABLE: Error = Error::Internal("a placement could not be read");
const PLACED: &str = "LEFT JOIN shown_series p ON p.copy_id=b.copy_id
    LEFT JOIN catalog_series t ON t.connection_id=p.connection_id AND t.upstream_id=p.upstream_series";

pub(crate) const NATIVE: &str = "native-folders";
const WAITING: i64 = 0;

impl Placing<Sqlite> for Library {
    #[inline]
    fn shelf(db: &Connection, view: &View, private: bool) -> Result<Shelf> {
        shelf(db, view, private)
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
    fn place(db: &Connection, copy: Copy<'_>, fit: &Fit, ask: bool) -> Result<Placement> {
        place(db, copy, fit, ask)
    }
    #[inline]
    fn lift(db: &Connection, copy: Copy<'_>, why: Lifted) -> Result<()> {
        lift(db, copy, why)
    }
    #[inline]
    fn wait(db: &Connection, copy: &str) -> Result<()> {
        wait(db, copy)
    }
    #[inline]
    fn leave(db: &Connection, copy: &str) -> Result<()> {
        leave(db, copy)
    }
    #[inline]
    fn chosen(db: &Connection, view: &View, copy: Copy<'_>, about: About, id: &str) -> Result<Option<Candidate>> {
        chosen(db, view, copy, about, id)
    }
    #[inline]
    fn answer(db: &Connection, copy: Copy<'_>, question: &str, chosen: Option<&Candidate>) -> Result<Placement> {
        answer(db, copy, question, chosen)
    }
    #[inline]
    fn credit(db: &Connection, view: &View, copy: Copy<'_>, writers: &[(String, String)]) -> Result<()> {
        super::crediting::credit(db, view, copy, writers)
    }
    #[inline]
    fn undo(db: &Connection, copy: Copy<'_>) -> Result<Placement> {
        undo(db, copy)
    }
    #[inline]
    fn held(db: &Connection, view: &View, main_library: &str, series: &str) -> Result<Numbers> {
        held(db, view, main_library, series)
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
    let mut query = db.prepare_cached(&format!(
        "SELECT b.copy_id,COALESCE((SELECT n.name FROM tidy_joined j JOIN catalog_writer n ON n.connection_id=j.shown_connection
            AND n.person_id=j.shown_id WHERE j.about='author' AND j.connection_id=w.connection_id
            AND j.upstream_id=w.person_id LIMIT 1),w.name) {JOINED} JOIN catalog_writer w ON w.connection_id=b.connection_id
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

pub(super) fn seen(view: &View, private: bool) -> String {
    visible(view, private) + " AND b.recorded=0"
}

pub(crate) fn shared(view: &View) -> String {
    visible(view, false)
}

fn visible(view: &View, private: bool) -> String {
    let mut visible = view_visible(view);
    if !private {
        visible.push_str(" AND NOT EXISTS (SELECT 1 FROM private_copy own WHERE own.id=b.copy_id)");
    }
    visible
}

fn connected(connection: String) -> Option<String> {
    (connection != NATIVE).then_some(connection)
}

pub(crate) fn shelf(db: &Connection, view: &View, private: bool) -> Result<Shelf> {
    let visible = seen(view, private);
    let mut writers = writers(db, &visible)?;
    let mut identifiers = identifiers(db)?;
    let mut series = BTreeMap::new();
    let mut query = db.prepare_cached(&format!(
        "SELECT b.copy_id,b.book_id,b.title,b.number,b.language,b.isbn13,
            COALESCE(t.connection_id,b.connection_id),COALESCE(t.upstream_id,b.upstream_series),
            COALESCE(t.name,s.name),b.connection_id
         {JOINED} {PLACED} WHERE {visible} ORDER BY b.book_id,b.copy_id"
    ))?;
    let books = query
        .query_map([], |row| {
            let copy: String = row.get(0)?;
            let library: String = row.get(6)?;
            let place = scoped(&library, &row.get::<_, String>(7)?);
            series.insert(place.clone(), (row.get::<_, String>(8)?, connected(library)));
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
                library: connected(row.get(9)?),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let series = series
        .into_iter()
        .map(|(id, (name, library))| ShelfSeries { id, name, library })
        .collect();
    Ok(Shelf { books, series })
}

fn held(db: &Connection, view: &View, main_library: &str, series: &str) -> Result<Numbers> {
    let Some((connection, upstream)) = resolve(main_library, series) else {
        return Ok(Numbers::default());
    };
    let books = db
        .prepare_cached(&format!(
            "SELECT b.book_id,b.number {JOINED} {PLACED} WHERE {}
             AND COALESCE(t.connection_id,b.connection_id)=? AND COALESCE(t.upstream_id,b.upstream_series)=?",
            seen(view, true)
        ))?
        .query_map([connection.as_str(), upstream], |row| {
            Ok(ShelfBook {
                id: row.get(0)?,
                number: row.get(1)?,
                series: Some(series.to_owned()),
                ..ShelfBook::default()
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let shelf = Shelf {
        books,
        ..Shelf::default()
    };
    Ok(numbers(&shelf, series))
}

pub(super) fn refused(db: &Connection, copy: &str) -> Result<Refused> {
    let rows = db
        .prepare_cached(
            "SELECT about,CASE about WHEN 'book' THEN COALESCE((SELECT work_id FROM work_alias WHERE alias=target),target)
                ELSE target END FROM copy_apart WHERE copy_id=?",
        )?
        .query_map([copy], |row| Ok((row.get::<_, String>(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(about, target)| Ok((About::named(&about).ok_or(UNREADABLE)?, target)))
        .collect()
}

fn placed(db: &Connection, copy: &str) -> Result<Option<Placed>> {
    let row = db
        .prepare_cached(
            "SELECT fitted,undone_at IS NOT NULL,question_id,CASE WHEN answered_at IS NULL THEN question END,fitted_at
             FROM copy_fit WHERE copy_id=?",
        )?
        .query_row([copy], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?))
        })
        .optional()?;
    let Some((fitted, undone, id, question, at)) = row else {
        return Ok(None);
    };
    let (id, at): (Option<String>, i64) = (id, at);
    Ok(Some(Placed {
        placement: read(fitted)?,
        asked: id.is_some(),
        question: id.zip(read::<Question>(question)?),
        undone,
        waiting: at == WAITING,
    }))
}

fn place(db: &Connection, copy: Copy<'_>, fit: &Fit, ask: bool) -> Result<Placement> {
    let known = placed(db, copy.id)?.unwrap_or_default();
    if known.undone {
        return Ok(Placement::default());
    }
    let mut placement = known.placement.unwrap_or_default();
    if let (None, Some(edition)) = (&placement.edition, &fit.edition) {
        join_book(db, copy, edition, &mut placement)?;
    }
    if let (None, Some(joined)) = (&placement.series, &fit.series) {
        join_series(db, copy, joined, false, &mut placement)?;
    }
    for renamed in &fit.authors {
        if !placement.authors.iter().any(|known| known.from == renamed.from) {
            placement.authors.push(renamed.clone());
        }
    }
    let settled = known.question.is_some_and(|(_, question)| match question.about {
        About::Book => placement.edition.is_some(),
        About::Series => placement.edition.is_some() || placement.series.is_some(),
        About::Author => placement.authors.iter().any(|renamed| renamed.from == question.subject),
    });
    let question = fit
        .question
        .as_ref()
        .filter(|_| ask && !known.asked)
        .map(written)
        .transpose()?;
    let id = question.is_some().then(wordperch_store::uuid).transpose()?;
    db.execute(
        "INSERT INTO copy_fit(copy_id,fitted,fitted_at,question_id,question) VALUES(?1,?2,?3,?4,?5)
         ON CONFLICT(copy_id) DO UPDATE SET fitted=excluded.fitted,fitted_at=excluded.fitted_at,
            question_id=COALESCE(copy_fit.question_id,excluded.question_id),
            question=COALESCE(copy_fit.question,excluded.question),
            answered_at=CASE WHEN ?6 THEN COALESCE(copy_fit.answered_at,?3) ELSE copy_fit.answered_at END",
        params![copy.id, kept(&placement)?, copy.now, id, question, settled],
    )?;
    Ok(placement)
}

fn others_have(db: &Connection, copy: Copy<'_>, book: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM catalog_book WHERE book_id=?1 AND copy_id<>?2
            AND copy_id NOT IN (SELECT id FROM private_copy))",
        [works::canonical(db, book)?.as_str(), copy.id],
        |row| row.get(0),
    )?)
}

fn others_see(db: &Connection, copy: Copy<'_>, series: &str) -> Result<bool> {
    let Some((connection, upstream)) = resolve(copy.main_library, series) else {
        return Ok(false);
    };
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM catalog_series WHERE connection_id=?1 AND upstream_id=?2 AND NOT (
            connection_id='native-folders'
            AND library_id IN (SELECT connection_id FROM library_member WHERE provider='added-private')))",
        [connection.as_str(), upstream],
        |row| row.get(0),
    )?)
}

fn lift(db: &Connection, copy: Copy<'_>, why: Lifted) -> Result<()> {
    let Some(known) = placed(db, copy.id)?.filter(|known| !known.undone) else {
        return Ok(());
    };
    let mut placement = known.placement.unwrap_or_default();
    let chosen = placement.by_person.clone();
    let stays = |about: About| chosen.contains(&about) && why != Lifted::Edited(Some(about));
    let same_book = matches!(why, Lifted::Edited(_)) || stays(About::Book);
    if let Some(edition) = placement.edition.take() {
        if same_book && (copy.private || others_have(db, copy, &edition.id)?) {
            placement.edition = Some(edition);
        } else {
            works::take_apart(db, &work(db, copy.id)?)?;
        }
    }
    if let Some(joined) = placement.series.take() {
        if stays(About::Series) && (copy.private || others_see(db, copy, &joined.series.id)?) {
            placement.series = Some(joined);
        } else {
            db.execute("DELETE FROM copy_series WHERE copy_id=?", [copy.id])?;
        }
    }
    db.execute("DELETE FROM copy_writer WHERE copy_id=?", [copy.id])?;
    if !stays(About::Author) {
        placement.authors.clear();
    }
    placement.by_person.retain(|about| match about {
        About::Book => placement.edition.is_some(),
        About::Series => placement.series.is_some(),
        About::Author => !placement.authors.is_empty(),
    });
    db.execute(
        "UPDATE copy_fit SET fitted=?1,fitted_at=?2,
            question_id=CASE WHEN answered_at IS NULL THEN NULL ELSE question_id END,
            question=CASE WHEN answered_at IS NULL THEN NULL ELSE question END WHERE copy_id=?3",
        params![kept(&placement)?, WAITING, copy.id],
    )?;
    Ok(())
}

fn wait(db: &Connection, copy: &str) -> Result<()> {
    db.prepare_cached("UPDATE copy_fit SET fitted_at=? WHERE copy_id=? AND undone_at IS NULL")?
        .execute(params![WAITING, copy])?;
    Ok(())
}

fn leave(db: &Connection, copy: &str) -> Result<()> {
    let placement = placed(db, copy)?.and_then(|known| known.placement);
    if placement.is_some_and(|placement| placement.edition.is_some()) {
        let own = work(db, copy)?;
        if !works::joined_by_others(db, &own, copy)? {
            works::take_apart(db, &own)?;
        }
    }
    db.execute("DELETE FROM copy_series WHERE copy_id=?", [copy])?;
    db.execute("DELETE FROM copy_writer WHERE copy_id=?", [copy])?;
    db.execute("DELETE FROM copy_fit WHERE copy_id=?", [copy])?;
    Ok(())
}

fn chosen(db: &Connection, view: &View, copy: Copy<'_>, about: About, id: &str) -> Result<Option<Candidate>> {
    if about == About::Author {
        return author_chosen(db, view, copy, id);
    }
    let shelf = shelf(db, view, copy.private)?;
    let own = work(db, copy.id)?;
    let others = shelf.books.iter().filter(|book| book.id != own);
    Ok(if about == About::Book {
        let id = works::canonical(db, id)?;
        others.into_iter().find(|book| book.id == id).map(|book| Candidate {
            id: book.id.clone(),
            name: book.title.clone(),
            authors: book.authors.clone(),
            books: 1,
            number: book.number,
            cover: Some(book.id.clone()),
            library: book.library.clone(),
            ..Candidate::default()
        })
    } else {
        let books = others.filter(|book| book.series.as_deref() == Some(id)).count();
        let series = shelf.series.iter().find(|series| series.id == id && books > 0);
        series.map(|series| Candidate {
            id: series.id.clone(),
            name: series.name.clone(),
            books,
            library: series.library.clone(),
            ..Candidate::default()
        })
    })
}

fn author_chosen(db: &Connection, view: &View, copy: Copy<'_>, id: &str) -> Result<Option<Candidate>> {
    let Some((connection, person)) = resolve(copy.main_library, id) else {
        return Ok(None);
    };
    let name: Option<String> = db
        .prepare_cached(&format!(
            "SELECT w.name {JOINED} JOIN catalog_writer w ON w.connection_id=b.connection_id
                AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
             WHERE {} AND w.connection_id=? AND w.person_id=? AND b.copy_id<>? ORDER BY w.name LIMIT 1",
            seen(view, copy.private)
        ))?
        .query_row([connection.as_str(), person, copy.id], |row| row.get(0))
        .optional()?;
    Ok(name.map(|name| Candidate {
        id: name.clone(),
        name,
        ..Candidate::default()
    }))
}

fn kept(placement: &Placement) -> Result<Option<String>> {
    (*placement != Placement::default())
        .then(|| written(placement))
        .transpose()
}

fn work(db: &Connection, copy: &str) -> Result<String> {
    db.query_row_cached("SELECT work_id FROM library_copy WHERE id=?", [copy], |row| row.get(0))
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

fn in_it_already(db: &Connection, copy: Copy<'_>, connection: &str, series: &str) -> Result<bool> {
    Ok(db.query_row_cached(
        "SELECT EXISTS(SELECT 1 FROM library_copy WHERE id=? AND connection_id=? AND upstream_series=?)",
        [copy.id, connection, series],
        |row| row.get(0),
    )?)
}

fn join_series(
    db: &Connection,
    copy: Copy<'_>,
    joined: &Joined,
    by_person: bool,
    placement: &mut Placement,
) -> Result<bool> {
    let (connection, series) = resolve(copy.main_library, &joined.series.id).ok_or(Error::Failure("invalid_answer"))?;
    if !by_person && in_it_already(db, copy, &connection, series)? {
        return Ok(false);
    }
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
                from: question.subject.clone(),
                to: author.name.clone(),
            });
            true
        }
    };
    if !done {
        return Err(Error::Failure("invalid_answer"));
    }
    if chosen.is_some() {
        placement.by_person.push(question.about);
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
        works::take_apart(db, &work(db, copy.id)?)?;
        keep_apart(db, copy, About::Book, &edition.id)?;
    }
    if let Some(joined) = &placement.series {
        db.execute("DELETE FROM copy_series WHERE copy_id=?", [copy.id])?;
        keep_apart(db, copy, About::Series, &joined.series.id)?;
    }
    db.execute("DELETE FROM copy_writer WHERE copy_id=?", [copy.id])?;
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
