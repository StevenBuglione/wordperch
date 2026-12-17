//! The front door's runner for the active library's catalogue syncs (S7, S14; Kotlin `CatalogSyncKind`,
//! `Catalog.runJob` and `Catalog.syncNow`). Kotlin still queues each reader's sync and lists and controls it in
//! Admin → Jobs; with `catalog-sync-runs` in its `WORDPERCH_KOTLIN_OFF` it never claims one for the library readers
//! sign in to, and this runner does.
//!
//! A run finds the reader's key the way Kotlin's resume does (`withUpstream` for a scheduled grant), then writes what
//! Kotlin's sync writes, statement by statement and transaction by transaction, telling Kotlin to drop what it built
//! from the catalogue after each one. A pause or cancel from the owner clears the run's token: the next progress
//! report sees it, and the run stops as Kotlin's does.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rusqlite::{OptionalExtension as _, Transaction};
use wordperch_accounts::upstream::{self, KeyFailure, Linked};
use wordperch_accounts::{Error, now};
use wordperch_jobs::{Run, Share};
use wordperch_kavita::{Failure, Kavita};
use wordperch_library::catalog::sync;
use wordperch_library_protocol::SeriesListing;
use zeroize::Zeroizing;

use super::Api;

const KIND: &str = "catalog_sync";
/// Kotlin's lanes for the kind: several readers' syncs at once.
const LANES: usize = 8;
/// How often the runner looks for queued syncs. Kotlin's queue wakes on a submit; the runner is told nothing.
const POLL: Duration = Duration::from_secs(1);
const STOPPED_BY_OWNER: &str = "cancelled";
const KEY_REJECTED: &str = "upstream_key_rejected";

/// Why a run ended without finishing.
#[derive(Debug)]
enum Stop {
    /// A `JobFailure`: the job fails with this reason.
    Failed(String),
    /// The owner paused or cancelled it, or it was replaced: it stops where it is.
    Superseded,
    /// Anything else Kotlin's queue records as `unexpected_error`.
    Unexpected,
}

/// What a sync stopped by: a library failure's code, or the name of the exception Kotlin would have thrown.
#[derive(Debug)]
enum SyncStop {
    Superseded,
    Reason(String),
}

impl From<Error> for SyncStop {
    fn from(error: Error) -> Self {
        Self::Reason(
            match error {
                Error::Failure(code) => code,
                Error::Store(_) => "SQLiteException",
                Error::Random(_) | Error::Internal(_) => "IllegalStateException",
            }
            .to_owned(),
        )
    }
}

impl From<Failure> for SyncStop {
    fn from(failure: Failure) -> Self {
        Self::Reason(failure.0.to_owned())
    }
}

/// Starts the runner; it waits for Kotlin to serve a library before it takes anything.
pub(super) fn spawn(api: &Arc<Api>) {
    let api = api.clone();
    tokio::spawn(async move {
        let running = Arc::new(Mutex::new(HashSet::<String>::new()));
        let mut recovered = HashSet::new();
        loop {
            tokio::time::sleep(POLL).await;
            if !*api.upstream.ready_signal().borrow() || api.library_served().await != Some(true) {
                continue;
            }
            if let Err(error) = round(&api, &running, &mut recovered).await {
                tracing::warn!(%error, "The catalogue sync runner could not start work");
            }
        }
    });
}

