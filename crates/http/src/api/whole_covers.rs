use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use sha2::{Digest as _, Sha256};
use wordperch_content::book_cover::from_picture;
use wordperch_content::helper::HelperError;
use wordperch_content::parts::{Look, Parts, TAIL};
use wordperch_core::language::Language;
use wordperch_folders_api::NATIVE;
use wordperch_jobs_api::kinds::{COVER_CHECK, WHOLE_COVERS};
use wordperch_jobs_api::titles;
use wordperch_jobs_api::{Queue as _, Run, Submission};
use wordperch_kavita_api::Failure;
use wordperch_kavita_api::client::Client as _;
use wordperch_kavita_api::cover::Cover;
use wordperch_library_api::catalog::query::View;
use wordperch_library_api::catalog::text::WHOLE_SERIES;
use wordperch_library_api::cover_checks::{CoverChecks as _, Cut};
use wordperch_library_api::offline::Offline as _;
use wordperch_library_provider_api::{Part, Span};
use wordperch_store::{Error, Result, now};

use super::Api;
use super::cover_checks::{Ended, Source, opened, served};
use super::prepare::covers::Kept;
use super::prepare::lock;
use crate::Services;

const MOST_KEPT: u64 = 1 << 30;
const MOST_PARTS: usize = 10;
const MOST_CUT_OFF: usize = 3;
const ASK_AGAIN: Duration = Duration::from_hours(24);
const LOOK_AGAIN: Duration = Duration::from_secs(1);
const BETWEEN_BOOKS: Duration = Duration::from_millis(500);

#[derive(Debug, Default)]
pub(super) struct Waiting {
    denied: Mutex<HashMap<String, Instant>>,
    unanswered: Mutex<HashSet<String>>,
}

impl Waiting {
    fn denied_now(&self, subject: &str) {
        lock(&self.denied).insert(subject.to_owned(), Instant::now());
    }

    fn denied_lately(&self, subject: &str) -> bool {
        lock(&self.denied)
            .get(subject)
            .is_some_and(|at| at.elapsed() < ASK_AGAIN)
    }

    fn unanswered_last(&self, books: &mut [Cut]) {
        let unanswered = lock(&self.unanswered);
        books.sort_by_key(|book| unanswered.contains(&book.shown.copy));
    }
}

enum Stop {
    Refused,
    Silent,
    CutOff,
    Denied,
    Superseded,
    Broken,
}

impl From<Failure> for Stop {
    fn from(Failure(code): Failure) -> Self {
        match code {
            "upstream_unavailable" | "upstream_tls_error" | "upstream_dns_error" => Self::Silent,
            "incomplete_epub" => Self::CutOff,
            "download_denied" | "upstream_access_denied" | "upstream_key_rejected" | "upstream_unsupported" => {
                Self::Denied
            }
            _ => Self::Refused,
        }
    }
}

impl From<std::io::Error> for Stop {
    fn from(error: std::io::Error) -> Self {
        tracing::warn!(%error, "A fetched cover could not be kept");
        Self::Broken
    }
}

impl From<HelperError> for Stop {
    fn from(error: HelperError) -> Self {
        match error {
            HelperError::Crashed { .. } | HelperError::TimedOut(_) | HelperError::OutputTooLarge(_) => Self::Refused,
            HelperError::Start(_) | HelperError::Unreadable(_) | HelperError::Io(_) => {
                tracing::warn!(%error, "A fetched cover could not be compared");
                Self::Broken
            }
        }
    }
}

