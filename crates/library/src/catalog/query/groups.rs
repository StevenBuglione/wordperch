use std::collections::HashMap;

use rusqlite::Connection;
use wordperch_library_api::catalog::query::scoped;

use super::order::{Direction, ON_AN_AUTHORS_PAGE, Sql, order_of};
use super::{
    Brief, Group, Grouping, JOINED, JOINED_BY_BOOK, Key, PREFERENCE, Placed, Query, View, Writers, added, added_for,
    marks, placements, view_condition, view_parsed, view_visible,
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
        Grouping::Author => added(this, db)?.credits.groups(&mut found),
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
    let placements = placements(this, db)?;
    for chunk in books.chunks(500) {
        let sql = format!(
            "SELECT b.book_id, b.title, (SELECT w.name FROM catalog_writer w WHERE w.connection_id=b.connection_id
                 AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter ORDER BY w.position LIMIT 1),
                 b.connection_id, b.upstream_series, b.rowid
             {JOINED_BY_BOOK} WHERE {} AND b.book_id IN ({}) ORDER BY b.book_id, {PREFERENCE}",
            view_visible(this),
            marks(chunk.len())
        );
        let mut statement = db.prepare_cached(&sql)?;
        let mut rows = statement.query(rusqlite::params_from_iter(chunk))?;
        while let Some(row) = rows.next()? {
            let shown_in = placements.series_of(row.get(5)?);
            let own = || Ok::<_, rusqlite::Error>(scoped(row.get_ref(3)?.as_str()?, row.get_ref(4)?.as_str()?));
            let brief = Brief {
                series: shown_in.map_or_else(own, Ok)?,
                title: row.get(1)?,
                author: row.get(2)?,
            };
            found.entry(row.get(0)?).or_insert(brief);
        }
    }
    Ok(found)
}

pub fn view_writers(this: &View, db: &Connection, books: &[&str]) -> rusqlite::Result<Writers> {
    let mut found: Writers = HashMap::new();
    let mut copies: HashMap<String, String> = HashMap::new();
    let credits = added(this, db)?.credits;
    for chunk in books.chunks(500) {
        let sql = format!(
            "SELECT b.book_id, b.copy_id, w.connection_id, w.person_id, w.name, b.rowid {JOINED_BY_BOOK}
             JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series
                 AND w.upstream_chapter=b.upstream_chapter
             WHERE {} AND b.book_id IN ({}) ORDER BY b.book_id, {PREFERENCE}, w.position",
            view_visible(this),
            marks(chunk.len())
        );
        let mut statement = db.prepare_cached(&sql)?;
        let mut rows = statement.query(rusqlite::params_from_iter(chunk))?;
        while let Some(row) = rows.next()? {
            let (book, copy): (String, String) = (row.get(0)?, row.get(1)?);
            if *copies.entry(book.clone()).or_insert_with(|| copy.clone()) == copy {
                let writer = scoped(row.get_ref(2)?.as_str()?, row.get_ref(3)?.as_str()?);
                let writer = credits.author_of(row.get(5)?, &writer).unwrap_or(writer);
                found.entry(book).or_default().push((writer, row.get(4)?));
            }
        }
    }
    Ok(found)
}
