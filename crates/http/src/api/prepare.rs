use wordperch_library_api::catalog::states::States as _;
pub(super) mod access;
pub(in crate::api) mod contents;
mod copies;
pub(in crate::api) mod covers;
mod eviction;
mod files;
mod format;
mod pages;
mod purpose;
pub(in crate::api) mod ranges;
pub(super) mod routes;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use wordperch_accounts_api::{reader::Reader as _, upstream::Upstream as _};
use wordperch_kavita_api::client::Client as _;
use wordperch_library_api::offline::Offline as _;
use wordperch_library_api::works::Works as _;
use wordperch_reading_api::prepared::Prepared as _;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use wordperch_content::helper::{Helper, Limits};
use wordperch_kavita_api::download::MAX_ORIGINAL_BYTES;
use wordperch_library_api::offline;
use wordperch_reading_api::prepared;
use wordperch_reading_api::prepared::Contents;
use wordperch_store::{Error, now};

pub(in crate::api) use files::{Dirs, temp};
pub(in crate::api) use purpose::Purpose;

pub(in crate::api) async fn comic_issue<S: Services>(
    api: &Arc<Api<S>>,
    digest: &str,
) -> Result<Option<(String, Option<String>)>, Stop> {
    pages::comic_issue(api, digest).await.map_err(|unread| match unread {
        Unread::Reader(code) => refused(code),
        Unread::Internal(why) => internal(why),
    })
}

use super::account::Stop;
use super::book::{WHOLE_SERIES, refused};
use super::catalog::Reader;
use super::{Api, diagnostics};
use crate::Services;
use access::Readable;
pub(super) use copies::prepare_within;
use copies::{offline_copy, prefetch};
pub(in crate::api) use eviction::{clear, evict};
use format::Unread;

const VERIFIED_SECONDS: i64 = 3600;
const COVERS_AT_ONCE: usize = 4;
const COPY_CHECK: Duration = Duration::from_secs(10);
const CONTENT: [&str; 4] = [
    "download_denied",
    "book_not_found",
    "epub_size_limit",
    "incomplete_epub",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::api) struct ReadingCopy {
    pub(in crate::api) edition_id: String,
    pub(in crate::api) title: String,
    pub(in crate::api) source_sha256: String,
    pub(in crate::api) text_version: String,
    #[serde(default)]
    pub(in crate::api) layout: Option<String>,
    #[serde(default)]
    pub(in crate::api) place_notice: Option<String>,
}

#[derive(Debug, Clone)]
struct Verified {
    edition: String,
    digest: String,
    revision: String,
    at: i64,
    text_version: String,
}

pub(in crate::api) struct State {
    pub(in crate::api) dirs: Dirs,
    pub(in crate::api) helper: Option<Helper>,
    verified: Mutex<HashMap<String, Verified>>,
    checks: Mutex<HashMap<String, Instant>>,
    originals_lock: Mutex<()>,
    converting: Mutex<()>,
    evicting: tokio::sync::Mutex<()>,
    prefetching: Mutex<HashSet<String>>,
    covering: tokio::sync::Semaphore,
    pub(in crate::api) comparing: super::cover_checks::Comparing,
    pub(in crate::api) pages: pages::Caches,
    contents: contents::Kept,
    tickets: Mutex<HashMap<String, (Reader, String, i64)>>,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("State").finish_non_exhaustive()
    }
}

impl State {
    pub(in crate::api) fn new(staging: std::path::PathBuf) -> Self {
        let helper = Helper::locate(Limits::default()).ok();
        Self {
            dirs: Dirs::new(staging),
            helper,
            verified: Mutex::default(),
            checks: Mutex::default(),
            originals_lock: Mutex::default(),
            converting: Mutex::default(),
            evicting: tokio::sync::Mutex::default(),
            prefetching: Mutex::default(),
            covering: tokio::sync::Semaphore::new(COVERS_AT_ONCE),
            comparing: super::cover_checks::Comparing::default(),
            pages: pages::Caches::default(),
            contents: contents::Kept::default(),
            tickets: Mutex::default(),
        }
    }
}

impl std::fmt::Debug for Reader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader")
            .field("id", &self.grant.id)
            .finish_non_exhaustive()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug)]
struct Staged {
    digest: String,
    title: String,
    read: Option<format::Read>,
    text_version: String,
    existing: Option<String>,
    revision: Option<String>,
    reused: bool,
}

