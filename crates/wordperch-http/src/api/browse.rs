//! Browsing the catalogue once the reader's first sync finished (Kotlin `Library.catalogShelf`, `catalogSeries`,
//! `authorsFor`, `seriesDetailFor`, `authorDetailFor` and `previewShelf`): pages of books with their counts and
//! cursors, series and writers with where the reader is in each, one series or writer, and a smart shelf's preview.
//!
//! Before that sync finishes Kotlin lists the reader's books live from Kavita, with a per-process cache of writers;
//! those requests, and every page that continues a live list (`live.` cursors), still go to Kotlin.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use axum::http::StatusCode;
use axum::http::request::Parts;
use base64::Engine as _;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::{Value, json};
use wordperch_accounts::{Error, now, reader};
use wordperch_domain::kotlin;
use wordperch_library::catalog::query::{self, Book, Key, Query, View};
use wordperch_library::catalog::states::{self, BookState};
use wordperch_library::catalog::sync;
use wordperch_library::shelves::{self, JavaDouble};

use super::Api;
use super::account::{Stop, early, ok, token};
use super::catalog::{Reader, Upstream, reader, with_upstream};
use super::support::{error, query as param};

const PAGE: i64 = 30;
/// The longest shelf cursor a client may send back (`MAX_CURSOR`).
const MAX_CURSOR: usize = 1024;
/// The longest library ID a request may name (`LibraryIds.MAX`).
const MAX_ID: usize = 256 + 19;
const CURSOR_SECONDS: i64 = 15 * 60;
const DEFAULT_WPM: i64 = 250;

/// A library's own ID as Kotlin's `ProviderIdSerializer` writes it: a plain number as a number.
pub(super) fn provider_json<S: serde::Serializer>(id: &str, out: S) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(&wordperch_accounts::permissions::provider_id(id), out)
}

/// [`provider_json`] for an ID that may be absent.
#[expect(clippy::ref_option, reason = "serde's serialize_with passes the field by reference")]
pub(super) fn provider_json_opt<S: serde::Serializer>(id: &Option<String>, out: S) -> Result<S::Ok, S::Error> {
    match id {
        Some(id) => provider_json(id, out),
        None => out.serialize_none(),
    }
}

/// `providerIdParam`.
pub(super) fn provider_id(value: &str) -> bool {
    !value.is_empty() && kotlin::utf16_len(value) <= MAX_ID && !value.chars().any(kotlin::is_iso_control)
}

/// What a shelf asks for (`ShelfAsk`).
#[derive(Debug, Clone)]
pub(super) struct Ask {
    query: String,
    author: Option<String>,
    series: Option<String>,
    status: String,
    sort: String,
    shelf: Option<String>,
    wpm: Option<i64>,
}

/// Kotlin's `String.toIntOrNull`.
fn int(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<i32>().ok().map(i64::from)
}

/// `shelfAsk`, or `Err` with whether the query was one Rust can't read the way Ktor does.
fn shelf_ask(parts: &Parts) -> Result<Option<Ask>, Stop> {
    let uri = &parts.uri;
    if uri.query().is_some_and(|q| q.contains('%'))
        && uri
            .query()
            .is_some_and(|q| percent_encoding::percent_decode_str(q).decode_utf8().is_err())
    {
        return Err(Stop::Forward);
    }
    let get = |name: &str| param(uri, name).map(std::borrow::Cow::into_owned);
    let query = kotlin::trim(&get("query").unwrap_or_default()).to_owned();
    let id = |name: &str| match get(name) {
        None => Ok(None),
        Some(v) if provider_id(&v) => Ok(Some(v)),
        Some(_) => Err(()),
    };
    let (Ok(author), Ok(series)) = (id("author"), id("series")) else {
        return Ok(None);
    };
    let status = get("status").unwrap_or_else(|| "all".into());
    let shelf = match get("shelf") {
        None => None,
        Some(id) => {
            let units: Vec<u16> = id.encode_utf16().collect();
            let fits = (8..=64).contains(&units.len())
                && units
                    .iter()
                    .all(|&u| kotlin::unit_is_letter_or_digit(u) || u == u16::from(b'-') || u == u16::from(b'_'));
            if !fits {
                return Ok(None);
            }
            Some(id)
        }
    };
    let wpm = match get("wpm") {
        None => None,
        Some(w) => match int(&w).filter(|w| (60..=2400).contains(w)) {
            Some(w) => Some(w),
            None => return Ok(None),
        },
    };
    let sorts: &[&str] = if shelf.is_some() {
        &["added", "title", "author", "shelf"]
    } else {
        &["added", "title", "author"]
    };
    let sort = get("sort").unwrap_or_else(|| if shelf.is_some() { "shelf" } else { "added" }.into());
    if kotlin::utf16_len(&query) > 100
        || !["all", "reading", "unread", "finished"].contains(&status.as_str())
        || !sorts.contains(&sort.as_str())
    {
        return Ok(None);
    }
    Ok(Some(Ask {
        query,
        author,
        series,
        status,
        sort,
        shelf,
        wpm,
    }))
}

impl Ask {
    /// The cursor's scope: the source, the reader or TV it is bound to, and the filters (`cursorScope`).
    fn scope(&self, bound: &str, source: &str) -> String {
        let or_null = |v: &Option<String>| v.clone().unwrap_or_else(|| "null".into());
        format!(
            "{bound}{source}|{}|{}|{}|{}|{}",
            self.query,
            or_null(&self.author),
            or_null(&self.series),
            self.status,
            self.sort
        )
    }
}

/// A book on a shelf (`ShelfBook`, every field written).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ShelfBook {
    pub(super) id: String,
    title: String,
    library: String,
    author: Option<String>,
    progress_percent: i32,
    series: Option<String>,
    #[serde(serialize_with = "provider_json_opt")]
    series_id: Option<String>,
    number: Option<JavaDouble>,
    year: Option<i32>,
    pub(super) status: &'static str,
}

