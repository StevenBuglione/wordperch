//! The catalogue as a reader may see it (Kotlin `Catalog`'s queries): the books in their libraries and within their
//! age rating, searched, narrowed and ordered, a page at a time.
//!
//! Production serves one library (`LibraryWiring.shared = SharedLibraries.NONE`), so a reader's libraries are all
//! sections of the active one and `LibraryIds` reduces to [`qualify`] and [`parse`]. The SQL is Kotlin's, text for
//! text, so SQLite plans and orders it the same way.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, Row};
use wordperch_domain::kotlin;
use wordperch_library_protocol::AgeLimit;

use super::sync::sql_list;
use super::text;

/// What a reader may see: the active library's sections they may read, by the library's own ID, and their age limit.
#[derive(Debug, Clone)]
pub struct View {
    pub connection: String,
    pub sections: Vec<String>,
    pub age: Option<AgeLimit>,
}

/// An ID as the API writes it (`LibraryIds.qualify` for the active library): one that starts with `@` is escaped.
pub fn qualify(id: &str) -> String {
    if id.starts_with('@') {
        format!("@/{id}")
    } else {
        id.to_owned()
    }
}

/// The library's own ID for an API ID in the active library (`LibraryIds.parse`), or `None` for one that names
/// another library or nothing.
pub fn parse(id: &str) -> Option<&str> {
    if !id.starts_with('@') {
        return Some(id);
    }
    id.strip_prefix("@/").filter(|rest| !rest.is_empty())
}

impl View {
    /// `Catalog.visible` over `b` (`catalog_book`) and `s` (`catalog_series`).
    pub fn visible(&self) -> String {
        let libraries = if self.sections.is_empty() {
            "0".to_owned()
        } else {
            format!(
                "((b.connection_id={} AND s.library_id IN ({})))",
                sql_list(std::slice::from_ref(&self.connection)),
                sql_list(&self.sections)
            )
        };
        match self.age.filter(|a| a.rating > 0) {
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

    /// The ones of `ids` the reader may see (`Catalog.visibleBooks`), asked 400 at a time.
    pub fn visible_books(&self, db: &Connection, ids: &[String]) -> rusqlite::Result<Vec<String>> {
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
                self.visible()
            );
            let mut statement = db.prepare(&sql)?;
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

/// One book of the catalogue (`CatalogBook`): IDs as the API writes them.
#[derive(Debug, Clone)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub upstream_series: String,
    /// The book within its Kavita series, `0` for the series' only book.
    pub upstream_chapter: String,
    pub number: Option<f64>,
    pub position: i64,
    pub summary: Option<String>,
    pub genres: Vec<String>,
    pub year: Option<i32>,
    pub language: Option<String>,
    pub isbn: Option<String>,
    /// The words and pages Kavita counted, 0 when it didn't.
    pub word_count: i64,
    pub pages: i32,
    /// The series' name, for a series of more than one book.
    pub series_name: Option<String>,
    pub series_books: i64,
    pub library_id: String,
    /// Each writer's ID and name, in the book's order.
    pub writers: Vec<(String, String)>,
    pub age_rating: i64,
}

impl Book {
    pub fn author(&self) -> Option<&str> {
        self.writers.first().map(|(_, name)| name.as_str())
    }
}

fn strings(raw: Option<String>) -> Vec<String> {
    raw.and_then(|r| serde_json::from_str::<Vec<String>>(&r).ok())
        .unwrap_or_default()
        .iter()
        .filter_map(|g| text::genre_name(g))
        .collect()
}

/// `readBook` over [`BOOK_COLUMNS`], with the age rating in column `age`.
fn read_book(r: &Row<'_>, age: usize) -> rusqlite::Result<Book> {
    let writers: Option<String> = r.get(18)?;
    let writers = writers.map_or_else(Vec::new, |w| {
        w.split('\u{1e}')
            .filter_map(|pair| {
                let parts: Vec<&str> = pair.split('\u{1f}').collect();
                (parts.len() == 2).then(|| (qualify(parts[0]), parts[1].to_owned()))
            })
            .collect()
    });
    let count: i64 = r.get(16)?;
    let summary: Option<String> = r.get(6)?;
    Ok(Book {
        id: r.get(0)?,
        title: r.get(1)?,
        upstream_series: qualify(&r.get::<_, String>(2)?),
        upstream_chapter: r.get(3)?,
        number: r.get(4)?,
        position: r.get(5)?,
        summary: summary.map(|s| text::plain_text(&s)).filter(|s| !kotlin::is_blank(s)),
        genres: strings(r.get(7)?),
        year: r.get(8)?,
        language: r.get(9)?,
        isbn: r.get(10)?,
        word_count: r.get::<_, Option<i64>>(11)?.unwrap_or(0),
        pages: r.get::<_, Option<i32>>(12)?.unwrap_or(0),
        series_name: if count > 1 { Some(r.get(15)?) } else { None },
        series_books: count,
        library_id: qualify(&r.get::<_, String>(17)?),
        writers,
        age_rating: r.get(age)?,
    })
}

/// A value of a book's place in an order, as a cursor carries it: Kotlin binds a `Long`, `Double` or `String`.
#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    Int(i64),
    Real(f64),
    Text(String),
}

impl Key {
    /// As Kotlin binds it: `setLong`, `setDouble` or `setString`.
    fn value(&self) -> Value {
        match self {
            Self::Int(n) => Value::Integer(*n),
            Self::Real(n) => Value::Real(*n),
            Self::Text(t) => Value::Text(t.clone()),
        }
    }

