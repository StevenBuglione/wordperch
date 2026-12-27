use wordperch_library_api::offline::Offline as _;
mod arriving;
mod components;
pub(super) mod native;
mod reached;
mod refresh;
mod sources;
pub(super) use arriving::{FirstSync, Reach, Silent, arriving, out_of_reach, unanswered};
pub(super) use components::{connection, endpoint, plugin_of, present};
pub(super) use reached::Reached;
use refresh::refresh;
use sources::no_longer_linked;
pub(super) use sources::{Opening, available, borrowed_books, combined, combined_with};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Instant;
use wordperch_accounts_api::devices::Devices as _;
use wordperch_accounts_api::display::Display as _;
use wordperch_accounts_api::keys::Keys as _;
use wordperch_accounts_api::reader::Reader as _;
use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_library_api::catalog::query::QueryCalls as _;
use wordperch_library_api::notes::Notes as _;
use wordperch_library_api::source::SourceCalls as _;
use wordperch_library_api::suggestions::Suggestions as _;
use wordperch_reading_api::inbox::InboxCalls as _;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::Connection;
use serde::Serialize;
use wordperch_accounts_api::keys;
use wordperch_accounts_api::reader::Grant;
use wordperch_accounts_api::upstream::{KeyFailure, Linked};
use wordperch_kavita_api::client::Client;
use wordperch_library_api::catalog::query;
use wordperch_library_api::{notes, suggestions};
use wordperch_library_provider_api::AgeLimit;
use wordperch_store::{Error, now};
use zeroize::Zeroizing;

use super::access::{Asking, Token, granted};
use super::account::{Call, Private, Stop, early, finish, ok, token};
use super::{Api, browse, changes, lists};
use crate::Services;

const KEY_REJECTED: &str = "upstream_key_rejected";

#[derive(Debug, Clone)]
pub(super) enum Route {
    ReaderCapabilities,
    Keys,
    NoteDrafts,
    NoteSuggestions,
    Books { display: bool },
    Series { display: bool },
    SeriesDetail { display: bool, id: String },
    Authors { display: bool },
    Genres { display: bool },
    Search { display: bool },
    AuthorDetail { display: bool, id: String },
    AuthorPortrait { display: bool, id: String },
    ShelfPreview,
    Shelves { display: bool },
    Lists { display: bool },
    List { display: bool, id: String },
    Inbox { display: bool },
}

pub(super) fn route(method: &Method, local: &str) -> Option<Route> {
    if method == Method::POST && local == "me/shelves/preview" {
        return Some(Route::ShelfPreview);
    }
    if method != Method::GET {
        return None;
    }
    let (display, rest) = match local.strip_prefix("display/") {
        Some(rest) => (true, rest),
        None => (false, local),
    };
    Some(match rest {
        "reader/capabilities" if !display => Route::ReaderCapabilities,
        "me/keys" if !display => Route::Keys,
        "note-drafts" if !display => Route::NoteDrafts,
        "notes/suggestions" if !display => Route::NoteSuggestions,
        "books" => Route::Books { display },
        "series" => Route::Series { display },
        "authors" => Route::Authors { display },
        "genres" => Route::Genres { display },
        "search" => Route::Search { display },
        "me/shelves" => Route::Shelves { display },
        "me/lists" => Route::Lists { display },
        "me/inbox" => Route::Inbox { display },
        _ => {
            if let Some(id) = rest.strip_prefix("me/lists/") {
                return Some(Route::List {
                    display,
                    id: super::segment(id)?,
                });
            }
            if let Some(id) = rest.strip_prefix("series/") {
                return Some(Route::SeriesDetail {
                    display,
                    id: super::segment(id)?,
                });
            }
            let author = rest.strip_prefix("authors/")?;
            if let Some(id) = author.strip_suffix("/portrait") {
                return Some(Route::AuthorPortrait {
                    display,
                    id: super::segment(id)?,
                });
            }
            let id = super::segment(author)?;
            Route::AuthorDetail { display, id }
        }
    })
}