pub(in crate::api) async fn prepare<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    purpose: Purpose,
) -> Result<ReadingCopy, Stop> {
    let (staged, selected, source) = match Box::pin(diagnostics::job(
        "prepare_book",
        stage(api, reader, book),
        |stop| match stop {
            Stop::Library(code) | Stop::Fail(Error::Failure(code)) => Some(*code),
            Stop::Fail(_) | Stop::Reply(_) => None,
        },
    ))
    .await
    {
        Err(Stop::Library(code)) if offline::DOWN.contains(&code) => {
            return Box::pin(offline_copy(api, reader, book, purpose))
                .await?
                .ok_or(Stop::Library(code));
        }
        other => other?,
    };
    let Staged {
        digest,
        title,
        read,
        text_version,
        existing,
        revision,
        reused,
    } = staged;
    let fresh = existing.is_none();
    let input = StoreInput {
        selected,
        source,
        digest,
        title,
        read,
        text_version,
        existing,
        purpose,
    };
    let copy = Box::pin(store(api, reader, book, input)).await?;
    pages::keep_starts(api, &copy).await;
    if prepared::REUSABLE_TEXT_VERSIONS.contains(&copy.text_version.as_str())
        && let Some(revision) = &revision
        && !reused
    {
        lock(&api.prepare.verified).insert(
            book.to_owned(),
            Verified {
                edition: copy.edition_id.clone(),
                digest: copy.source_sha256.clone(),
                revision: revision.clone(),
                at: now(),
                text_version: copy.text_version.clone(),
            },
        );
    }
    if purpose != Purpose::NextInSeries && !reused {
        prefetch(api, reader, book);
    }
    if fresh {
        contents::of_edition(api, &copy.edition_id).await;
        let (api, keep) = (Arc::clone(api), copy.source_sha256.clone());
        tokio::spawn(async move { evict(&api, Some(&keep)).await });
    }
    Ok(copy)
}

struct StoreInput {
    selected: String,
    source: Reader,
    digest: String,
    title: String,
    read: Option<format::Read>,
    text_version: String,
    existing: Option<String>,
    purpose: Purpose,
}

async fn stage<S: Services>(api: &Arc<Api<S>>, reader: &Reader, book: &str) -> Result<(Staged, String, Reader), Stop> {
    let mut readable = Box::pin(access::open(api, reader, book)).await?;
    let result = Box::pin(fetch(api, reader, book, &mut readable)).await;
    let staged = access::close(api, reader, book, &readable, result).await?;
    Ok((staged, readable.copy, readable.upstream.source))
}

async fn revision<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    readable: &Readable<S::KavitaClient>,
) -> Result<Option<String>, Stop> {
    if !readable.own {
        return Ok(None);
    }
    let (c, s) = (readable.upstream.source.connection.clone(), readable.series.clone());
    let changed = api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogStates::series_changed_at(db, &c, &s)?)))
        .await?;
    Ok(changed.map(|at| format!("{}/{}/{}", reader.grant.id, readable.copy, at)))
}

async fn fetch<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    readable: &mut Readable<S::KavitaClient>,
) -> Result<Staged, Stop> {
    let revision = revision(api, reader, readable).await?;
    if let Some(staged) = reuse(api, reader, book, readable, revision.as_ref()) {
        return Ok(staged);
    }
    let files = match readable.reading_order().await {
        Ok(files) => files,
        Err(code) => return Err(access::action_failed(api, readable, reader, code).await),
    };
    let pick = if readable.chapter == WHOLE_SERIES {
        files
            .into_iter()
            .next()
            .ok_or_else(|| refused("edition_selection_required"))?
    } else {
        files
            .into_iter()
            .find(|f| *f == readable.chapter)
            .ok_or_else(|| refused("book_not_found"))?
    };
    let dirs = api.prepare.dirs.clone();
    let path = temp(dirs.staging(), "epub-", ".part").map_err(internal)?;
    let fetched = download(api, reader, readable, &pick, &path).await;
    let staged = match fetched {
        Ok(digest) => settle(api, book, &path, digest, readable.title.clone(), revision).await,
        Err(stop) => Err(stop),
    };
    drop(tokio::fs::remove_file(&path).await);
    staged
}

fn internal(error: impl std::fmt::Display) -> Stop {
    tracing::warn!(%error, "A book could not be prepared");
    Stop::Fail(Error::Internal("the book could not be prepared"))
}

async fn download<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    readable: &Readable<S::KavitaClient>,
    chapter: &str,
    path: &std::path::Path,
) -> Result<String, Stop> {
    let upstream = &readable.upstream;
    match upstream
        .kavita
        .download(&upstream.key, chapter, path, MAX_ORIGINAL_BYTES)
        .await
    {
        Ok(receipt) => Ok(receipt.sha256),
        Err(wordperch_kavita_api::Failure(code)) if CONTENT.contains(&code) => Err(refused(code)),
        Err(wordperch_kavita_api::Failure(code)) => Err(access::action_failed(api, readable, reader, code).await),
    }
}

