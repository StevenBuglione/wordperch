mod credits;
mod genres;
mod groups;
mod lettered;
mod lookup;
mod order;
mod placements;
mod rules;
mod service;
mod terms;
mod totals;
mod visible;

use std::collections::{HashMap, HashSet};
use wordperch_store::CachedReads as _;

use rusqlite::{Connection, Row};
use wordperch_core::{
    names::{self, Filed},
    utf16,
};

use super::text;
use credits::{Credits, Rows, credits};
pub use genres::{genre_spellings, view_genres};
pub use groups::{view_briefs, view_groups, view_ids, view_writers};
use lettered::{Lettered, lettered};
pub use lookup::{book, book_by_copy, book_of, series_of, view_book, writers_of};
use order::{COPY, Direction, Part, Sql, key_read, order_of, select};
use placements::Placements;
pub(crate) use placements::placements;
pub use rules::rule_condition;
pub use terms::{fts_query, search_terms};
pub use totals::{keep_series_total, series_total};
pub(crate) use visible::{limited, opened_by};
pub use visible::{
    view_allows, view_borrows, view_permits, view_shown, view_visible, view_visible_books, view_whole_books,
};
pub use wordperch_library_api::catalog::query::{
    Author, BY_LETTER, Book, Brief, Condition, Genre, Group, Grouping, Key, Page, Placed, Query, Series, SeriesTotal,
    Shown, View, Writers,
};
use wordperch_library_api::catalog::query::{resolve, scoped, section};

pub fn qualify(id: &str) -> String {
    scoped("", id)
}

pub fn parse(id: &str) -> Option<&str> {
    if !id.starts_with('@') {
        return Some(id);
    }
    id.strip_prefix("@/").filter(|rest| !rest.is_empty())
}

pub(crate) const JOINED: &str =
    "FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series";

const JOINED_BY_ROW: &str = "FROM catalog_book b NOT INDEXED JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series";

pub(crate) const JOINED_BY_BOOK: &str = "FROM catalog_book b INDEXED BY catalog_book_work CROSS JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series";

const FEW_BOOKS: usize = 500;

fn joined_for(query: &Query) -> &'static str {
    let few = query.only.as_ref().is_some_and(|only| only.len() <= FEW_BOOKS);
    let narrow = query.series.is_some() || query.author.is_some() || query.rules.is_some() || query.text.is_some();
    if few && !narrow { JOINED_BY_BOOK } else { JOINED }
}

const WRITTEN_BY: &str = " AND b.rowid IN (SELECT a.rowid FROM catalog_writer w INDEXED BY catalog_writer_person
        CROSS JOIN catalog_book a ON a.connection_id=w.connection_id AND a.upstream_series=w.upstream_series
            AND a.upstream_chapter=w.upstream_chapter
        WHERE w.connection_id=? AND w.person_id=?";

const BOOK_COLUMNS: &str = "
        b.book_id, b.title, b.upstream_series, b.upstream_chapter, b.number, b.position, b.summary, b.genres, b.release_year, b.language,
        b.isbn, b.word_count, b.pages, b.readable, b.added_at, s.name, s.book_count, s.library_id,
        (SELECT group_concat(w.person_id || char(31) || w.name, char(30)) FROM (SELECT person_id, name FROM catalog_writer w
            WHERE w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
            ORDER BY w.position) w) AS writers, b.connection_id, b.tags
    ";

fn strings(raw: Option<String>) -> Vec<String> {
    raw.and_then(|r| serde_json::from_str::<Vec<String>>(&r).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|g| text::genre_name(g))
        .collect()
}

