//! A reader's library before their first catalogue sync finishes (Kotlin `liveShelf`, `kavitaShelf`, and the live
//! halves of `authorsFor`, `seriesFor` and `searchFor`): Kavita's own lists, newest first, with what Kavita can
//! filter. A page that continues one carries a `live.` cursor, so the list stays on Kavita's pages even once the
//! sync finishes. A series listed here gets its WordPerch ID now, as Kotlin gives it one.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use base64::Engine as _;
use futures_util::StreamExt as _;
use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::{Value, json};
use wordperch_accounts::{Error, now};
use wordperch_domain::kotlin;
use wordperch_kavita::Filter;
use wordperch_library::catalog::states;
use wordperch_library::catalog::sync::{self, SyncState};
use wordperch_library::catalog::text::WHOLE_SERIES;
use wordperch_library::{copies, shelves};
use wordperch_library_protocol::SeriesRef;

use super::super::Api;
use super::super::account::Stop;
use super::super::catalog::{Reader, Upstream, library_failed, with_upstream};
use super::{Ask, AuthorRow, CURSOR_SECONDS, SeriesGroup, Shelf, ShelfBook, context, int, int_long};

/// The longest live cursor, after its `live.` (`decodeCursor`).
const MAX_CURSOR: usize = 200;
/// How long a series' writer is kept (`writersOf`).
const WRITER_MILLIS: i64 = 6 * 60 * 60 * 1000;
const CATALOG_TOTAL: &str = "catalog_total";

fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_catalog_cursor"))
}

/// `encodeCursor` behind its `live.`: the next page's number and when the cursor ends, sealed to the reader.
fn encode(api: &Api, reader: &Reader, scope: &str, page: i64) -> Result<String, Stop> {
    let aead = api.aead().ok_or_else(crate::api::served::unavailable)?;
    let plain = format!("{page}:{}", now() + CURSOR_SECONDS);
    let sealed = aead
        .encrypt(plain.as_bytes(), &context(reader, scope))
        .map_err(|_| Stop::Fail(Error::Internal("a cursor could not be sealed")))?;
    Ok(format!(
        "live.{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sealed)
    ))
}

/// `decodeCursor`: the page a live cursor continues at, or `invalid_catalog_cursor`.
fn decode(api: &Api, reader: &Reader, scope: &str, value: &str) -> Result<i64, Stop> {
    let shaped = (24..=MAX_CURSOR).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !shaped {
        return Err(invalid());
    }
    let aead = api.aead().ok_or_else(crate::api::served::unavailable)?;
    let sealed = super::url_decoder().decode(value).map_err(|_| invalid())?;
    let plain = aead.decrypt(&sealed, &context(reader, scope)).map_err(|_| invalid())?;
    let text = String::from_utf8_lossy(&plain);
    let page = int(text.split(':').next().unwrap_or_default());
    let deadline = int_long(text.split_once(':').map_or(&*text, |(_, after)| after));
    match (page, deadline) {
        (Some(page), Some(deadline)) if (2..=1000).contains(&page) && deadline > now() => Ok(page),
        _ => Err(invalid()),
    }
}

/// A first sync under way: how many of the library's series it has read (`syncing`).
fn syncing(state: Option<SyncState>) -> Option<Value> {
    state
        .filter(|s| s.running() && s.series_total > 0 && s.finished_at.is_none())
        .map(|s| json!({"done": s.series_done, "total": s.series_total}))
}

async fn sync_state(api: &Arc<Api>, reader: &Reader) -> Result<Option<SyncState>, Stop> {
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| store.read(|db| Ok(sync::state(db, &p, &c)?)))
        .await?)
}

/// The names of the reader's libraries, in order.
fn names(upstream: &Upstream) -> Vec<String> {
    let mut names: Vec<String> = upstream.libraries.iter().map(|(_, n)| n.clone()).collect();
    names.sort_by(|a, b| kotlin::compare(a, b));
    names
}