pub(super) async fn serve<S: Services>(api: &Arc<Api<S>>, request: Request, route: Route) -> Result<Response, Request> {
    let (parts, body) = request.into_parts();
    let mut call = Call { parts, body };
    let (private, result) = match route {
        Route::Books { display } => (Private::Before, browse::books(api, &call.parts, display).await),
        Route::Series { display } => (Private::Before, browse::series(api, &call.parts, display).await),
        Route::SeriesDetail { display, id } => (
            Private::Before,
            browse::series_detail(api, &call.parts, display, id).await,
        ),
        Route::Authors { display } => (Private::Before, browse::authors(api, &call.parts, display).await),
        Route::Genres { display } => (Private::Before, browse::genres(api, &call.parts, display).await),
        Route::Search { display } => (Private::Before, super::search::search(api, &call.parts, display).await),
        Route::AuthorDetail { display, id } => (
            Private::Before,
            browse::author_detail(api, &call.parts, display, id).await,
        ),
        Route::AuthorPortrait { display, id } => (
            Private::Before,
            super::people::author_portrait(api, &call.parts, display, id).await,
        ),
        Route::ShelfPreview => (Private::Before, browse::preview(api, &mut call).await),
        Route::Shelves { display } => (Private::Before, lists::my_shelves(api, &call.parts, display).await),
        Route::Lists { display } => (Private::Before, lists::reading_lists(api, &call.parts, display).await),
        Route::List { display, id } => (
            Private::Before,
            lists::reading_list(api, &call.parts, display, id).await,
        ),
        Route::ReaderCapabilities => (Private::After, capabilities(api, &call.parts).await),
        Route::Keys => (Private::After, my_keys(api, &call.parts).await),
        Route::NoteDrafts => (Private::Before, note_drafts(api, &call.parts).await),
        Route::NoteSuggestions => (Private::Before, note_suggestions(api, &call.parts).await),
        Route::Inbox { display } => (Private::Before, inbox(api, &call.parts, display).await),
    };
    Ok(finish(private, result))
}

#[derive(Clone)]
pub(super) struct Reader {
    pub(super) grant: Grant,
    pub(super) linked: Linked,
    pub(super) connection: String,
    pub(super) device: Option<String>,
    pub(super) scheduled: bool,
    pub(super) key_libraries: Option<Vec<String>>,
    pub(super) asking: Option<Arc<Asking>>,
}

pub(super) fn linked<S: Services>(db: &Connection, grant: &Grant, connection: &str) -> wordperch_store::Result<Linked> {
    if connection == wordperch_folders_api::NATIVE {
        Ok(native::link(grant))
    } else if connection.starts_with("member-") {
        S::AccountsUpstream::scheduled(db, &grant.id, connection)
    } else {
        S::AccountsUpstream::of_grant(db, grant)
    }
}

impl Reader {
    fn key_opens(&self, library: &str) -> bool {
        let limit = self.key_libraries.as_ref();
        limit.is_none_or(|chosen| chosen.iter().any(|id| id == library))
    }
}

pub(super) async fn reader<S: Services>(
    api: &Arc<Api<S>>,
    token: Option<Token>,
    display: bool,
) -> Result<Reader, Stop> {
    let found = api
        .db(move |store| {
            let now = now();
            let read = |db: &Connection, grant: &Grant, connection: String| {
                let linked = linked::<S>(db, grant, &connection)?;
                let device = if grant.display {
                    S::AccountsDisplay::device_for(db, grant.digest.as_slice())?
                } else {
                    None
                };
                Ok((linked, connection, device))
            };
            let (grant, (linked, connection, device)) =
                S::AccountsReader::reading(store, token.as_deref(), display, now, read)?;
            let key_libraries = grant.key_libraries.clone();
            Ok(Reader {
                asking: token.and_then(|token| token.asking()),
                grant,
                linked,
                connection,
                device,
                scheduled: false,
                key_libraries,
            })
        })
        .await?;
    changes::by(&found.grant.id);
    Ok(found)
}

mod scheduled;
#[cfg(test)]
pub(super) use scheduled::tests;
pub(super) use scheduled::{for_agent, on_behalf, scheduled};
pub(super) struct Upstream<K> {
    pub(super) source: Reader,
    pub(super) others: Vec<query::Scope>,
    pub(super) missed: Vec<(String, Reach)>,
    pub(super) kavita: K,
    pub(super) key: Zeroizing<String>,
    pub(super) libraries: Vec<(String, String)>,
    pub(super) can_download: bool,
    pub(super) age: Option<AgeLimit>,
}