fn read_book(r: &Row<'_>, age: usize) -> rusqlite::Result<Book> {
    let connection: String = r.get(19)?;
    let writers: Option<String> = r.get(18)?;
    let writers = writers.map_or_else(Vec::new, |w| {
        w.split('\u{1e}')
            .filter_map(|pair| {
                let mut parts = pair.split('\u{1f}');
                match (parts.next(), parts.next(), parts.next()) {
                    (Some(person), Some(name), None) => Some((scoped(&connection, person), name.to_owned())),
                    _ => None,
                }
            })
            .collect()
    });
    let count: i64 = r.get(16)?;
    let summary: Option<String> = r.get(6)?;
    Ok(Book {
        id: r.get(0)?,
        title: r.get(1)?,
        upstream_series: scoped(&connection, &r.get::<_, String>(2)?),
        upstream_chapter: r.get(3)?,
        number: r.get(4)?,
        position: r.get(5)?,
        summary: summary.map(|s| text::plain_text(&s)).filter(|s| !utf16::is_blank(s)),
        genres: strings(r.get(7)?),
        year: r.get(8)?,
        language: r.get(9)?,
        isbn: r.get(10)?,
        word_count: r.get::<_, Option<i64>>(11)?.unwrap_or(0),
        pages: r.get::<_, Option<i32>>(12)?.unwrap_or(0),
        series_name: if count > 1 { Some(r.get(15)?) } else { None },
        series_books: count,
        library_id: section(&connection, &r.get::<_, String>(17)?),
        writers,
        age_rating: r.get(age)?,
    })
}

fn marks(n: usize) -> String {
    vec!["?"; n].join(",")
}

fn in_the_series(sql: &mut Sql, place: (String, String), placements: &Placements) {
    if let Some(rows) = placements.rows(&place) {
        of_rows(sql, &rows);
        return;
    }
    let (from, series) = place;
    sql.add(
        " AND b.connection_id=? AND b.upstream_series=?",
        [Key::Text(from), Key::Text(series)],
    );
}

#[derive(Default)]
struct Added {
    placements: Placements,
    credits: Credits,
    written: Option<Rows>,
}

fn added(this: &View, db: &Connection) -> rusqlite::Result<Added> {
    let placements = placements(this, db)?;
    let credits = credits(this, db, &placements)?;
    Ok(Added {
        placements,
        credits,
        written: None,
    })
}

fn added_to(this: &View, db: &Connection, query: &Query) -> rusqlite::Result<Added> {
    let mut added = added(this, db)?;
    if let Some(id) = &query.author {
        added.written = added.credits.rows(&view_parsed(this, id));
    }
    Ok(added)
}

fn by_the_author(sql: &mut Sql, person: (String, String), moved: Option<&Rows>) {
    let person = [Key::Text(person.0), Key::Text(person.1)];
    let Some(moved) = moved else {
        sql.add(&format!("{WRITTEN_BY})"), person);
        return;
    };
    let rows = [&moved.leaving, &moved.arriving].map(|rows| Key::Text(serde_json::to_string(rows).unwrap_or_default()));
    sql.add(
        &format!(
            "{WRITTEN_BY} AND a.rowid NOT IN (SELECT value FROM json_each(?)) UNION SELECT value FROM json_each(?))"
        ),
        person.into_iter().chain(rows),
    );
}

fn of_rows(sql: &mut Sql, rows: &[i64]) {
    let rows = serde_json::to_string(rows).unwrap_or_default();
    sql.add(" AND b.rowid IN (SELECT value FROM json_each(?))", [Key::Text(rows)]);
}

