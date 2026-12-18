//! A reader's library as the catalogue holds it (Kotlin `content/CatalogRoutes.kt`, `display/DisplayRoutes.kt` and
//! the reads of `library/AccountRoutes.kt`, `SessionRoutes.kt` and `keys/ApiKeyRoutes.kt` that reach Kavita).
//!
//! Every one of these reads first reaches the reader's Kavita account (Kotlin `withUpstream`): the account and its
//! libraries, the account's creation time kept on first use, the owner's narrowing, and a catalogue sync queued when
//! the reader's is stale ([`refresh`]). Only then does the route read the catalogue.

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::Request;
use axum::http::Method;
use axum::http::request::Parts;
use axum::response::Response;
use rusqlite::OptionalExtension as _;
use serde::Serialize;
use wordperch_accounts::reader::{self, Grant};
use wordperch_accounts::upstream::{self, KeyFailure, Linked};
use wordperch_accounts::{Error, keys, now};
use wordperch_kavita::Kavita;
use wordperch_library::catalog::{query, sync};
use wordperch_library::{loans, notes, suggestions};
use wordperch_library_protocol::AgeLimit;
use zeroize::Zeroizing;

use super::account::{Call, Private, Stop, early, finish, ok, token};
use super::{Api, browse, lists};

const KEY_REJECTED: &str = "upstream_key_rejected";
/// How long a finished sync is fresh (`Catalog.refresh`'s `freshSeconds`).
const FRESH_SECONDS: i64 = 15 * 60;
/// How long after a failed sync the next waits.
const RETRY_SECONDS: i64 = 120;
const STOPPED_BY_OWNER: &str = "cancelled";

/// One catalogue route, by method and path.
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
    Search { display: bool },
    AuthorDetail { display: bool, id: String },
    ShelfPreview,
    Shelves { display: bool },
    Lists { display: bool },
    List { display: bool, id: String },
    Inbox { display: bool },
}

/// `local` is the path after `/api/v2/`.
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
            let id = super::segment(rest.strip_prefix("authors/")?)?;
            Route::AuthorDetail { display, id }
        }
    })
}