/// A book as an agent's `search_library` lists it (`Mcp.book`): what isn't known is left out.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentBook<'a> {
    id: &'a str,
    title: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<&'a str>,
    library: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    series: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    number: Option<JavaDouble>,
    #[serde(skip_serializing_if = "Option::is_none")]
    year: Option<i32>,
    status: &'a str,
    progress_percent: i32,
}

impl ShelfBook {
    /// The book as an agent's `search_library` lists it, as JSON.
    pub(super) fn agent(&self) -> String {
        let book = AgentBook {
            id: &self.id,
            title: &self.title,
            author: self.author.as_deref(),
            library: &self.library,
            series: self.series.as_deref(),
            number: self.number,
            year: self.year,
            status: self.status,
            progress_percent: self.progress_percent,
        };
        serde_json::to_string(&book).unwrap_or_default()
    }

    /// The book as a reading app's feed shows it.
    pub(super) fn opds(&self) -> wordperch_opds::Book {
        wordperch_opds::Book {
            id: self.id.clone(),
            title: self.title.clone(),
            library: self.library.clone(),
            author: self.author.clone(),
            series: self.series.clone(),
            number: self.number.map(|n| n.0),
            year: self.year,
        }
    }
}

/// `shelfBook`.
pub(super) fn shelf_book(book: &Book, libraries: &[(String, String)], state: Option<&BookState>) -> ShelfBook {
    ShelfBook {
        id: book.id.clone(),
        title: book.title.clone(),
        library: libraries
            .iter()
            .find(|(id, _)| *id == book.library_id)
            .map_or_else(String::new, |(_, name)| name.clone()),
        author: book.author().map(str::to_owned),
        progress_percent: state.map_or(0, |s| s.percent),
        series: book.series_name.clone(),
        series_id: (book.series_books > 1).then(|| book.upstream_series.clone()),
        number: book.number.map(JavaDouble),
        year: book.year,
        status: state.map_or("unread", |s| s.status),
    }
}

#[derive(Debug, Serialize)]
struct Counts {
    all: i64,
    reading: i64,
    unread: i64,
    finished: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Shelf {
    libraries: Vec<String>,
    books: Vec<ShelfBook>,
    next_cursor: Option<String>,
    total: Option<i64>,
    counts: Option<Counts>,
    syncing: Option<Value>,
}

/// Where a shelf continues (`ShelfCursor`).
#[derive(Debug, Clone)]
struct Cursor {
    page: i64,
    total: i64,
    after: Option<Vec<Key>>,
}

/// `cursorContext`: the cursor is bound to the library, the reader and their session (or "display"), and the scope.
/// A reader found without a session browses only as a reading app (`appGrant`), whose cursors are marked "app".
fn context(reader: &Reader, scope: &str) -> Vec<u8> {
    let session = if reader.grant.display {
        "display".to_owned()
    } else if reader.scheduled {
        "app".to_owned()
    } else {
        reader.grant.digest.iter().fold(String::new(), |mut hex, b| {
            use std::fmt::Write as _;
            let _ = write!(hex, "{b:02x}");
            hex
        })
    };
    format!("catalog/{}/{}/{session}/{scope}", reader.connection, reader.grant.id).into_bytes()
}

fn key_json(key: &Key) -> Value {
    match key {
        Key::Int(n) => json!(n),
        Key::Real(n) => json!(n),
        Key::Text(t) => json!(t),
    }
}

/// `encodeShelfCursor`.
fn encode(api: &Api, reader: &Reader, scope: &str, cursor: &Cursor) -> Result<String, Stop> {
    let aead = api.aead().ok_or(Stop::Forward)?;
    let mut body = serde_json::Map::new();
    body.insert("p".into(), json!(cursor.page));
    body.insert("t".into(), json!(cursor.total));
    if let Some(after) = &cursor.after {
        body.insert("k".into(), Value::Array(after.iter().map(key_json).collect()));
    }
    let plain = format!("{}:{}", now() + CURSOR_SECONDS, Value::Object(body));
    let sealed = aead
        .encrypt(plain.as_bytes(), &context(reader, scope))
        .map_err(|_| Stop::Fail(Error::Internal("a cursor could not be sealed")))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sealed))
}

/// `decodeShelfCursor`: any fault is `invalid_catalog_cursor`.
fn decode(api: &Api, reader: &Reader, scope: &str, value: &str) -> Result<Cursor, Stop> {
    let invalid = || Stop::Fail(Error::Failure("invalid_catalog_cursor"));
    let shaped = (24..=MAX_CURSOR).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !shaped {
        return Err(invalid());
    }
    let aead = api.aead().ok_or(Stop::Forward)?;
    let engine = base64::engine::GeneralPurpose::new(
        &base64::alphabet::URL_SAFE,
        base64::engine::GeneralPurposeConfig::new()
            .with_encode_padding(false)
            .with_decode_allow_trailing_bits(true)
            .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
    );
    let sealed = engine.decode(value).map_err(|_| invalid())?;
    let plain = aead.decrypt(&sealed, &context(reader, scope)).map_err(|_| invalid())?;
    let text = String::from_utf8_lossy(&plain);
    let (deadline, body) = text.split_once(':').ok_or_else(invalid)?;
    if int_long(deadline).is_none_or(|d| d <= now()) {
        return Err(invalid());
    }
    let body: Value = serde_json::from_str(body).map_err(|_| invalid())?;
    let page = body.get("p").and_then(Value::as_i64).ok_or_else(invalid)?;
    if !(2..=1000).contains(&page) {
        return Err(invalid());
    }
    let total = body.get("t").and_then(Value::as_i64).ok_or_else(invalid)?;
    let after = match body.get("k") {
        Some(Value::Array(keys)) => Some(
            keys.iter()
                .map(|k| match k {
                    Value::String(s) => Some(Key::Text(s.clone())),
                    Value::Number(n) => n.as_i64().map(Key::Int).or_else(|| n.as_f64().map(Key::Real)),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
                .ok_or_else(invalid)?,
        ),
        _ => None,
    };
    Ok(Cursor { page, total, after })
}

/// Kotlin's `String.toLongOrNull`.
fn int_long(text: &str) -> Option<i64> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// Whether the reader's catalogue is ready, read before anything is written: a reader whose isn't goes to Kotlin.
async fn ready(api: &Arc<Api>, reader: &Reader) -> Result<bool, Stop> {
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| store.read(|db| Ok(sync::ready(db, &p, &c)?)))
        .await?)
}

