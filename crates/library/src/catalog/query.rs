mod lookup;
mod rules;
mod service;
mod terms;
mod totals;

use std::collections::HashMap;
use wordperch_store::CachedReads as _;

use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, Row};
use wordperch_core::utf16;

use super::sync::sql_list;
use super::text;
pub use lookup::{book, book_by_copy, series_of, writers_of};
pub use rules::rule_condition;
pub use terms::{fts_query, search_terms, surname_key};
pub use totals::{keep_series_total, series_total};
pub use wordperch_library_api::catalog::query::{Author, Book, Condition, Key, Page, Query, Series, SeriesTotal, View};
use wordperch_library_api::catalog::query::{Scope, resolve, scoped, section};

pub fn qualify(id: &str) -> String {
    scoped("", id)
}

pub fn parse(id: &str) -> Option<&str> {
    if !id.starts_with('@') {
        return Some(id);
    }
    id.strip_prefix("@/").filter(|rest| !rest.is_empty())
}

pub fn view_visible(this: &View) -> String {
    if this.sources.is_empty() {
        return "0".to_owned();
    }
    let clauses = this.sources.iter().map(scope_visible).collect::<Vec<_>>();
    format!("({})", clauses.join(" OR "))
}

fn scope_visible(this: &Scope) -> String {
    let libraries = if this.sections.is_empty() {
        "0".to_owned()
    } else {
        format!(
            "((b.connection_id={} AND s.library_id IN ({})))",
            sql_list(std::slice::from_ref(&this.connection)),
            sql_list(&this.sections)
        )
    };
    match this.age.filter(|a| a.rating > 0) {
        None => libraries,
        Some(age) => format!(
            "{libraries} AND (b.age_rating BETWEEN 1 AND {}{})",
            age.rating,
            if age.include_unrated {
                " OR b.age_rating <= 0"
            } else {
                ""
            }
        ),
    }
}

pub fn view_visible_books(this: &View, db: &Connection, ids: &[String]) -> rusqlite::Result<Vec<String>> {
    let mut distinct: Vec<&String> = Vec::new();
    for id in ids {
        if !distinct.contains(&id) {
            distinct.push(id);
        }
    }
    let mut seen = Vec::new();
    for chunk in distinct.chunks(400) {
        let marks = vec!["?"; chunk.len()].join(",");
        let sql = format!(
            "SELECT b.book_id {JOINED} WHERE {} AND b.book_id IN ({marks})",
            view_visible(this)
        );
        let mut statement = db.prepare_cached(&sql)?;
        let rows = statement.query_map(rusqlite::params_from_iter(chunk.iter()), |r| r.get::<_, String>(0))?;
        for row in rows {
            let id = row?;
            if !seen.contains(&id) {
                seen.push(id);
            }
        }
    }
    Ok(seen)
}

pub(super) const JOINED: &str =
    "FROM catalog_book b JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series";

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

fn key_value(this: &Key) -> Value {
    match this {
        Key::Int(n) => Value::Integer(*n),
        Key::Real(n) => Value::Real(*n),
        Key::Text(t) => Value::Text(t.clone()),
    }
}

fn key_read(value: ValueRef<'_>) -> rusqlite::Result<Key> {
    Ok(match value {
        ValueRef::Integer(n) => Key::Int(n),
        ValueRef::Real(n) => Key::Real(n),
        ValueRef::Text(t) => Key::Text(String::from_utf8_lossy(t).into_owned()),
        ValueRef::Null | ValueRef::Blob(_) => {
            return Err(rusqlite::Error::InvalidColumnType(
                0,
                "an order key".into(),
                value.data_type(),
            ));
        }
    })
}

#[derive(Debug, Default, Clone)]
struct Sql {
    text: String,
    args: Vec<Value>,
}

impl Sql {
    fn add(&mut self, sql: &str, values: impl IntoIterator<Item = Key>) -> &mut Self {
        self.text.push_str(sql);
        self.args.extend(values.into_iter().map(|k| key_value(&k)));
        self
    }

    fn text(&mut self, sql: &str) -> &mut Self {
        self.add(sql, [])
    }

    fn part(&mut self, p: &Part) -> &mut Self {
        self.add(&p.sql, p.args.iter().cloned())
    }

    fn after(&mut self, parts: &[Part], after: &[Key]) {
        self.text(" AND (");
        for (i, p) in parts.iter().enumerate() {
            if i > 0 {
                self.text(" OR ");
            }
            self.text("(");
            for (j, prior) in parts.iter().enumerate().take(i) {
                self.part(prior);
                self.add(" IS ? AND ", after.get(j).cloned());
            }
            self.part(p);
            self.add(if p.descending { " < ?" } else { " > ?" }, after.get(i).cloned());
            self.text(")");
        }
        self.text(")");
    }
}

