use std::collections::HashMap;

use rusqlite::Connection;
use wordperch_library_api::catalog::query::scoped;

use super::credits::once;
use super::order::{Direction, ON_AN_AUTHORS_PAGE, Sql, order_of};
use super::{
    Added, Brief, Group, Grouping, JOINED, JOINED_BY_BOOK, Key, PREFERENCE, Placed, Query, View, Writers, added,
    added_for, marks, placements, view_condition, view_parsed, view_visible,
};

const IN_A_SERIES: &str = "(b.number IS NULL), b.number, b.position, b.book_id";

pub fn view_groups(
    this: &View,
    db: &Connection,
    by: Grouping,
    only: Option<&[String]>,
) -> rusqlite::Result<Vec<Group>> {
    if only.is_some_and(<[String]>::is_empty) {
        return Ok(Vec::new());
    }
    let (from, group, connection, order) = match by {
        Grouping::Author => (
            format!(
                "{JOINED} JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter"
            ),
            "w.person_id",
            "w.connection_id",
            ON_AN_AUTHORS_PAGE.join(", "),
        ),
        Grouping::Series => (
            JOINED.to_owned(),
            "b.upstream_series",
            "b.connection_id",
            IN_A_SERIES.to_owned(),
        ),
    };
    let expected = if by == Grouping::Series {
        "s.total_count"
    } else {
        "NULL"
    };
    let mut sql = Sql::default();
    sql.text(&format!(
        "SELECT {connection}, {group}, b.book_id, b.number, {expected} {from} WHERE {}",
        view_visible(this)
    ));
    if by == Grouping::Series {
        sql.text(" AND s.book_count > 1");
    }
    if let Some(only) = only {
        let wanted = only.iter().map(|id| view_parsed(this, id));
        sql.add(
            &format!(
                " AND ({connection}, {group}) IN (VALUES {})",
                vec!["(?,?)"; only.len()].join(",")
            ),
            wanted.flat_map(|(connection, id)| [Key::Text(connection), Key::Text(id)]),
        );
    }
    sql.text(&format!(" ORDER BY {connection}, {group}, {order}"));
    let mut found: Vec<Group> = Vec::new();
    let mut last: Option<(String, String)> = None;
    let mut statement = db.prepare_cached(&sql.text)?;
    let mut rows = statement.query(rusqlite::params_from_iter(&sql.args))?;
    while let Some(row) = rows.next()? {
        let (connection, id) = (row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?);
        let book = Placed {
            id: row.get(2)?,
            number: row.get(3)?,
        };
        match found.last_mut() {
            Some(group) if last.as_ref().is_some_and(|(c, i)| c == connection && i == id) => {
                if group.books.last().is_none_or(|before| before.id != book.id) {
                    group.books.push(book);
                }
            }
            _ => {
                found.push(Group {
                    id: scoped(connection, id),
                    books: vec![book],
                    expected: row.get(4)?,
                });
                last = Some((connection.to_owned(), id.to_owned()));
            }
        }
    }
    match by {
        Grouping::Author => added(this, db)?.credits.groups(this, db, &mut found)?,
        Grouping::Series => {
            let wanted = only.map(|only| only.iter().map(|id| view_parsed(this, id)).collect());
            placements(this, db)?.groups(&mut found, wanted.as_ref());
        }
    }
    Ok(found)
}

pub fn view_ids(this: &View, db: &Connection, query: &Query) -> rusqlite::Result<Vec<String>> {
    let added = added_for(this, db, query)?;
    let Some(condition) = view_condition(this, query, &added) else {
        return Ok(Vec::new());
    };
    let mut sql = Sql::default();
    sql.text(&format!("SELECT b.book_id {JOINED} WHERE "));
    sql.text.push_str(&condition.text);
    sql.args.extend(condition.args);
    sql.text(" ORDER BY ");
    for (at, part) in order_of(&query.sort, None, query.collection.as_deref())
        .iter()
        .enumerate()
    {
        if at > 0 {
            sql.text(", ");
        }
        sql.part(part);
        if part.direction == Direction::Down {
            sql.text(" DESC");
        }
    }
    db.prepare_cached(&sql.text)?
        .query_map(rusqlite::params_from_iter(&sql.args), |row| row.get(0))?
        .collect()
}