/// `readerView`: Kavita reached, then whether the catalogue is ready, read again as Kotlin reads it.
async fn view(api: &Arc<Api>, reader: &Reader) -> Result<(Upstream, View, bool), Stop> {
    let upstream = with_upstream(api, reader).await?;
    let view = upstream.view(&reader.connection);
    let is_ready = ready(api, reader).await?;
    Ok((upstream, view, is_ready))
}

/// The reader for a browse route, or Kotlin's when their catalogue isn't ready yet.
async fn ready_reader(api: &Arc<Api>, token: Option<String>, display: bool) -> Result<Reader, Stop> {
    let reader = reader(api, token, display).await?;
    require_ready(api, &reader).await?;
    Ok(reader)
}

/// Goes on once the reader's catalogue is ready; otherwise the request is Kotlin's, which lists the books live.
pub(super) async fn require_ready(api: &Arc<Api>, reader: &Reader) -> Result<(), Stop> {
    if ready(api, reader).await? {
        Ok(())
    } else {
        Err(forward(api, reader))
    }
}

/// Hands the request to Kotlin, whose `refresh` checks the catalogue's format for this reader as it reaches Kavita.
pub(super) fn forward(api: &Api, reader: &Reader) -> Stop {
    if api.config.catalog_syncs {
        super::catalog::format_checked(api, &reader.connection, &reader.grant.id);
    }
    Stop::Forward
}

/// The reader's reading and finished books.
fn split(states: &HashMap<String, BookState>) -> (Vec<String>, Vec<String>) {
    let of = |status: &str| {
        states
            .iter()
            .filter(|(_, s)| s.status == status)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>()
    };
    (of("reading"), of("finished"))
}

/// `GET /api/v2/books` and `GET /api/v2/display/books`.
pub(super) async fn books(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<axum::response::Response, Stop> {
    let shown = if display {
        Some(early(token(api, parts, true).await)?)
    } else {
        None
    };
    let cursor = param(&parts.uri, "cursor").map(std::borrow::Cow::into_owned);
    let ask = shelf_ask(parts)?;
    let Some(ask) = ask.filter(|_| cursor.as_ref().is_none_or(|c| kotlin::utf16_len(c) <= MAX_CURSOR)) else {
        return Err(Stop::Reply(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_catalog_query",
        )));
    };
    let token = match shown {
        Some(token) => token,
        None => early(token(api, parts, false).await)?,
    };
    if cursor.as_deref().is_some_and(|c| c.starts_with("live.")) {
        return Err(Stop::Forward);
    }
    let reader = ready_reader(api, token, display).await?;
    let bound = match &reader.device {
        Some(device) => format!("display/{device}/"),
        None => String::new(),
    };
    Ok(ok(&catalog_shelf(api, &reader, ask, cursor.as_deref(), &bound).await?))
}

/// `appShelf` for a reading app: one page of the reader's books with `status`, newest first, and the cursor for the
/// next. A list Kotlin keeps live (a `live.` cursor, a catalogue not ready) is Kotlin's.
pub(super) async fn app_shelf(
    api: &Arc<Api>,
    reader: &Reader,
    status: &str,
    cursor: Option<&str>,
) -> Result<(Vec<ShelfBook>, Option<String>), Stop> {
    if cursor.is_some_and(|c| c.starts_with("live.")) {
        return Err(Stop::Forward);
    }
    require_ready(api, reader).await?;
    let ask = Ask {
        query: String::new(),
        author: None,
        series: None,
        status: status.to_owned(),
        sort: "added".into(),
        shelf: None,
        wpm: None,
    };
    let shelf = catalog_shelf(api, reader, ask, cursor, "").await?;
    Ok((shelf.books, shelf.next_cursor))
}

/// `catalogShelf` from its `readerView` on: one page of the catalogue shelf with the cursor for the next, or Kotlin's
/// when the catalogue turned out not to be ready.
async fn catalog_shelf(
    api: &Arc<Api>,
    reader: &Reader,
    ask: Ask,
    cursor: Option<&str>,
    bound: &str,
) -> Result<Shelf, Stop> {
    let (upstream, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        return Err(forward(api, reader));
    }
    let scope = ask.scope(bound, "catalog");
    let at = cursor.map(|c| decode(api, reader, &scope, c)).transpose()?;
    let (r, libraries) = (reader.clone(), upstream.libraries.clone());
    let (shelf, next) = api
        .db(move |store| store.read(|db| shelf_page(db, &r, &view, &libraries, &ask, at.as_ref())))
        .await?;
    let next_cursor = next.map(|n| encode(api, reader, &scope, &n)).transpose()?;
    Ok(Shelf { next_cursor, ..shelf })
}