    fn read(value: ValueRef<'_>) -> rusqlite::Result<Self> {
        Ok(match value {
            ValueRef::Integer(n) => Self::Int(n),
            ValueRef::Real(n) => Self::Real(n),
            ValueRef::Text(t) => Self::Text(String::from_utf8_lossy(t).into_owned()),
            ValueRef::Null | ValueRef::Blob(_) => {
                return Err(rusqlite::Error::InvalidColumnType(
                    0,
                    "an order key".into(),
                    value.data_type(),
                ));
            }
        })
    }
}

/// A smart shelf's rules as an SQL condition over `b` and `s`, with its arguments (`RuleCondition`).
#[derive(Debug, Clone, Default)]
pub struct Condition {
    pub sql: String,
    pub args: Vec<Key>,
}

/// What to list (`BookQuery`).
#[derive(Debug, Clone)]
pub struct Query {
    pub text: Option<String>,
    pub author: Option<String>,
    pub series: Option<String>,
    pub only: Option<Vec<String>>,
    pub except: Option<Vec<String>>,
    pub sort: String,
    pub offset: i64,
    pub limit: i64,
    pub rules: Option<Condition>,
    pub collection: Option<String>,
    pub after: Option<Vec<Key>>,
    pub counted: bool,
}

impl Default for Query {
    fn default() -> Self {
        Self {
            text: None,
            author: None,
            series: None,
            only: None,
            except: None,
            sort: "added".into(),
            offset: 0,
            limit: 30,
            rules: None,
            collection: None,
            after: None,
            counted: false,
        }
    }
}

/// A page of books, with each one's place in the order (`BookPage`).
#[derive(Debug, Clone, Default)]
pub struct Page {
    pub rows: Vec<Book>,
    pub total: Option<i64>,
    pub keys: Vec<Vec<Key>>,
}

/// SQL built a piece at a time, with each piece's arguments in the order they bind.
#[derive(Debug, Default, Clone)]
struct Sql {
    text: String,
    args: Vec<Value>,
}

impl Sql {
    fn add(&mut self, sql: &str, values: impl IntoIterator<Item = Key>) -> &mut Self {
        self.text.push_str(sql);
        self.args.extend(values.into_iter().map(|k| k.value()));
        self
    }

    fn text(&mut self, sql: &str) -> &mut Self {
        self.add(sql, [])
    }

    fn part(&mut self, p: &Part) -> &mut Self {
        self.add(&p.sql, p.args.iter().cloned())
    }