/// One look at the queue: what this process left running goes back first, then waiting syncs start while a lane is free.
async fn round(
    api: &Arc<Api>,
    running: &Arc<Mutex<HashSet<String>>>,
    recovered: &mut HashSet<String>,
) -> wordperch_accounts::Result<()> {
    let Some(connection) = api
        .db(|store| store.read(wordperch_accounts::reader::active_connection))
        .await?
    else {
        return Ok(());
    };
    let prefix = format!("{connection}/");
    if !recovered.contains(&connection) {
        let p = prefix.clone();
        let count = api
            .db(move |store| {
                store.write(|tx| Ok(wordperch_jobs::recover(tx, Share { kind: KIND, prefix: &p }, now())?))
            })
            .await?;
        if count > 0 {
            tracing::info!(count, "Resuming interrupted catalogue syncs");
        }
        recovered.insert(connection.clone());
    }
    loop {
        if lock(running).len() >= LANES {
            return Ok(());
        }
        let p = prefix.clone();
        let waiting =
            api.db(move |store| store.read(|db| Ok(wordperch_jobs::waiting(db, Share { kind: KIND, prefix: &p })?)));
        if !waiting.await? {
            return Ok(());
        }
        let token = wordperch_crypto::tokens::secret_token().map_err(|e| Error::Random(e.to_string()))?;
        let token = token[..32].to_owned();
        let p = prefix.clone();
        let claimed = api
            .db(move |store| {
                store.write(|tx| {
                    Ok(wordperch_jobs::claim(
                        tx,
                        Share { kind: KIND, prefix: &p },
                        &token,
                        now(),
                    )?)
                })
            })
            .await?;
        let Some(run) = claimed else { return Ok(()) };
        lock(running).insert(run.id.clone());
        let (api, running, connection) = (api.clone(), running.clone(), connection.clone());
        tokio::spawn(async move {
            launch(&api, &connection, &run).await;
            lock(&running).remove(&run.id);
        });
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs a claimed sync and records how it ended (`Jobs.launch`).
async fn launch(api: &Arc<Api>, connection: &str, run: &Run) {
    let ended = match run_job(api, connection, run).await {
        Ok(()) => Some(("done", None)),
        Err(Stop::Failed(reason)) => Some(("failed", Some(reason))),
        Err(Stop::Unexpected) => Some(("failed", Some("unexpected_error".to_owned()))),
        Err(Stop::Superseded) => None,
    };
    let run = run.clone();
    let written = api
        .db(move |store| {
            store.write(|tx| {
                match &ended {
                    Some((state, failure)) => wordperch_jobs::finish(tx, &run, state, failure.as_deref(), now())?,
                    // Stopped by something other than the owner: it waits again (here, a no-op once the owner's
                    // pause or cancel cleared the token).
                    None => wordperch_jobs::release(tx, &run)?,
                }
                Ok(())
            })
        })
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, "A catalogue sync's end could not be recorded");
    }
}

/// The reader's key, libraries and whether an age limit applies, then the sync (`Catalog.runJob`).
async fn run_job(api: &Arc<Api>, connection: &str, run: &Run) -> Result<(), Stop> {
    let subject_connection = run.subject.rsplit_once('/').map(|(c, _)| c);
    if subject_connection != Some(connection) {
        return Err(Stop::Failed("library_changed".into()));
    }
    let principal = run
        .principal
        .clone()
        .ok_or_else(|| Stop::Failed("library_changed".into()))?;
    let (kavita, key, libraries, restricted) = resolve(api, connection, &principal).await?;
    match sync_now(api, &kavita, connection, &principal, &key, &libraries, restricted, run).await {
        Ok(()) => Ok(()),
        Err(SyncStop::Superseded) => {
            // Paused, cancelled or replaced: readers stop seeing it as under way.
            let (c, p, subject) = (connection.to_owned(), principal.clone(), run.subject.clone());
            let _ = write(api, move |tx| {
                let open = wordperch_jobs::open_state(tx, KIND, &subject)?;
                Ok(sync::stopped(
                    tx,
                    &p,
                    &c,
                    if open.is_none() { STOPPED_BY_OWNER } else { "paused" },
                )?)
            })
            .await;
            Err(Stop::Superseded)
        }
        Err(SyncStop::Reason(reason)) => {
            tracing::warn!(reason, "Catalog sync stopped");
            let (c, p, r) = (connection.to_owned(), principal.clone(), reason.clone());
            write(api, move |tx| Ok(sync::stopped(tx, &p, &c, &r)?))
                .await
                .map_err(|_| Stop::Unexpected)?;
            Err(Stop::Failed(if reason == KEY_REJECTED {
                reason
            } else {
                "library_unreachable".into()
            }))
        }
    }
}

type Inputs = (Kavita, Zeroizing<String>, Vec<String>, bool);

/// Finds the reader's key and libraries as Kotlin's resume does, mapping what goes wrong to the job's failure.
async fn resolve(api: &Arc<Api>, connection: &str, principal: &str) -> Result<Inputs, Stop> {
    match with_upstream(api, connection, principal).await {
        Ok(Some(inputs)) => Ok(inputs),
        // Without any of this library's sections, nothing asked for a sync.
        Ok(None) | Err(Reach::Reader) => Err(Stop::Failed("reader_signed_out".into())),
        Err(Reach::Library(code)) => Err(Stop::Failed(
            if code == KEY_REJECTED {
                code
            } else {
                "library_unreachable"
            }
            .into(),
        )),
        Err(Reach::Unexpected) => Err(Stop::Unexpected),
    }
}