fn view_condition(this: &View, query: &Query, added: &Added) -> Option<Sql> {
    let mut sql = Sql::default();
    sql.text(&view_visible(this));
    if let Some(id) = &query.author {
        by_the_author(&mut sql, view_parsed(this, id), added.written.as_ref());
    }
    if let Some(id) = &query.series {
        in_the_series(&mut sql, view_parsed(this, id), &added.placements);
    }
    if let Some(spellings) = &query.genres {
        let list = if spellings.is_empty() {
            "NULL".to_owned()
        } else {
            marks(spellings.len())
        };
        sql.add(
            &format!(" AND EXISTS (SELECT 1 FROM json_each(b.genres) g WHERE g.value IN ({list}))"),
            spellings.iter().map(|spelling| Key::Text(spelling.clone())),
        );
    }
    for (words, compared) in [(query.least_words, ">="), (query.most_words, "<=")] {
        if let Some(words) = words {
            sql.add(
                &format!(" AND b.word_count > 0 AND b.word_count {compared} ?"),
                [Key::Int(words)],
            );
        }
    }
    if let Some(only) = &query.only {
        let list = if only.is_empty() {
            "NULL".to_owned()
        } else {
            marks(only.len())
        };
        sql.add(
            &format!(" AND b.book_id IN ({list})"),
            only.iter().map(|b| Key::Text(b.clone())),
        );
    }
    if let Some(except) = query.except.as_ref().filter(|e| !e.is_empty()) {
        sql.add(
            &format!(" AND b.book_id NOT IN ({})", marks(except.len())),
            except.iter().map(|b| Key::Text(b.clone())),
        );
    }
    if let Some(rules) = &query.rules {
        sql.add(&format!(" AND ({})", rules.sql), rules.args.iter().cloned());
    }
    if let Some(text) = query.text.as_deref().map(utf16::trim).filter(|t| !t.is_empty()) {
        let matched = fts_query(text, None)?;
        sql.add(
            " AND b.rowid IN (SELECT rowid FROM catalog_search WHERE catalog_search MATCH ?)",
            [Key::Text(matched)],
        );
    }
    if query.series.is_none()
        && query.author.is_none()
        && query.rules.is_none()
        && query.text.as_deref().is_none_or(str::is_empty)
    {
        sql.text(&preferred(this));
    } else {
        let inner = std::mem::take(&mut sql.text);
        let joined = if query.author.is_some() { JOINED_BY_ROW } else { JOINED };
        sql.text = format!(
            "b.rowid IN (SELECT rowid FROM (SELECT b.rowid AS rowid, row_number() OVER (PARTITION BY b.book_id ORDER BY {PREFERENCE}) AS rank {joined} WHERE {inner}) WHERE rank=1)"
        );
    }
    Some(sql)
}

const PREFERENCE: &str = "b.recorded, COALESCE((SELECT p.rank FROM library_priority p WHERE p.connection_id=CASE WHEN b.connection_id='native-folders' THEN s.library_id ELSE b.connection_id END),(SELECT m.position FROM library_member m WHERE m.connection_id=CASE WHEN b.connection_id='native-folders' THEN s.library_id ELSE b.connection_id END),0), b.copy_id";

fn preferred(this: &View) -> String {
    let visible = view_visible(this);
    format!(
        " AND (NOT EXISTS (SELECT 1 FROM catalog_book other WHERE other.book_id=b.book_id AND other.copy_id<>b.copy_id) OR b.rowid IN (SELECT rowid FROM (SELECT b.rowid AS rowid, row_number() OVER (PARTITION BY b.book_id ORDER BY {PREFERENCE}) AS rank {JOINED} WHERE {visible}) WHERE rank=1))"
    )
}

pub(crate) fn view_parsed(this: &View, id: &str) -> (String, String) {
    let primary = this
        .sources
        .iter()
        .find(|s| !s.connection.starts_with("member-") && s.connection != "native-folders")
        .map_or("", |s| s.connection.as_str());
    resolve(primary, id).map_or_else(Default::default, |(source, local)| (source, local.to_owned()))
}

fn arrange(this: &View, query: &Query, added: &Added, moved: &HashSet<String>, page: &mut Page) {
    if query.after.is_some() || query.offset > 0 {
        return;
    }
    if let Some(id) = query.series.as_ref().filter(|_| query.sort == "series") {
        added.placements.arrange(&view_parsed(this, id), page);
    }
    if query.author.is_some() && query.sort == "author-page" && !moved.is_empty() {
        credits::arrange(page, moved);
        added.placements.arrange_each(&mut page.rows);
    }
}