    /// `Sql.after`: a tuple comparison that runs high to low where a part does.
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

/// One part of an order (`OrderPart`).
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

/// `orderOf`: the order of `sort`, made total by the book's series and place in it, after a search's rank.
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

static TERMS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]+").unwrap_or_else(|_| unreachable!()));

/// The words of a search, as the index splits them, at most eight (`searchTerms`).
pub fn search_terms(text: &str) -> Vec<&str> {
    TERMS.find_iter(text).map(|m| m.as_str()).take(8).collect()
}

/// A full-text query for `text`: every word, each as the start of a word, in `columns` or anywhere (`ftsQuery`).
pub fn fts_query(text: &str, columns: Option<&str>) -> Option<String> {
    let terms = search_terms(text);
    if terms.is_empty() {
        return None;
    }
    let all = terms
        .iter()
        .map(|t| format!("\"{t}\"*"))
        .collect::<Vec<_>>()
        .join(" AND ");
    Some(columns.map_or_else(|| all.clone(), |c| format!("{{{c}}} : ({all})")))
}

/// "Frank Herbert" sorts under H; "Le Guin, Ursula K." already leads with the surname (`surnameKey`).
pub fn surname_key(name: &str) -> String {
    let n = kotlin::trim(name).to_lowercase();
    if n.contains(',') {
        return n;
    }
    // Java's `\s+`: ASCII whitespace only.
    let parts: Vec<&str> = n
        .split([' ', '\t', '\n', '\u{0B}', '\u{0C}', '\r'])
        .filter(|p| !p.is_empty())
        .collect();
    match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{last} {}", rest.join(" ")),
        _ => n,
    }
}

fn marks(n: usize) -> String {
    vec!["?"; n].join(",")
}