fn verified_lately<S: Services>(api: &Api<S>, book: &str) -> bool {
    lock(&api.prepare.verified)
        .get(book)
        .is_some_and(|verified| now() - verified.at < VERIFIED_SECONDS)
}

fn reuse<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    readable: &Readable<S::KavitaClient>,
    revision: Option<&String>,
) -> Option<Staged> {
    let revision = revision?;
    let verified = lock(&api.prepare.verified).get(book).cloned()?;
    if verified.revision != *revision
        || now() - verified.at >= VERIFIED_SECONDS
        || !files::is_file(&api.prepare.dirs.original::<S>(&verified.digest))
    {
        return None;
    }
    check_reused(api, reader, book, readable, &verified.digest);
    Some(Staged {
        digest: verified.digest,
        title: readable.title.clone(),
        read: None,
        text_version: verified.text_version,
        existing: Some(verified.edition),
        revision: Some(revision.clone()),
        reused: true,
    })
}

fn check_reused<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    readable: &Readable<S::KavitaClient>,
    digest: &str,
) {
    {
        let mut checks = lock(&api.prepare.checks);
        if checks.get(book).is_some_and(|last| last.elapsed() < COPY_CHECK) {
            return;
        }
        checks.insert(book.to_owned(), Instant::now());
    }
    let (api, book, digest) = (Arc::clone(api), book.to_owned(), digest.to_owned());
    let (kavita, key, series, chapter) = (
        readable.upstream.kavita.clone(),
        readable.upstream.key.clone(),
        readable.series.clone(),
        readable.chapter.clone(),
    );
    let _ = reader;
    tokio::spawn(async move {
        let Ok(files) = kavita.reading_order(&key, &series).await else {
            return;
        };
        let pick = if chapter == WHOLE_SERIES {
            files.into_iter().next()
        } else {
            files.into_iter().find(|f| *f == chapter)
        };
        let Some(pick) = pick else {
            lock(&api.prepare.verified).remove(&book);
            return;
        };
        let Ok(path) = temp(api.prepare.dirs.staging(), "check-", ".part") else {
            return;
        };
        let fetched = kavita.download(&key, &pick, &path, MAX_ORIGINAL_BYTES).await;
        drop(tokio::fs::remove_file(&path).await);
        if let Ok(receipt) = fetched
            && receipt.sha256 != digest
        {
            let mut verified = lock(&api.prepare.verified);
            if verified.get(&book).is_some_and(|v| v.digest == digest) {
                verified.remove(&book);
            }
        }
    });
}

async fn settle<S: Services>(
    api: &Arc<Api<S>>,
    book: &str,
    path: &std::path::Path,
    digest: String,
    title: String,
    revision: Option<String>,
) -> Result<Staged, Stop> {
    let (state, book, path) = (Arc::clone(api), book.to_owned(), path.to_owned());
    let settled = api
        .db(move |store| {
            let file = Downloaded {
                book: &book,
                path: &path,
                digest: &digest,
            };
            Ok(read_file::<S>(&state.prepare, store, file, title, revision))
        })
        .await?;
    match settled {
        Ok(staged) => Ok(staged),
        Err(Unread::Reader(code)) => Err(refused(code)),
        Err(Unread::Internal(why)) => Err(internal(why)),
    }
}

#[derive(Clone, Copy)]
struct Downloaded<'a> {
    book: &'a str,
    path: &'a std::path::Path,
    digest: &'a str,
}