pub(super) async fn with_upstream<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
) -> Result<Upstream<S::KavitaClient>, Stop> {
    with_upstream_and(api, reader, |_, _| std::future::ready(()))
        .await
        .map(|(upstream, ())| upstream)
}

pub(super) async fn with_upstream_and<S: Services, T, F>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    also: impl FnOnce(S::KavitaClient, Zeroizing<String>) -> F,
) -> Result<(Upstream<S::KavitaClient>, T), Stop>
where
    F: Future<Output = T>,
{
    if reader.connection == wordperch_folders_api::NATIVE {
        let upstream = native::open(api, reader).await?;
        let extra = also(upstream.kavita.clone(), upstream.key.clone()).await;
        return Ok((upstream, extra));
    }
    let aead = api.aead().ok_or_else(super::served::unavailable)?;
    let c = reader.connection.clone();
    let base: Option<String> = api
        .db(move |store| store.read(|db| Ok(S::LibrarySource::base_url(db, &c)?)))
        .await?;
    let kavita = connection(api, &reader.connection, base)
        .await
        .map_err(|why| Stop::Library(why.or("upstream_not_found")))?;
    let (c, l) = (reader.connection.clone(), reader.linked.clone());
    let key = api
        .db(move |store| Ok(S::AccountsUpstream::key(store, &aead, &l, &c, now())))
        .await?;
    let key = match key {
        Ok(key) => key,
        Err(KeyFailure::Reader(code)) => return Err(no_longer_linked(api, reader, code).await),
        Err(KeyFailure::Unexpected) => return Err(Error::Internal("the reader's key could not be opened").into()),
    };
    let (reached, extra) = tokio::join!(heard(api, &kavita, reader, &key), also(kavita.clone(), key.clone()));
    match reached {
        Ok((libraries, can_download, age)) => {
            if !libraries.is_empty() && !api.silent.resting(&reader.connection, now()) {
                refresh(api, &reader.connection, &reader.grant.id, age).await?;
            }
            let upstream = Upstream {
                source: reader.clone(),
                others: Vec::new(),
                missed: Vec::new(),
                kavita,
                key,
                libraries,
                can_download,
                age,
            };
            Ok((upstream, extra))
        }
        Err(Stop::Library(code)) => Err(library_failed(api, reader, code).await),
        Err(other) => Err(other),
    }
}

pub(super) fn format_checked<S: Services>(api: &Api<S>, connection: &str, principal: &str) -> bool {
    api.format_checked
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(format!("{connection}/{principal}"))
}

pub(super) async fn library_failed<S: Services>(api: &Arc<Api<S>>, reader: &Reader, code: &'static str) -> Stop {
    if code == KEY_REJECTED && reader.connection.starts_with("member-") {
        let (link, source) = (reader.linked.clone(), reader.connection.clone());
        if let Err(e) = api
            .db(move |store| {
                store.write(|tx| {
                    S::LibraryOffline::forget_reader(tx, &link.id)?;
                    S::AccountsUpstream::reject_member(tx, &source, &link, now())
                })
            })
            .await
        {
            return e.into();
        }
        return Stop::Library(code);
    }
    if code == KEY_REJECTED {
        let l = reader.linked.clone();
        if let Err(stop) = api
            .db(move |store| store.write(|tx| S::AccountsUpstream::key_rejected(tx, &l, now())))
            .await
        {
            return stop.into();
        }
    }
    Stop::Library(code)
}

type Access = (Vec<(String, String)>, bool, Option<AgeLimit>);

async fn heard<S: Services>(
    api: &Arc<Api<S>>,
    kavita: &impl Client,
    reader: &Reader,
    key: &str,
) -> Result<Access, Stop> {
    let asked = Instant::now();
    let found = reach(api, kavita, reader, key).await;
    if let Err(Stop::Library(code)) = &found
        && Reach::missing(code).is_some()
    {
        api.reached.failed(&reader.connection, asked, Instant::now());
    } else {
        api.reached.answered(&reader.connection, asked.elapsed());
    }
    found
}