pub fn view_books(this: &View, db: &Connection, query: &Query) -> rusqlite::Result<Page> {
    let added = added_to(this, db, query)?;
    let Some(condition) = view_condition(this, query, &added) else {
        return Ok(Page {
            total: query.counted.then_some(0),
            ..Page::default()
        });
    };
    let total = if query.counted {
        let mut sql = Sql::default();
        sql.text(&format!("SELECT count(*) {JOINED} WHERE "));
        sql.text.push_str(&condition.text);
        sql.args.extend(condition.args.iter().cloned());
        Some(db.query_row_cached(&sql.text, rusqlite::params_from_iter(&sql.args), |r| r.get(0))?)
    } else {
        None
    };
    if query.limit <= 0 {
        return Ok(Page {
            total,
            ..Page::default()
        });
    }
    let Lettered { keys, letters } = if query.sort == BY_LETTER {
        lettered(db, &condition, query)?
    } else {
        let parts = order_of(query, rank_of(query));
        Lettered {
            keys: page_keys(db, &parts, &condition, query)?,
            letters: Vec::new(),
        }
    };
    if keys.is_empty() {
        return Ok(Page {
            total,
            ..Page::default()
        });
    }
    let sql = format!(
        "SELECT {BOOK_COLUMNS}, b.rowid, b.age_rating {JOINED} WHERE b.rowid IN ({})",
        marks(keys.len())
    );
    let mut by_row: HashMap<i64, Book> = HashMap::new();
    let mut moved: HashSet<String> = HashSet::new();
    let mut statement = db.prepare_cached(&sql)?;
    let mut rows = statement.query(rusqlite::params_from_iter(keys.iter().map(|(row, _)| row)))?;
    while let Some(r) = rows.next()? {
        let row = r.get(21)?;
        let mut book = read_book(r, 22)?;
        if !added.placements.is_empty() {
            added.placements.show(row, &(r.get(19)?, r.get(2)?), &mut book);
        }
        added.credits.show(row, &mut book);
        if added.placements.moved(row) || added.credits.moved(row) {
            moved.insert(book.id.clone());
        }
        by_row.insert(row, book);
    }
    let mut page = Page {
        total,
        letters,
        ..Page::default()
    };
    for (row, key) in keys {
        if let Some(book) = by_row.remove(&row) {
            page.rows.push(book);
            page.keys.push(key);
        }
    }
    arrange(this, query, &added, &moved, &mut page);
    Ok(page)
}

fn added_for(this: &View, db: &Connection, query: &Query) -> rusqlite::Result<Added> {
    if query.series.is_some() || query.author.is_some() {
        added_to(this, db, query)
    } else {
        Ok(Added::default())
    }
}

pub fn view_counts(this: &View, db: &Connection, query: &Query, groups: &[&[String]]) -> rusqlite::Result<Vec<i64>> {
    let added = added_for(this, db, query)?;
    let Some(condition) = view_condition(this, query, &added) else {
        return Ok(vec![0; groups.len() + 1]);
    };
    let mut sql = Sql::default();
    sql.text("SELECT count(*)");
    for group in groups {
        let list = if group.is_empty() {
            "NULL".to_owned()
        } else {
            marks(group.len())
        };
        sql.add(
            &format!(", COALESCE(sum(b.book_id IN ({list})), 0)"),
            group.iter().map(|b| Key::Text(b.clone())),
        );
    }
    sql.text(&format!(" {JOINED} WHERE "));
    sql.text.push_str(&condition.text);
    sql.args.extend(condition.args.iter().cloned());
    db.query_row_cached(&sql.text, rusqlite::params_from_iter(&sql.args), |r| {
        (0..=groups.len()).map(|i| r.get(i)).collect()
    })
}

