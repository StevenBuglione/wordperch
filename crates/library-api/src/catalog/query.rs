use std::collections::{BTreeSet, HashMap};
use wordperch_core::db::Db;
use wordperch_library_provider_api::AgeLimit;

#[derive(Debug, Clone)]
pub struct View {
    pub sources: Vec<Scope>,
    pub by_key: bool,
}

impl View {
    #[must_use]
    pub fn limit(&self) -> Option<&Self> {
        self.by_key.then_some(self)
    }
}

#[derive(Debug, Clone)]
pub struct Scope {
    pub connection: String,
    pub sections: Vec<String>,
    pub age: Option<AgeLimit>,
    pub listed: Option<Listed>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub reader: String,
    pub limit: AgeLimit,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Shown {
    pub limited: Vec<String>,
    pub series: BTreeSet<String>,
}

impl Shown {
    pub fn shows(&self, connection: &str, series: &str) -> bool {
        self.limited.iter().all(|c| c != connection) || self.series.contains(series)
    }
}

#[derive(Debug, Clone)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub upstream_series: String,
    pub upstream_chapter: String,
    pub number: Option<f64>,
    pub position: i64,
    pub summary: Option<String>,
    pub genres: Vec<String>,
    pub year: Option<i32>,
    pub language: Option<String>,
    pub isbn: Option<String>,
    pub word_count: i64,
    pub pages: i32,
    pub series_name: Option<String>,
    pub series_books: i64,
    pub library_id: String,
    pub writers: Vec<(String, String)>,
    pub age_rating: i64,
}