async fn reach<S: Services>(
    api: &Arc<Api<S>>,
    kavita: &impl Client,
    reader: &Reader,
    key: &str,
) -> Result<Access, Stop> {
    let (account, sections) = tokio::join!(kavita.linked(key), kavita.libraries(key));
    let account = account.map_err(|f| Stop::Library(f.0))?;
    let linked = &reader.linked;
    if account.id != linked.upstream_id {
        return Err(Stop::Library(KEY_REJECTED));
    }
    if linked.created.as_ref().is_some_and(|c| *c != account.created_at) {
        return Err(Stop::Fail(Error::Failure("upstream_identity_changed")));
    }
    if linked.created.is_none() && !reader.connection.starts_with("member-") {
        let (g, l, c, created) = (
            reader.grant.clone(),
            linked.clone(),
            reader.connection.clone(),
            account.created_at.clone(),
        );
        let scheduled = reader.scheduled;
        api.db(move |store| store.write(|tx| keep_created::<S>(tx, scheduled, &g, &l, &c, &created)))
            .await?;
    }
    let (p, asking) = (linked.id.clone(), reader.asking.clone());
    let mut listed: Vec<(String, String)> = Vec::new();
    for section in sections.map_err(|f| Stop::Library(f.0))? {
        let id = S::LibraryCatalogQuery::qualify(&section.id);
        match listed.iter_mut().find(|(known, _)| *known == id) {
            Some(entry) => entry.1 = section.name,
            None => listed.push((id, section.name)),
        }
    }
    let raw: Vec<String> = listed
        .iter()
        .filter_map(|(id, _)| S::LibraryCatalogQuery::parse(id).map(str::to_owned))
        .collect();
    let source = reader.connection.clone();
    let granted = api
        .db(move |store| store.read(|db| granted::<S>(db, &p, asking.as_deref())))
        .await?;
    let allowed = S::AccountsUpstream::scoped_sections(granted.libraries.as_deref(), &source, &raw);
    listed.retain(|(id, _)| S::LibraryCatalogQuery::parse(id).is_some_and(|raw| allowed.iter().any(|a| a == raw)));
    for (id, _) in &mut listed {
        if let Some(raw) = S::LibraryCatalogQuery::parse(id) {
            *id = query::section(&reader.connection, raw);
        }
    }
    listed.retain(|(id, _)| reader.key_opens(id));
    Ok((listed, account.can_download && granted.download, account.age_limit))
}

fn keep_created<S: Services>(
    tx: &rusqlite::Transaction<'_>,
    scheduled: bool,
    grant: &Grant,
    linked: &Linked,
    connection: &str,
    created: &str,
) -> wordperch_store::Result<()> {
    if scheduled {
        S::AccountsUpstream::keep_created(tx, linked, connection, created)
    } else {
        S::AccountsUpstream::keep_created_for(tx, grant, linked, connection, created, now())
    }
}

pub(super) async fn current<S: Services>(api: &Arc<Api<S>>, reader: &Reader) -> Result<(), Stop> {
    let (g, l, c, scheduled) = (
        reader.grant.clone(),
        reader.linked.clone(),
        reader.connection.clone(),
        reader.scheduled,
    );
    let still = api
        .db(move |store| {
            store.read(|db| {
                if scheduled {
                    S::AccountsUpstream::still_current(db, &l, &c)
                } else {
                    Ok(S::AccountsReader::still_current(db, &g, &c, now())?
                        && (!c.starts_with("member-") || S::AccountsUpstream::still_current(db, &l, &c)?))
                }
            })
        })
        .await?;
    if still {
        Ok(())
    } else {
        Err(Stop::Fail(Error::Failure("sign_in_required")))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Capabilities {
    can_browse: bool,
    can_read: bool,
    reason: Option<&'static str>,
}

async fn capabilities<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    let reader = reader(api, token, false).await?;
    let upstream = combined(api, &reader).await?;
    let available = !upstream.libraries.is_empty();
    let reading = available && upstream.can_download;
    current(api, &reader).await?;
    Ok(ok(&Capabilities {
        can_browse: true,
        can_read: reading,
        reason: if reading {
            None
        } else if available {
            Some("download_denied")
        } else {
            Some("no_library_grants")
        },
    }))
}

async fn my_keys<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    let principal = match reader(api, token.clone(), false).await {
        Ok(reader) => reader.grant.id,
        Err(Stop::Fail(Error::Failure(_))) => return Err(Stop::Fail(Error::Failure("sign_in_required"))),
        Err(other) => return Err(other),
    };
    let libraries = match reader(api, token, false).await {
        Ok(reader) => match combined(api, &reader).await {
            Ok(upstream) => {
                let mut libraries: Vec<keys::Library> = upstream
                    .libraries
                    .into_iter()
                    .map(|(id, name)| keys::Library { id, name })
                    .collect();
                libraries.sort_by_cached_key(|l| l.name.to_lowercase());
                libraries
            }
            Err(_) => Vec::new(),
        },
        Err(_) => Vec::new(),
    };
    let mut list = api
        .db(move |store| store.read(|db| S::AccountsKeys::list(db, Some(&principal), now())))
        .await?;
    list.libraries = libraries;
    Ok(ok(&list))
}

