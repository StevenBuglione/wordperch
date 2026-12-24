use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use wordperch_accounts_api::household::Household as _;
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::catalog::states::States as _;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::copies::Copies as _;
use wordperch_library_api::shelves::Shelves as _;
use wordperch_library_api::works::Works as _;

use base64::Engine as _;
use futures_util::StreamExt as _;
use rusqlite::Connection;
use serde_json::{Value, json};
use wordperch_core::utf16;
use wordperch_kavita_api::browse::Filter;
use wordperch_library_api::catalog::query;
use wordperch_library_api::catalog::sync::SyncState;
use wordperch_library_api::catalog::text::WHOLE_SERIES;
use wordperch_library_provider_api::SeriesRef;
use wordperch_store::{Error, now};

use super::super::Api;
use super::super::account::Stop;
use super::super::catalog::{Reader, Upstream, library_failed, with_upstream};
use super::{Ask, AuthorRow, CURSOR_SECONDS, MAX_CURSOR, SeriesGroup, Shelf, ShelfBook, context, int, int_long};
use crate::Services;

const WRITER_MILLIS: i64 = 6 * 60 * 60 * 1000;
const CATALOG_TOTAL: &str = "catalog_total";

fn invalid() -> Stop {
    Stop::Fail(Error::Failure("invalid_catalog_cursor"))
}

struct At {
    page: i64,
    last: Option<String>,
}

fn encode<S: Services>(api: &Api<S>, reader: &Reader, scope: &str, next: &At) -> Result<String, Stop> {
    let aead = api.aead().ok_or_else(crate::api::served::unavailable)?;
    let last = next.last.as_deref().unwrap_or_default();
    let plain = format!("{}:{}:{last}", next.page, now() + CURSOR_SECONDS);
    let sealed = aead
        .encrypt(plain.as_bytes(), &context(reader, scope))
        .map_err(|_| Stop::Fail(Error::Internal("a cursor could not be sealed")))?;
    Ok(format!(
        "live.{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sealed)
    ))
}

fn decode<S: Services>(api: &Api<S>, reader: &Reader, scope: &str, value: &str) -> Result<At, Stop> {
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
    let mut fields = text.splitn(3, ':');
    let page = fields.next().and_then(int);
    let deadline = fields.next().and_then(int_long);
    let last = fields.next().filter(|id| !id.is_empty()).map(str::to_owned);
    match (page, deadline) {
        (Some(page), Some(deadline)) if (2..=1000).contains(&page) && deadline > now() => Ok(At { page, last }),
        _ => Err(invalid()),
    }
}

fn syncing(state: Option<SyncState>) -> Option<Value> {
    state
        .filter(|s| s.running() && s.series_total > 0 && s.finished_at.is_none())
        .map(|s| json!({"done": s.series_done, "total": s.series_total}))
}

async fn sync_state<S: Services>(api: &Arc<Api<S>>, reader: &Reader) -> Result<Option<SyncState>, Stop> {
    let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
    Ok(api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogSync::state(db, &p, &c)?)))
        .await?)
}

fn names(upstream: &Upstream<impl wordperch_kavita_api::client::Client>) -> Vec<String> {
    let mut names: Vec<String> = upstream.libraries.iter().map(|(_, n)| n.clone()).collect();
    names.sort_by(|a, b| utf16::compare(a, b));
    names
}