/// Answers a catalogue route, or gives the request back for Kotlin.
pub(super) async fn serve(api: &Arc<Api>, request: Request, route: Route) -> Result<Response, Request> {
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
        Route::Search { display } => (Private::Before, super::search::search(api, &call.parts, display).await),
        Route::AuthorDetail { display, id } => (
            Private::Before,
            browse::author_detail(api, &call.parts, display, id).await,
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
    finish(call, private, result)
}

/// The reader a request signs in, as reaching their library needs them.
#[derive(Clone)]
pub(super) struct Reader {
    pub(super) grant: Grant,
    pub(super) linked: Linked,
    pub(super) connection: String,
    /// The paired TV's ID, for a TV's request.
    pub(super) device: Option<String>,
    /// A reader found with no session, as background work finds them (`grantForSchedule`): `grant` names them and
    /// holds their key's fence, and nothing else of it is read.
    pub(super) scheduled: bool,
    /// The libraries an API key was limited to (#149), for a key's grant or one Kotlin hands over (`keyLibraries`):
    /// only these are reached. `None` for every other grant.
    pub(super) key_libraries: Option<Vec<String>>,
}

/// Kotlin's `grant(token)` (renewing the session, or a reader's script key as its reader) or `displayGrant(token)`.
pub(super) async fn reader(api: &Arc<Api>, token: Option<String>, display: bool) -> Result<Reader, Stop> {
    Ok(api
        .db(move |store| {
            let now = now();
            let grant = reader::signed_in(store, token.as_deref(), display, now)?;
            store.read(|db| {
                let connection = reader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                let linked = upstream::of_grant(db, &grant)?;
                let device = if grant.display {
                    db.query_row(
                        "SELECT id FROM display_device WHERE verifier=?",
                        [grant.digest.as_slice()],
                        |r| r.get(0),
                    )
                    .optional()?
                } else {
                    None
                };
                // A reader's key reaches only the libraries it was limited to (`keyLibraries`).
                let key_libraries = grant.key_libraries.clone();
                Ok(Reader {
                    grant,
                    linked,
                    connection,
                    device,
                    scheduled: false,
                    key_libraries,
                })
            })
        })
        .await?)
}

/// `grantForSchedule`: the active reader `principal`, found without a session, or `sign_in_required`.
pub(super) async fn scheduled(api: &Arc<Api>, principal: &str) -> Result<Reader, Stop> {
    let p = principal.to_owned();
    Ok(api
        .db(move |store| {
            store.read(|db| {
                let connection = reader::active_connection(db)?.ok_or(Error::Failure("sign_in_required"))?;
                let linked = upstream::scheduled(db, &p, &connection)?;
                let grant = Grant {
                    id: linked.id.clone(),
                    name: linked.name.clone(),
                    digest: [0; 32],
                    fence: linked.fence.clone(),
                    renew: false,
                    display: false,
                    key: false,
                    key_libraries: None,
                };
                Ok(Reader {
                    grant,
                    linked,
                    connection,
                    device: None,
                    scheduled: true,
                    key_libraries: None,
                })
            })
        })
        .await?)
}

/// What the reader's Kavita account lets them see now (`withUpstream`'s arguments).
pub(super) struct Upstream {
    pub(super) kavita: Kavita,
    pub(super) key: Zeroizing<String>,
    /// The sections they may read, by API ID, with their names, in Kavita's order.
    pub(super) libraries: Vec<(String, String)>,
    pub(super) can_download: bool,
    pub(super) age: Option<AgeLimit>,
}

impl Upstream {
    /// The catalogue as this reader may see it.
    pub(super) fn view(&self, connection: &str) -> query::View {
        query::View {
            connection: connection.to_owned(),
            sections: self
                .libraries
                .iter()
                .filter_map(|(id, _)| query::parse(id).map(str::to_owned))
                .collect(),
            age: self.age,
        }
    }
}

/// Kotlin's `withUpstream` for a reader's request, up to its action.
pub(super) async fn with_upstream(api: &Arc<Api>, reader: &Reader) -> Result<Upstream, Stop> {
    with_upstream_and(api, reader, |_, _| std::future::ready(()))
        .await
        .map(|(upstream, ())| upstream)
}

/// [`with_upstream`], with `also` asked of Kavita alongside the reader's account and libraries, as Kotlin asks for a
/// book's series in the same round trip (#77). Its answer is used only once the account is confirmed.
pub(super) async fn with_upstream_and<T, F>(
    api: &Arc<Api>,
    reader: &Reader,
    also: impl FnOnce(Kavita, Zeroizing<String>) -> F,
) -> Result<(Upstream, T), Stop>
where
    F: std::future::Future<Output = T>,
{
    let aead = api.aead().ok_or_else(super::served::unavailable)?;
    let c = reader.connection.clone();
    let base: Option<String> = api
        .db(move |store| {
            store.read(|db| {
                Ok(db
                    .query_row("SELECT base_url FROM library_connection WHERE id=?", [&c], |r| r.get(0))
                    .optional()?)
            })
        })
        .await?;
    let kavita = base
        .and_then(|b| api.kavita(&b))
        .ok_or_else(super::served::unavailable)?;
    let (c, l) = (reader.connection.clone(), reader.linked.clone());
    let key = api
        .db(move |store| Ok(upstream::key(store, &aead, &l, &c, now())))
        .await?
        .map_err(|e| match e {
            KeyFailure::Reader(code) => Stop::Fail(Error::Failure(code)),
            KeyFailure::Unexpected => Stop::Fail(Error::Internal("the reader's key could not be opened")),
        })?;
    let (reached, extra) = tokio::join!(reach(api, &kavita, reader, &key), also(kavita.clone(), key.clone()));
    match reached {
        Ok((libraries, can_download, age)) => {
            if !libraries.is_empty() {
                refresh(api, &reader.connection, &reader.grant.id).await?;
            }
            let upstream = Upstream {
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

/// Notes that the reader's catalogue format was checked once since Kotlin started: whether this is the first time.
/// Kotlin keeps this set per process, so a request Rust hands to Kotlin's own `refresh` marks it here too; otherwise
/// the first read Rust answers would check again and queue a second sync after an upgrade.
pub(super) fn format_checked(api: &Api, connection: &str, principal: &str) -> bool {
    api.format_checked
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(format!("{connection}/{principal}"))
}

/// Kavita refused: a rejected key unlinks the reader, as `withUpstream` does for anything it or its action asked.
pub(super) async fn library_failed(api: &Arc<Api>, reader: &Reader, code: &'static str) -> Stop {
    if code == KEY_REJECTED {
        let l = reader.linked.clone();
        if let Err(stop) = api
            .db(move |store| store.write(|tx| upstream::key_rejected(tx, &l, now())))
            .await
        {
            return stop.into();
        }
    }
    Stop::Library(code)
}

/// The account and its libraries at once; the account's failure is the one reported.
async fn reach(
    api: &Arc<Api>,
    kavita: &Kavita,
    reader: &Reader,
    key: &str,
) -> Result<(Vec<(String, String)>, bool, Option<AgeLimit>), Stop> {
    let (account, sections) = tokio::join!(kavita.linked(key), kavita.libraries(key));
    let account = account.map_err(|f| Stop::Library(f.0))?;
    let linked = &reader.linked;
    if account.id != linked.upstream_id {
        return Err(Stop::Library(KEY_REJECTED));
    }
    if linked.created.as_ref().is_some_and(|c| *c != account.created_at) {
        return Err(Stop::Fail(Error::Failure("upstream_identity_changed")));
    }
    if linked.created.is_none() {
        let (g, l, c, created) = (
            reader.grant.clone(),
            linked.clone(),
            reader.connection.clone(),
            account.created_at.clone(),
        );
        let scheduled = reader.scheduled;
        api.db(move |store| {
            store.write(|tx| {
                if scheduled {
                    upstream::keep_created(tx, &l, &c, &created)
                } else {
                    upstream::keep_created_for(tx, &g, &l, &c, &created, now())
                }
            })
        })
        .await?;
    }
    let p = linked.id.clone();
    let mut listed: Vec<(String, String)> = Vec::new();
    for section in sections.map_err(|f| Stop::Library(f.0))? {
        let id = query::qualify(&section.id);
        // `associate`: a section listed twice keeps its first place and its last name.
        match listed.iter_mut().find(|(known, _)| *known == id) {
            Some(entry) => entry.1 = section.name,
            None => listed.push((id, section.name)),
        }
    }
    let raw: Vec<String> = listed
        .iter()
        .filter_map(|(id, _)| query::parse(id).map(str::to_owned))
        .collect();
    let (allowed, download) = api
        .db(move |store| {
            store.read(|db| {
                let allowed = upstream::allowed_sections(db, &p, &raw)?;
                let download = wordperch_accounts::permissions::read(db, &p)?.download;
                Ok((allowed, download))
            })
        })
        .await?;
    listed.retain(|(id, _)| query::parse(id).is_some_and(|raw| allowed.iter().any(|a| a == raw)));
    if let Some(chosen) = &reader.key_libraries {
        listed.retain(|(id, _)| chosen.contains(id));
    }
    Ok((listed, account.can_download && download, account.age_limit))
}

/// `Catalog.refresh` while the front door runs the syncs: queues the reader's sync unless the last finished within
/// fifteen minutes or failed within two (a cancelled one waits as long as a finished one), or one is already waiting.
/// The first request after the library opens syncs at once if any series was read in an older way. The sync finds
/// the reader's key, libraries and age limit itself, as it does after a restart.
async fn refresh(api: &Arc<Api>, connection: &str, principal: &str) -> Result<(), Stop> {
    if !api.config.catalog_syncs {
        return Ok(());
    }
    let first = format_checked(api, connection, principal);
    let (c, p) = (connection.to_owned(), principal.to_owned());
    let id = wordperch_accounts::uuid()?;
    api.db(move |store| {
        // Read and queued in one write, so a sync that ends in between can't be queued again (Kotlin's `pending`).
        store.write(|tx| {
            let last = sync::state(tx, &p, &c)?;
            let upgraded = first && sync::outdated(tx, &c)?;
            let now = now();
            if let Some(last) = &last {
                if !upgraded && last.failure.is_none() && last.finished_at.is_some_and(|f| now - f < FRESH_SECONDS) {
                    return Ok(());
                }
                if let Some(failure) = &last.failure {
                    let wait = if failure == STOPPED_BY_OWNER {
                        FRESH_SECONDS
                    } else {
                        RETRY_SECONDS
                    };
                    if now - last.started_at < wait {
                        return Ok(());
                    }
                }
            }
            let subject = format!("{c}/{p}");
            wordperch_jobs::submit(tx, &id, "catalog_sync", &subject, "Sync the library", Some(&p), now)?;
            Ok(())
        })
    })
    .await?;
    Ok(())
}

/// Whether the reader is still signed in the same way, read on its own (`stillCurrent`).
pub(super) async fn current(api: &Arc<Api>, reader: &Reader) -> Result<(), Stop> {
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
                    upstream::still_current(db, &l, &c)
                } else {
                    reader::still_current(db, &g, &c, now())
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

/// `GET /api/v2/reader/capabilities`.
async fn capabilities(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    let reader = reader(api, token, false).await?;
    let upstream = with_upstream(api, &reader).await?;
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

/// `GET /api/v2/me/keys`: the reader's keys, and the libraries a new one can be limited to (none when Kavita can't
/// be reached).
async fn my_keys(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    let principal = match reader(api, token.clone(), false).await {
        Ok(reader) => reader.grant.id,
        Err(Stop::Fail(Error::Failure(_))) => return Err(Stop::Fail(Error::Failure("sign_in_required"))),
        Err(other) => return Err(other),
    };
    let libraries = match reader(api, token, false).await {
        Ok(reader) => match with_upstream(api, &reader).await {
            Ok(upstream) => {
                let mut libraries: Vec<keys::Library> = upstream
                    .libraries
                    .into_iter()
                    .map(|(id, name)| keys::Library { id, name })
                    .collect();
                libraries.sort_by_cached_key(|l| l.name.to_lowercase());
                libraries
            }
            Err(Stop::Forward) => return Err(Stop::Forward),
            Err(_) => Vec::new(),
        },
        Err(Stop::Forward) => return Err(Stop::Forward),
        Err(_) => Vec::new(),
    };
    let mut list = api
        .db(move |store| store.read(|db| keys::list(db, Some(&principal), now())))
        .await?;
    list.libraries = libraries;
    Ok(ok(&list))
}

#[derive(Serialize)]
struct Drafts {
    drafts: Vec<notes::Draft>,
}

/// `GET /api/v2/note-drafts`: notes started on a TV, in books the reader can still see.
async fn note_drafts(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    let reader = reader(api, token, false).await?;
    let upstream = with_upstream(api, &reader).await?;
    let view = upstream.view(&reader.connection);
    let (g, c) = (reader.grant, reader.connection);
    let drafts = api
        .db(move |store| {
            store.read(|db| {
                if !reader::still_current(db, &g, &c, now())? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let drafts = notes::drafts(db, &g.id)?;
                let books: Vec<String> = drafts.iter().map(|d| d.book_id.clone()).collect();
                let seen: HashSet<String> = view.visible_books(db, &books)?.into_iter().collect();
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

/// `GET /api/v2/notes/suggestions`: what WordPerch suggests in the books the reader can still open; `book` narrows
/// it to one.
async fn note_suggestions(api: &Arc<Api>, parts: &Parts) -> Result<Response, Stop> {
    let token = early(token(api, parts, false).await)?;
    let book = super::support::query(&parts.uri, "book");
    if book.is_none() && parts.uri.query().is_some_and(|q| q.contains('%')) {
        return Err(Stop::Forward);
    }
    let book = book
        .map(std::borrow::Cow::into_owned)
        .filter(|b| (1..=64).contains(&wordperch_domain::kotlin::utf16_len(b)));
    let reader = reader(api, token, false).await?;
    let upstream = with_upstream(api, &reader).await?;
    let view = upstream.view(&reader.connection);
    let (g, c) = (reader.grant, reader.connection);
    let shown = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                if !reader::still_current(tx, &g, &c, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let mine = suggestions::noted_books(tx, &g.id)?;
                let seen = view.visible_books(tx, &mine)?;
                let books: HashSet<String> = seen
                    .into_iter()
                    .filter(|id| book.as_ref().is_none_or(|b| b == id))
                    .collect();
                let every = book.is_none() && books.len() == mine.len();
                let found = suggestions::list(tx, &g.id, (!every).then_some(&books), now)?;
                Ok(found.into_iter().filter(|s| books.contains(&s.book_id)).collect())
            })
        })
        .await?;
    Ok(ok(&Suggestions { suggestions: shown }))
}

/// `GET /api/v2/me/inbox` and its TV twin: the reader's news, naming only books they may see now (a book lent to them
/// counts while the loan lasts). Reading it ends every past-due loan first, any reader's, as Kotlin's does.
async fn inbox(api: &Arc<Api>, parts: &Parts, display: bool) -> Result<Response, Stop> {
    let token = token(api, parts, display).await?;
    let reader = reader(api, token, display).await?;
    let upstream = with_upstream(api, &reader).await?;
    let view = upstream.view(&reader.connection);
    let (g, c) = (reader.grant, reader.connection);
    let inbox = api
        .db(move |store| {
            store.write(|tx| {
                let now = now();
                if !reader::still_current(tx, &g, &c, now)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let borrowed: HashSet<String> = loans::borrowed(tx, &g.id, now)?.into_iter().map(|l| l.book).collect();
                wordperch_reading::inbox::inbox(tx, &g.id, now, &mut |ids: &[String]| {
                    let mut seen: HashSet<String> = view.visible_books(tx, ids)?.into_iter().collect();
                    seen.extend(ids.iter().filter(|id| borrowed.contains(*id)).cloned());
                    Ok(seen)
                })
            })
        })
        .await?;
    Ok(ok(&inbox))
}