/// How reaching the library for a reader failed: Kotlin's `ReaderFailure`, `LibraryFailure` or anything else.
#[derive(Debug)]
pub(super) enum Reach {
    Reader,
    Library(&'static str),
    Unexpected,
}

impl From<Error> for Reach {
    fn from(error: Error) -> Self {
        match error {
            Error::Failure(_) => Self::Reader,
            _ => Self::Unexpected,
        }
    }
}

/// `withUpstream` for a scheduled grant: the reader's account and libraries, the account's creation time kept, and
/// a reader whose key Kavita refused signed out. Returns the key, the sections of this library the reader may read
/// and whether an age limit applies, or `None` when they may read none of its sections.
///
/// Kotlin also refreshes the reader's other libraries' catalogues here; the runner leaves that to their next
/// request.
pub(super) async fn with_upstream(api: &Arc<Api>, connection: &str, principal: &str) -> Result<Option<Inputs>, Reach> {
    let aead = api.aead().ok_or(Reach::Reader)?;
    let (c, p) = (connection.to_owned(), principal.to_owned());
    let (linked, base) = api
        .db(move |store| {
            store.read(|db| {
                let linked = upstream::scheduled(db, &p, &c)?;
                let base: Option<String> = db
                    .query_row("SELECT base_url FROM library_connection WHERE id=?", [&c], |r| r.get(0))
                    .optional()?;
                Ok((linked, base))
            })
        })
        .await?;
    let kavita = base.and_then(|b| api.kavita(&b)).ok_or(Reach::Unexpected)?;
    let (c, l, a) = (connection.to_owned(), linked.clone(), aead.clone());
    let key = api
        .db(move |store| Ok(upstream::key(store, &a, &l, &c, now())))
        .await?
        .map_err(|e| match e {
            KeyFailure::Reader(_) => Reach::Reader,
            KeyFailure::Unexpected => Reach::Unexpected,
        })?;
    match reach(api, &kavita, connection, &linked, &key).await {
        Ok(Some((libraries, restricted))) => Ok(Some((kavita, key, libraries, restricted))),
        Ok(None) => Ok(None),
        Err(Reach::Library(KEY_REJECTED)) => {
            let l = linked.clone();
            api.db(move |store| store.write(|tx| upstream::key_rejected(tx, &l, now())))
                .await?;
            Err(Reach::Library(KEY_REJECTED))
        }
        Err(other) => Err(other),
    }
}

/// The account and its libraries at once; the account's failure is the one reported.
async fn reach(
    api: &Arc<Api>,
    kavita: &Kavita,
    connection: &str,
    linked: &Linked,
    key: &str,
) -> Result<Option<(Vec<String>, bool)>, Reach> {
    let (account, sections) = tokio::join!(kavita.linked(key), kavita.libraries(key));
    let account = account.map_err(|f| Reach::Library(f.0))?;
    if account.id != linked.upstream_id {
        return Err(Reach::Library(KEY_REJECTED));
    }
    if linked.created.as_ref().is_some_and(|c| *c != account.created_at) {
        return Err(Reach::Reader);
    }
    let (c, l, created) = (connection.to_owned(), linked.clone(), account.created_at.clone());
    if linked.created.is_none() {
        api.db(move |store| store.write(|tx| upstream::keep_created(tx, &l, &c, &created)))
            .await?;
    }
    let p = linked.id.clone();
    let sections: Vec<String> = sections
        .map_err(|f| Reach::Library(f.0))?
        .into_iter()
        .map(|s| s.id)
        .collect();
    let allowed = api
        .db(move |store| store.read(|db| upstream::allowed_sections(db, &p, &sections)))
        .await?;
    let restricted = account.age_limit.is_some_and(|a| a.rating > 0);
    Ok((!allowed.is_empty()).then_some((allowed, restricted)))
}

async fn write<T: Send + 'static>(
    api: &Arc<Api>,
    work: impl FnOnce(&Transaction<'_>) -> wordperch_accounts::Result<T> + Send + 'static,
) -> wordperch_accounts::Result<T> {
    api.db(move |store| store.write(work)).await
}

/// A catalogue write, then Kotlin told to drop what it built from the catalogue (`Catalog.version`).
async fn catalog_write<T: Send + 'static>(
    api: &Arc<Api>,
    work: impl FnOnce(&Transaction<'_>) -> wordperch_accounts::Result<T> + Send + 'static,
) -> Result<T, SyncStop> {
    let result = write(api, work).await?;
    api.upstream
        .invalidate(&serde_json::json!({ "scopes": ["catalog"] }))
        .await;
    Ok(result)
}

/// Progress for Admin → Jobs; a run the owner paused, cancelled or replaced stops here.
async fn progress(api: &Arc<Api>, run: &Run, done: usize, total: usize) -> Result<(), SyncStop> {
    let run = run.clone();
    let current = write(api, move |tx| {
        Ok(wordperch_jobs::report(tx, &run, count(done), Some(count(total)), None)?)
    })
    .await?;
    if current { Ok(()) } else { Err(SyncStop::Superseded) }
}

fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// `Catalog.syncNow`: every series listed, those that changed read again six at a time, and what's gone removed.
#[expect(
    clippy::too_many_arguments,
    reason = "Kotlin's sync inputs, as the job resolved them"
)]
async fn sync_now(
    api: &Arc<Api>,
    kavita: &Kavita,
    connection: &str,
    principal: &str,
    key: &str,
    libraries: &[String],
    restricted: bool,
    run: &Run,
) -> Result<(), SyncStop> {
    let generation = millis();
    let (c, p) = (connection.to_owned(), principal.to_owned());
    catalog_write(api, move |tx| Ok(sync::begin(tx, &p, &c, now())?)).await?;
    let mut listed: Vec<SeriesListing> = Vec::new();
    let mut page = 1;
    loop {
        let found = kavita.catalog_page(key, page, 200).await?;
        let empty = found.rows.is_empty();
        listed.extend(found.rows);
        if !found.more || empty || page >= 500 {
            break;
        }
        page += 1;
    }
    let listed = Arc::new(listed);
    let (c, p, l) = (connection.to_owned(), principal.to_owned(), listed.clone());
    let stale = catalog_write(api, move |tx| sync::store_listed(tx, &p, &c, &l, generation)).await?;
    let (c, p, total, fresh) = (
        connection.to_owned(),
        principal.to_owned(),
        listed.len(),
        listed.len() - stale.len(),
    );
    catalog_write(api, move |tx| Ok(sync::totals(tx, &p, &c, total, fresh)?)).await?;
    progress(api, run, fresh, total).await?;
    read_again(api, kavita, connection, principal, key, &listed, &stale, run).await?;
    let (c, p, l, r) = (
        connection.to_owned(),
        principal.to_owned(),
        libraries.to_vec(),
        run.clone(),
    );
    catalog_write(api, move |tx| {
        let now = now();
        sync::finish(tx, &p, &c, generation, restricted, &l, now)?;
        // The job ends in the same write: a request between the two would find the sync neither under way nor
        // finished and queue another, which Kotlin's in-process `pending` prevents when it runs the syncs itself.
        wordperch_jobs::finish(tx, &r, "done", None, now)?;
        Ok(())
    })
    .await?;
    tracing::info!(series = listed.len(), again = stale.len(), "Catalog sync finished");
    Ok(())
}