#[derive(Serialize)]
struct Drafts {
    drafts: Vec<notes::Draft>,
}

async fn note_drafts<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    let reader = reader(api, token, false).await?;
    let upstream = combined(api, &reader).await?;
    let view = upstream.view();
    let (g, c) = (reader.grant, reader.connection);
    let drafts = api
        .db(move |store| {
            store.read(|db| {
                if !S::AccountsReader::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let drafts = S::LibraryNotes::drafts(db, &g.id)?;
                let books: Vec<String> = drafts.iter().map(|d| d.book_id.clone()).collect();
                let seen: HashSet<String> = S::LibraryCatalogQuery::view_visible_books(&view, db, &books)?
                    .into_iter()
                    .collect();
                Ok(drafts.into_iter().filter(|d| seen.contains(&d.book_id)).collect())
            })
        })
        .await?;
    Ok(ok(&Drafts { drafts }))
}

#[derive(Serialize)]
struct Suggestions {
    suggestions: Vec<suggestions::Suggestion>,
}

async fn note_suggestions<S: Services>(api: &Arc<Api<S>>, parts: &Parts) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    let book =
        super::support::query(&parts.uri, "book").filter(|b| (1..=64).contains(&wordperch_core::utf16::utf16_len(b)));
    let reader = reader(api, token, false).await?;
    let upstream = combined(api, &reader).await?;
    let view = upstream.view();
    let (g, c, language) = (reader.grant, reader.connection, super::support::language(parts));
    let shown = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                if !S::AccountsReader::still_current(tx, &g, &c, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let mine = S::LibrarySuggestions::noted_books(tx, &g.id)?;
                let seen = S::LibraryCatalogQuery::view_visible_books(&view, tx, &mine)?;
                let books: HashSet<String> = seen
                    .into_iter()
                    .filter(|id| book.as_ref().is_none_or(|b| b == id))
                    .collect();
                let every = book.is_none() && books.len() == mine.len();
                let found = S::LibrarySuggestions::list(tx, &g.id, (!every).then_some(&books), now, language)?;
                Ok(found.into_iter().filter(|s| books.contains(&s.book_id)).collect())
            })
        })
        .await?;
    Ok(ok(&Suggestions { suggestions: shown }))
}

async fn inbox<S: Services>(api: &Arc<Api<S>>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    let upstream = combined(api, &reader).await?;
    let view = upstream.view();
    let (g, c) = (reader.grant, reader.connection);
    let notices = super::signed_in::Notices::of(parts, display);
    let language = super::support::language(parts);
    let inbox = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                if !S::AccountsReader::still_current(tx, &g, &c, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let borrowed = borrowed_books::<S>(tx, &g.id, &view, now)?;
                let device = S::AccountsDevices::id_of(tx, &g.digest)?;
                S::ReadingInbox::inbox(tx, &g.id, device.as_deref(), language, now, &mut |ids: &[String]| {
                    let mut seen: HashSet<String> = S::LibraryCatalogQuery::view_visible_books(&view, tx, ids)?
                        .into_iter()
                        .collect();
                    seen.extend(ids.iter().filter(|id| borrowed.contains(*id)).cloned());
                    Ok(seen)
                })
                .and_then(|inbox| notices.shown::<S>(tx, &g, inbox, now))
            })
        })
        .await?;
    Ok(ok(&inbox))
}