#[derive(Debug, Clone)]
struct Part {
    sql: String,
    descending: bool,
    args: Vec<Key>,
}

fn part(sql: &str) -> Part {
    Part {
        sql: sql.to_owned(),
        descending: false,
        args: Vec::new(),
    }
}

fn down(sql: &str) -> Part {
    Part {
        descending: true,
        ..part(sql)
    }
}

fn order_of(sort: &str, rank: Option<Part>, collection: Option<&str>) -> Vec<Part> {
    let place = || {
        vec![
            part("length(b.upstream_series)"),
            part("b.upstream_series"),
            part("b.position"),
            part("b.connection_id"),
        ]
    };
    let parts = match sort {
        "title" => [vec![part("b.sort_title")], place()].concat(),
        "author" => [
            vec![
                part("(b.author_key IS NULL)"),
                part("COALESCE(b.author_key, '')"),
                part("b.sort_title"),
            ],
            place(),
        ]
        .concat(),
        "series" => vec![
            part("b.position"),
            part("COALESCE(b.number, 0)"),
            part("b.connection_id"),
            part("b.upstream_series"),
        ],
        "shelf" => vec![
            Part {
                sql: "COALESCE((SELECT k.position FROM reader_shelf_book k WHERE k.shelf_id=? AND k.book_id=b.book_id), 2147483647)".into(),
                descending: false,
                args: vec![Key::Text(collection.unwrap_or_default().to_owned())],
            },
            part("b.book_id"),
            part("b.connection_id"),
        ],
        _ => vec![
            down("s.added_at"),
            down("length(b.upstream_series)"),
            down("b.upstream_series"),
            part("b.position"),
            part("b.connection_id"),
        ],
    };
    rank.into_iter().chain(parts).collect()
}

fn marks(n: usize) -> String {
    vec!["?"; n].join(",")
}

fn view_condition(this: &View, query: &Query) -> Option<Sql> {
    let mut sql = Sql::default();
    sql.text(&view_visible(this));
    if let Some(id) = &query.author {
        let (from, person) = view_parsed(this, id);
        sql . add (" AND b.connection_id=? AND EXISTS (SELECT 1 FROM catalog_writer w WHERE w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter AND w.person_id=?)" , [Key :: Text (from) , Key :: Text (person)]) ;
    }
    if let Some(id) = &query.series {
        let (from, series) = view_parsed(this, id);
        sql.add(
            " AND b.connection_id=? AND b.upstream_series=?",
            [Key::Text(from), Key::Text(series)],
        );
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
        sql.text = format!(
            "b.rowid IN (SELECT rowid FROM (SELECT b.rowid AS rowid, row_number() OVER (PARTITION BY b.book_id ORDER BY {PREFERENCE}) AS rank {JOINED} WHERE {inner}) WHERE rank=1)"
        );
    }
    Some(sql)
}

const PREFERENCE: &str = "COALESCE((SELECT p.rank FROM library_priority p WHERE p.connection_id=CASE WHEN b.connection_id='native-folders' THEN s.library_id ELSE b.connection_id END),(SELECT m.position FROM library_member m WHERE m.connection_id=CASE WHEN b.connection_id='native-folders' THEN s.library_id ELSE b.connection_id END),0), b.copy_id";

fn preferred(this: &View) -> String {
    let visible = view_visible(this);
    format!(
        " AND (NOT EXISTS (SELECT 1 FROM catalog_book other WHERE other.book_id=b.book_id AND other.copy_id<>b.copy_id) OR b.rowid IN (SELECT rowid FROM (SELECT b.rowid AS rowid, row_number() OVER (PARTITION BY b.book_id ORDER BY {PREFERENCE}) AS rank {JOINED} WHERE {visible}) WHERE rank=1))"
    )
}

fn view_parsed(this: &View, id: &str) -> (String, String) {
    let primary = this
        .sources
        .iter()
        .find(|s| !s.connection.starts_with("member-") && s.connection != "native-folders")
        .map_or("", |s| s.connection.as_str());
    resolve(primary, id).map_or_else(Default::default, |(source, local)| (source, local.to_owned()))
}

