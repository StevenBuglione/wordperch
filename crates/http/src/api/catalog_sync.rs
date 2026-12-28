use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use wordperch_library_api::offline::{DOWN, Offline as _, PLUGIN_OFF};

use wordperch_accounts_api::upstream::Upstream as _;
use wordperch_library_api::catalog::sync::Sync as _;
use wordperch_library_api::source::SourceCalls as _;

use rusqlite::Transaction;
use wordperch_accounts_api::upstream::{KeyFailure, Linked};
use wordperch_jobs_api::{Queue as _, Run, Share};
use wordperch_kavita_api::Failure;
use wordperch_kavita_api::client::Client;
use wordperch_library_provider_api::{AgeLimit, BookListing, SeriesListing};
use wordperch_store::{Error, now};
use zeroize::Zeroizing;

use super::catalog::unanswered;
use super::changes::Change;
use super::{Api, diagnostics};
use crate::Services;
use crate::api::access::granted;

pub(super) const KIND: &str = "catalog_sync";
const LANES: usize = 8;
const LISTED_AT_ONCE: usize = 1_000;
const STORED_AT_ONCE: usize = 8;
const POLL: Duration = Duration::from_secs(1);
const STOPPED_BY_OWNER: &str = "cancelled";
const KEY_REJECTED: &str = "upstream_key_rejected";

#[derive(Debug)]
enum Stop {
    Failed(String),
    Superseded,
    Unexpected,
}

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
                Error::Random(_) | Error::Internal(_) | Error::Unhandled(_) => "IllegalStateException",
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

pub(super) fn spawn<S: Services>(api: &Arc<Api<S>>) {
    let api = Arc::clone(api);
    tokio::spawn(async move {
        let running = Arc::new(Mutex::new(HashSet::<String>::new()));
        api.queue.started().await;
        loop {
            tokio::time::sleep(POLL).await;

            if let Err(error) = round(&api, &running).await {
                tracing::warn!(%error, "The catalogue sync runner could not start work");
            }
        }
    });
}

pub(super) async fn round<S: Services>(
    api: &Arc<Api<S>>,
    running: &Arc<Mutex<HashSet<String>>>,
) -> wordperch_store::Result<()> {
    let share = Share { kind: KIND, prefix: "" };
    loop {
        if lock(running).len() >= LANES {
            return Ok(());
        }
        let waiting = api.db(move |store| store.read(|db| Ok(S::Jobs::waiting(db, share)?)));
        if !waiting.await? {
            return Ok(());
        }
        let token = wordperch_crypto::tokens::secret_token().map_err(|e| Error::Random(e.to_string()))?;
        let token = token[..32].to_owned();
        let claimed = api
            .db(move |store| store.write(|tx| Ok(S::Jobs::claim(tx, share, &token, now())?)))
            .await?;
        let Some(run) = claimed else { return Ok(()) };
        lock(running).insert(run.id.clone());
        let connection = run
            .subject
            .rsplit_once('/')
            .map_or_else(String::new, |(id, _)| id.to_owned());
        let (api, running) = (Arc::clone(api), Arc::clone(running));
        tokio::spawn(async move {
            launch(&api, &connection, &run).await;
            lock(&running).remove(&run.id);
        });
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn signed_out<S: Services>(db: &rusqlite::Connection, run: &Run) -> wordperch_store::Result<bool> {
    let subject = run.subject.rsplit_once('/');
    let Some((principal, (connection, _))) = run.principal.as_deref().zip(subject) else {
        return Ok(false);
    };
    match S::AccountsUpstream::scheduled(db, principal, connection) {
        Ok(_) => Ok(false),
        Err(Error::Failure(_)) => Ok(true),
        Err(error) => Err(error),
    }
}

async fn launch<S: Services>(api: &Arc<Api<S>>, connection: &str, run: &Run) {
    let ended = match diagnostics::job("catalog_sync", run_job(api, connection, run), |_| None).await {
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
                    Some(("failed", Some(why))) if why != KEY_REJECTED && signed_out::<S>(tx, &run)? => {
                        S::Jobs::finish(tx, &run, "cancelled", None, now())?;
                    }
                    Some((state, failure)) => S::Jobs::finish(tx, &run, state, failure.as_deref(), now())?,
                    None => S::Jobs::release(tx, &run)?,
                }
                Ok(())
            })
        })
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, "A catalogue sync's end could not be recorded");
    }
}