const CLOSEST_FIRST: &str = r"CASE WHEN lower(b.title)=? OR b.sort_title=? THEN 0
    WHEN lower(b.title) LIKE ? ESCAPE '\' OR b.sort_title LIKE ? ESCAPE '\' THEN 1
    WHEN lower(b.title) LIKE ? ESCAPE '\' THEN 2
    WHEN lower(s.name) LIKE ? ESCAPE '\' OR s.sort_name LIKE ? ESCAPE '\' THEN 3 ELSE 4 END";

fn rank_of(query: &Query) -> Option<Part> {
    let text = query
        .text
        .as_deref()
        .map(utf16::trim)
        .filter(|t| !t.is_empty())?
        .to_lowercase();
    let words = text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_") + "%";
    let inside = format!("% {words}");
    let args = [&text, &text, &words, &words, &inside, &words, &words];
    Some(Part {
        sql: CLOSEST_FIRST.into(),
        direction: Direction::Up,
        args: args.map(|a| Key::Text(a.clone())).to_vec(),
    })
}

fn page_of(parts: &[Part], condition: &Sql, query: &Query) -> Sql {
    let mut page = Sql::default();
    page.text(&select(query)).text(" b.rowid");
    for p in parts {
        page.text(", ").part(p);
    }
    page.text(&format!(", {COPY} {} WHERE ", joined_for(query)));
    page.text.push_str(&condition.text);
    page.args.extend(condition.args.iter().cloned());
    if let Some(after) = &query.after {
        page.after(parts, after);
    }
    page.text(" ORDER BY ");
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            page.text(", ");
        }
        page.part(p);
        if p.direction == Direction::Down {
            page.text(" DESC");
        }
    }
    page.add(&format!(" LIMIT {} OFFSET ?", query.limit), [Key::Int(query.offset)]);
    page
}

fn page_keys(
    db: &Connection,
    parts: &[Part],
    condition: &Sql,
    query: &Query,
) -> rusqlite::Result<Vec<(i64, Vec<Key>)>> {
    let page = page_of(parts, condition, query);
    let mut statement = db.prepare_cached(&page.text)?;
    let mut rows = statement.query(rusqlite::params_from_iter(&page.args))?;
    let mut keys = Vec::new();
    while let Some(r) = rows.next()? {
        let key = (0..=parts.len())
            .map(|i| key_read(r.get_ref(i + 1)?))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        keys.push((r.get(0)?, key));
    }
    Ok(keys)
}

fn matching_rows(db: &Connection, words: &str) -> rusqlite::Result<HashSet<i64>> {
    db.prepare_cached("SELECT rowid FROM catalog_search WHERE catalog_search MATCH ?")?
        .query_map([words], |row| row.get(0))?
        .collect()
}

pub fn view_series(this: &View, db: &Connection, matched: Option<&str>) -> rusqlite::Result<Vec<Series>> {
    let filter = if matched.is_some() {
        "AND (s.connection_id, s.upstream_id) IN (SELECT m.connection_id, m.upstream_series FROM catalog_search f
                JOIN catalog_book m ON m.rowid = f.rowid WHERE catalog_search MATCH ?)"
    } else {
        ""
    };
    let sql = format ! ("SELECT s.upstream_id, s.name, count(DISTINCT b.book_id), min(b.release_year), max(b.release_year), s.added_at, s.first_book, s.author, s.connection_id, s.sort_name
            FROM catalog_series s JOIN catalog_book b ON b.connection_id=s.connection_id AND b.upstream_series=s.upstream_id
            WHERE s.book_count > 1 AND {}
            {filter}
            GROUP BY s.connection_id, s.upstream_id ORDER BY s.connection_id" , view_visible(this)) ;
    let mut statement = db.prepare_cached(&sql)?;
    let read = |r: &Row<'_>| {
        let filed = names::filed_as(names::fold(r.get_ref(9)?.as_str()?));
        let series = Series {
            id: scoped(&r.get::<_, String>(8)?, &r.get::<_, String>(0)?),
            name: r.get(1)?,
            books: r.get(2)?,
            author: r.get(7)?,
            first_year: r.get(3)?,
            last_year: r.get(4)?,
            first_book: r.get(6)?,
            letter: filed.letter,
        };
        Ok((filed, series))
    };
    let mut found: Vec<(Filed, Series)> = match matched {
        Some(m) => statement.query_map([m], read)?.collect::<rusqlite::Result<_>>()?,
        None => statement.query_map([], read)?.collect::<rusqlite::Result<_>>()?,
    };
    let placements = placements(this, db)?;
    if !placements.is_empty() {
        let rows = matched.map(|words| matching_rows(db, words)).transpose()?;
        placements.series(&mut found, rows.as_ref());
    }
    found.sort_by(|(a, _), (b, _)| a.order().cmp(&b.order()));
    Ok(found.into_iter().map(|(_, series)| series).collect())
}