/// `liveShelf`: a filter Kavita can't apply (a series, a reading state, a shelf) gives an empty first page while
/// the catalogue has no books; anything else is Kavita's own list.
pub(super) async fn shelf(
    api: &Arc<Api>,
    reader: &Reader,
    ask: &Ask,
    cursor: Option<&str>,
    bound: &str,
) -> Result<Shelf, Stop> {
    if ask.series.is_some() || ask.status != "all" || ask.shelf.is_some() {
        if cursor.is_some() {
            return Err(invalid());
        }
        // A shelf the reader may not open is missing, even before the catalogue has their books.
        if let Some(id) = ask.shelf.clone() {
            let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
            api.db(move |store| store.read(|db| shelves::get(db, &p, &c, &id).map(|_| ())))
                .await?;
        }
        let upstream = with_upstream(api, reader).await?;
        let state = sync_state(api, reader).await?;
        return Ok(Shelf {
            libraries: names(&upstream),
            books: Vec::new(),
            next_cursor: None,
            total: Some(0),
            counts: None,
            syncing: syncing(state),
        });
    }
    let shelf = kavita_shelf(api, reader, ask, cursor, bound).await?;
    let state = sync_state(api, reader).await?;
    Ok(Shelf {
        syncing: syncing(state),
        ..shelf
    })
}

/// `kavitaShelf`: one page of Kavita's newest series (one writer's, with `author`), or of its search, with the
/// WordPerch ID each series has, where the reader is in it, and its writer.
pub(super) async fn kavita_shelf(
    api: &Arc<Api>,
    reader: &Reader,
    ask: &Ask,
    cursor: Option<&str>,
    bound: &str,
) -> Result<Shelf, Stop> {
    let scope = ask.scope(bound, "kavita");
    let page = match cursor {
        None => 1,
        Some(c) => decode(api, reader, &scope, c.strip_prefix("live.").unwrap_or(c))?,
    };
    let upstream = with_upstream(api, reader).await?;
    let listed = match listed(&upstream, ask, page, api.config.catalog_page_size).await {
        Ok(listed) => listed,
        Err(code) => return Err(library_failed(api, reader, code).await),
    };
    let total = listed.total.filter(|_| ask.query.is_empty());
    let ids: Vec<String> = listed.rows.iter().map(|r| r.id.clone()).collect();
    let writers = writers_of(api, &upstream, &reader.connection, ids).await;
    let (r, rows, libraries) = (reader.clone(), listed.rows, upstream.libraries.clone());
    let books = api
        .db(move |store| store.write(|tx| cards(tx, &r, &rows, &libraries, &writers)))
        .await?;
    if let Some(total) = total.filter(|_| ask.author.is_none() && ask.query.is_empty() && cursor.is_none()) {
        remember_total(api, total).await;
    }
    let next_cursor = if listed.more && page < 1000 {
        Some(encode(api, reader, &scope, page + 1)?)
    } else {
        None
    };
    Ok(Shelf {
        libraries: names(&upstream),
        books,
        next_cursor,
        total: total.map(i64::from),
        counts: None,
        syncing: None,
    })
}

/// A page of series from Kavita, in the reader's libraries.
struct Listed {
    rows: Vec<SeriesRef>,
    more: bool,
    total: Option<i32>,
}

/// The page Kotlin asks Kavita for, or the library contract's code for what went wrong.
async fn listed(upstream: &Upstream, ask: &Ask, page: i64, size: u32) -> Result<Listed, &'static str> {
    let theirs = |row: &SeriesRef| upstream.libraries.iter().any(|(id, _)| *id == row.section);
    if upstream.libraries.is_empty() {
        return Ok(Listed {
            rows: Vec::new(),
            more: false,
            total: None,
        });
    }
    let key = upstream.key.as_str();
    let mut listed = if ask.author.is_some() || ask.query.is_empty() {
        let filter = ask.author.as_deref().map(writer).transpose()?;
        let page = u32::try_from(page).unwrap_or(1);
        let found = upstream
            .kavita
            .newest_series(key, page, size, filter)
            .await
            .map_err(|f| f.0)?;
        Listed {
            rows: found.rows,
            more: found.more,
            total: found.total,
        }
    } else {
        let size = usize::try_from(size).unwrap_or(30);
        let offset = usize::try_from(page - 1).unwrap_or(0) * size;
        let found = upstream.kavita.search(key, &ask.query).await.map_err(|f| f.0)?;
        let mut rows: Vec<SeriesRef> = found.into_iter().filter(theirs).skip(offset).take(size + 1).collect();
        let more = rows.len() > size;
        rows.truncate(size);
        Listed {
            rows,
            more,
            total: None,
        }
    };
    listed.rows.retain(theirs);
    Ok(listed)
}