fn read_file<S: Services>(
    state: &State,
    store: &wordperch_store::Store,
    file: Downloaded<'_>,
    title: String,
    revision: Option<String>,
) -> Result<Staged, Unread> {
    let Downloaded { book, path, digest } = file;
    let io = |e: std::io::Error| Unread::Internal(e.to_string());
    let format = format::detect(path).map_err(io)?;
    let size = std::fs::metadata(path).map_err(io)?.len();
    if !format.large() && size > format::MAX_EPUB_BYTES {
        return Err(Unread::Reader("epub_size_limit"));
    }
    let kept = state.dirs.original::<S>(digest);
    if format.reusable()
        && let Some((edition, version)) = store
            .read(|db| S::ReadingPrepared::prepared_from(db, book, digest))
            .map_err(|e| Unread::Internal(e.to_string()))?
        && files::is_file(&kept)
    {
        files::sync(path).map_err(io)?;
        let _guard = lock(&state.originals_lock);
        std::fs::rename(path, &kept).map_err(io)?;
        return Ok(Staged {
            digest: digest.to_owned(),
            title,
            read: None,
            text_version: version,
            existing: Some(edition),
            revision,
            reused: false,
        });
    }
    let made = format::Made {
        converted: &state.dirs.converted(digest),
        extracted: &state.dirs.extracted(digest),
    };
    let read = format::read(format, path, made, state.helper.as_ref())?;
    std::fs::create_dir_all(state.dirs.originals()).map_err(io)?;
    files::sync(path).map_err(io)?;
    {
        let _guard = lock(&state.originals_lock);
        std::fs::rename(path, &kept).map_err(io)?;
        let bytes = i64::try_from(std::fs::metadata(&kept).map_err(io)?.len()).unwrap_or(i64::MAX);
        store
            .write(|tx| Ok::<_, Error>(S::LibraryOffline::kept(tx, digest, bytes, now())?))
            .map_err(|e| Unread::Internal(e.to_string()))?;
    }
    if let Some((layout, _)) = &read.layout {
        state.pages.keep_layout(&state.dirs, digest, layout);
    }
    Ok(Staged {
        digest: digest.to_owned(),
        title,
        read: Some(read),
        text_version: format.text_version().to_owned(),
        existing: None,
        revision,
        reused: false,
    })
}

pub(in crate::api) fn still<S: Services>(db: &Connection, reader: &Reader) -> wordperch_store::Result<bool> {
    if reader.scheduled {
        S::AccountsUpstream::still_current(db, &reader.linked, &reader.connection)
    } else {
        Ok(
            S::AccountsReader::still_current(db, &reader.grant, &reader.connection, now())?
                && (!reader.connection.starts_with("member-")
                    || S::AccountsUpstream::still_current(db, &reader.linked, &reader.connection)?),
        )
    }
}

async fn store<S: Services>(
    api: &Arc<Api<S>>,
    reader: &Reader,
    book: &str,
    input: StoreInput,
) -> Result<ReadingCopy, Stop> {
    let id = wordperch_store::uuid()?;
    let (reader, book) = (reader.clone(), book.to_owned());
    let dirs = api.prepare.dirs.clone();
    let (prepared, changed) = api
        .db(move |store| {
            store.write(|tx| {
                if !still::<S>(tx, &reader)? || !still::<S>(tx, &input.source)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let now = now();
                let original = S::LibraryWorks::canonical(tx, &book)?;
                let book = S::LibraryWorks::identify(tx, &input.selected, &input.digest, now)?;
                if input.existing.is_some() {
                    let bytes = std::fs::metadata(dirs.original::<S>(&input.digest))
                        .map_or(0, |m| i64::try_from(m.len()).unwrap_or(i64::MAX));
                    S::LibraryOffline::kept(tx, &input.digest, bytes, now)?;
                }
                let edition = match (&input.existing, &input.read) {
                    (Some(existing), _) => existing.clone(),
                    (None, Some(read)) => S::ReadingPrepared::store(
                        tx,
                        &id,
                        &book,
                        &input.digest,
                        &input.text_version,
                        &Contents {
                            sections: &read.sections,
                            blocks: &read.blocks,
                            metadata: &read.metadata,
                        },
                    )?,
                    (None, None) => return Err(Error::Internal("nothing to store")),
                };
                S::LibraryWorks::bind(tx, &input.selected, &edition)?;
                S::ReadingPrepared::carry_over(tx, &reader.grant.id, &book, &edition, now, input.purpose.opens())?;
                let carried = S::ReadingPrepared::carry_places(tx, &reader.grant.id, &book, &edition)?;
                let layout = match &input.read {
                    Some(read) => read.layout.as_ref().map(|(_, name)| (*name).to_owned()),
                    None => None,
                };
                Ok((
                    ReadingCopy {
                        edition_id: edition,
                        title: input.title.clone(),
                        source_sha256: input.digest.clone(),
                        text_version: input.text_version.clone(),
                        layout,
                        place_notice: carried.place_notice(),
                    },
                    original != book,
                ))
            })
        })
        .await?;
    if changed {
        api.home.catalog_changed();
    }
    Ok(prepared)
}

pub(in crate::api) fn start<S: Services>(api: &Arc<Api<S>>) {
    pages::spawn(api);
    let api = Arc::clone(api);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if api.serves_books().await {
                evict(&api, None).await;
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::State;

    #[test]
    fn printing_the_prepared_books_never_shows_a_download_ticket() {
        let state = State::new(std::path::PathBuf::from("staging"));
        for printed in [format!("{state:?}"), format!("{state:#?}")] {
            assert!(!printed.contains("tickets"), "{printed}");
        }
    }
}