/// One page of the catalogue shelf, read as Kotlin reads it, with the cursor for the next.
fn shelf_page(
    db: &Connection,
    reader: &Reader,
    view: &View,
    libraries: &[(String, String)],
    ask: &Ask,
    at: Option<&Cursor>,
) -> wordperch_accounts::Result<(Shelf, Option<Cursor>)> {
    if !super::prepare::still(db, reader)? {
        return Err(Error::Failure("sign_in_required"));
    }
    let (grant, connection) = (&reader.grant, reader.connection.as_str());
    let states = states::reading_states(db, &grant.id, connection)?;
    let (reading, finished) = split(&states);
    let asked = Query {
        text: Some(ask.query.clone()),
        author: ask.author.clone(),
        series: ask.series.clone(),
        sort: ask.sort.clone(),
        ..Query::default()
    };
    let base = match &ask.shelf {
        Some(id) => shelf_query(db, &grant.id, connection, id, asked, &reading, &finished, ask.wpm)?,
        None => asked,
    };
    let wanted = if ask.shelf.is_some() {
        "all"
    } else {
        ask.status.as_str()
    };
    let counts = if at.is_some() {
        None
    } else {
        let n = view.counts(db, &base, &[&reading, &finished])?;
        Some(Counts {
            all: n[0],
            reading: n[1],
            unread: (n[0] - n[1] - n[2]).max(0),
            finished: n[2],
        })
    };
    let total = at.map_or_else(
        || {
            counts.as_ref().map_or(0, |c| match wanted {
                "reading" => c.reading,
                "finished" => c.finished,
                "unread" => c.unread,
                _ => c.all,
            })
        },
        |a| a.total,
    );
    let (rows, next) = rows(db, view, &states, base, wanted, at, total, &reading, &finished)?;
    let mut names: Vec<String> = libraries.iter().map(|(_, n)| n.clone()).collect();
    names.sort_by(|a, b| kotlin::compare(a, b));
    let books = rows
        .iter()
        .map(|b| shelf_book(b, libraries, states.get(&b.id)))
        .collect();
    let shelf = Shelf {
        libraries: names,
        books,
        next_cursor: None,
        total: Some(total),
        counts,
        syncing: None,
    };
    Ok((shelf, next))
}

/// The page's books and where the next page continues.
#[expect(clippy::too_many_arguments, reason = "the shelf's state, passed along")]
fn rows(
    db: &Connection,
    view: &View,
    states: &HashMap<String, BookState>,
    base: Query,
    wanted: &str,
    at: Option<&Cursor>,
    total: i64,
    reading: &[String],
    finished: &[String],
) -> rusqlite::Result<(Vec<Book>, Option<Cursor>)> {
    if wanted == "reading" {
        // The books being read come most recent first, as Home has them; there are few, so they page by number.
        let page = at.map_or(1, |a| a.page);
        let mut all = view
            .books(
                db,
                &Query {
                    only: Some(reading.to_vec()),
                    limit: 1000,
                    ..base
                },
            )?
            .rows;
        all.sort_by_key(|b| std::cmp::Reverse(states.get(&b.id).map_or(0, |s| s.recency)));
        let more = page * PAGE < i64::try_from(all.len()).unwrap_or(i64::MAX) && page < 1000;
        let skip = usize::try_from((page - 1) * PAGE).unwrap_or(usize::MAX);
        let rows = all.into_iter().skip(skip).take(30).collect();
        let next = more.then_some(Cursor {
            page: page + 1,
            total,
            after: None,
        });
        return Ok((rows, next));
    }
    let query = match wanted {
        "finished" => Query {
            only: Some(finished.to_vec()),
            ..base
        },
        "unread" => Query {
            except: Some([reading, finished].concat()),
            ..base
        },
        _ => base,
    };
    let found = view.books(
        db,
        &Query {
            after: at.and_then(|a| a.after.clone()),
            limit: PAGE + 1,
            ..query
        },
    )?;
    let more = found.rows.len() > 30;
    let next = more.then(|| Cursor {
        page: at.map_or(1, |a| a.page) + 1,
        total,
        after: found.keys.get(29).cloned(),
    });
    Ok((found.rows.into_iter().take(30).collect(), next))
}

/// `shelfQuery`: the query narrowed to one of the reader's collections or smart shelves, or one shared with them.
#[expect(clippy::too_many_arguments, reason = "Kotlin's arguments")]
fn shelf_query(
    db: &Connection,
    principal: &str,
    connection: &str,
    id: &str,
    query: Query,
    reading: &[String],
    finished: &[String],
    wpm: Option<i64>,
) -> wordperch_accounts::Result<Query> {
    let shelf = shelves::get(db, principal, connection, id)?;
    let sort = if query.sort == "shelf" {
        if shelf.sort == "manual" {
            "shelf".to_owned()
        } else {
            shelf.sort.clone()
        }
    } else {
        query.sort.clone()
    };
    if !shelf.smart() {
        return Ok(Query {
            only: Some(shelves::books(db, id)?),
            collection: Some(id.to_owned()),
            sort,
            ..query
        });
    }
    let rules = shelf.rules.clone().unwrap_or_default();
    Ok(rules_query(
        &rules,
        principal,
        connection,
        Query { sort, ..query },
        reading,
        finished,
        wpm,
    ))
}

/// `rulesQuery`: read state from the reader's own books, the rest in SQL.
fn rules_query(
    rules: &shelves::Rules,
    principal: &str,
    connection: &str,
    query: Query,
    reading: &[String],
    finished: &[String],
    wpm: Option<i64>,
) -> Query {
    let states: HashSet<&str> = rules.states.iter().map(String::as_str).collect();
    let (mut only, mut except) = (None, None);
    if !states.is_empty() && states.len() < 3 {
        let pick = |state: &str, books: &[String]| {
            if states.contains(state) {
                books.to_vec()
            } else {
                Vec::new()
            }
        };
        if states.contains("unread") {
            let skip_reading = if states.contains("reading") {
                Vec::new()
            } else {
                reading.to_vec()
            };
            let skip_finished = if states.contains("finished") {
                Vec::new()
            } else {
                finished.to_vec()
            };
            except = Some(union(skip_reading, skip_finished));
        } else {
            only = Some(union(pick("reading", reading), pick("finished", finished)));
        }
    }
    let speed = wpm.filter(|w| (60..=2400).contains(w)).unwrap_or(DEFAULT_WPM);
    Query {
        only,
        except,
        rules: Some(query::rule_condition(
            rules,
            connection,
            principal,
            speed,
            now().div_euclid(86_400),
        )),
        ..query
    }
}