/// `SeriesFilter.Author` as Kavita reads it: a writer's ID is a positive whole number.
fn writer(person: &str) -> Result<Filter, &'static str> {
    let digits = person.strip_prefix('+').unwrap_or(person);
    let id = (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse::<i32>().ok())
        .flatten()
        .filter(|n| *n > 0);
    id.map(Filter::Writer).ok_or("upstream_not_found")
}

fn millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// `writersOf`: each series' first writer from Kavita's metadata, six at a time, kept six hours. A lookup that fails
/// leaves the writer out and is tried again next time. Home's live rows use it too.
pub(in crate::api) async fn writers_of(
    api: &Arc<Api>,
    upstream: &Upstream,
    connection: &str,
    ids: Vec<String>,
) -> HashMap<String, Option<String>> {
    let at = millis();
    let mut seen = HashSet::new();
    let lookups = ids.into_iter().filter(|id| seen.insert(id.clone())).map(|id| {
        let cached = format!("{connection}/{id}");
        async move {
            let known = api
                .live_writers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .get(&cached)
                .filter(|(when, _)| at - when < WRITER_MILLIS)
                .map(|(_, name)| name.clone());
            if let Some(name) = known {
                return (id, name);
            }
            let Ok(metadata) = upstream.kavita.metadata(&upstream.key, &id).await else {
                return (id, None);
            };
            let name = metadata
                .writers
                .iter()
                .map(|w| kotlin::trim(w))
                .find(|w| !w.is_empty())
                .map(str::to_owned);
            api.live_writers
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(cached, (at, name.clone()));
            (id, name)
        }
    });
    futures_util::stream::iter(lookups).buffer_unordered(6).collect().await
}

/// `seriesId`: the WordPerch ID of a series listed live, the series' only book or, once the catalogue split it into
/// books, the first of them.
fn series_id(db: &Connection, connection: &str, series: &str) -> wordperch_accounts::Result<String> {
    if let Some(first) = copies::first_of(db, connection, series)? {
        return Ok(first.work);
    }
    Ok(copies::find_or_create(db, connection, series, WHOLE_SERIES, now(), || Ok(None))?.work)
}

/// The page's books, each with where the reader is in it: progress only for books prepared here, and the writer
/// from the edition, else from Kavita.
fn cards(
    db: &Connection,
    reader: &Reader,
    rows: &[SeriesRef],
    libraries: &[(String, String)],
    writers: &HashMap<String, Option<String>>,
) -> wordperch_accounts::Result<Vec<ShelfBook>> {
    if !super::super::prepare::still(db, reader)? {
        return Err(Error::Failure("sign_in_required"));
    }
    let ids = rows
        .iter()
        .map(|row| series_id(db, &reader.connection, &row.id))
        .collect::<wordperch_accounts::Result<Vec<_>>>()?;
    let known = states::summaries(db, &reader.grant.id, &ids)?;
    Ok(rows
        .iter()
        .zip(ids)
        .map(|(row, id)| {
            let summary = known.get(&id);
            ShelfBook {
                title: row.name.clone(),
                library: libraries
                    .iter()
                    .find(|(section, _)| *section == row.section)
                    .map_or_else(String::new, |(_, name)| name.clone()),
                author: summary
                    .and_then(|s| s.author.clone())
                    .or_else(|| writers.get(&row.id).cloned().flatten()),
                progress_percent: summary.map_or(0, |s| s.percent),
                series: None,
                series_id: None,
                number: None,
                year: None,
                status: "unread",
                id,
            }
        })
        .collect())
}

/// `ServerSettings.rememberCatalogTotal`: the library's size when a reader last opened the whole list. Nothing is
/// lost if it can't be kept.
async fn remember_total(api: &Arc<Api>, total: i32) {
    let kept = api
        .db(move |store| {
            store.write(|tx| {
                let known: Option<String> = tx
                    .query_row("SELECT value FROM server_setting WHERE name=?", [CATALOG_TOTAL], |r| r.get(0))
                    .optional()?;
                if known.and_then(|v| v.parse::<i32>().ok()) != Some(total) {
                    tx.execute(
                        "INSERT INTO server_setting(name,value) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
                        params![CATALOG_TOTAL, total.to_string()],
                    )?;
                }
                Ok(())
            })
        })
        .await;
    if let Err(error) = kept {
        tracing::debug!(%error, "The library's size was not kept");
    }
}