async fn left<S: Services>(api: &Arc<Api<S>>, view: View) -> Result<Vec<Cut>> {
    let cut = api
        .db(move |store| store.read(|db| Ok(S::LibraryCoverChecks::perhaps_cut(db, &view)?)))
        .await?;
    let dirs = api.prepare.dirs.clone();
    let undecided = tokio::task::spawn_blocking(move || {
        cut.into_iter()
            .filter(|book| !Kept::fetched(&dirs, &book.shown).decided())
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|_| Error::Internal("the kept covers could not be read"))?;
    let originals = api.prepare.dirs.originals();
    api.db(move |store| store.read(|db| Ok(without_a_file::<S>(db, undecided, &originals)?)))
        .await
}

fn without_a_file<S: Services>(db: &Connection, books: Vec<Cut>, originals: &Path) -> rusqlite::Result<Vec<Cut>> {
    let mut left = Vec::new();
    for book in books {
        if S::LibraryOffline::copy(db, &book.book, originals)?.is_none() {
            left.push(book);
        }
    }
    Ok(left)
}

fn going_on<S: Services>(tx: &Connection, run: &Run, done: i64, total: i64) -> rusqlite::Result<(bool, bool)> {
    let ours = S::Jobs::report(tx, run, done, Some(total), None)?;
    let checking = S::Jobs::open_state(tx, COVER_CHECK.id, &run.subject)?;
    Ok((ours, checking.is_some()))
}

pub(super) async fn queue<S: Services>(api: &Arc<Api<S>>, connection: &str, principal: &str, view: View) {
    let subject = format!("{connection}/{principal}");
    if api.prepare.helper.is_none() || connection == NATIVE || api.prepare.waiting.denied_lately(&subject) {
        return;
    }
    if let Err(error) = queued(api, connection, principal, view).await {
        tracing::warn!(%error, "The whole covers could not be queued");
    }
}

async fn queued<S: Services>(api: &Arc<Api<S>>, connection: &str, principal: &str, view: View) -> Result<()> {
    if left(api, view).await?.is_empty() {
        return Ok(());
    }
    let (principal, subject) = (principal.to_owned(), format!("{connection}/{principal}"));
    let id = wordperch_store::uuid()?;
    api.db(move |store| {
        let job = Submission {
            id: &id,
            kind: WHOLE_COVERS.id,
            subject: &subject,
            title: titles::whole_covers(Language::English),
            principal: Some(&principal),
        };
        store.write(|tx| {
            if S::Jobs::open_state(tx, WHOLE_COVERS.id, &subject)?.is_none() {
                S::Jobs::submit(tx, job, now())?;
            }
            Ok(())
        })
    })
    .await
}

pub(super) async fn fetch_all<S: Services>(api: &Arc<Api<S>>, run: &Run) -> std::result::Result<(), Ended> {
    let (connection, principal) = run.subject.rsplit_once('/').ok_or(Ended::Failed("unexpected_error"))?;
    let source = opened(api, connection, principal).await?;
    let mut room = tidied(api).await?;
    let mut left = left(api, source.view.clone()).await?;
    api.prepare.waiting.unanswered_last(&mut left);
    let fetching = Fetching {
        api,
        run,
        connection,
        source: &source,
        total: left.len(),
    };
    let mut cut_off = 0;
    for (done, book) in left.iter().enumerate() {
        if room == 0 {
            tracing::info!("The whole covers fill their folder; the rest stay as the library sends them");
            return Ok(());
        }
        match fetching.one(done, book).await {
            Ok(bytes) => {
                cut_off = 0;
                room = room.saturating_sub(bytes);
            }
            Err(Stop::CutOff) => cut_off += 1,
            Err(Stop::Silent) => {
                lock(&api.prepare.waiting.unanswered).insert(book.shown.copy.clone());
                return Err(Ended::Failed("library_unreachable"));
            }
            Err(Stop::Denied) => {
                api.prepare.waiting.denied_now(&run.subject);
                return Ok(());
            }
            Err(Stop::Superseded) => return Err(Ended::Superseded),
            Err(Stop::Refused | Stop::Broken) => return Err(Ended::Failed("unexpected_error")),
        }
        if cut_off >= MOST_CUT_OFF {
            return Err(Ended::Failed("library_unreachable"));
        }
        tokio::time::sleep(BETWEEN_BOOKS).await;
    }
    Ok(())
}

async fn tidied<S: Services>(api: &Arc<Api<S>>) -> Result<u64> {
    let shown = api
        .db(|store| store.read(|db| Ok(S::LibraryCoverChecks::all_shown(db)?)))
        .await?;
    let dirs = api.prepare.dirs.clone();
    tokio::task::spawn_blocking(move || {
        let wanted: HashSet<OsString> = shown
            .iter()
            .flat_map(|shown| {
                Kept::fetched(&dirs, shown)
                    .files()
                    .map(|file| file.file_name().map(OsString::from))
            })
            .flatten()
            .collect();
        MOST_KEPT.saturating_sub(only(&dirs.fetched_covers(), &wanted))
    })
    .await
    .map_err(|_| Error::Internal("the kept covers could not be tidied"))
}

fn only(folder: &Path, wanted: &HashSet<OsString>) -> u64 {
    let Ok(files) = std::fs::read_dir(folder) else { return 0 };
    let mut bytes = 0;
    for file in files.flatten() {
        if wanted.contains(&file.file_name()) {
            bytes += file.metadata().map_or(0, |about| about.len());
        } else {
            drop(std::fs::remove_file(file.path()));
        }
    }
    bytes
}

struct Fetching<'a, S: Services> {
    api: &'a Arc<Api<S>>,
    run: &'a Run,
    connection: &'a str,
    source: &'a Source<S::KavitaClient>,
    total: usize,
}