/// Kotlin's `Set + Set`: each book once.
fn union(mut a: Vec<String>, b: Vec<String>) -> Vec<String> {
    for id in b {
        if !a.contains(&id) {
            a.push(id);
        }
    }
    a
}

/// `SeriesVolumes.missing`: the whole numbers from 1 up to the highest volume owned (or `expected`, when higher) that
/// no owned book carries; empty when the numbering can't be a run of volumes.
fn missing(owned: &[Option<f64>], expected: Option<i32>) -> Vec<i64> {
    let numbers: Vec<f64> = owned
        .iter()
        .flatten()
        .copied()
        .filter(|n| n.is_finite() && *n >= 0.0)
        .collect();
    #[expect(clippy::cast_possible_truncation, reason = "Kotlin's Double.toInt")]
    let wholes: HashSet<i64> = numbers
        .iter()
        .filter(|n| *n % 1.0 == 0.0 && **n >= 1.0)
        .map(|n| *n as i32)
        .map(i64::from)
        .collect();
    #[expect(clippy::cast_possible_truncation, reason = "Kotlin's Double.toInt")]
    let highest = numbers
        .iter()
        .copied()
        .reduce(f64::max)
        .map_or(0, |n| i64::from(n as i32));
    if highest > 1000 {
        return Vec::new();
    }
    let last = highest.max(expected.filter(|e| (1..=1000).contains(e)).map_or(0, i64::from));
    if last == 0 || numbers.is_empty() {
        return Vec::new();
    }
    let gaps: Vec<i64> = (1..=last).filter(|n| !wholes.contains(n)).collect();
    if gaps.len() > 100 { Vec::new() } else { gaps }
}

/// `inSeriesOrder`: numbered books by number, then the rest, each in the order given.
fn in_series_order(mut rows: Vec<Book>) -> Vec<Book> {
    rows.sort_by(|a, b| match (a.number, b.number) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, None) => std::cmp::Ordering::Equal,
    });
    rows
}

/// The first of the most frequent, as Kotlin's `groupingBy { }.eachCount().maxByOrNull { it.value }` finds it.
fn most<T: PartialEq + Clone>(items: impl IntoIterator<Item = T>) -> Option<T> {
    let mut counts: Vec<(T, usize)> = Vec::new();
    for item in items {
        match counts.iter_mut().find(|(known, _)| *known == item) {
            Some((_, n)) => *n += 1,
            None => counts.push((item, 1)),
        }
    }
    let mut best: Option<(T, usize)> = None;
    for (item, n) in counts {
        if best.as_ref().is_none_or(|(_, b)| n > *b) {
            best = Some((item, n));
        }
    }
    best.map(|(item, _)| item)
}