/// Reads the stale series' books, 48 at a time and six at once, storing each series in the order listed.
#[expect(clippy::too_many_arguments, reason = "the sync's state, passed along")]
async fn read_again(
    api: &Arc<Api>,
    kavita: &Kavita,
    connection: &str,
    principal: &str,
    key: &str,
    listed: &Arc<Vec<SeriesListing>>,
    stale: &[String],
    run: &Run,
) -> Result<(), SyncStop> {
    let gate = Arc::new(tokio::sync::Semaphore::new(6));
    let mut done = listed.len() - stale.len();
    for chunk in stale.chunks(48) {
        let reads: Vec<_> = chunk
            .iter()
            .map(|id| {
                let (gate, kavita, key, id) = (gate.clone(), kavita.clone(), key.to_owned(), id.clone());
                tokio::spawn(async move {
                    let _permit = gate.acquire_owned().await;
                    kavita.books(&key, &id).await
                })
            })
            .collect();
        let mut books = Vec::with_capacity(reads.len());
        let mut handles = reads.into_iter();
        while let Some(read) = handles.next() {
            match read.await.unwrap_or(Err(Failure("upstream_unavailable"))) {
                Err(Failure(KEY_REJECTED)) => {
                    handles.for_each(|h| h.abort());
                    return Err(SyncStop::Reason(KEY_REJECTED.into()));
                }
                // A series Kavita can't list now is read again next time.
                Err(_) => books.push(None),
                Ok(found) => books.push(Some(found)),
            }
        }
        for (id, found) in chunk.iter().zip(books) {
            let Some(found) = found else { continue };
            let Some(series) = listed.iter().rev().find(|s| s.id == *id).cloned() else {
                continue;
            };
            let (c, p) = (connection.to_owned(), principal.to_owned());
            catalog_write(api, move |tx| sync::store_books(tx, &p, &c, &series, &found, now())).await?;
        }
        done += chunk.len();
        let (c, p) = (connection.to_owned(), principal.to_owned());
        catalog_write(api, move |tx| Ok(sync::done(tx, &p, &c, done)?)).await?;
        progress(api, run, done, listed.len()).await?;
    }
    Ok(())
}