pub fn view_books(this: &View, db: &Connection, query: &Query) -> rusqlite::Result<Page> {
    let Some(condition) = view_condition(this, query) else {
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
    let parts = order_of(&query.sort, rank_of(query), query.collection.as_deref());
    let keys = page_keys(db, &parts, &condition, query)?;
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
    let mut statement = db.prepare_cached(&sql)?;
    let mut rows = statement.query(rusqlite::params_from_iter(keys.iter().map(|(row, _)| row)))?;
    while let Some(r) = rows.next()? {
        by_row.insert(r.get(21)?, read_book(r, 22)?);
    }
    let mut page = Page {
        total,
        ..Page::default()
    };
    for (row, key) in keys {
        if let Some(book) = by_row.remove(&row) {
            page.rows.push(book);
            page.keys.push(key);
        }
    }
    Ok(page)
}

pub fn view_counts(this: &View, db: &Connection, query: &Query, groups: &[&[String]]) -> rusqlite::Result<Vec<i64>> {
    let Some(condition) = view_condition(this, query) else {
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

fn rank_of(query: &Query) -> Option<Part> {
    let text = query
        .text
        .as_deref()
        .map(utf16::trim)
        .filter(|t| !t.is_empty())?
        .to_lowercase();
    let prefix = text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_") + "%";
    Some(Part {
        sql: "CASE WHEN lower(b.title)=? THEN 0 WHEN lower(b.title) LIKE ? ESCAPE '\\' THEN 1 WHEN lower(s.name) LIKE ? ESCAPE '\\' THEN 2 ELSE 3 END".into(),
        descending: false,
        args: vec![Key::Text(text), Key::Text(prefix.clone()), Key::Text(prefix)],
    })
}

fn page_keys(
    db: &Connection,
    parts: &[Part],
    condition: &Sql,
    query: &Query,
) -> rusqlite::Result<Vec<(i64, Vec<Key>)>> {
    let mut page = Sql::default();
    page.text("SELECT b.rowid");
    for p in parts {
        page.text(", ").part(p);
    }
    page.text(&format!(" {JOINED} WHERE "));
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
        if p.descending {
            page.text(" DESC");
        }
    }
    page.add(" LIMIT ? OFFSET ?", [Key::Int(query.limit), Key::Int(query.offset)]);
    let mut statement = db.prepare_cached(&page.text)?;
    let mut rows = statement.query(rusqlite::params_from_iter(&page.args))?;
    let mut keys = Vec::new();
    while let Some(r) = rows.next()? {
        let key = (0..parts.len())
            .map(|i| key_read(r.get_ref(i + 1)?))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        keys.push((r.get(0)?, key));
    }
    Ok(keys)
}

pub fn view_series(this: &View, db: &Connection, matched: Option<&str>) -> rusqlite::Result<Vec<Series>> {
    let filter = if matched.is_some() {
        "AND (s.connection_id, s.upstream_id) IN (SELECT m.connection_id, m.upstream_series FROM catalog_search f
                JOIN catalog_book m ON m.rowid = f.rowid WHERE catalog_search MATCH ?)"
    } else {
        ""
    };
    let sql = format ! ("SELECT s.upstream_id, s.name, count(*), min(b.release_year), max(b.release_year), s.added_at, s.first_book, s.author, s.connection_id
            FROM catalog_series s JOIN catalog_book b ON b.connection_id=s.connection_id AND b.upstream_series=s.upstream_id
            WHERE s.book_count > 1 AND {}
            {filter}
            GROUP BY s.connection_id, s.upstream_id ORDER BY s.sort_name, s.connection_id" , view_visible(this)) ;
    let mut statement = db.prepare_cached(&sql)?;
    let read = |r: &Row<'_>| {
        Ok(Series {
            id: scoped(&r.get::<_, String>(8)?, &r.get::<_, String>(0)?),
            name: r.get(1)?,
            books: r.get(2)?,
            author: r.get(7)?,
            first_year: r.get(3)?,
            last_year: r.get(4)?,
            first_book: r.get(6)?,
        })
    };
    match matched {
        Some(m) => statement.query_map([m], read)?.collect(),
        None => statement.query_map([], read)?.collect(),
    }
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
    let mut authors: Vec<Author> = db
        .prepare_cached(&sql)?
        .query_map(rusqlite::params_from_iter(args), |r| {
            Ok(Author {
                id: scoped(&r.get::<_, String>(5)?, &r.get::<_, String>(0)?),
                name: r.get(1)?,
                books: r.get(2)?,
                series: r.get(3)?,
                cover: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    authors.sort_by_cached_key(|a| (surname_key(&a.name), a.name.to_lowercase()));
    Ok(authors)
}

pub fn view_allows(this: &View, book: &Book) -> bool {
    let Some(this) = this.sources.iter().find(|source| {
        source
            .sections
            .iter()
            .any(|id| section(&source.connection, id) == book.library_id)
    }) else {
        return false;
    };
    match this.age.filter(|a| a.rating > 0) {
        None => true,
        Some(age) if book.age_rating <= 0 => age.include_unrated,
        Some(age) => book.age_rating <= i64::from(age.rating),
    }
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