/// The first of those with the greatest `key` (`maxByOrNull`).
fn first_max<T>(items: impl IntoIterator<Item = T>, key: impl Fn(&T) -> i64) -> Option<T> {
    let mut best: Option<(T, i64)> = None;
    for item in items {
        let k = key(&item);
        if best.as_ref().is_none_or(|(_, b)| k > *b) {
            best = Some((item, k));
        }
    }
    best.map(|(item, _)| item)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SeriesGroup {
    #[serde(serialize_with = "provider_json")]
    pub(super) id: String,
    pub(super) name: String,
    pub(super) books: Option<i64>,
    pub(super) author: Option<String>,
    pub(super) cover: Option<String>,
    first_year: Option<i32>,
    last_year: Option<i32>,
    read: i64,
    status: &'static str,
}

/// `catalogSeriesOf`: each series with where the reader is in it.
fn series_groups(
    db: &Connection,
    connection: &str,
    view: &View,
    states: &HashMap<String, BookState>,
) -> rusqlite::Result<Vec<SeriesGroup>> {
    let ids: Vec<String> = states.keys().cloned().collect();
    let of = query::series_of(db, connection, &ids)?;
    Ok(view
        .series(db, None)?
        .into_iter()
        .map(|s| {
            let mine: Vec<(&String, &BookState)> = of
                .iter()
                .filter(|(_, series)| **series == s.id)
                .filter_map(|(book, _)| states.get(book).map(|state| (book, state)))
                .collect();
            let read = i64::try_from(mine.iter().filter(|(_, st)| st.status == "finished").count()).unwrap_or(0);
            let current = first_max(mine.iter().filter(|(_, st)| st.status == "reading"), |(_, st)| {
                st.recency
            });
            let label = if read >= s.books {
                "finished"
            } else if current.is_some() || read > 0 {
                "reading"
            } else {
                "unread"
            };
            SeriesGroup {
                id: s.id,
                name: s.name,
                books: Some(s.books),
                author: s.author,
                cover: current.map(|(book, _)| (*book).clone()).or(s.first_book),
                first_year: s.first_year,
                last_year: s.last_year,
                read,
                status: label,
            }
        })
        .collect())
}

/// `GET /api/v2/series` and its TV twin, once the reader's catalogue is ready.
pub(super) async fn series(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<axum::response::Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let reader = ready_reader(api, token, display).await?;
    let series = series_list(api, &reader).await?;
    Ok(ok(&json!({ "series": series })))
}

/// `catalogSeries` for a reader whose catalogue is ready (checked first), or Kotlin's when it turned out not to be.
pub(super) async fn series_list(api: &Arc<Api>, reader: &Reader) -> Result<Vec<SeriesGroup>, Stop> {
    let (_, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        return Err(forward(api, reader));
    }
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    let series = api
        .db(move |store| {
            store.read(|db| {
                let states = states::reading_states(db, &p, &c)?;
                Ok(series_groups(db, &c, &view, &states)?)
            })
        })
        .await?;
    Ok(series)
}

#[derive(Debug, Serialize)]
pub(super) struct AuthorRow {
    #[serde(serialize_with = "provider_json")]
    pub(super) id: String,
    pub(super) name: String,
    pub(super) books: Option<i64>,
    pub(super) series: Option<i64>,
    pub(super) cover: Option<String>,
    read: i64,
    status: &'static str,
}

/// `GET /api/v2/authors` and its TV twin, once the reader's catalogue is ready.
pub(super) async fn authors(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<axum::response::Response, Stop> {
    let token = early(token(api, parts, display).await)?;
    let reader = ready_reader(api, token, display).await?;
    let authors = author_list(api, &reader).await?;
    Ok(ok(&json!({ "authors": authors })))
}

/// `authorsFor` for a reader whose catalogue is ready (checked first), or Kotlin's when it turned out not to be.
pub(super) async fn author_list(api: &Arc<Api>, reader: &Reader) -> Result<Vec<AuthorRow>, Stop> {
    let (_, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        return Err(forward(api, reader));
    }
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    let authors = api
        .db(move |store| {
            store.read(|db| {
                let states = states::reading_states(db, &p, &c)?;
                let ids: Vec<String> = states.keys().cloned().collect();
                let mut read: HashMap<String, i64> = HashMap::new();
                let mut reading: HashSet<String> = HashSet::new();
                for (book, people) in query::writers_of(db, &ids)? {
                    let Some(state) = states.get(&book) else { continue };
                    for person in people {
                        match state.status {
                            "finished" => *read.entry(person).or_default() += 1,
                            "reading" => {
                                reading.insert(person);
                            }
                            _ => {}
                        }
                    }
                }
                Ok(view
                    .authors(db)?
                    .into_iter()
                    .map(|a| {
                        let done = read.get(&a.id).copied().unwrap_or(0);
                        let label = if (1..=done).contains(&a.books) {
                            "finished"
                        } else if reading.contains(&a.id) || done > 0 {
                            "reading"
                        } else {
                            "unread"
                        };
                        AuthorRow {
                            id: a.id,
                            name: a.name,
                            books: Some(a.books),
                            series: Some(a.series),
                            cover: a.cover,
                            read: done,
                            status: label,
                        }
                    })
                    .collect::<Vec<_>>())
            })
        })
        .await?;
    Ok(authors)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SeriesDetail {
    #[serde(serialize_with = "provider_json")]
    id: String,
    pub(super) name: String,
    author: Option<String>,
    #[serde(serialize_with = "provider_json_opt")]
    author_id: Option<String>,
    pub(super) books: Vec<ShelfBook>,
    summary: Option<String>,
    genres: Vec<String>,
    first_year: Option<i32>,
    last_year: Option<i32>,
    next: Option<String>,
    read: i64,
    missing: Vec<i64>,
}

/// The reader for a detail route: a catalogue that isn't ready is `catalog_not_ready`.
async fn detail_reader(
    api: &Arc<Api>,
    parts: &Parts,
    display: bool,
    id: &str,
    missing: &'static str,
) -> Result<(Reader, Upstream, View), Stop> {
    let token = early(token(api, parts, display).await)?;
    if !provider_id(id) {
        return Err(Stop::Reply(super::support::failure(&Error::Failure(missing))));
    }
    let reader = reader(api, token, display).await?;
    let (upstream, view) = detail_view(api, &reader).await?;
    Ok((reader, upstream, view))
}

/// The reader's library for a detail: a catalogue that isn't ready is `catalog_not_ready`.
async fn detail_view(api: &Arc<Api>, reader: &Reader) -> Result<(Upstream, View), Stop> {
    let (upstream, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        return Err(Stop::Fail(Error::Failure("catalog_not_ready")));
    }
    Ok((upstream, view))
}

/// `GET /api/v2/series/{id}` and its TV twin.
pub(super) async fn series_detail(
    api: &Arc<Api>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<axum::response::Response, Stop> {
    let (reader, upstream, view) = detail_reader(api, parts, display, &id, "series_not_found").await?;
    Ok(ok(&series_of(api, &reader, upstream, view, id).await?))
}

/// `seriesDetailFor` for a reading app: the series' books, in order.
pub(super) async fn app_series(api: &Arc<Api>, reader: &Reader, id: String) -> Result<SeriesDetail, Stop> {
    let (upstream, view) = detail_view(api, reader).await?;
    series_of(api, reader, upstream, view, id).await
}

/// One series with what the reader has read of it and, unless they hide them, the volumes missing from the library.
async fn series_of(
    api: &Arc<Api>,
    reader: &Reader,
    upstream: Upstream,
    view: View,
    id: String,
) -> Result<SeriesDetail, Stop> {
    let (p, c, libraries, i) = (
        reader.grant.id.clone(),
        reader.connection.clone(),
        upstream.libraries.clone(),
        id.clone(),
    );
    let (mut detail, hide) = api
        .db(move |store| store.read(|db| series_page(db, &p, &c, &view, &libraries, &i)))
        .await?;
    if !hide {
        let owned: Vec<Option<f64>> = detail.books.iter().map(|b| b.number.map(|n| n.0)).collect();
        let total = series_total(api, reader, &upstream, &id).await?;
        detail.missing = missing(&owned, total);
    }
    Ok(detail)
}

fn series_page(
    db: &Connection,
    principal: &str,
    connection: &str,
    view: &View,
    libraries: &[(String, String)],
    id: &str,
) -> wordperch_accounts::Result<(SeriesDetail, bool)> {
    let states = states::reading_states(db, principal, connection)?;
    let hide = wordperch_reading::account::preferences(db, principal)?
        .values
        .get("library.missingVolumes")
        .is_some_and(|v| v == "hide");
    let found = view.books(
        db,
        &Query {
            series: Some(id.to_owned()),
            sort: "series".into(),
            limit: 500,
            ..Query::default()
        },
    )?;
    let rows = in_series_order(found.rows);
    let Some(first) = rows.first() else {
        return Err(Error::Failure("series_not_found"));
    };
    let books: Vec<ShelfBook> = rows
        .iter()
        .map(|b| shelf_book(b, libraries, states.get(&b.id)))
        .collect();
    let author = most(rows.iter().flat_map(|b| b.writers.iter().cloned()));
    let next = first_max(books.iter().filter(|b| b.status == "reading"), |b| {
        states.get(&b.id).map_or(0, |s| s.recency)
    })
    .or_else(|| books.iter().find(|b| b.status != "finished"))
    .map(|b| b.id.clone());
    let mut genres: Vec<String> = Vec::new();
    for genre in rows.iter().flat_map(|b| b.genres.iter()) {
        if !genres.contains(genre) {
            genres.push(genre.clone());
        }
    }
    genres.truncate(5);
    let detail = SeriesDetail {
        id: id.to_owned(),
        name: first.series_name.clone().unwrap_or_else(|| first.title.clone()),
        author: author.as_ref().map(|(_, name)| name.clone()),
        author_id: author.map(|(id, _)| id),
        summary: rows.iter().find_map(|b| b.summary.clone()),
        genres,
        first_year: rows.iter().filter_map(|b| b.year).min(),
        last_year: rows.iter().filter_map(|b| b.year).max(),
        next,
        read: i64::try_from(books.iter().filter(|b| b.status == "finished").count()).unwrap_or(0),
        books,
        missing: Vec::new(),
    };
    Ok((detail, hide))
}

/// `seriesTotal`: the series' expected count, read from Kavita when the kept one is stale, waiting at most 2.5 s;
/// a slow or failed answer leaves the last count known.
async fn series_total(api: &Arc<Api>, reader: &Reader, upstream: &Upstream, id: &str) -> Result<Option<i32>, Stop> {
    let now = now();
    let (i, c) = (id.to_owned(), reader.connection.clone());
    let known = api
        .db(move |store| store.read(|db| Ok(query::series_total(db, &c, &i, now)?)))
        .await?;
    let Some(known) = known else { return Ok(None) };
    if known.fresh || known.connection != reader.connection {
        return Ok(known.total);
    }
    let read = tokio::time::timeout(
        std::time::Duration::from_millis(2500),
        upstream.kavita.series_total(&upstream.key, &known.upstream),
    )
    .await;
    let Ok(Ok(total)) = read else { return Ok(known.total) };
    let (c, u) = (known.connection.clone(), known.upstream.clone());
    api.db(move |store| store.write(|tx| Ok(query::keep_series_total(tx, &c, &u, total, now)?)))
        .await?;
    Ok(total)
}

#[derive(Debug, Serialize)]
pub(super) struct AuthorDetail {
    #[serde(serialize_with = "provider_json")]
    id: String,
    pub(super) name: String,
    pub(super) books: Vec<ShelfBook>,
    read: i64,
    reading: i64,
    series: i64,
}

/// `GET /api/v2/authors/{id}` and its TV twin: series first, each in its own order, then single books by year.
pub(super) async fn author_detail(
    api: &Arc<Api>,
    parts: &Parts,
    display: bool,
    id: String,
) -> Result<axum::response::Response, Stop> {
    let (reader, upstream, view) = detail_reader(api, parts, display, &id, "author_not_found").await?;
    Ok(ok(&author_of(api, &reader, &upstream, view, id).await?))
}

/// `authorDetailFor` for a reading app: the writer's books, series first.
pub(super) async fn app_author(api: &Arc<Api>, reader: &Reader, id: String) -> Result<AuthorDetail, Stop> {
    let (upstream, view) = detail_view(api, reader).await?;
    author_of(api, reader, &upstream, view, id).await
}

/// One writer's books, series first, each in its own order, then single books by year.
async fn author_of(
    api: &Arc<Api>,
    reader: &Reader,
    upstream: &Upstream,
    view: View,
    id: String,
) -> Result<AuthorDetail, Stop> {
    let (p, c, libraries) = (
        reader.grant.id.clone(),
        reader.connection.clone(),
        upstream.libraries.clone(),
    );
    let detail = api
        .db(move |store| {
            store.read(|db| {
                let states = states::reading_states(db, &p, &c)?;
                let query = Query {
                    author: Some(id.clone()),
                    sort: "title".into(),
                    limit: 1000,
                    ..Query::default()
                };
                let mut rows = view.books(db, &query)?.rows;
                let Some(first) = rows.first().cloned() else {
                    return Err(Error::Failure("author_not_found"));
                };
                rows.sort_by_cached_key(|b| {
                    (
                        b.series_name.is_none(),
                        b.series_name.as_ref().map(|n| n.to_lowercase()),
                        b.position,
                        b.year.unwrap_or(i32::MAX),
                        b.title.to_lowercase(),
                    )
                });
                let books: Vec<ShelfBook> = rows
                    .iter()
                    .map(|b| shelf_book(b, &libraries, states.get(&b.id)))
                    .collect();
                let name = first
                    .writers
                    .iter()
                    .find(|(w, _)| *w == id)
                    .map_or_else(|| first.author().unwrap_or_default().to_owned(), |(_, n)| n.clone());
                let distinct: HashSet<&String> = rows
                    .iter()
                    .filter(|r| r.series_books > 1)
                    .map(|r| &r.upstream_series)
                    .collect();
                let count =
                    |status: &str| i64::try_from(books.iter().filter(|b| b.status == status).count()).unwrap_or(0);
                Ok(AuthorDetail {
                    id,
                    name,
                    read: count("finished"),
                    reading: count("reading"),
                    series: i64::try_from(distinct.len()).unwrap_or(0),
                    books,
                })
            })
        })
        .await?;
    Ok(detail)
}

/// `searchFor`'s books for a reading app, once the reader's catalogue is ready: the 30 that match best, by title.
/// Before then Kotlin searches the library live.
pub(super) async fn app_search(api: &Arc<Api>, reader: &Reader, text: String) -> Result<Vec<ShelfBook>, Stop> {
    require_ready(api, reader).await?;
    let (upstream, view, is_ready) = view(api, reader).await?;
    if !is_ready {
        return Err(forward(api, reader));
    }
    let (p, c, libraries) = (
        reader.grant.id.clone(),
        reader.connection.clone(),
        upstream.libraries.clone(),
    );
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let states = states::reading_states(db, &p, &c)?;
                let query = Query {
                    text: Some(text),
                    sort: "title".into(),
                    limit: 30,
                    ..Query::default()
                };
                Ok(view
                    .books(db, &query)?
                    .rows
                    .iter()
                    .map(|b| shelf_book(b, &libraries, states.get(&b.id)))
                    .collect())
            })
        })
        .await?)
}