impl Book {
    pub fn author(&self) -> Option<&str> {
        self.writers.first().map(|(_, name)| name.as_str())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Key {
    Int(i64),
    Real(f64),
    Text(String),
}

#[derive(Debug, Clone, Default)]
pub struct Condition {
    pub sql: String,
    pub args: Vec<Key>,
}

pub const BY_LETTER: &str = "letter";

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
    pub genres: Option<Vec<String>>,
    pub least_words: Option<i64>,
    pub most_words: Option<i64>,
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
            genres: None,
            least_words: None,
            most_words: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Page {
    pub rows: Vec<Book>,
    pub total: Option<i64>,
    pub keys: Vec<Vec<Key>>,
    pub letters: Vec<(char, i64)>,
}

#[derive(Debug, Clone)]
pub struct Series {
    pub id: String,
    pub name: String,
    pub books: i64,
    pub author: Option<String>,
    pub first_year: Option<i32>,
    pub last_year: Option<i32>,
    pub first_book: Option<String>,
    pub letter: char,
}

#[derive(Debug, Clone)]
pub struct Author {
    pub id: String,
    pub name: String,
    pub letter: char,
    pub sort_name: Option<String>,
    pub books: i64,
    pub series: i64,
    pub cover: Option<String>,
    pub portrait: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SeriesTotal {
    pub connection: String,
    pub upstream: String,
    pub total: Option<i32>,
    pub summary: Option<String>,
    pub fresh: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grouping {
    Author,
    Series,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub id: String,
    pub number: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    pub id: String,
    pub books: Vec<Placed>,
    pub expected: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Genre {
    pub name: String,
    pub books: Vec<String>,
}

pub type Writers = HashMap<String, Vec<(String, String)>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brief {
    pub series: String,
    pub title: String,
    pub author: Option<String>,
    pub words: i64,
}

pub fn scoped(connection: &str, id: &str) -> String {
    if let Some(key) = connection.strip_prefix("member-") {
        format!("@{key}/{id}")
    } else if connection == "native-folders" {
        format!("@_/{id}")
    } else if id.starts_with('@') {
        format!("@/{id}")
    } else {
        id.to_owned()
    }
}

pub fn section(connection: &str, id: &str) -> String {
    if connection == "native-folders" {
        id.to_owned()
    } else {
        scoped(connection, id)
    }
}

pub fn resolve<'a>(connection: &str, id: &'a str) -> Option<(String, &'a str)> {
    if let Some(rest) = id.strip_prefix('@') {
        let (key, value) = rest.split_once('/')?;
        if value.is_empty() {
            return None;
        }
        match key {
            "_" => return Some(("native-folders".to_owned(), value)),
            "" => return Some((connection.to_owned(), value)),
            k if k.len() <= 16 && k.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) => {
                return Some((format!("member-{k}"), value));
            }
            _ => return None,
        }
    }
    Some((connection.to_owned(), id))
}

pub trait QueryCalls<D: Db> {
    fn qualify(id: &str) -> String;
    fn parse(id: &str) -> Option<&str>;
    fn view_visible_books(this: &View, db: &D::Conn, ids: &[String]) -> Result<Vec<String>, D::Error>;
    fn view_whole_books(this: &View, db: &D::Conn, ids: &[String]) -> Result<Vec<String>, D::Error>;
    fn fts_query(text: &str, columns: Option<&str>) -> Option<String>;
    fn view_books(this: &View, db: &D::Conn, query: &Query) -> Result<Page, D::Error>;
    fn view_counts(this: &View, db: &D::Conn, query: &Query, groups: &[&[String]]) -> Result<Vec<i64>, D::Error>;
    fn view_series(this: &View, db: &D::Conn, matched: Option<&str>) -> Result<Vec<Series>, D::Error>;
    fn view_authors(this: &View, db: &D::Conn) -> Result<Vec<Author>, D::Error>;
    fn view_groups(this: &View, db: &D::Conn, by: Grouping, only: Option<&[String]>) -> Result<Vec<Group>, D::Error>;
    fn view_genres(this: &View, db: &D::Conn) -> Result<Vec<Genre>, D::Error>;
    fn genre_spellings(db: &D::Conn, name: &str) -> Result<Vec<String>, D::Error>;
    fn view_ids(this: &View, db: &D::Conn, query: &Query) -> Result<Vec<String>, D::Error>;
    fn view_writers(this: &View, db: &D::Conn, books: &[&str]) -> Result<Writers, D::Error>;
    fn view_briefs(this: &View, db: &D::Conn, books: &[&str]) -> Result<HashMap<String, Brief>, D::Error>;
    fn view_permits(this: &View, book: &Book) -> bool;
    fn view_allows(this: &View, db: &D::Conn, book: &Book) -> Result<bool, D::Error>;
    fn view_shown(this: &View, db: &D::Conn) -> Result<Shown, D::Error>;
    fn view_borrows(this: &View, db: &D::Conn, lender: &str, book: &str) -> Result<bool, D::Error>;
    fn view_book(this: &View, db: &D::Conn, person: &str, id: &str) -> Result<Option<Book>, D::Error>;
    fn series_of(
        this: &View,
        db: &D::Conn,
        connection: &str,
        books: &[String],
    ) -> Result<Vec<(String, String)>, D::Error>;
    fn writers_of(this: &View, db: &D::Conn, books: &[String]) -> Result<HashMap<String, Vec<String>>, D::Error>;
    fn book(db: &D::Conn, connection: &str, id: &str) -> Result<Option<Book>, D::Error>;
    fn book_of(db: &D::Conn, person: &str, id: &str) -> Result<Option<Book>, D::Error>;
    fn book_by_copy(db: &D::Conn, id: &str, copy: &str) -> Result<Option<Book>, D::Error>;
    fn rule_condition(rules: &crate::shelves::Rules, connection: &str, reader: &str, wpm: i64, today: i64)
    -> Condition;
    fn series_total(db: &D::Conn, connection: &str, id: &str, now: i64) -> Result<Option<SeriesTotal>, D::Error>;
    fn keep_series_total(
        db: &D::Conn,
        connection: &str,
        upstream: &str,
        total: Option<i32>,
        summary: Option<&str>,
        now: i64,
    ) -> Result<(), D::Error>;
}
