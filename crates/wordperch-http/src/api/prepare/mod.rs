//! Preparing a book to read (Kotlin `Library.prepareForGrant`, M6): the reader may read and download it, its file is
//! fetched from Kavita within the size limits and checked against its digest, read in its own format
//! ([`format`]) and kept as the original, and its edition stored once per book, file and text version. Opening it
//! then brings the reader's notes, bookmarks, place and confirmed reading over from the book's other editions
//! ([`wordperch_reading::prepared`]).
//!
//! An EPUB already prepared from the same file needs no second reading: its edition stands, and for an hour while
//! the catalogue's revision of its series is unchanged the file fetched then stands for the book too, checked again
//! behind the reader's back at most every ten seconds (S12). While Kavita can't be reached, a book the reader opened
//! before opens from the copy kept for it. After an open the next book in the series is prepared ahead
//! ([`prefetch`]), and the kept originals are held within the owner's cap ([`evict`], S13).
//!
//! Once the front door answers the reading routes, Kotlin prepares nothing: its `originals` switch sends every
//! `prepareForGrant` here through `/internal/prepare` ([`internal`]).

pub(super) mod access;
mod files;
mod format;
pub(in crate::api) mod internal;
mod pages;
mod ranges;
pub(super) mod routes;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension as _};
use serde::{Deserialize, Serialize};
use wordperch_accounts::{Error, now, reader as accounts, upstream};
use wordperch_content::helper::{Helper, Limits};
use wordperch_kavita::MAX_ORIGINAL_BYTES;
use wordperch_library::offline;
use wordperch_reading::prepared::{self, Contents};

pub(in crate::api) use files::Dirs;

/// The series and issue number a prepared comic names (`nextIssue`); a failure of the server's own is internal.
pub(in crate::api) async fn comic_issue(
    api: &Arc<Api>,
    digest: &str,
) -> Result<Option<(String, Option<String>)>, Stop> {
    pages::comic_issue(api, digest).await.map_err(|unread| match unread {
        Unread::Reader(code) => refused(code),
        Unread::Internal(why) => internal(why),
    })
}

use super::Api;
use super::account::Stop;
use super::book::{WHOLE_SERIES, refused};
use super::catalog::Reader;
use access::Readable;
use format::Unread;

/// How long a book's checked file stands for it while its series is unchanged (`VERIFIED_SECONDS`).
const VERIFIED_SECONDS: i64 = 3600;
/// How often a reused copy is checked against the library at most (`COPY_CHECK_SECONDS`).
const COPY_CHECK: Duration = Duration::from_secs(10);
/// Failures about the one file, which reach the reader as they are (`LibraryFailure.CONTENT`).
const CONTENT: [&str; 4] = [
    "download_denied",
    "book_not_found",
    "epub_size_limit",
    "incomplete_epub",
];

/// What the reader opens (`ReadingCopy`).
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

/// A book's file as last fetched and checked (`VerifiedCopy`).
#[derive(Debug, Clone)]
struct Verified {
    edition: String,
    digest: String,
    revision: String,
    at: i64,
    text_version: String,
}