/// `POST /api/v2/me/shelves/preview`: how many books a smart shelf's rules hold now, with the first few.
pub(super) async fn preview(api: &Arc<Api>, call: &mut super::account::Call) -> Result<axum::response::Response, Stop> {
    if !super::account::trusted(api, &call.parts) {
        return Err(super::account::untrusted());
    }
    let rules: shelves::Rules = call.json(20_000).await?;
    let wpm = param(&call.parts.uri, "wpm").and_then(|w| int(&w));
    let token = token(api, &call.parts, false).await?;
    if !rules.valid() {
        return Err(Stop::Fail(Error::Failure("invalid_shelf")));
    }
    let reader = reader(api, token, false).await?;
    let (_, view, is_ready) = view(api, &reader).await?;
    if !is_ready {
        return Ok(ok(&json!({"books": 0, "sample": []})));
    }
    let (g, c) = (reader.grant.clone(), reader.connection.clone());
    let page = api
        .db(move |store| {
            store.read(|db| {
                if !reader::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let states = states::reading_states(db, &g.id, &c)?;
                let (reading, finished) = split(&states);
                let base = Query {
                    limit: 6,
                    ..Query::default()
                };
                let query = rules_query(&rules, &g.id, &c, base, &reading, &finished, wpm);
                Ok(view.books(db, &Query { counted: true, ..query })?)
            })
        })
        .await?;
    let sample: Vec<&str> = page.rows.iter().map(|b| b.id.as_str()).collect();
    Ok(ok(&json!({"books": page.total.unwrap_or(0), "sample": sample})))
}