pub(super) async fn shelf<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    ask: &Ask,
    cursor: Option<&str>,
    bound: &str,
) -> Result<Shelf, Stop> {
    if ask.series.is_some() || ask.status != "all" || ask.shelf.is_some() {
        if cursor.is_some() {
            return Err(invalid());
        }
        if let Some(id) = ask.shelf.clone() {
            let (p, c) = (reader.grant.id.clone(), reader.connection.clone());
            api.db(move |store| store.read(|db| S::LibraryShelves::get(db, &p, &c, &id).map(|_| ())))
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

pub(super) async fn kavita_shelf<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    ask: &Ask,
    cursor: Option<&str>,
    bound: &str,
) -> Result<Shelf, Stop> {
    let scope = ask.scope(bound, "kavita");
    let At { page, last } = match cursor {
        None => At { page: 1, last: None },
        Some(c) => decode(api, reader, &scope, c.strip_prefix("live.").unwrap_or(c))?,
    };
    let upstream = with_upstream(api, reader).await?;
    let mut listed = match listed(&upstream, ask, page, api.config.catalog_page_size).await {
        Ok(listed) => listed,
        Err(code) => return Err(library_failed(api, reader, code).await),
    };
    let total = listed.total.filter(|_| ask.query.is_empty());
    let end = listed.rows.last().map(|r| r.id.clone()).or_else(|| last.clone());
    unseen(&mut listed.rows, last.as_deref());
    let ids: Vec<String> = listed.rows.iter().map(|r| r.id.clone()).collect();
    let writers = writers_of(api, &upstream, &reader.connection, ids).await;
    let (r, rows, libraries) = (reader.clone(), listed.rows, upstream.libraries.clone());
    let books = api
        .db(move |store| store.write(|tx| cards::<S>(tx, &r, &rows, &libraries, &writers)))
        .await?;
    if let Some(total) = total.filter(|_| ask.author.is_none() && ask.query.is_empty() && cursor.is_none()) {
        remember_total(api, total).await;
    }
    let next_cursor = if listed.more && page < 1000 {
        let next = At {
            page: page + 1,
            last: end,
        };
        Some(encode(api, reader, &scope, &next)?)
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

fn unseen(rows: &mut Vec<SeriesRef>, last: Option<&str>) {
    if let Some(at) = rows.iter().position(|row| Some(row.id.as_str()) == last) {
        rows.drain(..=at);
    }
}

struct Listed {
    rows: Vec<SeriesRef>,
    more: bool,
    total: Option<i32>,
}

async fn listed(
    upstream: &Upstream<impl wordperch_kavita_api::client::Client>,
    ask: &Ask,
    page: i64,
    size: u32,
) -> Result<Listed, &'static str> {
    let theirs = |row: &SeriesRef| upstream.libraries.iter().any(|(id, _)| *id == row.section);
    if upstream.libraries.is_empty() {
        return Ok(Listed {
            rows: Vec::new(),
            more: false,
            total: None,
        });
    }
    let key = upstream.key.as_str();
    let connection = &upstream.source.connection;
    let here = |row: SeriesRef| SeriesRef {
        section: query::section(connection, &row.section),
        ..row
    };
    let mut listed = if ask.author.is_some() || ask.query.is_empty() {
        let filter = ask.author.as_deref().map(writer).transpose()?;
        let page = u32::try_from(page).unwrap_or(1);
        let found = upstream
            .kavita
            .newest_series(key, page, size, filter)
            .await
            .map_err(|f| f.0)?;
        Listed {
            rows: found.rows.into_iter().map(here).collect(),
            more: found.more,
            total: found.total,
        }
    } else {
        let size = usize::try_from(size).unwrap_or(30);
        let offset = usize::try_from(page - 1).unwrap_or(0) * size;
        let found = upstream.kavita.search(key, &ask.query).await.map_err(|f| f.0)?;
        let mut rows: Vec<SeriesRef> = found
            .into_iter()
            .map(here)
            .filter(theirs)
            .skip(offset)
            .take(size + 1)
            .collect();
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

pub(in crate::api) async fn writers_of<S: Services>(
    api: &Arc<Api<S>>,
    upstream: &Upstream<S::KavitaClient>,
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
                .map(|w| utf16::trim(w))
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

fn series_id<S: Services>(db: &Connection, connection: &str, series: &str) -> wordperch_store::Result<String> {
    if let Some(first) = S::LibraryCopies::first_of(db, connection, series)? {
        return Ok(S::LibraryWorks::canonical(db, &first.work)?);
    }
    Ok(S::LibraryCopies::find_or_create(db, connection, series, WHOLE_SERIES, now(), || Ok(None))?.work)
}

fn cards<S: Services>(
    db: &Connection,
    reader: &Reader,
    rows: &[SeriesRef],
    libraries: &[(String, String)],
    writers: &HashMap<String, Option<String>>,
) -> wordperch_store::Result<Vec<ShelfBook>> {
    if !super::super::prepare::still::<S>(db, reader)? {
        return Err(Error::Failure("sign_in_required"));
    }
    let ids = rows
        .iter()
        .map(|row| series_id::<S>(db, &reader.connection, &row.id))
        .collect::<wordperch_store::Result<Vec<_>>>()?;
    let known = S::LibraryCatalogStates::summaries(db, &reader.grant.id, &ids)?;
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

async fn remember_total<S: Services>(api: &Arc<Api<S>>, total: i32) {
    let kept = api
        .db(move |store| {
            store.write(|tx| {
                let known = S::AccountsHousehold::setting(tx, CATALOG_TOTAL)?;
                if known.and_then(|v| v.parse::<i32>().ok()) != Some(total) {
                    S::AccountsHousehold::set_setting(tx, CATALOG_TOTAL, &total.to_string())?;
                }
                Ok(())
            })
        })
        .await;
    if let Err(error) = kept {
        tracing::debug!(%error, "The library's size was not kept");
    }
}

pub(super) async fn authors<S: Services>(api: &Arc<Api<S>>, reader: &Reader) -> Result<Vec<AuthorRow>, Stop> {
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
            let name = utf16::trim(p.name.as_deref()?);
            name.encode_utf16().any(utf16::unit_is_letter).then(|| AuthorRow {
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
    out.sort_by(|a, b| utf16::compare(&a.0, &b.0));
    Ok(out.into_iter().map(|(_, a)| a).collect())
}

pub(super) async fn series<S: Services>(api: &Arc<Api<S>>, reader: &Reader) -> Result<Vec<SeriesGroup>, Stop> {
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
            let title = utf16::trim(c.title.as_deref()?);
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
    out.sort_by(|a, b| utf16::compare(&a.0, &b.0));
    Ok(out.into_iter().map(|(_, s)| s).collect())
}

pub(super) async fn search<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    query: String,
) -> Result<Vec<ShelfBook>, Stop> {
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
            limit: None,
        };
        assert_eq!(syncing(Some(state(None, 8))), Some(json!({"done": 3, "total": 8})));
        assert_eq!(syncing(Some(state(None, 0))), None);
        assert_eq!(syncing(Some(state(Some(5), 8))), None);
        assert_eq!(syncing(None), None);
    }
}