/// What preparing keeps between requests (S11–S13).
#[derive(Debug)]
pub(in crate::api) struct State {
    pub(in crate::api) dirs: Dirs,
    /// The content helper, for the formats read natively (PDF, RAR comics); `None` when it can't be found.
    pub(in crate::api) helper: Option<Helper>,
    /// The books opened since the start, each as its file was last fetched (`verifiedCopies`).
    verified: Mutex<HashMap<String, Verified>>,
    /// When each reused copy was last checked behind the reader's back (`copyChecks`).
    checks: Mutex<HashMap<String, Instant>>,
    /// Putting an original in place and evicting one never overlap (`originalsLock`).
    originals_lock: Mutex<()>,
    /// Making a KEPUB's or FB2's EPUB again for reading, once at a time (`synchronized(formats)`).
    converting: Mutex<()>,
    /// One eviction at a time (`evicting`).
    evicting: tokio::sync::Mutex<()>,
    /// The next books being prepared ahead, by `reader\nbook` (`prefetching`).
    prefetching: Mutex<HashSet<String>>,
    pub(in crate::api) pages: pages::Caches,
    /// One-time links to an original, five minutes each (`originalTickets`, S11).
    tickets: Mutex<HashMap<String, (Reader, String, i64)>>,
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
            pages: pages::Caches::default(),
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

/// The file fetched and read, ready to store (`Staged`).
#[derive(Debug)]
struct Staged {
    digest: String,
    title: String,
    read: Option<format::Read>,
    text_version: String,
    /// The edition that stands for the file: one prepared from it already.
    existing: Option<String>,
    revision: Option<String>,
    /// A copy fetched within the hour stood for the book: no file was fetched now.
    reused: bool,
}

/// Prepares `book` for `reader` (`prepareForGrant`); with `next`, the next book in its series is prepared after.
pub(in crate::api) async fn prepare(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    next: bool,
) -> Result<ReadingCopy, Stop> {
    let staged = match stage(api, reader, book).await {
        Err(Stop::Library(code)) if offline::DOWN.contains(&code) => {
            return offline_copy(api, reader, book).await?.ok_or(Stop::Library(code));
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
        digest,
        title,
        read,
        text_version,
        existing,
    };
    let copy = store(api, reader, book, input).await?;
    if format_reusable(&copy.text_version)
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
    if next && !reused {
        prefetch(api, reader, book);
    }
    if fresh {
        let (api, keep) = (api.clone(), copy.source_sha256.clone());
        tokio::spawn(async move { evict(&api, Some(&keep)).await });
    }
    Ok(copy)
}

fn format_reusable(version: &str) -> bool {
    prepared::REUSABLE_TEXT_VERSIONS.contains(&version)
}

/// What the store step writes.
struct StoreInput {
    digest: String,
    title: String,
    read: Option<format::Read>,
    text_version: String,
    existing: Option<String>,
}

/// `withReadableBook`, its action fetching and reading the file, and `ownCopy`'s closing checks.
async fn stage(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<Staged, Stop> {
    let mut readable = access::open(api, reader, book).await?;
    let result = fetch(api, reader, book, &mut readable).await;
    access::close(api, reader, book, &readable, result).await
}

/// The catalogue's revision of the book's series (`Catalog.revision`), for a book read through the reader's own account.
async fn revision(api: &Arc<Api>, reader: &Reader, readable: &Readable) -> Result<Option<String>, Stop> {
    if !readable.own {
        return Ok(None);
    }
    let (c, s) = (reader.connection.clone(), readable.series.clone());
    Ok(api
        .db(move |store| {
            store.read(|db| {
                Ok(db
                    .query_row(
                        "SELECT changed_at FROM catalog_series WHERE connection_id=? AND upstream_id=?",
                        [&c, &s],
                        |r| r.get::<_, Option<String>>(0),
                    )
                    .optional()?
                    .flatten())
            })
        })
        .await?)
}

/// Prepare's action: the copy verified within the hour, or the file fetched, checked and read.
async fn fetch(api: &Arc<Api>, reader: &Reader, book: &str, readable: &mut Readable) -> Result<Staged, Stop> {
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
    let path = files::temp(dirs.staging(), "epub-", ".part").map_err(internal)?;
    let fetched = download(api, reader, readable, &pick, &path).await;
    let staged = match fetched {
        Ok(digest) => settle(api, book, &path, digest, readable.title.clone(), revision).await,
        Err(stop) => Err(stop),
    };
    let _ = tokio::fs::remove_file(&path).await;
    staged
}

fn internal(error: impl std::fmt::Display) -> Stop {
    tracing::warn!(%error, "A book could not be prepared");
    Stop::Fail(Error::Internal("the book could not be prepared"))
}

/// `acquire`: the file into `path`, its digest checked; a failure about this one file reaches the reader as it is.
async fn download(
    api: &Arc<Api>,
    reader: &Reader,
    readable: &Readable,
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
        Err(wordperch_kavita::Failure(code)) if CONTENT.contains(&code) => Err(refused(code)),
        Err(wordperch_kavita::Failure(code)) => Err(access::action_failed(api, readable, reader, code).await),
    }
}

/// The copy fetched within the hour, while the series is unchanged and its original is on disk (#77).
fn reuse(
    api: &Arc<Api>,
    reader: &Reader,
    book: &str,
    readable: &Readable,
    revision: Option<&String>,
) -> Option<Staged> {
    let revision = revision?;
    let verified = lock(&api.prepare.verified).get(book).cloned()?;
    if verified.revision != *revision
        || now() - verified.at >= VERIFIED_SECONDS
        || !files::is_file(&api.prepare.dirs.original(&verified.digest))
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

/// `checkReusedCopy`: fetches the reused copy's file again behind the reader's back, at most every ten seconds a
/// book; a changed file means the next open fetches it.
fn check_reused(api: &Arc<Api>, reader: &Reader, book: &str, readable: &Readable, digest: &str) {
    {
        let mut checks = lock(&api.prepare.checks);
        if checks.get(book).is_some_and(|last| last.elapsed() < COPY_CHECK) {
            return;
        }
        checks.insert(book.to_owned(), Instant::now());
    }
    let (api, book, digest) = (api.clone(), book.to_owned(), digest.to_owned());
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
        let Ok(path) = files::temp(api.prepare.dirs.staging(), "check-", ".part") else {
            return;
        };
        let fetched = kavita.download(&key, &pick, &path, MAX_ORIGINAL_BYTES).await;
        let _ = tokio::fs::remove_file(&path).await;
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

/// The fetched file read in its format and put in place as the original (`prepareForGrant`'s `withContext(IO)`).
async fn settle(
    api: &Arc<Api>,
    book: &str,
    path: &std::path::Path,
    digest: String,
    title: String,
    revision: Option<String>,
) -> Result<Staged, Stop> {
    let (state, book, path) = (api.clone(), book.to_owned(), path.to_owned());
    let settled = api
        .db(move |store| Ok(read_file(&state.prepare, store, &book, &path, &digest, title, revision)))
        .await?;
    match settled {
        Ok(staged) => Ok(staged),
        Err(Unread::Reader(code)) => Err(refused(code)),
        Err(Unread::Internal(why)) => Err(internal(why)),
    }
}

fn read_file(
    state: &State,
    store: &wordperch_store::Store,
    book: &str,
    path: &std::path::Path,
    digest: &str,
    title: String,
    revision: Option<String>,
) -> Result<Staged, Unread> {
    let io = |e: std::io::Error| Unread::Internal(e.to_string());
    let format = format::detect(path).map_err(io)?;
    let size = std::fs::metadata(path).map_err(io)?.len();
    if !format.large() && size > format::MAX_EPUB_BYTES {
        return Err(Unread::Reader("epub_size_limit"));
    }
    let kept = state.dirs.original(digest);
    if format.reusable()
        && let Some((edition, version)) = store
            .read(|db| prepared::prepared_from(db, book, digest))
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
            .write(|tx| Ok::<_, Error>(offline::kept(tx, digest, bytes, now())?))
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

/// `stillCurrent` on the caller's connection.
pub(in crate::api) fn still(db: &Connection, reader: &Reader) -> wordperch_accounts::Result<bool> {
    if reader.scheduled {
        upstream::still_current(db, &reader.linked, &reader.connection)
    } else {
        accounts::still_current(db, &reader.grant, &reader.connection, now())
    }
}

/// The edition stored, the reader's notes and places brought over, in one transaction.
async fn store(api: &Arc<Api>, reader: &Reader, book: &str, input: StoreInput) -> Result<ReadingCopy, Stop> {
    let id = wordperch_accounts::uuid()?;
    let (reader, book) = (reader.clone(), book.to_owned());
    let dirs = api.prepare.dirs.clone();
    Ok(api
        .db(move |store| {
            store.write(|tx| {
                if !still(tx, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let now = now();
                if input.existing.is_some() {
                    let bytes = std::fs::metadata(dirs.original(&input.digest))
                        .map_or(0, |m| i64::try_from(m.len()).unwrap_or(i64::MAX));
                    offline::kept(tx, &input.digest, bytes, now)?;
                }
                let edition = match (&input.existing, &input.read) {
                    (Some(existing), _) => existing.clone(),
                    (None, Some(read)) => prepared::store(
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
                prepared::carry_over(tx, &reader.grant.id, &book, &edition, now)?;
                let carried = prepared::carry_places(tx, &reader.grant.id, &book, &edition)?;
                let layout = match &input.read {
                    Some(read) => read.layout.as_ref().map(|(_, name)| (*name).to_owned()),
                    None => None,
                };
                Ok(ReadingCopy {
                    edition_id: edition,
                    title: input.title.clone(),
                    source_sha256: input.digest.clone(),
                    text_version: input.text_version.clone(),
                    layout,
                    place_notice: carried.lost_place.then(|| "another_edition".to_owned()),
                })
            })
        })
        .await?)
}

/// `offlineCopy`: while the library is down, the newest copy of a book the reader may still read offline.
async fn offline_copy(api: &Arc<Api>, reader: &Reader, book: &str) -> Result<Option<ReadingCopy>, Stop> {
    let (reader, book) = (reader.clone(), book.to_owned());
    let originals = api.prepare.dirs.originals();
    let copy = api
        .db(move |store| {
            store.write(|tx| {
                if !still(tx, &reader)? {
                    return Err(Error::Failure("sign_in_required"));
                }
                let now = now();
                wordperch_library::loans::expire(tx, now)?;
                let Some(title) = offline::title(tx, &reader.grant.id, &book, now)? else {
                    return Ok(None);
                };
                let Some((edition, sha, version)) = offline::copy(tx, &book, &originals)? else {
                    return Ok(None);
                };
                offline::read(tx, &sha, now)?;
                Ok(Some(ReadingCopy {
                    edition_id: edition,
                    title,
                    source_sha256: sha,
                    text_version: version,
                    layout: None,
                    place_notice: None,
                }))
            })
        })
        .await?;
    let Some(mut copy) = copy else { return Ok(None) };
    if [
        wordperch_content::pdf::TEXT_VERSION,
        wordperch_content::comic::TEXT_VERSION,
    ]
    .contains(&copy.text_version.as_str())
    {
        copy.layout = pages::layout(api, &copy.source_sha256)
            .await
            .ok()
            .map(|l| l.name.to_owned());
    }
    Ok(Some(copy))
}

/// `prepareNext`: after an open, the next book in the series is prepared, or only the reader's access to it renewed
/// when its copy is kept already, so it reads while the library is down.
fn prefetch(api: &Arc<Api>, reader: &Reader, book: &str) {
    let (api, reader, book) = (api.clone(), reader.clone(), book.to_owned());
    tokio::spawn(async move {
        let Some(next) = super::browse::next_in_series(&api, &reader, &book).await else {
            return;
        };
        let key = format!("{}\n{next}", reader.grant.id);
        if !lock(&api.prepare.prefetching).insert(key.clone()) {
            return;
        }
        let (n, originals) = (next.clone(), api.prepare.dirs.originals());
        let kept = api
            .db(move |store| store.read(|db| Ok(offline::copy(db, &n, &originals)?)))
            .await
            .ok()
            .flatten()
            .is_some();
        if kept {
            if let Ok(readable) = access::open(&api, &reader, &next).await {
                let _ = access::close(&api, &reader, &next, &readable, Ok(())).await;
            }
        } else {
            let _ = Box::pin(prepare(&api, &reader, &next, false)).await;
        }
        lock(&api.prepare.prefetching).remove(&key);
    });
}

/// The originals of every book an active reader of the library is in the middle of: never evicted.
fn continuing(db: &Connection, connection: &str) -> wordperch_accounts::Result<HashSet<String>> {
    let readers: Vec<String> = db
        .prepare("SELECT id FROM library_reader WHERE active=1 AND connection_id=?")?
        .query_map([connection], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut works = HashSet::new();
    for reader in readers {
        let states = wordperch_library::catalog::states::reading_states(db, &reader, connection)?;
        works.extend(
            states
                .into_iter()
                .filter(|(_, s)| s.status == "reading")
                .map(|(w, _)| w),
        );
    }
    let mut digests = HashSet::new();
    let mut statement = db.prepare("SELECT DISTINCT source_sha256 FROM reading_edition WHERE series_id=?")?;
    for work in works {
        for sha in statement.query_map([work], |r| r.get::<_, String>(0))? {
            digests.insert(sha?);
        }
    }
    Ok(digests)
}

/// The owner's cap on kept originals, a GB counted as 10^9 bytes (`offlineCacheBytes`).
fn cap(db: &Connection) -> wordperch_accounts::Result<i64> {
    let chosen: Option<String> = db
        .query_row(
            "SELECT value FROM server_setting WHERE name='offline_cache_gb'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let gb = chosen
        .and_then(|v| v.parse::<i64>().ok())
        .filter(|gb| [1, 2, 5, 10, 20, 50, 100].contains(gb))
        .unwrap_or(5);
    Ok(gb * 1_000_000_000)
}

/// `evictOriginals`: keeps the originals within the owner's cap, the least recently read going first, never one a
/// reader is in the middle of nor `keep`.
pub(in crate::api) async fn evict(api: &Arc<Api>, keep: Option<&str>) {
    let _one = api.prepare.evicting.lock().await;
    let (state, keep) = (api.clone(), keep.map(str::to_owned));
    let evicted = api
        .db(move |store| {
            let dirs = &state.prepare.dirs;
            let (candidates, used, cap) = store.write(|tx| {
                let now = now();
                offline::reconcile(tx, &dirs.originals(), now)?;
                let connection = accounts::active_connection(tx)?.unwrap_or_default();
                let mut protected = continuing(tx, &connection)?;
                protected.extend(keep.clone());
                Ok::<_, Error>((offline::candidates(tx, &protected)?, offline::used(tx)?, cap(tx)?))
            })?;
            let mut total = used;
            for candidate in candidates {
                if total <= cap {
                    break;
                }
                let _guard = lock(&state.prepare.originals_lock);
                if store.write(|tx| Ok::<_, Error>(offline::evict(tx, &candidate, now())?))? {
                    let _ = std::fs::remove_file(dirs.original(&candidate.sha256));
                    let _ = std::fs::remove_file(dirs.converted(&candidate.sha256));
                }
                total -= candidate.bytes;
            }
            Ok(())
        })
        .await;
    if let Err(error) = evicted {
        tracing::warn!(%error, "Kept originals could not be evicted");
    }
}

/// Starts what comes with preparing: the `pdf_pages` runner, and once Kotlin serves a library, an eviction that gives
/// originals kept before the cap a row (Kotlin's `Library` does this at start unless its `originals` switch is set).
pub(in crate::api) fn start(api: &Arc<Api>) {
    pages::spawn(api);
    let api = api.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if *api.upstream.ready_signal().borrow() && api.library_served().await == Some(true) {
                evict(&api, None).await;
                return;
            }
        }
    });
}