impl<S: Services> Fetching<'_, S> {
    async fn one(&self, done: usize, book: &Cut) -> std::result::Result<u64, Stop> {
        self.turn(done).await?;
        let Source { library, key, .. } = self.source;
        let chapter = (book.chapter != WHOLE_SERIES).then_some(book.chapter.as_str());
        let compared = match library.cover(key, &book.series, chapter).await {
            Ok(cover) if *Sha256::digest(&cover.bytes) != *book.shown.digest => {
                served(self.api, book.shown.copy.clone(), cover);
                return Ok(0);
            }
            Ok(cover) => self.compared(done, book, cover).await,
            Err(failure) => Err(failure.into()),
        };
        let whole = match compared {
            Ok(whole) => whole,
            Err(Stop::Refused) => None,
            Err(other) => return Err(other),
        };
        let bytes = whole.as_ref().map_or(0, Vec::len);
        let (api, book) = (Arc::clone(self.api), book.clone());
        tokio::task::spawn_blocking(move || {
            Kept::fetched(&api.prepare.dirs, &book.shown).keep(whole.as_deref())?;
            if whole.is_some() {
                api.prepare.sized.forget(&book.book)?;
            }
            Ok::<_, std::io::Error>(())
        })
        .await
        .map_err(|_| Stop::Broken)??;
        Ok(u64::try_from(bytes).unwrap_or(u64::MAX))
    }

    async fn compared(&self, done: usize, book: &Cut, cover: Cover) -> std::result::Result<Option<Vec<u8>>, Stop> {
        let Some(picture) = self.inside(done, book).await? else {
            return Ok(None);
        };
        let helper = self.api.prepare.helper.clone().ok_or(Stop::Broken)?;
        let _turn = self.api.prepare.covering.acquire().await.map_err(|_| Stop::Broken)?;
        let compared = tokio::task::spawn_blocking(move || from_picture(&helper, &picture, &cover.bytes));
        Ok(compared.await.map_err(|_| Stop::Broken)??)
    }

    async fn inside(&self, done: usize, book: &Cut) -> std::result::Result<Option<Vec<u8>>, Stop> {
        let file = self.file(book).await?;
        let last = self.part(done, &file, Span::Last(TAIL)).await?;
        let mut parts = Parts::new(last.placed.whole).map_err(|_| Stop::Refused)?;
        parts.put(last.placed.start, &last.bytes).map_err(|_| Stop::Refused)?;
        for _ in 0..MOST_PARTS {
            let look;
            (parts, look) = tokio::task::spawn_blocking(move || {
                let look = parts.look();
                (parts, look)
            })
            .await
            .map_err(|_| Stop::Broken)?;
            let needed = match look {
                Look::Cover(picture) => return Ok(Some(picture)),
                Look::Nothing => return Ok(None),
                Look::Needs(needed) => needed,
            };
            let span = Span::From(needed.start, needed.end - needed.start);
            let part = self.part(done, &file, span).await?;
            if part.placed.whole != last.placed.whole {
                return Err(Stop::CutOff);
            }
            parts.put(part.placed.start, &part.bytes).map_err(|_| Stop::Refused)?;
        }
        Ok(None)
    }

    async fn file(&self, book: &Cut) -> std::result::Result<String, Stop> {
        if book.chapter != WHOLE_SERIES {
            return Ok(book.chapter.clone());
        }
        if let Some(file) = &book.file {
            return Ok(file.clone());
        }
        let Source { library, key, .. } = self.source;
        let files = library.reading_order(key, &book.series).await?;
        files.into_iter().next().ok_or(Stop::Refused)
    }

    async fn part(&self, done: usize, file: &str, span: Span) -> std::result::Result<Part, Stop> {
        self.turn(done).await?;
        Ok(self.source.library.part(&self.source.key, file, span).await?)
    }

    async fn turn(&self, done: usize) -> std::result::Result<(), Stop> {
        loop {
            let (run, count) = (self.run.clone(), |n: usize| i64::try_from(n).unwrap_or(i64::MAX));
            let (done, total) = (count(done), count(self.total));
            let (ours, checking) = self
                .api
                .db(move |store| store.write(|tx| Ok(going_on::<S>(tx, &run, done, total)?)))
                .await
                .map_err(|_| Stop::Broken)?;
            if !ours {
                return Err(Stop::Superseded);
            }
            if self.api.reached.silent(self.connection) {
                return Err(Stop::Silent);
            }
            if !checking && !self.api.prepare.busy.anyone() {
                return Ok(());
            }
            tokio::time::sleep(LOOK_AGAIN).await;
        }
    }
}