async fn run_job<S: Services>(api: &Arc<Api<S>>, connection: &str, run: &Run) -> Result<(), Stop> {
    let subject_connection = run.subject.rsplit_once('/').map(|(c, _)| c);
    if subject_connection != Some(connection) {
        return Err(Stop::Failed("library_changed".into()));
    }
    let principal = run
        .principal
        .clone()
        .ok_or_else(|| Stop::Failed("library_changed".into()))?;
    let (kavita, key, libraries, limit) = resolve(api, connection, &principal).await?;
    let syncing = Syncing {
        kavita: &kavita,
        connection,
        principal: &principal,
        key: &key,
        run,
    };
    let (c, p) = (connection.to_owned(), principal.clone());
    let browsed = api
        .db(move |store| store.read(|db| Ok(S::LibraryCatalogSync::ready(db, &p, &c)?)))
        .await
        .map_err(|_| Stop::Unexpected)?;
    let synced = sync_now(api, syncing, &libraries, limit).await;
    let synced = synced.map(|listed| {
        let anew = api.listings.moved_on(&run.subject, listed.fingerprint);
        anew.unwrap_or(listed.stale || !browsed)
    });
    if browsed && synced.is_ok() {
        super::home::catalog_refreshed(api).await;
    } else {
        api.home.catalog_changed();
    }
    match synced {
        Ok(anew) => {
            if anew {
                let _nobody_waits = api.live.changed(&principal, Change::Shelf);
            }
            api.silent.answered(connection);
            let view = super::cover_checks::view_of(connection, &principal, &libraries, limit);
            super::adding::fit_again(api, &principal, view.clone()).await;
            super::cover_checks::queue(api, connection, &principal, view.clone()).await;
            super::whole_covers::queue(api, connection, &principal, view).await;
            super::people::refresh(api, super::people::Asking::new(kavita, connection, &principal, key));
            Ok(())
        }
        Err(SyncStop::Superseded) => {
            let (c, p, subject) = (connection.to_owned(), principal.clone(), run.subject.clone());
            drop(
                write(api, move |tx| {
                    let open = S::Jobs::open_state(tx, KIND, &subject)?;
                    Ok(S::LibraryCatalogSync::stopped(
                        tx,
                        &p,
                        &c,
                        if open.is_none() { STOPPED_BY_OWNER } else { "paused" },
                    )?)
                })
                .await,
            );
            Err(Stop::Superseded)
        }
        Err(SyncStop::Reason(reason)) => {
            tracing::warn!(reason, "Catalog sync stopped");
            if DOWN.contains(&reason.as_str()) {
                unanswered(api, connection);
            }
            let (c, p, r) = (connection.to_owned(), principal.clone(), reason.clone());
            write(api, move |tx| Ok(S::LibraryCatalogSync::stopped(tx, &p, &c, &r)?))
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

type Inputs<K> = (K, Zeroizing<String>, Vec<String>, Option<AgeLimit>);

async fn resolve<S: Services>(
    api: &Arc<Api<S>>,
    connection: &str,
    principal: &str,
) -> Result<Inputs<S::KavitaClient>, Stop> {
    match with_upstream(api, connection, principal).await {
        Ok(Some(inputs)) => Ok(inputs),
        Ok(None) | Err(Reach::Reader) => Err(Stop::Failed("reader_signed_out".into())),
        Err(Reach::Library(code @ (KEY_REJECTED | PLUGIN_OFF))) => Err(Stop::Failed(code.into())),
        Err(Reach::Library(_)) => {
            unanswered(api, connection);
            Err(Stop::Failed("library_unreachable".into()))
        }
        Err(Reach::Unexpected) => Err(Stop::Unexpected),
    }
}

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
            Error::Store(_) | Error::Random(_) | Error::Internal(_) | Error::Unhandled(_) => Self::Unexpected,
        }
    }
}