pub fn view_authors(this: &View, db: &Connection) -> rusqlite::Result<Vec<Author>> {
    view_authors_of(this, db, None)
}

pub(super) fn view_authors_of(
    this: &View,
    db: &Connection,
    only: Option<&[(String, String)]>,
) -> rusqlite::Result<Vec<Author>> {
    if only.is_some_and(<[_]>::is_empty) {
        return Ok(Vec::new());
    }
    let filter = only.map_or_else(String::new, |only| {
        format!(
            "AND (w.connection_id, w.person_id) IN (VALUES {})",
            vec!["(?,?)"; only.len()].join(",")
        )
    });
    let sql = format ! ("SELECT w.person_id, w.name, count(DISTINCT b.book_id), count(DISTINCT CASE WHEN s.book_count > 1 THEN s.upstream_id END), min(b.book_id),
                    w.connection_id
                FROM catalog_writer w
                JOIN catalog_book b ON b.connection_id=w.connection_id AND b.upstream_series=w.upstream_series AND b.upstream_chapter=w.upstream_chapter
                JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
                WHERE {}
                {filter}
                GROUP BY w.connection_id, w.person_id" , view_visible(this)) ;
    let args = only
        .unwrap_or_default()
        .iter()
        .flat_map(|(from, person)| [from, person]);
    let connections: Vec<&str> = this.sources.iter().map(|scope| scope.connection.as_str()).collect();
    let mut portraits = crate::people::portraits(db, &connections)?;
    let mut sort_names = crate::people::sort_names(db, &connections)?;
    let mut authors: Vec<(Filed, Author)> = db
        .prepare_cached(&sql)?
        .query_map(rusqlite::params_from_iter(args), |r| {
            let name: String = r.get(1)?;
            let who = (r.get::<_, String>(5)?, r.get::<_, String>(0)?);
            let sort_name = sort_names.remove(&who);
            let filed = sort_name
                .as_deref()
                .map_or_else(|| names::filed(&name), |given| names::filed_as(names::fold(given)));
            let author = Author {
                id: scoped(&who.0, &who.1),
                portrait: portraits.remove(&who),
                letter: filed.letter,
                sort_name,
                name,
                books: r.get(2)?,
                series: r.get(3)?,
                cover: r.get(4)?,
            };
            Ok((filed, author))
        })?
        .collect::<rusqlite::Result<_>>()?;
    added(this, db)?.credits.authors(this, db, &mut authors)?;
    authors.sort_by(|(a, one), (b, other)| (a.order(), &one.name).cmp(&(b.order(), &other.name)));
    Ok(authors.into_iter().map(|(_, author)| author).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qualifies_the_home_library_ids() {
        assert_eq!(qualify("12"), "12");
        assert_eq!(qualify("@x"), "@/@x");
        assert_eq!(parse("@/@x"), Some("@x"));
        assert_eq!(parse("12"), Some("12"));
        assert_eq!(parse("@/"), None);
    }
}