impl View {
    /// `conditionOf`: the condition for `query`'s books among those the reader may see, or `None` when it can match
    /// none.
    fn condition(&self, query: &Query) -> Option<Sql> {
        let mut sql = Sql::default();
        sql.text(&self.visible());
        if let Some(id) = &query.author {
            let (from, person) = self.parsed(id);
            sql.add(" AND b.connection_id=? AND EXISTS (SELECT 1 FROM catalog_writer w WHERE w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter AND w.person_id=?)", [Key::Text(from), Key::Text(person)]);
        }
        if let Some(id) = &query.series {
            let (from, series) = self.parsed(id);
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
        if let Some(text) = query.text.as_deref().map(kotlin::trim).filter(|t| !t.is_empty()) {
            let matched = fts_query(text, None)?;
            sql.add(
                " AND b.rowid IN (SELECT rowid FROM catalog_search WHERE catalog_search MATCH ?)",
                [Key::Text(matched)],
            );
        }
        Some(sql)
    }

    /// `ids.parse(id) ?: ("" to "")`: the library and its own ID.
    fn parsed(&self, id: &str) -> (String, String) {
        parse(id).map_or_else(Default::default, |own| (self.connection.clone(), own.to_owned()))
    }

    /// A page of the books the reader may see, narrowed and ordered as `query` says (`Catalog.books`).
    pub fn books(&self, db: &Connection, query: &Query) -> rusqlite::Result<Page> {
        let Some(condition) = self.condition(query) else {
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
            Some(db.query_row(&sql.text, rusqlite::params_from_iter(&sql.args), |r| r.get(0))?)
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
        let mut statement = db.prepare(&sql)?;
        let mut rows = statement.query(rusqlite::params_from_iter(keys.iter().map(|(row, _)| row)))?;
        while let Some(r) = rows.next()? {
            by_row.insert(r.get(21)?, read_book(r, 22)?);
        }
        // A book removed between the two reads is left out, with its place.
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

    /// How many of `query`'s books there are, and how many of them are in each of `groups` (`Catalog.counts`).
    pub fn counts(&self, db: &Connection, query: &Query, groups: &[&[String]]) -> rusqlite::Result<Vec<i64>> {
        let Some(condition) = self.condition(query) else {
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
        db.query_row(&sql.text, rusqlite::params_from_iter(&sql.args), |r| {
            (0..=groups.len()).map(|i| r.get(i)).collect()
        })
    }
}

/// `rankOf`: a search ranks exact and leading title matches, then series matches, first.
fn rank_of(query: &Query) -> Option<Part> {
    let text = query
        .text
        .as_deref()
        .map(kotlin::trim)
        .filter(|t| !t.is_empty())?
        .to_lowercase();
    let prefix = text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_") + "%";
    Some(Part {
        sql: "CASE WHEN lower(b.title)=? THEN 0 WHEN lower(b.title) LIKE ? ESCAPE '\\' THEN 1 WHEN lower(s.name) LIKE ? ESCAPE '\\' THEN 2 ELSE 3 END".into(),
        descending: false,
        args: vec![Key::Text(text), Key::Text(prefix.clone()), Key::Text(prefix)],
    })
}

/// The page's rows in order, each with its place: sorted on the order's keys alone.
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
    let mut statement = db.prepare(&page.text)?;
    let mut rows = statement.query(rusqlite::params_from_iter(&page.args))?;
    let mut keys = Vec::new();
    while let Some(r) = rows.next()? {
        let key = (0..parts.len())
            .map(|i| Key::read(r.get_ref(i + 1)?))
            .collect::<rusqlite::Result<Vec<_>>>()?;
        keys.push((r.get(0)?, key));
    }
    Ok(keys)
}

/// A series of more than one book (`CatalogSeries`).
#[derive(Debug, Clone)]
pub struct Series {
    pub id: String,
    pub name: String,
    pub books: i64,
    pub author: Option<String>,
    pub first_year: Option<i32>,
    pub last_year: Option<i32>,
    pub first_book: Option<String>,
}

/// A writer of books the reader may see (`CatalogAuthor`).
#[derive(Debug, Clone)]
pub struct Author {
    pub id: String,
    pub name: String,
    pub books: i64,
    pub series: i64,
    pub cover: Option<String>,
}

impl View {
    /// Series with more than one book the reader may see, A to Z (`Catalog.series`); with `matched`, a full-text
    /// query, only those whose name or writers it matches.
    pub fn series(&self, db: &Connection, matched: Option<&str>) -> rusqlite::Result<Vec<Series>> {
        let filter = if matched.is_some() {
            "AND (s.connection_id, s.upstream_id) IN (SELECT m.connection_id, m.upstream_series FROM catalog_search f
                JOIN catalog_book m ON m.rowid = f.rowid WHERE catalog_search MATCH ?)"
        } else {
            ""
        };
        let sql = format!(
            "SELECT s.upstream_id, s.name, count(*), min(b.release_year), max(b.release_year), s.added_at, s.first_book, s.author, s.connection_id
            FROM catalog_series s JOIN catalog_book b ON b.connection_id=s.connection_id AND b.upstream_series=s.upstream_id
            WHERE s.book_count > 1 AND {}
            {filter}
            GROUP BY s.connection_id, s.upstream_id ORDER BY s.sort_name, s.connection_id={} DESC",
            self.visible(),
            sql_list(std::slice::from_ref(&self.connection))
        );
        let mut statement = db.prepare(&sql)?;
        let read = |r: &Row<'_>| {
            Ok(Series {
                id: qualify(&r.get::<_, String>(0)?),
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

    /// Writers of books the reader may see, by surname, with how many of their books there are (`Catalog.authors`).
    pub fn authors(&self, db: &Connection) -> rusqlite::Result<Vec<Author>> {
        self.authors_of(db, None)
    }

    /// [`Self::authors`]; with `only`, just those writers, by library and the library's person ID.
    pub(super) fn authors_of(
        &self,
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
        let sql = format!(
            "SELECT w.person_id, w.name, count(DISTINCT b.book_id), count(DISTINCT CASE WHEN s.book_count > 1 THEN s.upstream_id END), min(b.book_id),
                    w.connection_id
                FROM catalog_writer w
                JOIN catalog_book b ON b.connection_id=w.connection_id AND b.upstream_series=w.upstream_series AND b.upstream_chapter=w.upstream_chapter
                JOIN catalog_series s ON s.connection_id=b.connection_id AND s.upstream_id=b.upstream_series
                WHERE {}
                {filter}
                GROUP BY w.connection_id, w.person_id",
            self.visible()
        );
        let args = only
            .unwrap_or_default()
            .iter()
            .flat_map(|(from, person)| [from, person]);
        let mut authors: Vec<Author> = db
            .prepare(&sql)?
            .query_map(rusqlite::params_from_iter(args), |r| {
                Ok(Author {
                    id: qualify(&r.get::<_, String>(0)?),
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

    /// May the reader see `book` (`Catalog.allows`)?
    pub fn allows(&self, book: &Book) -> bool {
        if !self.sections.iter().any(|s| qualify(s) == book.library_id) {
            return false;
        }
        match self.age.filter(|a| a.rating > 0) {
            None => true,
            Some(age) if book.age_rating <= 0 => age.include_unrated,
            Some(age) => book.age_rating <= i64::from(age.rating),
        }
    }
}

/// The series of each of these books, the active library's copy kept (`Catalog.seriesOf`), in Kotlin's `buildMap`
/// order: each book where its first row came, holding its last row's series.
pub fn series_of(db: &Connection, connection: &str, books: &[String]) -> rusqlite::Result<Vec<(String, String)>> {
    if books.is_empty() {
        return Ok(Vec::new());
    }
    let sql = format!(
        "SELECT book_id, upstream_series, connection_id FROM catalog_book WHERE book_id IN ({}) ORDER BY connection_id=?",
        marks(books.len())
    );
    let args: Vec<&str> = books.iter().map(String::as_str).chain([connection]).collect();
    let mut out: Vec<(String, String)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut statement = db.prepare(&sql)?;
    let mut rows = statement.query(rusqlite::params_from_iter(args))?;
    while let Some(r) = rows.next()? {
        let (book, series): (String, String) = (r.get(0)?, qualify(&r.get::<_, String>(1)?));
        if let Some(&i) = at.get(&book) {
            out[i].1 = series;
        } else {
            at.insert(book.clone(), out.len());
            out.push((book, series));
        }
    }
    Ok(out)
}

/// The writers of each of these books, by book (`Catalog.writersOf`).
pub fn writers_of(db: &Connection, books: &[String]) -> rusqlite::Result<HashMap<String, Vec<String>>> {
    if books.is_empty() {
        return Ok(HashMap::new());
    }
    let sql = format!(
        "SELECT b.book_id, w.person_id, b.connection_id FROM catalog_book b
            JOIN catalog_writer w ON w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter
            WHERE b.book_id IN ({})",
        marks(books.len())
    );
    let mut out: HashMap<String, Vec<String>> = HashMap::new();
    let mut statement = db.prepare(&sql)?;
    let mut rows = statement.query(rusqlite::params_from_iter(books))?;
    while let Some(r) = rows.next()? {
        out.entry(r.get(0)?).or_default().push(qualify(&r.get::<_, String>(1)?));
    }
    Ok(out)
}

/// One book, the active library's copy first (`Catalog.book`); callers check the reader may see it.
pub fn book(db: &Connection, connection: &str, id: &str) -> rusqlite::Result<Option<Book>> {
    use rusqlite::OptionalExtension as _;
    db.query_row(
        &format!(
            "SELECT {BOOK_COLUMNS}, b.age_rating {JOINED} WHERE b.book_id=? ORDER BY b.connection_id=? DESC LIMIT 1"
        ),
        [id, connection],
        |r| read_book(r, 21),
    )
    .optional()
}

/// The catalogue's row for one copy of a book (`Catalog.bookByCopy`); callers check the reader may see it.
pub fn book_by_copy(db: &Connection, id: &str, copy: &str) -> rusqlite::Result<Option<Book>> {
    use rusqlite::OptionalExtension as _;
    db.query_row(
        &format!("SELECT {BOOK_COLUMNS}, b.age_rating {JOINED} WHERE b.book_id=? AND b.copy_id=?"),
        [id, copy],
        |r| read_book(r, 21),
    )
    .optional()
}

/// `each` for any of `ids` on `connection`, or `0` for none.
fn any_of(ids: &[&str], connection: &str, args: &mut Vec<Key>, each: &str) -> String {
    if ids.is_empty() {
        return "0".into();
    }
    let all: Vec<&str> = ids
        .iter()
        .map(|id| {
            args.push(Key::Text(connection.to_owned()));
            args.push(Key::Text((*id).to_owned()));
            each
        })
        .collect();
    format!("({})", all.join(" OR "))
}

/// A smart shelf's rules as SQL over `b` and `s` for `reader` reading `wpm` words a minute, on UTC day `today`
/// (`Catalog.ruleCondition`).
pub fn rule_condition(
    rules: &crate::shelves::Rules,
    connection: &str,
    reader: &str,
    wpm: i64,
    today: i64,
) -> Condition {
    let mut parts: Vec<String> = Vec::new();
    let mut args: Vec<Key> = Vec::new();
    let text = |s: &str| Key::Text(s.to_owned());
    if !rules.authors.is_empty() {
        let people: Vec<&str> = rules.authors.iter().filter_map(|a| parse(a)).collect();
        parts.push(any_of(&people, connection, &mut args, "(b.connection_id=? AND EXISTS (SELECT 1 FROM catalog_writer w WHERE w.connection_id=b.connection_id AND w.upstream_series=b.upstream_series AND w.upstream_chapter=b.upstream_chapter AND w.person_id=?))"));
    }
    if !rules.series.is_empty() {
        let series: Vec<&str> = rules.series.iter().filter_map(|a| parse(a)).collect();
        parts.push(any_of(
            &series,
            connection,
            &mut args,
            "(b.connection_id=? AND b.upstream_series=?)",
        ));
    }
    if !rules.genres.is_empty() {
        let mut names: Vec<String> = Vec::new();
        for genre in &rules.genres {
            let name = kotlin::trim(kotlin::trim(genre).trim_start_matches('#')).to_lowercase();
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        let list = if names.is_empty() {
            "NULL".to_owned()
        } else {
            marks(names.len())
        };
        parts.push(format!(
            "EXISTS (SELECT 1 FROM json_each(b.genres) g WHERE lower(g.value) IN ({list}))"
        ));
        args.extend(names.into_iter().map(Key::Text));
    }
    if !rules.formats.is_empty() {
        parts.push(format!("b.format IN ({})", marks(rules.formats.len())));
        args.extend(rules.formats.iter().map(|f| text(f)));
    }
    if !rules.ratings.is_empty() {
        let given: Vec<&String> = rules.ratings.iter().filter(|r| *r != "unrated").collect();
        let mut any: Vec<String> = Vec::new();
        if !given.is_empty() {
            any.push(format!("EXISTS (SELECT 1 FROM reader_book_rating r WHERE r.principal_id=? AND r.book_id=b.book_id AND r.rating IN ({}))", marks(given.len())));
            args.push(text(reader));
            args.extend(given.iter().map(|g| text(g)));
        }
        if rules.ratings.iter().any(|r| r == "unrated") {
            any.push(
                "NOT EXISTS (SELECT 1 FROM reader_book_rating r WHERE r.principal_id=? AND r.book_id=b.book_id)".into(),
            );
            args.push(text(reader));
        }
        parts.push(format!("({})", any.join(" OR ")));
    }
    if let Some(days) = rules.added_within_days {
        parts.push("substr(b.added_at, 1, 10) >= ?".into());
        args.push(Key::Text(wordperch_domain::java::local_date(today - i64::from(days))));
    }
    let per_hour = 60 * wpm;
    // `(hours * perHour).toLong().coerceAtMost(Int.MAX_VALUE)`, bound as an `Int`.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "Kotlin's Double.toLong"
    )]
    let words = |hours: f64| Key::Int(((hours * per_hour as f64) as i64).min(i64::from(i32::MAX)));
    if let Some(min) = rules.min_hours {
        parts.push("b.word_count > 0 AND b.word_count >= ?".into());
        args.push(words(min.0));
    }
    if let Some(max) = rules.max_hours {
        parts.push("b.word_count > 0 AND b.word_count <= ?".into());
        args.push(words(max.0));
    }
    if !rules.libraries.is_empty() {
        let sections: Vec<String> = rules
            .libraries
            .iter()
            .filter_map(|l| parse(l).map(str::to_owned))
            .collect();
        parts.push(if sections.is_empty() {
            "0".into()
        } else {
            format!(
                "((b.connection_id={} AND s.library_id IN ({})))",
                sql_list(&[connection.to_owned()]),
                sql_list(&sections)
            )
        });
    }
    if parts.is_empty() {
        parts.push("1".into());
    }
    Condition {
        sql: parts.join(" AND "),
        args,
    }
}

/// What the catalogue keeps of a series' expected book count (`SeriesTotal`); `fresh` when there's no need to ask
/// the library again.
#[derive(Debug, Clone)]
pub struct SeriesTotal {
    pub connection: String,
    pub upstream: String,
    pub total: Option<i32>,
    pub fresh: bool,
}

/// How long a series' expected count is trusted (`SERIES_TOTAL_SECONDS`).
const SERIES_TOTAL_SECONDS: i64 = 7 * 24 * 60 * 60;

/// Kotlin's `toLongOrNull` on a library's own series ID.
fn long_id(id: &str) -> Option<i64> {
    let digits = id.strip_prefix(['+', '-']).unwrap_or(id);
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| id.parse().ok())
        .flatten()
}

/// `Catalog.seriesTotal` for series `id` of the active library, read on its own connection.
pub fn series_total(db: &Connection, connection: &str, id: &str, now: i64) -> rusqlite::Result<Option<SeriesTotal>> {
    use rusqlite::OptionalExtension as _;
    let Some(series) = parse(id) else { return Ok(None) };
    let Some(upstream) = long_id(series) else {
        return Ok(None);
    };
    db.query_row(
        "SELECT total_count, total_for IS changed_at AND total_checked_at >= ? FROM catalog_series WHERE connection_id=? AND upstream_id=?",
        rusqlite::params![now - SERIES_TOTAL_SECONDS, connection, upstream],
        |r| {
            Ok(SeriesTotal {
                connection: connection.to_owned(),
                upstream: series.to_owned(),
                total: r.get(0)?,
                fresh: r.get::<_, Option<i64>>(1)? == Some(1),
            })
        },
    )
    .optional()
}

/// Keeps the count `total` just read for series `upstream`, for the series as it is now (`keepSeriesTotal`).
pub fn keep_series_total(
    db: &Connection,
    connection: &str,
    upstream: &str,
    total: Option<i32>,
    now: i64,
) -> rusqlite::Result<()> {
    let Some(id) = long_id(upstream) else { return Ok(()) };
    db.execute(
        "UPDATE catalog_series SET total_count=?, total_for=changed_at, total_checked_at=? WHERE connection_id=? AND upstream_id=?",
        rusqlite::params![total.filter(|t| (1..=100_000).contains(t)), now, connection, id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_every_word_as_a_prefix() {
        assert_eq!(fts_query("  ", None), None);
        assert_eq!(
            fts_query("Fennel & Fog", None).as_deref(),
            Some(r#""Fennel"* AND "Fog"*"#)
        );
        assert_eq!(
            fts_query("árbol", Some("title")).as_deref(),
            Some(r#"{title} : ("árbol"*)"#)
        );
        assert_eq!(search_terms("a b c d e f g h i j").len(), 8);
        assert_eq!(search_terms("Wren's Atlas, vol.2"), ["Wren", "s", "Atlas", "vol", "2"]);
    }

    #[test]
    fn sorts_writers_by_surname() {
        assert_eq!(surname_key(" Frank Herbert "), "herbert frank");
        assert_eq!(surname_key("Le Guin, Ursula K."), "le guin, ursula k.");
        assert_eq!(surname_key("Plato"), "plato");
        // Java's `\s` is ASCII: a no-break space joins the name.
        assert_eq!(surname_key("Ana\u{A0}Ruiz"), "ana\u{A0}ruiz");
    }

    #[test]
    fn qualifies_the_home_library_ids() {
        assert_eq!(qualify("12"), "12");
        assert_eq!(qualify("@x"), "@/@x");
        assert_eq!(parse("@/@x"), Some("@x"));
        assert_eq!(parse("12"), Some("12"));
        assert_eq!(parse("@/"), None);
        assert_eq!(long_id("+12"), Some(12));
        assert_eq!(long_id("1x"), None);
    }
}