pub(super) async fn with_upstream<S: Services>(
    api: &Arc<Api<S>>,
    connection: &str,
    principal: &str,
) -> Result<Option<Inputs<S::KavitaClient>>, Reach> {
    let aead = api.aead().ok_or(Reach::Reader)?;
    let (c, p) = (connection.to_owned(), principal.to_owned());
    let (linked, base) = api
        .db(move |store| {
            store.read(|db| {
                let linked = S::AccountsUpstream::scheduled(db, &p, &c)?;
                let base = S::LibrarySource::base_url(db, &c)?;
                Ok((linked, base))
            })
        })
        .await?;
    let kavita = super::catalog::connection(api, connection, base)
        .await
        .map_err(|why| Reach::Library(why.or("upstream_unavailable")))?;
    let (c, l, a) = (connection.to_owned(), linked.clone(), Arc::clone(&aead));
    let key = api
        .db(move |store| Ok(S::AccountsUpstream::key(store, &a, &l, &c, now())))
        .await?
        .map_err(|e| match e {
            KeyFailure::Reader(_) => Reach::Reader,
            KeyFailure::Unexpected => Reach::Unexpected,
        })?;
    match reach(api, &kavita, connection, &linked, &key).await {
        Ok(Some((libraries, limit))) => Ok(Some((kavita, key, libraries, limit))),
        Ok(None) => Ok(None),
        Err(Reach::Library(KEY_REJECTED)) => {
            reject_link(api, connection.to_owned(), linked).await?;
            Err(Reach::Library(KEY_REJECTED))
        }
        Err(other) => Err(other),
    }
}

pub(super) async fn reject_link<S: Services>(
    api: &Arc<Api<S>>,
    source: String,
    link: Linked,
) -> wordperch_store::Result<()> {
    let reader = link.id.clone();
    let newly = api
        .db(move |store| {
            store.write(|tx| {
                let newly = S::AccountsUpstream::still_current(tx, &link, &source)?;
                S::LibraryOffline::forget_reader(tx, &link.id)?;
                if source.starts_with("member-") {
                    S::AccountsUpstream::reject_member(tx, &source, &link, now())?;
                } else {
                    S::AccountsUpstream::key_rejected(tx, &link, now())?;
                }
                Ok(newly)
            })
        })
        .await?;
    if newly {
        let _nobody_waits = api.live.changed(&reader, Change::Shelf);
    }
    Ok(())
}

async fn reach<S: Services>(
    api: &Arc<Api<S>>,
    kavita: &impl Client,
    connection: &str,
    linked: &Linked,
    key: &str,
) -> Result<Option<(Vec<String>, Option<AgeLimit>)>, Reach> {
    let (account, sections) = tokio::join!(kavita.linked(key), kavita.libraries(key));
    let account = account.map_err(|f| Reach::Library(f.0))?;
    if account.id != linked.upstream_id {
        return Err(Reach::Library(KEY_REJECTED));
    }
    if linked.created.as_ref().is_some_and(|c| *c != account.created_at) {
        return Err(Reach::Reader);
    }
    let (c, l, created) = (connection.to_owned(), linked.clone(), account.created_at.clone());
    if linked.created.is_none() && !connection.starts_with("member-") {
        api.db(move |store| store.write(|tx| S::AccountsUpstream::keep_created(tx, &l, &c, &created)))
            .await?;
    }
    let p = linked.id.clone();
    let sections: Vec<String> = sections
        .map_err(|f| Reach::Library(f.0))?
        .into_iter()
        .map(|s| s.id)
        .collect();
    let libraries = api
        .db(move |store| store.read(|db| Ok(granted::<S>(db, &p, None)?.libraries)))
        .await?;
    let allowed = S::AccountsUpstream::scoped_sections(libraries.as_deref(), connection, &sections);
    Ok((!allowed.is_empty()).then_some((allowed, account.age_limit)))
}

async fn write<S: Services, T: Send + 'static>(
    api: &Arc<Api<S>>,
    work: impl FnOnce(&Transaction<'_>) -> wordperch_store::Result<T> + Send + 'static,
) -> wordperch_store::Result<T> {
    api.db(move |store| store.write(work)).await
}