/// `nextInSeries`: the book after `book` in its series, from the catalogue, when the reader may see it; `None` at
/// the series' end, for a book alone in its series, or when anything fails.
pub(super) async fn next_in_series(api: &Arc<Api>, reader: &Reader, book: &str) -> Option<String> {
    let (b, c) = (book.to_owned(), reader.connection.clone());
    let listed = api
        .db(move |store| store.read(|db| Ok(query::book(db, &c, &b)?)))
        .await
        .ok()??;
    if listed.series_books <= 1 {
        return None;
    }
    let (_, view, is_ready) = view(api, reader).await.ok()?;
    if !is_ready {
        return None;
    }
    let series = listed.upstream_series.clone();
    let rows = api
        .db(move |store| {
            store.read(|db| {
                let found = view.books(
                    db,
                    &Query {
                        series: Some(series),
                        sort: "series".into(),
                        limit: 500,
                        ..Query::default()
                    },
                )?;
                Ok(found.rows.into_iter().map(|row| row.id).collect::<Vec<_>>())
            })
        })
        .await
        .ok()?;
    let at = rows.iter().position(|id| id == book)?;
    rows.get(at + 1).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_missing_volumes() {
        let owned = |n: &[f64]| n.iter().map(|n| Some(*n)).collect::<Vec<_>>();
        assert_eq!(missing(&owned(&[1.0, 2.0, 4.0, 5.0]), Some(6)), [3, 6]);
        assert_eq!(missing(&owned(&[1.0, 2.5, 4.0]), None), [2, 3]);
        assert_eq!(missing(&owned(&[0.0, 1.0]), None), Vec::<i64>::new());
        assert_eq!(missing(&owned(&[1.0, 1999.0]), None), Vec::<i64>::new());
        assert_eq!(missing(&owned(&[1.0, 200.0]), None), Vec::<i64>::new());
        assert_eq!(missing(&[None], Some(3)), Vec::<i64>::new());
        assert_eq!(missing(&owned(&[2.0]), Some(1001)), [1]);
    }

    #[test]
    fn keeps_kotlin_orders() {
        assert_eq!(most(["b", "a", "a", "b"]), Some("b"));
        assert_eq!(first_max([(1, 3), (2, 5), (3, 5)], |p| p.1), Some((2, 5)));
        assert_eq!(int("+42"), Some(42));
        assert_eq!(int("2147483648"), None);
        assert_eq!(int("4 2"), None);
        assert!(provider_id("2"));
        assert!(!provider_id("a\u{1}b"));
        assert!(!provider_id(&"x".repeat(276)));
    }
}