/// `authorsFor` before the catalogue is ready: Kavita's writers, by name. A name with no letters is a tagging slip,
/// such as an ISBN in the writer field.
pub(super) async fn authors(api: &Arc<Api>, reader: &Reader) -> Result<Vec<AuthorRow>, Stop> {
    let upstream = with_upstream(api, reader).await?;
    if upstream.libraries.is_empty() {
        return Ok(Vec::new());
    }
    let people = match upstream.kavita.writers(&upstream.key).await {
        Ok(people) => people,
        Err(failure) => return Err(library_failed(api, reader, failure.0).await),
    };
    let mut seen = HashSet::new();
    let mut out: Vec<(String, AuthorRow)> = people
        .into_iter()
        .filter_map(|p| {
            let name = kotlin::trim(p.name.as_deref()?);
            name.encode_utf16().any(kotlin::unit_is_letter).then(|| AuthorRow {
                id: p.id,
                name: name.to_owned(),
                books: None,
                series: None,
                cover: None,
                read: 0,
                status: "unread",
            })
        })
        .filter(|a| seen.insert(a.id.clone()))
        .map(|a| (a.name.to_lowercase(), a))
        .collect();
    out.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
    Ok(out.into_iter().map(|(_, a)| a).collect())
}

/// `seriesFor` before the catalogue is ready: Kavita's collections, by title.
pub(super) async fn series(api: &Arc<Api>, reader: &Reader) -> Result<Vec<SeriesGroup>, Stop> {
    let upstream = with_upstream(api, reader).await?;
    if upstream.libraries.is_empty() {
        return Ok(Vec::new());
    }
    let collections = match upstream.kavita.collections(&upstream.key).await {
        Ok(collections) => collections,
        Err(failure) => return Err(library_failed(api, reader, failure.0).await),
    };
    let mut out: Vec<(String, SeriesGroup)> = collections
        .into_iter()
        .filter_map(|c| {
            let title = kotlin::trim(c.title.as_deref()?);
            (!title.is_empty()).then(|| SeriesGroup {
                id: c.id,
                name: title.to_owned(),
                books: c.item_count.map(i64::from),
                author: None,
                cover: None,
                first_year: None,
                last_year: None,
                read: 0,
                status: "unread",
            })
        })
        .map(|s| (s.name.to_lowercase(), s))
        .collect();
    out.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
    Ok(out.into_iter().map(|(_, s)| s).collect())
}

/// `searchFor` before the catalogue is ready: the first page of Kavita's search.
pub(super) async fn search(api: &Arc<Api>, reader: &Reader, query: String) -> Result<Vec<ShelfBook>, Stop> {
    let ask = Ask {
        query,
        author: None,
        series: None,
        status: "all".into(),
        sort: "added".into(),
        shelf: None,
        wpm: None,
    };
    Ok(kavita_shelf(api, reader, &ask, None, "").await?.books)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writers_are_kavitas_ids() {
        assert!(matches!(writer("13"), Ok(Filter::Writer(13))));
        assert!(matches!(writer("+13"), Ok(Filter::Writer(13))));
        for refused in ["", "0", "-1", "a", "@/13", "99999999999"] {
            assert_eq!(writer(refused).err(), Some("upstream_not_found"), "{refused}");
        }
    }

    #[test]
    fn only_a_first_sync_under_way_shows() {
        let state = |finished: Option<i64>, total: i64| SyncState {
            started_at: 10,
            finished_at: finished,
            series_total: total,
            series_done: 3,
            failure: None,
        };
        assert_eq!(syncing(Some(state(None, 8))), Some(json!({"done": 3, "total": 8})));
        assert_eq!(syncing(Some(state(None, 0))), None);
        assert_eq!(syncing(Some(state(Some(5), 8))), None);
        assert_eq!(syncing(None), None);
    }
}