async fn progress<S: Services>(api: &Arc<Api<S>>, run: &Run, done: usize, total: usize) -> Result<(), SyncStop> {
    let run = run.clone();
    let current = write(api, move |tx| {
        Ok(S::Jobs::report(tx, &run, count(done), Some(count(total)), None)?)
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

struct Syncing<'a, K> {
    kavita: &'a K,
    connection: &'a str,
    principal: &'a str,
    key: &'a str,
    run: &'a Run,
}

impl<K> Clone for Syncing<'_, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Syncing<'_, K> {}

struct Synced {
    fingerprint: u64,
    stale: bool,
}

async fn sync_now<S: Services, K: Client>(
    api: &Arc<Api<S>>,
    syncing: Syncing<'_, K>,
    libraries: &[String],
    limit: Option<AgeLimit>,
) -> Result<Synced, SyncStop> {
    let Syncing {
        kavita,
        connection,
        principal,
        key,
        run,
    } = syncing;
    let generation = millis();
    let (c, p) = (connection.to_owned(), principal.to_owned());
    write(api, move |tx| Ok(S::LibraryCatalogSync::begin(tx, &p, &c, now())?)).await?;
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
    let listed: Arc<[SeriesListing]> = Arc::from(listed);
    let mut stale = Vec::new();
    for from in (0..listed.len()).step_by(LISTED_AT_ONCE) {
        let (c, p, l) = (connection.to_owned(), principal.to_owned(), Arc::clone(&listed));
        let found = write(api, move |tx| {
            let part = l.get(from..l.len().min(from + LISTED_AT_ONCE)).unwrap_or_default();
            S::LibraryCatalogSync::store_listed(tx, &p, &c, part, generation)
        })
        .await?;
        stale.extend(found);
    }
    let (c, p, total, fresh) = (
        connection.to_owned(),
        principal.to_owned(),
        listed.len(),
        listed.len() - stale.len(),
    );
    let every = Arc::clone(&listed);
    write(api, move |tx| {
        S::LibraryCatalogSync::listed(tx, &p, &c, &every, limit)?;
        Ok(S::LibraryCatalogSync::totals(tx, &p, &c, total, fresh)?)
    })
    .await?;
    progress(api, run, fresh, total).await?;
    read_again(api, syncing, &listed, &stale).await?;
    let (c, p, l, r) = (
        connection.to_owned(),
        principal.to_owned(),
        libraries.to_vec(),
        run.clone(),
    );
    write(api, move |tx| {
        let now = now();
        let sync = wordperch_library_api::catalog::sync::Finish {
            principal: &p,
            connection: &c,
            generation,
            restricted: limit.is_some(),
            libraries: &l,
        };
        S::LibraryCatalogSync::finish(tx, sync, now)?;
        super::tidy::join_namesakes::<S>(tx, now)?;
        S::Jobs::finish(tx, &r, "done", None, now)?;
        Ok(())
    })
    .await?;
    tracing::info!(series = listed.len(), again = stale.len(), "Catalog sync finished");
    Ok(Synced {
        fingerprint: super::catalog::fingerprint(&listed),
        stale: !stale.is_empty(),
    })
}

async fn read_again<S: Services, K: Client>(
    api: &Arc<Api<S>>,
    syncing: Syncing<'_, K>,
    listed: &[SeriesListing],
    stale: &[String],
) -> Result<(), SyncStop> {
    let Syncing {
        kavita,
        connection,
        principal,
        key,
        run,
    } = syncing;
    let gate = Arc::new(tokio::sync::Semaphore::new(6));
    let mut done = listed.len() - stale.len();
    for chunk in stale.chunks(48) {
        let reads: Vec<_> = chunk
            .iter()
            .map(|id| {
                let (gate, kavita, key, id) = (Arc::clone(&gate), kavita.clone(), key.to_owned(), id.clone());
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
                Err(_) => books.push(None),
                Ok(found) => books.push(Some(found)),
            }
        }
        let read = chunk
            .iter()
            .zip(books)
            .filter_map(|(id, found)| Some((listed.iter().rev().find(|s| s.id == *id).cloned()?, found?)))
            .collect();
        store_read(api, syncing, read).await?;
        done += chunk.len();
        let (c, p) = (connection.to_owned(), principal.to_owned());
        write(api, move |tx| Ok(S::LibraryCatalogSync::done(tx, &p, &c, done)?)).await?;
        progress(api, run, done, listed.len()).await?;
    }
    Ok(())
}

async fn store_read<S: Services, K: Client>(
    api: &Arc<Api<S>>,
    syncing: Syncing<'_, K>,
    mut read: Vec<(SeriesListing, Vec<BookListing>)>,
) -> Result<(), SyncStop> {
    while !read.is_empty() {
        let rest = read.split_off(read.len().min(STORED_AT_ONCE));
        let part = std::mem::replace(&mut read, rest);
        let (c, p) = (syncing.connection.to_owned(), syncing.principal.to_owned());
        write(api, move |tx| {
            for (series, found) in &part {
                S::LibraryCatalogSync::store_books(tx, &p, &c, series, found, now())?;
            }
            Ok(())
        })
        .await?;
    }
    Ok(())
}