pub fn view_briefs(this: &View, db: &Connection, books: &[&str]) -> rusqlite::Result<HashMap<String, Brief>> {
    let mut found = HashMap::new();
    let Added {
        placements, credits, ..
    } = added(this, db)?;
    for chunk in books.chunks(500) {
        let sql = format!(
            "SELECT b.book_id, b.title, w.name, b.connection_id, b.upstream_series, b.rowid, w.person_id,
                 b.word_count
             {JOINED_BY_BOOK} LEFT JOIN catalog_writer w ON w.connection_id=b.connection_id
                 AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
             WHERE {} AND b.book_id IN ({}) ORDER BY b.book_id, {PREFERENCE}, w.position",
            view_visible(this),
            marks(chunk.len())
        );
        let mut statement = db.prepare_cached(&sql)?;
        let mut rows = statement.query(rusqlite::params_from_iter(chunk))?;
        while let Some(row) = rows.next()? {
            let at = row.get(5)?;
            let shown_in = placements.series_of(at);
            let writer: Option<String> = row.get(6)?;
            let shown_as = match writer {
                Some(writer) => credits.author_of(at, &scoped(row.get_ref(3)?.as_str()?, &writer)),
                None => None,
            };
            let own = || Ok::<_, rusqlite::Error>(scoped(row.get_ref(3)?.as_str()?, row.get_ref(4)?.as_str()?));
            let brief = Brief {
                series: shown_in.map_or_else(own, Ok)?,
                title: row.get(1)?,
                author: match shown_as {
                    Some((_, name)) => Some(name),
                    None => row.get(2)?,
                },
                words: row.get(7)?,
            };
            found.entry(row.get(0)?).or_insert(brief);
        }
    }
    Ok(found)
}

struct Credited {
    copy: String,
    position: i64,
    writer: (String, String),
}

pub fn view_writers(this: &View, db: &Connection, books: &[&str]) -> rusqlite::Result<Writers> {
    let credits = added(this, db)?.credits;
    let mut found: Vec<(String, Vec<Credited>)> = Vec::new();
    for chunk in books.chunks(500) {
        let sql = format!(
            "SELECT b.book_id, b.copy_id, w.position, w.connection_id, w.person_id, w.name, b.rowid {JOINED_BY_BOOK}
             CROSS JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series
                 AND w.upstream_chapter=b.upstream_chapter
             WHERE {} AND b.book_id IN ({})",
            view_visible(this),
            marks(chunk.len())
        );
        let mut statement = db.prepare_cached(&sql)?;
        let mut rows = statement.query(rusqlite::params_from_iter(chunk))?;
        while let Some(row) = rows.next()? {
            let writer = scoped(row.get_ref(3)?.as_str()?, row.get_ref(4)?.as_str()?);
            let credited = Credited {
                copy: row.get(1)?,
                position: row.get(2)?,
                writer: match credits.author_of(row.get(6)?, &writer) {
                    Some(author) => author,
                    None => (writer, row.get(5)?),
                },
            };
            let book = row.get_ref(0)?.as_str()?;
            match found.last_mut() {
                Some((last, writers)) if last == book => writers.push(credited),
                _ => found.push((book.to_owned(), vec![credited])),
            }
        }
    }
    let several: Vec<&str> = found
        .iter()
        .filter(|(_, writers)| {
            writers
                .windows(2)
                .any(|pair| matches!(pair, [a, b] if a.copy != b.copy))
        })
        .map(|(book, _)| book.as_str())
        .collect();
    let mut preferred = preferred_copies(this, db, &several)?;
    Ok(found
        .into_iter()
        .map(|(book, mut writers)| {
            let copies = preferred.remove(&book).unwrap_or_default();
            let copy = copies.into_iter().find(|copy| writers.iter().any(|w| w.copy == *copy));
            if let Some(copy) = copy {
                writers.retain(|writer| writer.copy == copy);
            }
            writers.sort_by_key(|writer| writer.position);
            let mut writers = writers.into_iter().map(|writer| writer.writer).collect();
            once(&mut writers);
            (book, writers)
        })
        .collect())
}

fn preferred_copies(this: &View, db: &Connection, books: &[&str]) -> rusqlite::Result<HashMap<String, Vec<String>>> {
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    for chunk in books.chunks(500) {
        let sql = format!(
            "SELECT b.book_id, b.copy_id {JOINED_BY_BOOK} WHERE {} AND b.book_id IN ({}) ORDER BY b.book_id, {PREFERENCE}",
            view_visible(this),
            marks(chunk.len())
        );
        let mut statement = db.prepare_cached(&sql)?;
        let mut rows = statement.query(rusqlite::params_from_iter(chunk))?;
        while let Some(row) = rows.next()? {
            found.entry(row.get(0)?).or_default().push(row.get(1)?);
        }
    }
    Ok(found)
}
